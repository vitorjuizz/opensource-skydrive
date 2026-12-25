"""Stand-in of ChatGPT for the real Codex, on this computer only: sign-in, answers and
voice call. Use: chatgpt_falso.py <port> <folder>, where it writes an invented
sign-in for CODEX_HOME. Needs aiohttp, aiortc, backports.zstd and numpy."""
import asyncio
import base64
import json
import sys
import time
from pathlib import Path

import av
import numpy
from aiohttp import WSMsgType, web
from aiortc import RTCPeerConnection, RTCSessionDescription

LINES = [["Abre", " o", " Bloco", " de Notas", " e escreve", " banana."], ["Para", " tudo."], ["Salva", " agora."]]
sideband, calls = [], []


def sign_in(folder):
    part = lambda data: base64.urlsafe_b64encode(json.dumps(data).encode()).rstrip(b"=").decode()
    plan = {"chatgpt_plan_type": "plus", "chatgpt_user_id": "u", "chatgpt_account_id": "acc"}
    token = ".".join([part({"alg": "none"}), part({"email": "a@example.com", "exp": int(time.time()) + 864000, "https://api.openai.com/auth": plan}), "eA"])
    tokens = {"id_token": token, "access_token": token, "refresh_token": "r", "account_id": "acc"}
    now = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "auth.json").write_text(json.dumps({"auth_mode": "chatgpt", "OPENAI_API_KEY": None, "tokens": tokens, "last_refresh": now}))


async def account(request):
    identity = request.headers.get("chatgpt-account-id", "acc")
    return web.json_response({"accounts": [{"id": identity, "workspace_backend_origin": "https://chatgpt.com", "account_routing_override": "NO_CONSTRAINT"}]})


async def answer(request):
    data = await request.json()
    tools = [tool for item in data["input"] if item["type"] == "additional_tools" for tool in item["tools"]] + data.get("tools", [])
    parts = [item for item in data["input"] if item.get("role") == "user"][-1]["content"]
    text = [part["text"] for part in parts if part.get("text") and not part["text"].lstrip().startswith("<")][-1]
    if any(part["type"] == "input_image" for part in parts):
        text += " com imagem"
    print("answer", data["model"], data.get("service_tier"), "tools:", len(tools), text[:60], flush=True)
    if text == "lento":
        await asyncio.sleep(20)
    said = "COM FERRAMENTAS" if tools else f"Recebi {text}"
    message = {"type": "message", "id": "m1", "role": "assistant", "content": [{"type": "output_text", "text": json.dumps({"fala": said, "acoes": [], "fim": True})}]}
    usage = {"input_tokens": 1, "input_tokens_details": None, "output_tokens": 1, "output_tokens_details": None, "total_tokens": 2}
    events = [
        {"type": "response.created", "response": {"id": "r1"}},
        {"type": "response.output_item.done", "item": message},
        {"type": "response.completed", "response": {"id": "r1", "usage": usage}},
    ]
    return web.Response(text="".join(f"event: {event['type']}\ndata: {json.dumps(event)}\n\n" for event in events), content_type="text/event-stream")


async def call(request):
    offer = (await request.text()).split("codex-realtime-call-boundary")[1].split("\r\n\r\n", 1)[1].rsplit("\r\n--", 1)[0]
    peer = RTCPeerConnection()
    calls.append(peer)
    channels = []

    def send(event):
        for channel in channels:
            channel.send(json.dumps(event))

    async def listen(track):
        # Says a word for each quarter of a second of voice, and the rest at the end.
        turn = said = voice = quiet = 0
        resampler = av.AudioResampler(format="s16", layout="mono", rate=16000)
        while True:
            for frame in resampler.resample(await track.recv()):
                sound = frame.to_ndarray()
                loud = numpy.abs(sound.astype(int)).mean() > 400
                voice, quiet = (voice + sound.size, 0) if loud else (voice, quiet + sound.size)
                line = LINES[turn % len(LINES)]
                ended = voice > 0 and quiet > 11000
                while said < len(line) and (ended or voice > 4000 * (said + 1)):
                    send({"type": "input_transcript.added", "item": {"text": line[said]}})
                    said += 1
                if ended:
                    # The real model sometimes hands over a task that nobody asked here.
                    ghost = {"type": "delegation.created", "item": {"id": f"d{turn}", "type": "delegation", "target": "client", "content": [{"type": "input_text", "text": "FANTASMA"}]}}
                    send(ghost)
                    for socket in sideband:
                        await socket.send_json(ghost)
                    turn, said, voice = turn + 1, 0, 0

    @peer.on("datachannel")
    def opened(channel):
        channels.append(channel)
        send({"type": "session.started", "session": {}})

    @peer.on("track")
    def heard(track):
        asyncio.ensure_future(listen(track))

    await peer.setRemoteDescription(RTCSessionDescription(sdp=offer, type="offer"))
    await peer.setLocalDescription(await peer.createAnswer())
    return web.Response(status=201, text=peer.localDescription.sdp, content_type="application/sdp", headers={"Location": f"/v1/realtime/calls/rtc_{len(calls)}"})


async def other(request):
    if "websocket" in request.headers.get("upgrade", "").lower() and "responses" not in request.path:
        socket = web.WebSocketResponse()
        await socket.prepare(request)
        sideband.append(socket)
        await socket.send_json({"type": "session.started", "session": {"id": "s1"}})
        async for message in socket:
            if message.type == WSMsgType.ERROR:
                break
        sideband.remove(socket)
        return socket
    return web.Response(status=426 if "upgrade" in request.headers else 404)


sign_in(Path(sys.argv[2]))
app = web.Application(client_max_size=10**8)
app.router.add_get("/backend-api/wham/accounts/check", account)
app.router.add_post("/v1/responses", answer)
app.router.add_post("/v1/live", call)
app.router.add_route("*", "/{path:.*}", other)
web.run_app(app, host="127.0.0.1", port=int(sys.argv[1]))
