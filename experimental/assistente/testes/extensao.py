"""The extension in a real Chromium, with this script in the place of the assistant.
Use: python3 testes/extensao.py <chromium>. Needs playwright and Linux."""
import http.server, json, os, socket, struct, sys, tempfile, threading, time
from pathlib import Path
from playwright.sync_api import sync_playwright

here = Path(__file__).resolve().parent
work = Path(tempfile.mkdtemp())
address = str(work / "ponte")
host = work / "host.py"
host.write_text(f"""#!{sys.executable}
import os, socket, sys, threading
line = socket.socket(socket.AF_UNIX); line.connect({address!r})
def up():
    while data := line.recv(65536): os.write(1, data)
threading.Thread(target=up, daemon=True).start()
while data := os.read(0, 65536): line.sendall(data)
""")
host.chmod(0o755)
ident = "fnpcgjagdcigchemkngemjfnomeolnnl"
for place in (work / "perfil" / "NativeMessagingHosts", Path.home() / ".config/google-chrome-for-testing/NativeMessagingHosts", Path.home() / ".config/chromium/NativeMessagingHosts"):
    place.mkdir(parents=True, exist_ok=True)
    (place / "br.ossk.assistente.json").write_text(json.dumps({"name": "br.ossk.assistente", "description": "x", "path": str(host), "type": "stdio", "allowed_origins": [f"chrome-extension://{ident}/"]}))
server = socket.socket(socket.AF_UNIX); server.bind(address); server.listen()

class Pages(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        data = (here / "web.html").read_bytes() if not self.path.startswith("/outra") else b"<title>OSSK Outra</title><button>Voltar aqui</button>"
        self.send_response(200); self.send_header("Content-Type", "text/html; charset=utf-8"); self.end_headers(); self.wfile.write(data)
    def log_message(self, *_): pass
pages = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Pages)
threading.Thread(target=pages.serve_forever, daemon=True).start()
home = f"http://127.0.0.1:{pages.server_port}/"

class Line:
    def __init__(self, link): self.link, self.n = link, 0
    def part(self, size):
        data = b""
        while len(data) < size: data += self.link.recv(size - len(data)) or sys.exit("fechou")
        return data
    def ask(self, op, **more):
        self.n += 1; start = time.perf_counter()
        data = json.dumps({"id": self.n, "op": op, **more}).encode()
        self.link.sendall(struct.pack("<I", len(data)) + data)
        while True:
            answer = json.loads(self.part(struct.unpack("<I", self.part(4))[0]))
            if answer["id"] == self.n: break
        self.ms = (time.perf_counter() - start) * 1000
        return answer

fails = []
def check(name, good, detail=""):
    print("ok    " if good else "FALHOU", name, "" if good else detail)
    if not good: fails.append(name)

with sync_playwright() as p:
    ext = here.parent / "extensao"
    browser = p.chromium.launch_persistent_context(str(work / "perfil"), executable_path=sys.argv[1], headless=False, no_viewport=True,
        ignore_default_args=["--disable-extensions"], args=[f"--disable-extensions-except={ext}", f"--load-extension={ext}", "--no-sandbox", "--window-size=1200,900"])
    server.settimeout(20); link, _ = server.accept(); line = Line(link)
    check("versão", line.ask("ola")["version"] == json.loads((ext / "manifest.json").read_text())["version"])
    page = browser.pages[0]; page.goto(home)
    window = line.ask("janelas")["windows"][0]
    check("janela pelo título", window["title"].startswith("OSSK Web"), window)
    seen = {}
    def read():
        global seen
        seen = line.ask("ler", window=window["id"])
        assert seen["ok"], seen
        return seen
    def one(name, kind=None):
        for part in seen["pages"]:
            for e in part["list"]:
                if e["t"] == name and (not kind or e["r"] == kind): return part, e
        raise KeyError(name)
    def act(name, op, kind=None, **more):
        read(); part, e = one(name, kind)
        return line.ask("agir", tab=seen["tab"], frame=part["frame"], act={"op": op, "doc": part["doc"], "n": e["n"], **more})
    title = lambda text: any(text in page.title() or page.wait_for_timeout(20) for _ in range(60))
    times = []
    for _ in range(10): read(); times.append(line.ms)
    count = sum(len(part["list"]) for part in seen["pages"])
    print(f"  leitura de {count} controles: {sorted(times)[5]:.0f} ms (na página: {seen['pages'][0]['ms']} ms)")
    act("Continuar", "clicar"); check("clica", title("CONTINUOU")); print(f"  clique: {line.ms:.0f} ms")
    check("botão desativado", not act("Parado", "clicar")["ok"])
    check("caixa escondida", (read(), one("Perfume", "CheckBox")[1]["c"] is False)[1])
    act("Perfume", "marcar", "CheckBox", on=True); check("marca", title("CAIXA true"))
    act("Perfume", "marcar", "CheckBox", on=True); check("não inverte", page.evaluate("k.checked"))
    check("lista suspensa", act("Estado", "escrever", "ComboBox", text="bahia", whole=True)["same"] and title("ESTADO Bahia"))
    check("lista sem a opção", "tem:" in act("Estado", "escrever", "ComboBox", text="Acre", whole=True)["why"])
    done = act("Buscar produtos", "escrever", text="sabão em pó", whole=True); check("escreve", done["same"], done); print(f"  escrita: {line.ms:.0f} ms")
    check("lê o que está escrito", (read(), one("Buscar produtos")[1]["v"])[1] == "sabão em pó")
    act("Buscar produtos", "enter"); check("enter envia a busca", title("BUSCOU sabão em pó"))
    check("campo com máscara", act("Telefone", "escrever", text="77900001234", whole=True)["same"])
    act("Digite uma mensagem", "escrever", text="chego já", whole=True); done = act("Digite uma mensagem", "escrever", text="chego às 8, tá?", whole=True)
    check("mensagem inteira trocada", done["same"] and page.inner_text("#c") == "chego às 8, tá?", done)
    act("Marina 13:40 Oi", "clicar"); check("item que só ouve o mouse", title("CONVERSA Marina"))
    act("Dentro do quadro", "clicar"); check("dentro de um quadro", title("QUADRO"))
    act("Na sombra", "clicar"); check("dentro de shadow DOM", title("SOMBRA"))
    read(); text = json.dumps([[e["t"], e.get("v")] for part in seen["pages"] for e in part["list"]]); check("senha e código não saem", "segredo123" not in text and "987" not in text and one("Senha de acesso")[1].get("s") == 1)
    where = [(e["t"], e["b"]) for e in one("Dentro do quadro")[0]["list"]]; check("lugar do quadro", one("Dentro do quadro")[0]["at"][1] > 100, where)
    check("o que está fora da vista vem no fim", sum(e["t"] == "Excluir" for e in seen["pages"][0]["list"]) == 80 and one("Na sombra"))
    act("Excluir", "clicar"); check("exclui", title("RESTAM 79"))
    check("rola", line.ask("agir", tab=seen["tab"], frame=0, act={"op": "rolar", "pixels": 200})["ok"])
    old = one("Continuar"); act("Ir para outra", "clicar"); check("muda de página", title("OSSK Outra"))
    check("alvo antigo não vale", not line.ask("agir", tab=seen["tab"], frame=0, act={"op": "clicar", "doc": old[0]["doc"], "n": old[1]["n"]})["ok"])
    line.ask("ir", window=window["id"], where="voltar"); check("volta", title("OSSK Web"))
    act("Abrir oferta", "clicar"); time.sleep(.6); tabs = line.ask("abas", window=window["id"])["tabs"]; check("link em outra aba", len(tabs) == 2 and tabs[1]["active"], tabs)
    check("texto inteiro", "Voltar aqui" in line.ask("texto", window=window["id"])["text"])
    line.ask("fechar", tabs=[tabs[1]["id"]]); check("fecha a aba", len(line.ask("abas", window=window["id"])["tabs"]) == 1)
    line.ask("ir", window=window["id"], where="reabrir"); time.sleep(.5); check("reabre a aba", len(line.ask("abas", window=window["id"])["tabs"]) == 2)
    line.ask("abrir", window=window["id"], url=home + "?pop"); page.wait_for_timeout(600); page = next(one for one in browser.pages if "?pop" in one.url); page.wait_for_selector("#pop"); read()
    names = [e["t"] for e in seen["pages"][0]["list"]]; check("X sem nome vira Fechar", "Fechar" in names, names[:9])
    check("o que está atrás do pop-up não entra", "Continuar" in names)
    part, e = one("Fechar"); line.ask("agir", tab=seen["tab"], frame=0, act={"op": "clicar", "doc": part["doc"], "n": e["n"]}); check("fecha o pop-up", title("POPUP FECHADO"))
    page.goto("about:blank"); page.goto("chrome://version"); check("página interna", not line.ask("ler", window=window["id"])["ok"])
    browser.close()
sys.exit(f"falharam: {fails}" if fails else 0)
