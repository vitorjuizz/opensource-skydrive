//! Stands in for Codex in the tests of the window, with no network but this computer:
//! answers the requests like `claude_falso` and is the other side of the voice call.
//! After each sound it says the next line of "falas.txt", beside it.
#[allow(dead_code)]
#[path = "claude_falso.rs"]
mod claude;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::net::UdpSocket;
use std::time::Instant;
use str0m::change::SdpOffer;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, Input, Output, Rtc, RtcConfig};

fn say(message: &Value) {
    println!("{message}");
    std::io::stdout().flush().unwrap();
}

fn main() {
    if !std::env::args().any(|arg| arg == "app-server") {
        std::process::exit(2);
    }
    let diary = std::env::current_exe().unwrap().with_file_name("pedidos.txt");
    let mut threads = 0;
    for line in std::io::stdin().lock().lines() {
        let message: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let (method, params) = (message["method"].as_str().unwrap_or_default(), &message["params"]);
        let thread = params["threadId"].clone();
        let result = match method {
            "initialized" => continue,
            "config/read" => json!({"config": {}}),
            "account/read" => json!({"account": {"type": "chatgpt", "email": null, "planType": "plus"}}),
            "model/list" => json!({"data": [{"id": "gpt-9-luna", "isDefault": true}]}),
            "thread/start" => {
                threads += 1;
                json!({"modelProvider": "openai", "thread": {"id": format!("t{threads}")}})
            }
            "turn/start" => json!({"turn": {"id": "v1"}}),
            _ => json!({}),
        };
        say(&json!({"id": message["id"], "result": result}));
        if method == "turn/start" {
            let prompt = params["input"][0]["text"].as_str().unwrap();
            writeln!(std::fs::OpenOptions::new().create(true).append(true).open(&diary).unwrap(), "{prompt}").unwrap();
            let text = claude::answer(&serde_json::from_str(prompt).unwrap()).to_string();
            say(&json!({"method": "item/completed", "params": {"threadId": thread, "item": {"type": "agentMessage", "text": text}}}));
            say(&json!({"method": "turn/completed", "params": {"threadId": thread, "turn": {"id": "v1", "status": "completed"}}}));
        }
        let broken = std::env::current_exe().unwrap().with_file_name("sem-voz.txt").is_file();
        if method == "thread/realtime/start" && broken {
            say(&json!({"method": "thread/realtime/error", "params": {"threadId": thread, "message": "voice limit reached"}}));
        } else if method == "thread/realtime/start" {
            let offer = SdpOffer::from_sdp_string(params["transport"]["sdp"].as_str().unwrap()).unwrap();
            str0m::crypto::from_feature_flags().install_process_default();
            let probe = UdpSocket::bind("0.0.0.0:0").unwrap();
            probe.connect("1.1.1.1:443").unwrap();
            let socket = UdpSocket::bind((probe.local_addr().unwrap().ip(), 0)).unwrap();
            socket.set_nonblocking(true).unwrap();
            let mut rtc = RtcConfig::new().clear_codecs().enable_opus(true, false).build(Instant::now());
            rtc.add_local_candidate(Candidate::host(socket.local_addr().unwrap(), "udp").unwrap());
            let answer = rtc.sdp_api().accept_offer(offer).unwrap();
            say(&json!({"method": "thread/realtime/sdp", "params": {"threadId": thread, "sdp": answer.to_sdp_string()}}));
            std::thread::spawn(move || call(rtc, &socket));
        }
    }
}

fn call(mut rtc: Rtc, socket: &UdpSocket) {
    let lines = std::fs::read_to_string(std::env::current_exe().unwrap().with_file_name("falas.txt")).unwrap_or_default();
    let mut lines = lines.lines();
    let mut decoder = opus::Decoder::new(16_000, opus::Channels::Mono).unwrap();
    let (mut loud, mut quiet, mut channel) = (0, 0, None);
    let mut data = [0_u8; 2_000];
    while rtc.is_alive() {
        if let Ok((size, source)) = socket.recv_from(&mut data) {
            if let Ok(contents) = data[..size].try_into() {
                let receive = Receive { proto: Protocol::Udp, source, destination: socket.local_addr().unwrap(), contents };
                let _ = rtc.handle_input(Input::Receive(Instant::now(), receive));
            }
        } else {
            std::thread::sleep(std::time::Duration::from_millis(5));
            let _ = rtc.handle_input(Input::Timeout(Instant::now()));
        }
        let mut words = None;
        while let Ok(output) = rtc.poll_output() {
            match output {
                Output::Timeout(_) => break,
                Output::Transmit(packet) => drop(socket.send_to(&packet.contents, packet.destination)),
                Output::Event(Event::ChannelOpen(id, _)) => channel = Some(id),
                Output::Event(Event::MediaData(media)) => {
                    let mut sound = [0_i16; 5_760];
                    let size = decoder.decode(&media.data, &mut sound, false).unwrap_or(0);
                    if sound[..size].iter().map(|s| i64::from(*s).abs()).sum::<i64>() > 400 * size as i64 {
                        (loud, quiet) = (loud + 1, 0);
                    } else {
                        quiet += 1;
                    }
                    if loud > 5 && quiet == 15 {
                        loud = 0;
                        words = lines.next();
                    }
                }
                Output::Event(_) => {}
            }
        }
        for word in words.into_iter().flat_map(str::split_whitespace) {
            let event = json!({"type": "input_transcript.added", "item": {"text": format!(" {word}")}}).to_string();
            if let Some(mut channel) = channel.and_then(|id| rtc.channel(id)) {
                let _ = channel.write(false, event.as_bytes());
            }
        }
    }
}
