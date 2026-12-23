//! Microphone and local transcription. The sound stays in memory and is given to
//! whisper.cpp, which runs on this computer.
use std::path::{Path, PathBuf};

pub const RATE: u32 = 16_000;
const BLOCK: usize = 1_600; // 100 ms
/// Loudness of the last block, from 0 to 100, for the drawing of the voice.
pub static LEVEL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Cuts one sentence out of the microphone by its volume.
pub struct Sentence {
    noise: Vec<f32>,
    speech: u32,
    silence: u32,
    blocks: u32,
    pub samples: Vec<i16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    More,
    Complete,
    Nothing,
}

impl Default for Sentence {
    fn default() -> Self {
        Self::new()
    }
}

impl Sentence {
    pub fn new() -> Self {
        Self { noise: Vec::new(), speech: 0, silence: 0, blocks: 0, samples: Vec::new() }
    }

    pub fn started(&self) -> bool {
        self.speech >= 2
    }

    /// One block of 100 ms.
    pub fn push(&mut self, block: &[i16]) -> Heard {
        let power = block.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / block.len().max(1) as f64;
        let level = power.sqrt() as f32;
        LEVEL.store(((level / 32.0).sqrt() * 10.0).min(100.0) as u32, std::sync::atomic::Ordering::Relaxed);
        self.blocks += 1;
        self.samples.extend_from_slice(block);
        // The quietest blocks tell how loud the room is.
        self.noise.push(level);
        let mut sorted = self.noise.clone();
        sorted.sort_by(f32::total_cmp);
        let room = sorted[sorted.len() / 5];
        if level > (room * 2.8).clamp(260.0, 2_500.0) {
            self.speech += 1;
            self.silence = 0;
        } else {
            self.silence += 1;
        }
        if !self.started() {
            // Keeps half a second before the voice, so the first sound is not lost.
            if self.silence > 5 {
                self.speech = 0;
                let extra = self.samples.len().saturating_sub(5 * BLOCK);
                self.samples.drain(..extra);
            }
            return if self.blocks > 80 { Heard::Nothing } else { Heard::More };
        }
        if self.silence >= 10 || self.samples.len() > 25 * RATE as usize { Heard::Complete } else { Heard::More }
    }
}

pub fn wav(samples: &[i16]) -> Vec<u8> {
    let size = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    out
}

/// Whisper writes notes and known phrases when it hears no words.
pub fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '[' | '(' | '*' if depth == 0 => depth = 1,
            ']' | ')' | '*' => depth = 0,
            '♪' => {}
            '\n' | '\r' | '\t' => out.push(' '),
            c if depth == 0 && !c.is_control() => out.push(c),
            _ => {}
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = out.to_lowercase();
    let invented = ["amara.org", "legendas pela comunidade", "obrigado por assistir", "inscreva-se no canal", "legendas em português"];
    if invented.iter().any(|phrase| lower.contains(phrase)) || !out.chars().any(char::is_alphanumeric) { String::new() } else { out }
}

pub const MODEL_NAME: &str = "ggml-small-q5_1.bin";
pub const MODEL_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin";
pub const MODEL_SHA256: &str = "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb";
pub const MODEL_SIZE: u64 = 190_085_487;

pub struct Ears {
    pub program: PathBuf,
    pub model: PathBuf,
}

impl Ears {
    pub fn ready(&self) -> bool {
        self.program.is_file() && self.model.is_file()
    }

    pub fn transcribe(&self, samples: &[i16]) -> Result<String, String> {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().clamp(2, 8));
        let seconds = samples.len() as f32 / RATE as f32;
        // Whisper always works on 30 s. A shorter window makes a short sentence faster.
        let context = ((seconds * 50.0) as u32 + 200).clamp(512, 1_500);
        let mut command = Command::new(&self.program);
        command.arg("-m").arg(&self.model).args(["-l", "pt", "-np", "-bs", "3", "-t", &threads.to_string(), "-ac", &context.to_string()]);
        // Without another name for the output, "-" as input turns off the printed text.
        // No file is written, because no file format is asked for.
        command.args(["-of", "voz", "-f", "-"]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "o reconhecimento de voz não abriu")?;
        let mut input = child.stdin.take().ok_or("sem entrada")?;
        let sound = wav(samples);
        let writer = std::thread::spawn(move || {
            let _ = input.write_all(&sound);
        });
        let output = child.wait_with_output().map_err(|_| "o reconhecimento de voz falhou")?;
        let _ = writer.join();
        if !output.status.success() {
            return Err("o reconhecimento de voz falhou".into());
        }
        Ok(clean(&String::from_utf8_lossy(&output.stdout)))
    }
}

/// Downloads the voice model once, over https, and keeps it only if it is exactly
/// the expected file.
#[cfg(windows)]
pub fn download(model: &Path, mut progress: impl FnMut(u32), stopped: &dyn Fn() -> bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let system = std::env::var_os("SYSTEMROOT").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("System32");
    let part = model.with_extension("part");
    std::fs::create_dir_all(model.parent().ok_or("pasta inválida")?).map_err(|_| "sem acesso à pasta do programa")?;
    let mut child = Command::new(system.join("curl.exe"))
        .args(["--fail", "--location", "--silent", "--proto", "=https", "--proto-redir", "=https", "--retry", "3", "--continue-at", "-", "--output"])
        .arg(&part)
        .arg(MODEL_URL)
        .creation_flags(0x0800_0000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "não consegui iniciar o download")?;
    let ok = loop {
        if let Ok(Some(status)) = child.try_wait() {
            break status.success();
        }
        if stopped() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("download interrompido".into());
        }
        progress((std::fs::metadata(&part).map_or(0, |m| m.len()) * 100 / MODEL_SIZE).min(100) as u32);
        std::thread::sleep(std::time::Duration::from_millis(400));
    };
    if !ok {
        return Err("o download falhou. Confira a internet e tente de novo".into());
    }
    let output = Command::new(system.join("certutil.exe")).arg("-hashfile").arg(&part).arg("SHA256").creation_flags(0x0800_0000).output().map_err(|_| "não consegui conferir o arquivo")?;
    let text = String::from_utf8_lossy(&output.stdout).to_lowercase();
    if !text.lines().any(|line| line.replace(' ', "").trim() == MODEL_SHA256) {
        let _ = std::fs::remove_file(&part);
        return Err("o arquivo de voz veio diferente do esperado e foi apagado".into());
    }
    std::fs::rename(&part, model).map_err(|_| "não consegui guardar o arquivo de voz".into())
}

#[cfg(windows)]
pub fn listen(stopped: &dyn Fn() -> bool, mut speaking: impl FnMut()) -> Result<Option<Vec<i16>>, String> {
    use std::time::Duration;
    use windows::Win32::Media::Audio::*;
    const COUNT: usize = 8;
    let format = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
    let mut device = HWAVEIN::default();
    let header = size_of::<WAVEHDR>() as u32;
    let mut buffers = vec![[0_i16; BLOCK]; COUNT];
    let mut headers = [WAVEHDR::default(); COUNT];
    // SAFETY: the buffers and headers live until waveInReset and waveInClose below,
    // which end every use of them.
    unsafe {
        if waveInOpen(Some(&raw mut device), WAVE_MAPPER, &raw const format, None, None, CALLBACK_NULL) != 0 {
            return Err("não consegui usar o microfone. Veja Configurações > Privacidade > Microfone".into());
        }
        for (header_of, buffer) in headers.iter_mut().zip(&mut buffers) {
            header_of.lpData = windows::core::PSTR(buffer.as_mut_ptr().cast());
            header_of.dwBufferLength = (BLOCK * 2) as u32;
            waveInPrepareHeader(device, &raw mut *header_of, header);
            waveInAddBuffer(device, &raw mut *header_of, header);
        }
        let mut sentence = Sentence::new();
        let mut result = if waveInStart(device) == 0 { Heard::More } else { Heard::Nothing };
        let (mut next, mut announced, mut waited) = (0, false, 0);
        while result == Heard::More && !stopped() {
            let current = &raw mut headers[next];
            if std::ptr::read_volatile(&raw const (*current).dwFlags) & WHDR_DONE == 0 {
                waited += 1;
                if waited > 300 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            waited = 0;
            result = sentence.push(&buffers[next]);
            if sentence.started() && !announced {
                announced = true;
                speaking();
            }
            waveInAddBuffer(device, current, header);
            next = (next + 1) % COUNT;
        }
        waveInReset(device);
        for header_of in &mut headers {
            waveInUnprepareHeader(device, &raw mut *header_of, header);
        }
        waveInClose(device);
        if waited > 300 {
            return Err("o microfone parou de responder".into());
        }
        Ok((result == Heard::Complete && !stopped()).then_some(sentence.samples))
    }
}

/// The voice of Windows, on its own thread. Each sentence replaces the last one.
#[cfg(windows)]
pub fn speaker() -> std::sync::mpsc::Sender<String> {
    use windows::Win32::Media::Speech::{ISpVoice, SPF_ASYNC, SPF_IS_NOT_XML, SPF_PURGEBEFORESPEAK, SpVoice};
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    let (send, receive) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        // SAFETY: COM of this thread, which ends with the program.
        let voice: Option<ISpVoice> = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&SpVoice, None, CLSCTX_ALL).ok()
        };
        for text in receive {
            if let Some(voice) = &voice {
                let wide = windows::core::HSTRING::from(&text);
                // SAFETY: Speak copies the text before it returns.
                let _ = unsafe { voice.Speak(&wide, (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0 | SPF_IS_NOT_XML.0) as u32, None) };
            }
        }
    });
    send
}

#[cfg(not(windows))]
pub fn download(_: &Path, _: impl FnMut(u32), _: &dyn Fn() -> bool) -> Result<(), String> {
    Err("só no Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(level: i16) -> Vec<i16> {
        (0..BLOCK).map(|i| if i % 2 == 0 { level } else { -level }).collect()
    }

    #[test]
    fn a_sentence_ends_with_silence() {
        let mut s = Sentence::new();
        for _ in 0..20 {
            assert_eq!(s.push(&block(60)), Heard::More);
        }
        for _ in 0..12 {
            assert_eq!(s.push(&block(4_000)), Heard::More);
        }
        let results: Vec<_> = (0..10).map(|_| s.push(&block(60))).collect();
        assert_eq!(results[9], Heard::Complete);
        assert!(results[..9].iter().all(|r| *r == Heard::More));
        let seconds = s.samples.len() / BLOCK;
        assert!((22..=28).contains(&seconds), "{seconds}");
    }

    #[test]
    fn silence_and_a_noisy_room_are_not_a_sentence() {
        for level in [0, 60, 900] {
            let mut s = Sentence::new();
            let last = (0..81).map(|_| s.push(&block(level))).last();
            assert_eq!(last, Some(Heard::Nothing), "{level}");
        }
    }

    #[test]
    fn a_pause_inside_the_sentence_does_not_end_it() {
        let mut s = Sentence::new();
        for level in [60, 60, 60, 60, 60, 3_000, 3_000, 3_000, 60, 60, 60, 60, 60, 60, 3_000, 3_000] {
            assert_eq!(s.push(&block(level)), Heard::More);
        }
    }

    #[test]
    fn notes_and_invented_phrases_are_dropped() {
        assert_eq!(clean(" [Música] Abrir o\n bloco de notas. (risos)"), "Abrir o bloco de notas.");
        for text in ["[BLANK_AUDIO]", "Legendas pela comunidade Amara.org", "...", "*suspiro*", "♪"] {
            assert_eq!(clean(text), "", "{text}");
        }
        assert_eq!(wav(&[1, 2]).len(), 48);
    }
}
