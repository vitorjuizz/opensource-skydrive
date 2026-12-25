//! The real Codex with a stand-in of ChatGPT on this computer: no account and no
//! internet. Needs OSSK_CODEX, the program, OSSK_FALSO, the
//! address of `testes/chatgpt_falso.py`, and CODEX_HOME, the folder given to it.
use assistente::codex::Server;
use assistente::voice::Hear;
use assistente::{live, plan};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

fn open() -> Arc<Server> {
    let program = PathBuf::from(std::env::var_os("OSSK_CODEX").unwrap());
    let address = std::env::var("OSSK_FALSO").unwrap();
    let extra = [format!("openai_base_url=\"{address}/v1\""), format!("chatgpt_base_url=\"{address}/backend-api\""), format!("experimental_realtime_ws_base_url=\"{address}/v1\"")];
    let started = Instant::now();
    let server = Server::start(&program, &std::env::temp_dir().join("ossk codex"), &extra.each_ref().map(String::as_str)).unwrap();
    println!("Codex open in {:?}", started.elapsed());
    Arc::new(server)
}

fn samples(name: &str) -> Vec<i16> {
    let data = std::fs::read(Path::new("testes").join(name)).unwrap();
    let start = data.windows(4).position(|part| part == b"data").unwrap() + 8;
    data[start..].chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect()
}

#[test]
#[ignore = "needs the real Codex and the stand-in"]
fn asks_and_stops() {
    let server = open();
    let schema = serde_json::from_str(&plan::schema()).unwrap();
    let started = Instant::now();
    let chat = server.conversation(plan::SYSTEM, false).unwrap();
    for text in ["primeiro", "segundo"] {
        let answer = chat.ask(text, None, &schema, Duration::from_secs(30), &|| false, &mut |_| false).unwrap();
        println!("{:?} {answer}", started.elapsed());
        assert!(answer.contains(text) && plan::parse(&answer).is_ok());
    }
    // The smallest picture there is.
    let dot = [
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44, 0x41, 0x54,
        0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0, 5, 0, 1, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let file = std::env::temp_dir().join(format!("ossk-ponto-{}.png", std::process::id()));
    std::fs::write(&file, dot).unwrap();
    let answer = chat.ask("terceiro", Some(&file), &schema, Duration::from_secs(30), &|| false, &mut |_| false).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert!(answer.contains("terceiro com imagem"), "{answer}");
    let started = Instant::now();
    assert_eq!(chat.ask("lento", None, &schema, Duration::from_secs(30), &|| started.elapsed() > Duration::from_secs(1), &mut |_| false), Err("parado".into()));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
#[ignore = "needs the real Codex and the stand-in"]
fn hears_by_the_call() {
    let server = open();
    let (send, blocks) = channel();
    let on = Arc::new(AtomicBool::new(true));
    let mine = on.clone();
    std::thread::spawn(move || {
        let mut clock = Instant::now();
        for (file, pause) in [("longo.wav", 25), ("parar.wav", 25), ("clicar.wav", 30)] {
            for block in samples(file).into_iter().chain(vec![0; pause * 1_600]).collect::<Vec<_>>().chunks_exact(1_600) {
                clock += Duration::from_millis(100);
                std::thread::sleep(clock.saturating_duration_since(Instant::now()));
                let _ = send.send(block.to_vec());
            }
        }
        mine.store(false, Ordering::Relaxed);
    });
    let begin = Instant::now();
    let (tell, heard) = channel();
    let result = live::follow(&blocks, &on, || Ok(server.clone()), &move |event| {
        println!("{:>6.2} s  {event:?}", begin.elapsed().as_secs_f32());
        let _ = tell.send(event);
    });
    assert_eq!(result, Ok(()));
    let events: Vec<_> = heard.try_iter().collect();
    assert_eq!(events.first(), Some(&Hear::Open));
    let sentences: Vec<_> = events.iter().filter_map(|event| if let Hear::Sentence(text) = event { Some(text.as_str()) } else { None }).collect();
    assert_eq!(sentences, ["Abre o Bloco de Notas e escreve banana.", "Para tudo.", "Salva agora."]);
}
