//! Downloads the real model and transcribes two sentences with the installed
//! engine. Needs OSSK_VOZ, the folder of whisper-cli.exe, and OSSK_AMOSTRAS, "testes".
#![cfg(windows)]
use assistente::voice::{self, Ears};
use std::path::PathBuf;
use std::time::Instant;

fn samples(name: &str) -> Vec<i16> {
    let data = std::fs::read(PathBuf::from(std::env::var_os("OSSK_AMOSTRAS").unwrap()).join(name)).unwrap();
    let start = data.windows(4).position(|part| part == b"data").unwrap() + 8;
    data[start..].chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect()
}

#[test]
#[ignore = "downloads 190 MB"]
fn downloads_and_understands_portuguese() {
    let ears = Ears { program: PathBuf::from(std::env::var_os("OSSK_VOZ").unwrap()).join("whisper-cli.exe"), model: std::env::temp_dir().join("ossk voz do Vítor").join(voice::MODEL_NAME) };
    if !ears.model.is_file() {
        voice::download(&ears.model, |_| {}, &|| false).unwrap();
    }
    assert!(ears.ready());
    for (file, words) in [("abrir.wav", ["abri", "notas"]), ("clicar.wav", ["cli", "arquivo"])] {
        let sound = samples(file);
        // The same cut that the microphone uses.
        let mut sentence = voice::Sentence::new();
        for block in sound.chunks(1_600) {
            if sentence.push(block) == voice::Heard::Complete {
                break;
            }
        }
        assert!(sentence.started(), "{file}");
        let started = Instant::now();
        let text = ears.transcribe(&sentence.samples).unwrap();
        println!("{file}: {} samples \"{text}\" in {:?}", sentence.samples.len(), started.elapsed());
        assert!(words.iter().all(|word| text.to_lowercase().contains(word)), "{text}");
    }
    assert_eq!(ears.transcribe(&[0; 16_000]).unwrap(), "");
}
