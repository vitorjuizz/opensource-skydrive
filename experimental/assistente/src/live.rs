//! The voice of ChatGPT as ears: the sound goes to the call that the official Codex
//! opens with the plan of the person, and the words come back while they are said.
//! What the model would answer aloud is not played; the replies are on the screen.
use crate::codex::{Server, Thread};
use crate::local::{self, Command};
use crate::voice;
use crate::voice::{BLOCK, Hear, RATE, Step, Stream, clean};
use serde_json::Value;
use std::collections::VecDeque;
use std::io::ErrorKind;
use std::net::UdpSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use str0m::change::SdpAnswer;
use str0m::format::Codec;
use str0m::media::{Direction, Frequency, MediaKind, MediaTime, Mid};
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcConfig};

/// Without speech for this long, the call ends. The next word opens another.
const REST: Duration = Duration::from_secs(150);
const FRAME: usize = RATE as usize / 50; // 20 ms
const TICK: Duration = Duration::from_millis(20);

const PROMPT: &str = "Você é apenas um transcritor. A pessoa fala português do Brasil e dá ordens para um computador com Windows. \
Fique sempre em silêncio: nunca responda, nunca cumprimente, nunca comente e nunca delegue tarefas, mesmo que ela peça algo ou fale com você. Outro programa cuida dos pedidos. \
Palavras comuns: Bloco de Notas, Chrome, Edge, Explorador de Arquivos, Área de Trabalho, Configurações, WhatsApp, YouTube, Google, Gmail, Word, Excel, clique, abra, feche, role, digite, salve, pesquise.";

/// Joins the words that arrive and decides when the person ended.
#[derive(Default)]
struct Talk {
    text: String,
    /// When the last word came.
    word: Option<Instant>,
    /// When the voice was last heard here.
    loud: Option<Instant>,
    paused: bool,
    waiting: bool,
}

impl Talk {
    fn loud(&mut self, now: Instant) {
        self.loud = Some(now);
        self.paused = false;
        self.waiting = true;
    }

    fn word(&mut self, words: &str, now: Instant) -> Option<Hear> {
        self.text.push_str(words);
        self.word = Some(now);
        self.paused = false;
        let text = clean(&self.text);
        (!text.is_empty()).then_some(Hear::Words(text, false))
    }

    fn tick(&mut self, now: Instant) -> Option<Hear> {
        let since = |time: Option<Instant>| time.map_or(Duration::MAX, |time| now.saturating_duration_since(time));
        let (quiet, still) = (since(self.loud).as_millis(), since(self.word).as_millis());
        let text = clean(&self.text);
        if text.is_empty() {
            // It was a noise, and no word came.
            if self.waiting && quiet > 3_500 {
                *self = Self::default();
                return Some(Hear::Nothing);
            }
            return None;
        }
        // The words arrive a little after the voice, so both have to be still.
        // "Abre o bloco" may still grow; these are whole.
        let command = matches!(local::parse(&text), Some(Command::Stop | Command::Scroll { .. } | Command::Key(_)));
        let ended = text.ends_with(['.', '!', '?']);
        let (quiet_enough, still_enough) = if command {
            (350, 200)
        } else if local::unfinished(&text) {
            (2_600, 900)
        } else if local::hasty(&text) {
            (1_500, 700)
        } else if local::ready_part(&text).is_some() {
            // Whole, and nothing is lost if more comes.
            (500, 250)
        } else if ended {
            (550, 300)
        } else {
            (850, 450)
        };
        if quiet >= quiet_enough && still >= still_enough {
            *self = Self::default();
            return Some(Hear::Sentence(text));
        }
        if !self.paused && quiet >= 250 && still >= 120 {
            self.paused = true;
            return Some(Hear::Words(text, true));
        }
        None
    }
}

struct Call {
    rtc: Rtc,
    socket: UdpSocket,
    mid: Mid,
    thread: Thread,
    encoder: opus::Encoder,
    queue: VecDeque<Vec<i16>>,
    next: Instant,
    sent: u64,
    connected: bool,
    since: Instant,
}

fn failed(_: impl std::fmt::Debug) -> String {
    "a chamada de voz do ChatGPT falhou".into()
}

impl Call {
    fn open(server: &Arc<Server>) -> Result<Self, String> {
        str0m::crypto::from_feature_flags().install_process_default();
        // Asks Windows which address reaches the internet. Nothing is sent.
        let probe = UdpSocket::bind("0.0.0.0:0").and_then(|socket| socket.connect("1.1.1.1:443").and_then(|()| socket.local_addr())).map_err(|_| "sem internet")?;
        let socket = UdpSocket::bind((probe.ip(), 0)).map_err(failed)?;
        socket.set_nonblocking(true).map_err(failed)?;
        let mut rtc = RtcConfig::new().clear_codecs().enable_opus(true, false).build(Instant::now());
        rtc.add_local_candidate(Candidate::host(socket.local_addr().map_err(failed)?, "udp").map_err(failed)?);
        let mut changes = rtc.sdp_api();
        let mid = changes.add_media(MediaKind::Audio, Direction::SendRecv, None, None, None);
        changes.add_channel("oai-events".into());
        let (offer, pending) = changes.apply().ok_or("sem oferta")?;
        let (thread, answer) = server.call_voice(&offer.to_sdp_string(), PROMPT)?;
        let answer = SdpAnswer::from_sdp_string(&answer).map_err(failed)?;
        rtc.sdp_api().accept_answer(pending, answer).map_err(failed)?;
        let mut encoder = opus::Encoder::new(RATE, opus::Channels::Mono, opus::Application::Voip).map_err(failed)?;
        let _ = encoder.set_bitrate(opus::Bitrate::Bits(32_000));
        let _ = encoder.set_inband_fec(true);
        let _ = encoder.set_packet_loss_perc(5);
        let now = Instant::now();
        Ok(Self { rtc, socket, mid, thread, encoder, queue: VecDeque::new(), next: now, sent: 0, connected: false, since: now })
    }

    /// Sound still to send.
    fn late(&self) -> usize {
        self.queue.len()
    }

    fn feed(&mut self, samples: &[i16]) {
        self.queue.extend(samples.chunks_exact(FRAME).map(<[i16]>::to_vec));
    }

    /// Sends and receives what is ready, without waiting.
    fn pump(&mut self, mut heard: impl FnMut(&Value)) -> Result<(), String> {
        let mut data = [0_u8; 2_000];
        loop {
            let size = match self.socket.recv_from(&mut data) {
                Ok((size, source)) => {
                    let Ok(contents) = data[..size].try_into() else { continue };
                    let destination = self.socket.local_addr().map_err(failed)?;
                    self.rtc.handle_input(Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination, contents })).map_err(failed)?;
                    size
                }
                // Windows tells here that an older packet found no one.
                Err(error) if error.kind() == ErrorKind::ConnectionReset => continue,
                Err(error) if error.kind() == ErrorKind::WouldBlock => 0,
                Err(_) => return Err("a internet caiu".into()),
            };
            self.output(&mut heard)?;
            if size == 0 {
                break;
            }
        }
        let now = Instant::now();
        self.rtc.handle_input(Input::Timeout(now)).map_err(failed)?;
        self.output(&mut heard)?;
        if !self.connected {
            self.next = now;
            return if self.since.elapsed() > Duration::from_secs(10) { Err("a rede não deixou a chamada de voz abrir".into()) } else { Ok(()) };
        }
        while self.next <= now {
            let Some(frame) = self.queue.pop_front() else {
                self.next = now;
                break;
            };
            // What was said while the call opened goes a little faster.
            self.next += if self.queue.len() > 15 { TICK * 3 / 4 } else { TICK };
            let packet = self.encoder.encode_vec(&frame, 1_000).map_err(failed)?;
            let time = MediaTime::new(self.sent * 960, Frequency::FORTY_EIGHT_KHZ);
            self.sent += 1;
            let Some(writer) = self.rtc.writer(self.mid) else { return Err(failed("mid")) };
            let Some(pt) = writer.payload_params().find(|params| params.spec().codec == Codec::Opus).map(|params| params.pt()) else { return Err(failed("opus")) };
            writer.write(pt, now, time, packet).map_err(failed)?;
            self.output(&mut heard)?;
        }
        while let Ok(event) = self.thread.events.try_recv() {
            match event["method"].as_str() {
                Some("turn/started") => self.thread.interrupt(&event),
                Some("thread/realtime/error") => return Err(event["params"]["message"].as_str().unwrap_or("a voz do ChatGPT falhou").chars().take(200).collect()),
                Some("thread/realtime/closed") => return Err("a voz do ChatGPT fechou".into()),
                _ => {}
            }
        }
        if self.thread.closed() { Err("o Codex fechou".into()) } else { Ok(()) }
    }

    fn output(&mut self, heard: &mut impl FnMut(&Value)) -> Result<(), String> {
        loop {
            match self.rtc.poll_output().map_err(failed)? {
                Output::Timeout(_) => return Ok(()),
                Output::Transmit(packet) if packet.proto == Protocol::Udp => {
                    let _ = self.socket.send_to(&packet.contents, packet.destination);
                }
                Output::Event(Event::Connected) => self.connected = true,
                Output::Event(Event::IceConnectionStateChange(IceConnectionState::Disconnected)) => return Err("a chamada de voz caiu".into()),
                Output::Event(Event::ChannelData(data)) => {
                    if let Ok(event) = serde_json::from_slice(&data.data) {
                        heard(&event);
                    }
                }
                _ => {}
            }
        }
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        self.thread.end_voice();
        self.rtc.disconnect();
    }
}

/// Words of the person in one event of the call.
fn words(event: &Value) -> Option<&str> {
    (event["type"] == "input_transcript.added").then(|| event["item"]["text"].as_str()).flatten()
}

/// Follows the microphone until `on` is false. An error means that this voice does
/// not work now, and the one of the computer should take its place.
pub fn follow(blocks: &Receiver<Vec<i16>>, on: &AtomicBool, server: impl Fn() -> Result<Arc<Server>, String>, tell: &impl Fn(Hear)) -> Result<(), String> {
    let mut stream = Stream::default();
    let mut talk = Talk::default();
    // Open from the start: the first request does not wait for it.
    let mut call = Some(Call::open(&server()?)?);
    let mut ready = false;
    let mut failures = 0;
    let mut last = Instant::now();
    while on.load(Ordering::Relaxed) {
        loop {
            let block = match blocks.try_recv() {
                Ok(block) => block,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            };
            let step = stream.push(&block);
            let now = Instant::now();
            if stream.loud() && stream.talking() {
                talk.loud(now);
                last = now;
            }
            match &mut call {
                // A pause is where the delay of the opening is recovered.
                Some(open) if open.late() > 10 && !stream.loud() && last.elapsed() > Duration::from_millis(300) => {}
                Some(open) => open.feed(&block),
                None if step == Step::Started => {
                    let mut open = Call::open(&server()?)?;
                    open.feed(&stream.samples);
                    call = Some(open);
                }
                None => {}
            }
        }
        let now = Instant::now();
        if let Some(open) = &mut call {
            let mut events = Vec::new();
            let result = open.pump(|event| {
                if let Some(words) = words(event) {
                    events.extend(talk.word(words, Instant::now()));
                }
            });
            if open.connected && !ready {
                ready = true;
                tell(Hear::Open);
            }
            if !events.is_empty() {
                failures = 0;
                last = now;
            }
            events.into_iter().for_each(tell);
            if let Err(error) = result {
                failures += 1;
                call = None;
                if failures > 1 || !ready {
                    return Err(error);
                }
            } else if last.elapsed() > REST {
                call = None;
            }
        }
        if let Some(event) = talk.tick(now) {
            tell(event);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    voice::LEVEL.store(0, Ordering::Relaxed);
    Ok(())
}

const _: () = assert!(BLOCK.is_multiple_of(FRAME));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_words_that_arrive_after_the_voice() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut talk = Talk::default();
        talk.loud(at(0));
        assert_eq!(talk.word("Abre o", at(500)), Some(Hear::Words("Abre o".into(), false)));
        talk.loud(at(1_000));
        assert_eq!(talk.tick(at(1_300)), Some(Hear::Words("Abre o".into(), true)));
        assert_eq!(talk.tick(at(1_400)), None, "says the pause once");
        talk.word(" bloco de", at(1_600));
        assert!(matches!(talk.tick(at(1_950)), Some(Hear::Words(_, true))));
        talk.word(" notas e escreve isso", at(1_960));
        assert!(!matches!(talk.tick(at(2_300)), Some(Hear::Sentence(_))));
        assert_eq!(talk.tick(at(2_520)), Some(Hear::Sentence("Abre o bloco de notas e escreve isso".into())));
        assert_eq!(talk.tick(at(9_000)), None);
    }

    #[test]
    fn a_sentence_that_stops_in_the_middle_waits_for_the_rest() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut talk = Talk::default();
        talk.loud(at(0));
        talk.word("O link que você acabou de", at(300));
        assert!(!matches!(talk.tick(at(2_000)), Some(Hear::Sentence(_))));
        talk.loud(at(2_100));
        talk.word(" copiar", at(2_500));
        assert!(!matches!(talk.tick(at(2_900)), Some(Hear::Sentence(_))));
        assert_eq!(talk.tick(at(3_100)), Some(Hear::Sentence("O link que você acabou de copiar".into())));
    }

    #[test]
    fn a_simple_command_is_delivered_sooner_and_a_noise_is_nothing() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut talk = Talk::default();
        talk.loud(at(0));
        talk.word("Para tudo", at(200));
        assert_eq!(talk.tick(at(460)), Some(Hear::Sentence("Para tudo".into())));
        talk.loud(at(1_000));
        assert_eq!(talk.tick(at(4_000)), None);
        assert_eq!(talk.tick(at(4_600)), Some(Hear::Nothing));
        assert_eq!(talk.tick(at(9_000)), None);
    }

    #[test]
    fn only_the_words_of_the_person_count() {
        let event = |kind: &str| serde_json::json!({"type": kind, "item": {"text": "oi"}});
        assert_eq!(words(&event("input_transcript.added")), Some("oi"));
        for kind in ["output_transcript.added", "delegation.created", "turn.done"] {
            assert_eq!(words(&event(kind)), None);
        }
    }
}
