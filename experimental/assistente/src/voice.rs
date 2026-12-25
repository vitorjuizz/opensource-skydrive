//! Microphone and local transcription. The sound stays in memory and is given to
//! whisper.cpp, which runs on this computer.
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};

pub const RATE: u32 = 16_000;
pub const BLOCK: usize = 1_600; // 100 ms
/// Loudness of the last block, from 0 to 100, for the drawing of the voice.
pub static LEVEL: AtomicU32 = AtomicU32::new(0);
/// Last moment with a voice, to measure how long the person waits.
static VOICE: Mutex<Option<std::time::Instant>> = Mutex::new(None);

pub fn ended() -> std::time::Instant {
    VOICE.lock().ok().and_then(|time| *time).unwrap_or_else(std::time::Instant::now)
}

/// When words came that are not a whole sentence yet.
static PENDING: Mutex<Option<std::time::Instant>> = Mutex::new(None);

pub fn pending(more: bool) {
    if let Ok(mut time) = PENDING.lock() {
        *time = more.then(std::time::Instant::now);
    }
}

/// The person is in the middle of a sentence.
pub fn speaking() -> bool {
    let since = |time: &Mutex<Option<std::time::Instant>>, ms: u128| time.lock().is_ok_and(|time| time.is_some_and(|time| time.elapsed().as_millis() < ms));
    since(&PENDING, 3_000)
}

/// Follows the microphone without end and finds where each sentence starts and
/// stops, by the volume.
#[derive(Default)]
pub struct Stream {
    recent: VecDeque<f32>,
    speech: u32,
    silence: u32,
    since_text: u32,
    pub samples: Vec<i16>,
}

/// Finds a snap of the fingers: short, sharp and alone. A voice lasts longer, and a
/// knock on the desk is deeper.
#[derive(Default)]
pub struct Snaps {
    /// Loudness and sharpness of each piece of 5 ms, the newest at the end.
    past: VecDeque<(f32, f32)>,
    rest: u32,
}

impl Snaps {
    pub fn push(&mut self, block: &[i16]) -> bool {
        const PIECE: usize = RATE as usize / 200;
        const BEFORE: usize = 24;
        const AFTER: usize = 14;
        let mut found = false;
        for piece in block.chunks_exact(PIECE) {
            let mean = |sum: f32| (sum / PIECE as f32).sqrt();
            let loud = mean(piece.iter().map(|s| f32::from(*s).powi(2)).sum());
            let sharp = mean(piece.windows(2).map(|pair| (f32::from(pair[1]) - f32::from(pair[0])).powi(2)).sum()) / loud.max(1.0);
            self.past.push_back((loud, sharp));
            self.rest = self.rest.saturating_sub(1);
            if self.past.len() <= BEFORE + AFTER {
                continue;
            }
            self.past.pop_front();
            let (peak, edge) = self.past[BEFORE];
            let most = |list: std::ops::Range<usize>| list.map(|at| self.past[at].0).fold(0.0, f32::max);
            let quiet = most(0..BEFORE - 2);
            // Loud against what came before, gone in a moment, and full of high sound.
            if self.rest == 0 && peak > 2_500.0 && peak > quiet * 7.0 && peak >= most(BEFORE + 1..BEFORE + 4) && most(BEFORE + 9..BEFORE + AFTER) < peak * 0.18 && edge > 0.75 {
                found = true;
                self.rest = 160;
            }
        }
        found
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Quiet,
    /// First moment of a sentence.
    Started,
    Speaking,
    /// Time to show what was said until now.
    Due,
    /// A short silence: the sentence may be over.
    Paused,
    /// The sentence is over and is in `samples`, until the next block.
    Ended,
    /// It was a cough or a knock.
    Dropped,
}

const BEFORE: usize = 5;
const PAUSE: u32 = 3;
const END: u32 = 8;
const LONGEST: usize = 20 * RATE as usize;

impl Stream {
    /// What was heard is already delivered.
    pub fn cut(&mut self) {
        self.samples.clear();
        (self.speech, self.silence, self.since_text) = (0, 0, 0);
    }

    pub fn talking(&self) -> bool {
        self.speech >= 2
    }

    /// The last block had a voice.
    pub fn loud(&self) -> bool {
        self.silence == 0
    }

    /// Amount of speech, that tells whether two copies hold the same words.
    pub fn speech(&self) -> u32 {
        self.speech
    }

    /// One block of 100 ms.
    pub fn push(&mut self, block: &[i16]) -> Step {
        if self.talking() && self.silence >= END || self.samples.len() >= LONGEST {
            self.cut();
        }
        let power = block.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / block.len().max(1) as f64;
        let level = power.sqrt() as f32;
        LEVEL.store(((level / 32.0).sqrt() * 10.0).min(100.0) as u32, Ordering::Relaxed);
        self.samples.extend_from_slice(block);
        // The quietest blocks of the last seconds tell how loud the room is.
        self.recent.push_back(level);
        if self.recent.len() > 120 {
            self.recent.pop_front();
        }
        let mut sorted: Vec<f32> = self.recent.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let room = sorted[sorted.len() / 5];
        let was_talking = self.talking();
        if level > (room * 2.8).clamp(260.0, 2_500.0) {
            self.speech += 1;
            self.silence = 0;
            if let (true, Ok(mut time)) = (self.speech > 1, VOICE.lock()) {
                *time = Some(std::time::Instant::now());
            }
        } else {
            self.silence += 1;
        }
        if !self.talking() {
            // Keeps half a second before the voice, so the first sound is not lost.
            if self.silence > BEFORE as u32 {
                self.speech = 0;
                let extra = self.samples.len().saturating_sub(BEFORE * BLOCK);
                self.samples.drain(..extra);
            }
            return Step::Quiet;
        }
        if !was_talking {
            return Step::Started;
        }
        self.since_text += 1;
        if self.silence >= END || self.samples.len() >= LONGEST {
            return if self.speech >= 3 { Step::Ended } else { Step::Dropped };
        }
        if self.silence == PAUSE && self.speech >= 3 {
            self.since_text = 0;
            return Step::Paused;
        }
        if self.silence == 0 && self.since_text >= 7 {
            self.since_text = 0;
            return Step::Due;
        }
        Step::Speaking
    }
}

/// The engine sometimes gets stuck and writes the same words again and again: three
/// times in a row become one.
fn once(words: &[&str]) -> String {
    let same = |a: &str, b: &str| a.trim_matches(|c: char| !c.is_alphanumeric()).eq_ignore_ascii_case(b.trim_matches(|c: char| !c.is_alphanumeric()));
    let mut out: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let size = (1..=12).find(|size| {
            let part = &words[i..(i + size).min(words.len())];
            i + size * 3 <= words.len() && (1..3).all(|turn| part.iter().zip(&words[i + size * turn..]).all(|(a, b)| same(a, b)))
        });
        let Some(size) = size else {
            out.push(words[i]);
            i += 1;
            continue;
        };
        out.extend(&words[i..i + size]);
        // The last turn may be cut in the middle.
        let start = i;
        while i < words.len() && same(words[i], words[start + (i - start) % size]) {
            i += 1;
        }
    }
    out.join(" ")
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
    let out = once(&out.split_whitespace().collect::<Vec<_>>());
    // The rest of the sentence before.
    let out = out.trim_start_matches(['.', ',', '…', ';', ':', '!', '?', '-', ' ']).to_string();
    // The name as it is written, and not as it is heard.
    let named = |word: &str| {
        let core = word.trim_matches(|c: char| !c.is_alphanumeric());
        if matches!(core.to_lowercase().as_str(), "cron" | "crom" | "crome" | "cromo" | "chrom" | "chromo" | "kromo") { word.replacen(core, "Chrome", 1) } else { word.into() }
    };
    let out = out.split(' ').map(named).collect::<Vec<_>>().join(" ");
    let lower = out.to_lowercase();
    let invented = ["amara.org", "legendas pela comunidade", "obrigado por assistir", "inscreva-se no canal", "legendas em português"];
    if invented.iter().any(|phrase| lower.contains(phrase)) || !out.chars().any(char::is_alphanumeric) { String::new() } else { out }
}

/// A voice model: exactly this file, from this address.
pub struct Model {
    pub name: &'static str,
    sha256: &'static str,
    pub size: u64,
}
/// Light, for the words that appear while the person speaks.
pub const QUICK: Model = Model { name: "ggml-base-q5_1.bin", sha256: "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898", size: 59_707_625 };
/// Better, for the sentence that counts.
pub const CAREFUL: Model = Model { name: "ggml-small-q5_1.bin", sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb", size: 190_085_487 };
const SOURCE: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/";

/// Understands Portuguese and English in a fraction of a second, with no service.
pub const FRESH: Model = Model { name: "ggml-parakeet-tdt-0.6b-v3-q4_k.bin", sha256: "8b205b8b39c6535e153de6fb11c51db46125d45c4f16ba496fe41a0fe71b885e", size: 415_611_879 };
const FRESH_SOURCE: &str = "https://huggingface.co/ggml-org/parakeet-GGUF/resolve/main/";

pub fn has(folder: &Path, model: &Model) -> bool {
    folder.join(model.name).is_file()
}

/// Whether the older pair is here.
pub fn older(folder: &Path) -> bool {
    has(folder, &QUICK) && has(folder, &CAREFUL)
}

/// Models that still have to be downloaded to this folder.
pub fn missing(folder: &Path) -> Vec<Model> {
    [FRESH].into_iter().filter(|model| !has(folder, model)).collect()
}

/// Names that the person uses: of the vocabulary, of the assistant and of programs.
pub static PREFERRED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The program that listens, with the model loaded.
pub struct Ears {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Ears {
    /// Takes about a second.
    pub fn open(program: &Path, folder: &Path, model: &Model) -> Result<Self, String> {
        // One core stays for the programs of the person.
        let threads = std::thread::available_parallelism().map_or(3, |n| (n.get() - 1).clamp(2, 8));
        let mut command = Command::new(program);
        command.arg(folder.join(model.name)).arg(threads.to_string()).arg("1");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "o reconhecimento de voz não abriu")?;
        let (input, output) = (child.stdin.take().ok_or("sem entrada")?, child.stdout.take().ok_or("sem saída")?);
        let mut ears = Self { child, input, output: BufReader::new(output) };
        if ears.line()?.trim() == "pronto" {
            if model.name == FRESH.name {
                ears.prefer()?;
            }
            Ok(ears)
        } else {
            Err("o reconhecimento de voz não iniciou".into())
        }
    }

    /// What the person usually says, that wins when the sound leaves a doubt.
    fn prefer(&mut self) -> Result<(), String> {
        let list = PREFERRED.lock().map(|names| format!("{}\n={}\n", include_str!("comandos.txt"), names.join(" "))).unwrap_or_default();
        let mut data = u32::MAX.to_le_bytes().to_vec();
        data.extend((list.len() as u32).to_le_bytes());
        data.extend(list.bytes());
        self.input.write_all(&data).and_then(|()| self.input.flush()).map_err(|_| "o reconhecimento de voz fechou".into())
    }

    fn line(&mut self) -> Result<String, String> {
        let mut line = Vec::new();
        match self.output.read_until(b'\n', &mut line) {
            Ok(size) if size > 0 => Ok(String::from_utf8_lossy(&line).into_owned()),
            _ => Err("o reconhecimento de voz fechou".into()),
        }
    }

    pub fn transcribe(&mut self, samples: &[i16]) -> Result<String, String> {
        let mut data = Vec::with_capacity(4 + samples.len() * 2);
        data.extend((samples.len() as u32).to_le_bytes());
        data.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        self.input.write_all(&data).and_then(|()| self.input.flush()).map_err(|_| "o reconhecimento de voz fechou")?;
        Ok(clean(&self.line()?))
    }
}

impl Drop for Ears {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hear {
    /// The microphone is open and the model is loaded.
    Open,
    /// Words until now. `true` when the person paused.
    Words(String, bool),
    Sentence(String),
    /// The sound had no words.
    Nothing,
    /// A snap of the fingers or a clap.
    Snap,
    /// The voice of ChatGPT does not work now, and why.
    NoCall(String),
    Failed(String),
}

struct Piece {
    sentence: u64,
    /// How much speech it covers: the same amount has the same words.
    speech: u32,
    step: Step,
    samples: Vec<i16>,
}

#[derive(Default)]
struct Queue {
    /// Only the newest one matters.
    now: Option<Piece>,
    ended: VecDeque<Piece>,
    closed: bool,
}

type Line = Arc<(Mutex<Queue>, Condvar)>;

fn next(line: &Line) -> Option<Piece> {
    let (lock, bell) = &**line;
    let mut queue = lock.lock().ok()?;
    loop {
        if queue.closed {
            return None;
        }
        if let Some(piece) = queue.ended.pop_front().or_else(|| queue.now.take()) {
            return Some(piece);
        }
        queue = bell.wait(queue).ok()?;
    }
}

/// Who understands the sentence that counts.
pub enum Better {
    Here(Ears),
    /// The new model of this computer, and the free services for what it did not take as a
    /// command: they understand better, and have a limit for each day.
    /// The number is how long the last one took here, in milliseconds.
    Both(Ears, Option<crate::cloud::Cloud>, u128),
    /// The free services, and the model of this computer, opened only if they fail.
    Away {
        cloud: crate::cloud::Cloud,
        program: PathBuf,
        folder: PathBuf,
        ears: Option<Ears>,
    },
}

impl Better {
    /// `whole` when the person paused: only then it is worth to ask somebody else.
    fn transcribe(&mut self, samples: &[i16], whole: bool) -> Result<String, String> {
        match self {
            Self::Here(ears) => ears.transcribe(samples),
            Self::Both(ears, cloud, took) => {
                let began = std::time::Instant::now();
                let text = ears.transcribe(samples)?;
                *took = began.elapsed().as_millis();
                let known = crate::local::request(&crate::hearing::mend(&text)).is_some() && crate::local::waits(&text).is_none();
                match cloud {
                    Some(cloud) if whole && !known && !text.is_empty() => Ok(cloud.transcribe(samples).ok().filter(|better| !better.is_empty()).unwrap_or(text)),
                    _ => Ok(text),
                }
            }
            Self::Away { cloud, program, folder, ears } => cloud.transcribe(samples).or_else(|why| {
                if ears.is_none() {
                    let model = [FRESH, CAREFUL, QUICK].into_iter().find(|model| has(folder, model)).ok_or(why)?;
                    *ears = Some(Ears::open(program, folder, &model)?);
                }
                ears.as_mut().map_or(Ok(String::new()), |ears| ears.transcribe(samples))
            }),
        }
    }
}

/// How many blocks of silence end a text that is already whole. A command is one from
/// the first word to the last; a sentence for the model has to be ended.
fn whole(text: &str) -> Option<u32> {
    use crate::local;
    if local::waits(text).is_some() || local::unfinished(text) || local::hasty(text) {
        return None;
    }
    match local::request(text) {
        Some(_) => Some(4),
        None => text.ends_with(['.', '!', '?']).then_some(6),
    }
}

/// What both listeners know about the sentences.
#[derive(Default)]
struct Shared {
    /// Newest sentence and speech with the better text: older words do not show.
    better: (u64, u32),
    /// Last sentence already delivered.
    done: u64,
    /// Sentences that ended and were not delivered yet.
    waiting: Vec<u64>,
    /// What the light model understood of each whole speech not delivered yet.
    light: std::collections::BTreeMap<u64, (u32, String)>,
    /// A text that is whole, the speech it covers and the silence that it still needs.
    ready: Option<(u64, u32, u32, String)>,
}

impl Shared {
    /// Whether this sentence may be delivered now by the light model. It never passes
    /// ahead of an earlier one, which would be lost; an order to stop does, on purpose.
    fn passes(&mut self, sentence: u64, stop: bool) -> bool {
        if self.done >= sentence || (!stop && self.waiting.iter().any(|other| *other < sentence)) {
            return false;
        }
        self.finish(sentence);
        true
    }

    /// The better model sometimes ends before the person did. Losing the end of a
    /// request is worse than a wrong letter: then the light text is the one used.
    fn whole(&self, sentence: u64, speech: u32, text: String) -> String {
        let size = |text: &str| text.chars().count();
        match self.light.get(&sentence) {
            Some((same, light)) if *same == speech && size(&text) >= 20 && size(&text) * 5 < size(light) * 4 => light.clone(),
            _ => text,
        }
    }

    fn finish(&mut self, sentence: u64) {
        self.done = sentence;
        self.waiting.retain(|other| *other > sentence);
        self.light.retain(|other, _| *other > sentence);
    }
}

/// Takes the sound of the stream and gives the text, in order. The light model
/// shows the words at once and delivers simple commands; the better one gives
/// the other sentences.
pub struct Recognizer {
    lines: [Line; 2],
    shared: Arc<Mutex<Shared>>,
    sentence: u64,
    /// Without the light model there are no words before the pause.
    light: bool,
    /// The better one is fast enough to write while the person speaks.
    live: Arc<AtomicBool>,
    tell: Box<dyn Fn(Hear) + Send>,
}

impl Recognizer {
    pub fn start(quick: Option<Ears>, careful: Better, tell: impl Fn(Hear) + Send + Clone + 'static) -> Self {
        let lines = [Line::default(), Line::default()];
        let shared = Arc::new(Mutex::new(Shared::default()));
        let light = quick.is_some();
        if let Some(quick) = quick {
            let (line, state, say) = (lines[0].clone(), shared.clone(), tell.clone());
            std::thread::spawn(move || {
                if let Err(error) = show(quick, &line, &state, &say) {
                    say(Hear::Failed(error));
                }
            });
        }
        let say = Box::new(tell.clone());
        let live = Arc::new(AtomicBool::new(false));
        let (line, state, fast) = (lines[1].clone(), shared.clone(), live.clone());
        std::thread::spawn(move || {
            if let Err(error) = deliver(careful, &line, &state, &fast, &tell) {
                tell(Hear::Failed(error));
            }
        });
        Self { lines, shared, sentence: 0, light, live, tell: say }
    }

    /// The sentence is whole before the long silence: true when it was delivered, and
    /// the next block begins another.
    fn soon(&self, stream: &Stream) -> bool {
        let text = {
            let Ok(mut state) = self.shared.lock() else { return false };
            let now = state.ready.as_ref().is_some_and(|(sentence, speech, silence, _)| (*sentence, *speech) == (self.sentence, stream.speech()) && stream.silence >= *silence);
            let Some((sentence, _, _, text)) = state.ready.take_if(|_| now) else { return false };
            if !state.passes(sentence, false) {
                return false;
            }
            text
        };
        (self.tell)(Hear::Sentence(text));
        true
    }

    /// Called after each block, by who reads the microphone. Never waits.
    pub fn follow(&mut self, step: Step, stream: &mut Stream) {
        if stream.talking() && self.soon(stream) {
            return stream.cut();
        }
        if step == Step::Started {
            self.sentence += 1;
        }
        if !matches!(step, Step::Due | Step::Paused | Step::Ended) {
            return;
        }
        if step == Step::Ended {
            if let Ok(mut state) = self.shared.lock() {
                state.waiting.push(self.sentence);
            }
        }
        for (careful, line) in self.lines.iter().enumerate() {
            let careful = careful == 1;
            if careful && step == Step::Due && !self.live.load(Ordering::Relaxed) || !careful && !self.light {
                continue;
            }
            let (lock, bell) = &**line;
            if let Ok(mut queue) = lock.lock() {
                let piece = Piece { sentence: self.sentence, speech: stream.speech(), step, samples: stream.samples.clone() };
                if step == Step::Ended || (step == Step::Paused && !careful) {
                    queue.now = None;
                    queue.ended.push_back(piece);
                } else {
                    queue.now = Some(piece);
                }
                bell.notify_one();
            }
        }
    }
}

/// The light model.
fn show(mut ears: Ears, line: &Line, shared: &Mutex<Shared>, tell: &impl Fn(Hear)) -> Result<(), String> {
    let mut command: Option<(u64, u32, String)> = None;
    while let Some(piece) = next(line) {
        if piece.step == Step::Ended {
            // A whole and simple command does not wait for the other model.
            let Some((sentence, speech, text)) = command.take() else { continue };
            let Ok(mut state) = shared.lock() else { return Ok(()) };
            let stop = crate::local::parse(&text) == Some(crate::local::Command::Stop);
            if (sentence, speech) == (piece.sentence, piece.speech) && state.passes(sentence, stop) {
                tell(Hear::Sentence(text));
            }
            continue;
        }
        let text = ears.transcribe(&piece.samples)?;
        if piece.step == Step::Paused {
            if let Ok(mut state) = shared.lock() {
                if state.done < piece.sentence {
                    state.light.insert(piece.sentence, (piece.speech, text.clone()));
                }
            }
        }
        let late = shared.lock().is_ok_and(|state| state.better >= (piece.sentence, piece.speech) || state.done >= piece.sentence);
        if text.is_empty() || late {
            continue;
        }
        let simple = piece.step == Step::Paused && crate::local::parse(&text).is_some();
        if simple {
            command = Some((piece.sentence, piece.speech, text.clone()));
        }
        tell(Hear::Words(text, simple));
    }
    Ok(())
}

/// The better model.
fn deliver(mut ears: Better, line: &Line, shared: &Mutex<Shared>, live: &AtomicBool, tell: &impl Fn(Hear)) -> Result<(), String> {
    let mut known: Option<(u64, u32, String)> = None;
    while let Some(piece) = next(line) {
        let done = |state: &Shared| state.done >= piece.sentence;
        if shared.lock().is_ok_and(|state| done(&state)) {
            continue;
        }
        // The pause already gave the text of this same speech.
        let text = match &known {
            Some((sentence, speech, text)) if (*sentence, *speech) == (piece.sentence, piece.speech) => text.clone(),
            _ => {
                let text = ears.transcribe(&piece.samples, piece.step != Step::Due)?;
                live.store(matches!(ears, Better::Both(_, _, took) if took < 450), Ordering::Relaxed);
                text
            }
        };
        known = Some((piece.sentence, piece.speech, text.clone()));
        let Ok(mut state) = shared.lock() else { return Ok(()) };
        if done(&state) {
            continue;
        }
        state.better = (piece.sentence, piece.speech);
        let text = state.whole(piece.sentence, piece.speech, text);
        if piece.step == Step::Ended {
            state.finish(piece.sentence);
        } else {
            state.ready = whole(&text).map(|silence| (piece.sentence, piece.speech, silence, text.clone()));
        }
        drop(state);
        match (piece.step == Step::Ended, text.is_empty()) {
            (true, true) => tell(Hear::Nothing),
            (true, false) => tell(Hear::Sentence(text)),
            (false, true) => {}
            (false, false) => tell(Hear::Words(text, piece.step == Step::Paused)),
        }
    }
    Ok(())
}

impl Drop for Recognizer {
    fn drop(&mut self) {
        for line in &self.lines {
            if let Ok(mut queue) = line.0.lock() {
                queue.closed = true;
                line.1.notify_one();
            }
        }
    }
}

/// Downloads what is missing, over https, and keeps each file only if it is exactly
/// the expected one.
#[cfg(windows)]
pub fn download(folder: &Path, mut progress: impl FnMut(u32), stopped: &dyn Fn() -> bool) -> Result<(), String> {
    let models = missing(folder);
    let total: u64 = models.iter().map(|model| model.size).sum();
    let mut before = 0;
    for model in &models {
        fetch(folder, model, |size| progress(((before + size) * 100 / total.max(1)).min(100) as u32), stopped)?;
        before += model.size;
    }
    Ok(())
}

#[cfg(windows)]
fn fetch(folder: &Path, model: &Model, mut progress: impl FnMut(u64), stopped: &dyn Fn() -> bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let system = std::env::var_os("SYSTEMROOT").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("System32");
    let part = folder.join(model.name).with_extension("part");
    std::fs::create_dir_all(folder).map_err(|_| "sem acesso à pasta do programa")?;
    let mut child = Command::new(system.join("curl.exe"))
        .args(["--fail", "--location", "--silent", "--proto", "=https", "--proto-redir", "=https", "--retry", "3", "--continue-at", "-", "--output"])
        .arg(&part)
        .arg(format!("{}{}", if model.name == FRESH.name { FRESH_SOURCE } else { SOURCE }, model.name))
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
        progress(std::fs::metadata(&part).map_or(0, |m| m.len()));
        std::thread::sleep(std::time::Duration::from_millis(400));
    };
    if !ok {
        return Err("o download falhou. Confira a internet e tente de novo".into());
    }
    let output = Command::new(system.join("certutil.exe")).arg("-hashfile").arg(&part).arg("SHA256").creation_flags(0x0800_0000).output().map_err(|_| "não consegui conferir o arquivo")?;
    let text = String::from_utf8_lossy(&output.stdout).to_lowercase();
    if !text.lines().any(|line| line.replace(' ', "").trim() == model.sha256) {
        let _ = std::fs::remove_file(&part);
        return Err("o arquivo de voz veio diferente do esperado e foi apagado".into());
    }
    std::fs::rename(&part, folder.join(model.name)).map_err(|_| "não consegui guardar o arquivo de voz".into())
}

/// Reads the microphone while `on` is true. When it returns, the microphone is
/// closed and the sign of Windows goes away.
#[cfg(windows)]
pub fn microphone(on: &AtomicBool, mut block: impl FnMut(&[i16])) -> Result<(), String> {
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
        let started = waveInStart(device) == 0;
        let (mut next, mut waited) = (0, 0);
        while started && waited <= 300 && on.load(Ordering::Relaxed) {
            let current = &raw mut headers[next];
            if std::ptr::read_volatile(&raw const (*current).dwFlags) & WHDR_DONE == 0 {
                waited += 1;
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            waited = 0;
            block(&buffers[next]);
            waveInAddBuffer(device, current, header);
            next = (next + 1) % COUNT;
        }
        waveInReset(device);
        for header_of in &mut headers {
            waveInUnprepareHeader(device, &raw mut *header_of, header);
        }
        waveInClose(device);
        LEVEL.store(0, Ordering::Relaxed);
        if !started || waited > 300 { Err("o microfone parou de responder".into()) } else { Ok(()) }
    }
}

/// The open microphone with the voice of ChatGPT, on its own threads, until `on` is
/// false.
#[cfg(windows)]
pub fn open_call(folder: PathBuf, on: Arc<AtomicBool>, tell: impl Fn(Hear) + Send + Clone + 'static) {
    let (send, blocks) = std::sync::mpsc::channel();
    let (mine, say) = (on.clone(), tell.clone());
    std::thread::spawn(move || {
        let mut snaps = Snaps::default();
        let listen = |block: &[i16]| {
            if snaps.push(block) {
                say(Hear::Snap);
            }
            drop(send.send(block.to_vec()));
        };
        if let Err(error) = microphone(&mine, listen) {
            say(Hear::Failed(error));
        }
    });
    std::thread::spawn(move || {
        if let Err(error) = crate::live::follow(&blocks, &on, || crate::codex::shared(&folder), &tell) {
            tell(Hear::NoCall(error));
        }
    });
}

/// The open microphone, on its own thread, until `on` is false. With the free services,
/// no model stays in the memory of this computer.
#[cfg(windows)]
pub fn open_microphone(program: PathBuf, folder: PathBuf, cloud: Option<crate::cloud::Cloud>, on: Arc<AtomicBool>, tell: impl Fn(Hear) + Send + Clone + 'static) {
    std::thread::spawn(move || {
        let (quick, careful) = match cloud {
            cloud if has(&folder, &FRESH) => match Ears::open(&program, &folder, &FRESH) {
                Ok(ears) => (None, Better::Both(ears, cloud, 0)),
                Err(error) => return tell(Hear::Failed(error)),
            },
            Some(cloud) => (None, Better::Away { cloud, program, folder, ears: None }),
            None => match Ears::open(&program, &folder, &QUICK).and_then(|quick| Ok((quick, Ears::open(&program, &folder, &CAREFUL)?))) {
                Ok((quick, careful)) => (Some(quick), Better::Here(careful)),
                Err(error) => return tell(Hear::Failed(error)),
            },
        };
        let mut recognizer = Recognizer::start(quick, careful, tell.clone());
        let mut stream = Stream::default();
        let mut snaps = Snaps::default();
        tell(Hear::Open);
        let result = microphone(&on, |block| {
            if snaps.push(block) {
                tell(Hear::Snap);
            }
            let step = stream.push(block);
            recognizer.follow(step, &mut stream);
        });
        if let Err(error) = result {
            tell(Hear::Failed(error));
        }
    });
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

    fn play(stream: &mut Stream, level: i16, blocks: usize) -> Vec<Step> {
        (0..blocks).map(|_| stream.push(&block(level))).collect()
    }

    #[test]
    fn finds_each_sentence_and_keeps_listening() {
        let mut s = Stream::default();
        for _ in 0..3 {
            assert!(play(&mut s, 60, 30).iter().all(|step| *step == Step::Quiet));
            let said = play(&mut s, 4_000, 20);
            assert_eq!(said.iter().filter(|step| **step == Step::Started).count(), 1);
            assert_eq!(said.iter().filter(|step| **step == Step::Due).count(), 2);
            let after = play(&mut s, 60, END as usize);
            assert_eq!(after[PAUSE as usize - 1], Step::Paused);
            assert_eq!(after.last(), Some(&Step::Ended));
            assert!((28..=36).contains(&(s.samples.len() / BLOCK)), "{}", s.samples.len() / BLOCK);
        }
    }

    #[test]
    fn a_snap_is_not_a_voice_nor_a_knock() {
        // Noise that fades, with more or less high sound.
        let mut seed = 7_u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as f32 / 32_768.0 - 1.0
        };
        let mut hit = |fade: f32, smooth: usize| -> Vec<i16> {
            let mut sound: Vec<f32> = (0..16_000).map(|_| noise() * 60.0).collect();
            let raw: Vec<f32> = (0..6_000).map(|n| noise() * 24_000.0 * (-(n as f32) / fade).exp()).collect();
            for n in 0..6_000_usize {
                let from = n.saturating_sub(smooth);
                sound[5_000 + n] += raw[from..=n].iter().sum::<f32>() / (n - from + 1) as f32 * (1.0 + smooth as f32).sqrt();
            }
            sound.into_iter().map(|s| s.clamp(-32_000.0, 32_000.0) as i16).collect()
        };
        let count = |sound: &[i16]| {
            let mut snaps = Snaps::default();
            sound.chunks(BLOCK).filter(|block| snaps.push(block)).count()
        };
        assert_eq!(count(&hit(120.0, 0)), 1, "a snap");
        assert_eq!(count(&hit(120.0, 40)), 0, "a knock is deep");
        assert_eq!(count(&hit(2_500.0, 0)), 0, "a hiss lasts");
        let voice: Vec<i16> = (0..32_000).map(|n| ((n as f32 * 0.09).sin() * 9_000.0 * ((n as f32 / 3_000.0).sin().abs())) as i16).collect();
        assert_eq!(count(&voice), 0, "a voice");
        assert_eq!(count(&vec![0; 32_000]), 0);
    }

    #[test]
    fn hours_of_silence_or_noise_keep_little_sound() {
        for level in [0, 60, 900] {
            let mut s = Stream::default();
            assert!(play(&mut s, level, 5_000).iter().all(|step| *step == Step::Quiet), "{level}");
            assert!(s.samples.len() <= 7 * BLOCK && s.recent.len() <= 120);
        }
    }

    #[test]
    fn a_pause_inside_the_sentence_does_not_end_it_and_a_knock_is_dropped() {
        let mut s = Stream::default();
        play(&mut s, 60, 30);
        let mut steps = play(&mut s, 3_000, 5);
        steps.extend(play(&mut s, 60, 5));
        steps.extend(play(&mut s, 3_000, 5));
        assert!(!steps.contains(&Step::Ended));
        play(&mut s, 60, 30);
        let mut knock = play(&mut s, 6_000, 2);
        knock.extend(play(&mut s, 60, 10));
        assert!(knock.contains(&Step::Dropped) && !knock.contains(&Step::Ended));
    }

    #[test]
    fn a_speech_without_end_is_cut() {
        let mut s = Stream::default();
        play(&mut s, 60, 40);
        let ends = play(&mut s, 4_000, 300).iter().filter(|step| **step == Step::Ended).count();
        assert!(ends >= 1 && s.samples.len() <= LONGEST);
    }

    #[test]
    fn a_short_command_does_not_erase_the_sentence_before_it() {
        let mut state = Shared { waiting: vec![1, 2], ..Shared::default() };
        assert!(!state.passes(2, false), "sentence 1 is still being understood");
        state.finish(1);
        assert!(state.passes(2, false));
        assert!(!state.passes(2, false), "only once");
        state.waiting = vec![3, 4];
        assert!(state.passes(4, true), "an order to stop does not wait");
        assert!(state.waiting.is_empty() && state.done == 4);
    }

    #[test]
    fn a_cut_sentence_is_replaced_by_the_whole_one() {
        let whole = "Abra o boco de notas, escreva banana, tomate e depois salve na área de trabalho.";
        let state = Shared { light: [(3, (40, whole.into())), (4, (9, "Clique em Arquivo.".into()))].into(), ..Shared::default() };
        let cut = "Abra o Bloco de Notas, escreva banana, to";
        assert_eq!(state.whole(3, 40, cut.into()), whole);
        assert_eq!(state.whole(3, 41, cut.into()), cut, "another speech");
        let better = "Abra o Bloco de Notas, escreva banana, tomate e salve na área de trabalho.";
        assert_eq!(state.whole(3, 40, better.into()), better);
        assert_eq!(state.whole(3, 40, String::new()), "", "nothing understood stays nothing");
    }

    #[test]
    fn a_stuck_text_is_said_once() {
        assert_eq!(clean("Abra o bloco de notas. Abra o bloco de notas. Abra o bloco de notas. Abra o bloco"), "Abra o bloco de notas.");
        assert_eq!(clean("com o que o que o que o que o"), "com o que");
        for text in ["muito, muito bom", "Clique em Arquivo.", "ana e bia e ana e bia"] {
            assert_eq!(clean(text), text);
        }
    }

    #[test]
    fn notes_and_invented_phrases_are_dropped() {
        assert_eq!(clean(" [Música] Abrir o\n bloco de notas. (risos)"), "Abrir o bloco de notas.");
        for text in ["[BLANK_AUDIO]", "Legendas pela comunidade Amara.org", "...", "*suspiro*", "♪"] {
            assert_eq!(clean(text), "", "{text}");
        }
    }

    #[test]
    fn a_whole_command_does_not_wait_for_the_long_silence() {
        let (send, heard) = std::sync::mpsc::channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let mut recognizer = Recognizer { lines: Default::default(), shared: shared.clone(), sentence: 0, light: false, live: Arc::default(), tell: Box::new(move |event| drop(send.send(event))) };
        let mut stream = Stream::default();
        let mut hear = |level: i16, blocks: usize, stream: &mut Stream| {
            for _ in 0..blocks {
                let block: Vec<i16> = (0..BLOCK).map(|i| if i % 2 == 0 { level } else { -level }).collect();
                let step = stream.push(&block);
                recognizer.follow(step, stream);
            }
        };
        hear(20, 10, &mut stream);
        hear(4_000, 8, &mut stream);
        hear(20, 3, &mut stream);
        // The answer came during the silence.
        shared.lock().unwrap().ready = whole("Abra o YouTube.").map(|silence| (1, stream.speech(), silence, "Abra o YouTube.".into()));
        hear(20, 1, &mut stream);
        assert_eq!(heard.try_recv(), Ok(Hear::Sentence("Abra o YouTube.".into())));
        assert!(!stream.talking());
        // The person went on: what was whole is not anymore.
        hear(4_000, 8, &mut stream);
        shared.lock().unwrap().ready = Some((2, stream.speech(), 4, "Abra o YouTube.".into()));
        hear(4_000, 4, &mut stream);
        hear(20, 7, &mut stream);
        assert!(heard.try_recv().is_err());
        for (text, silence) in [("Abra o", None), ("Feche a aba", None), ("Role para baixo", Some(4)), ("Escreva uma resposta para a Ana.", Some(6)), ("Escreva uma resposta", None)] {
            assert_eq!(whole(text), silence, "{text}");
        }
    }

    #[test]
    fn the_browser_is_written_by_its_name() {
        assert_eq!(clean("Abra uma aba no Crom."), "Abra uma aba no Chrome.");
        assert_eq!(clean("Abra a cromoterapia"), "Abra a cromoterapia");
    }
}
