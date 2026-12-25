//! Downloads the real model and follows invented sentences as if they came from
//! the open microphone. Needs OSSK_VOZ, the folder of ouvido.exe, and
//! OSSK_AMOSTRAS, "testes".
#![cfg(windows)]
use assistente::voice::{self, Better, CAREFUL, Ears, Hear, QUICK, Recognizer, Step, Stream};
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

fn samples(name: &str) -> Vec<i16> {
    let data = std::fs::read(PathBuf::from(std::env::var_os("OSSK_AMOSTRAS").unwrap()).join(name)).unwrap();
    let start = data.windows(4).position(|part| part == b"data").unwrap() + 8;
    data[start..].chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect()
}

#[test]
#[ignore = "downloads 250 MB"]
fn follows_portuguese_in_real_time() {
    let program = PathBuf::from(std::env::var_os("OSSK_VOZ").unwrap()).join("ouvido.exe");
    let folder = std::env::temp_dir().join("ossk voz do Vítor");
    voice::download(&folder, |_| {}, &|| false).unwrap();
    assert!(voice::missing(&folder).is_empty());
    let mut open = [&QUICK, &CAREFUL].map(|model| {
        let started = Instant::now();
        let mut ears = Ears::open(&program, &folder, model).unwrap();
        println!("{} loaded in {:?}", model.name, started.elapsed());
        for seconds in [1, 3, 8] {
            let sound: Vec<i16> = samples("longo.wav").into_iter().take(seconds * 16_000).collect();
            let started = Instant::now();
            let text = ears.transcribe(&sound).unwrap();
            println!("{seconds} s of sound in {:?}: {text}", started.elapsed());
        }
        println!("noise: {:?}", ears.transcribe(&samples("ruido.wav")).unwrap());
        Some(ears)
    });
    let (quick, careful) = (open[0].take().unwrap(), open[1].take().unwrap());

    // Noise without a voice does not even reach the models.
    let mut stream = Stream::default();
    for block in samples("ruido.wav").chunks_exact(1_600) {
        assert_eq!(stream.push(block), Step::Quiet);
    }

    let (tell, heard) = channel();
    let begin = Instant::now();
    let mut recognizer = Recognizer::start(Some(quick), Better::Here(careful), move |event| {
        let _ = tell.send((begin.elapsed(), event));
    });
    let mut stream = Stream::default();
    let mut ends = Vec::new();
    let mut clock = Instant::now();
    let mut events: Vec<(Duration, Hear)> = Vec::new();
    for file in ["abrir.wav", "longo.wav", "clicar.wav", "", "parar.wav"] {
        if file == "parar.wav" {
            // The order to stop drops what was not delivered yet, on purpose.
            while events.iter().filter(|(_, event)| matches!(event, Hear::Sentence(_))).count() < 3 {
                let Ok(event) = heard.recv_timeout(Duration::from_secs(60)) else { break };
                events.push(event);
            }
            clock = Instant::now();
        }
        let sound = if file.is_empty() { vec![0; 12 * 16_000] } else { samples(file) };
        for block in sound.chunks_exact(1_600) {
            clock += Duration::from_millis(100);
            std::thread::sleep(clock.saturating_duration_since(Instant::now()));
            let step = stream.push(block);
            recognizer.follow(step, &mut stream);
            if step == Step::Ended {
                ends.push(begin.elapsed());
            }
        }
    }
    // A slow machine takes longer than the speech; the order is what matters.
    while let Ok(event) = heard.recv_timeout(Duration::from_secs(25)) {
        events.push(event);
    }
    for (at, event) in &events {
        println!("{:>6.2} s  {event:?}", at.as_secs_f32());
    }
    let sentences: Vec<_> = events.iter().filter_map(|(at, event)| if let Hear::Sentence(text) = event { Some((*at, text.to_lowercase())) } else { None }).collect();
    println!("sentences ended at {ends:?}");
    let all = sentences.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(" ");
    // In the order they were said: the short command does not pass the long sentence.
    let mut rest = all.as_str();
    for word in ["abr", "notas", "tomate", "trabal", "arquivo", "para tudo"] {
        let at = rest.find(word).unwrap_or_else(|| panic!("{word}: {all}"));
        rest = &rest[at + word.len()..];
    }
    assert!(events.iter().filter(|(_, event)| matches!(event, Hear::Words(..))).count() >= 4);
}
