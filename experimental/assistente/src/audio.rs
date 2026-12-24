//! The sound of a voice message that was downloaded, for the voice model of this computer.
use crate::voice::RATE;
use std::path::Path;

pub const KINDS: [&str; 4] = ["ogg", "opus", "oga", "wav"];
/// The model hears at most half a minute at a time.
const PART: usize = 25 * RATE as usize;

pub fn samples(path: &Path) -> Result<Vec<i16>, String> {
    if path.metadata().map_err(|_| "não consegui abrir o áudio")?.len() > 60_000_000 {
        return Err("o áudio é grande demais".into());
    }
    let data = std::fs::read(path).map_err(|_| "não consegui abrir o áudio")?;
    let samples = if data.starts_with(b"RIFF") { wave(&data) } else { ogg(&data) }?;
    if samples.len() < RATE as usize / 4 { Err("esse áudio está vazio".into()) } else { Ok(samples) }
}

/// The packets of an Ogg file, whole.
fn packets(data: &[u8]) -> Vec<Vec<u8>> {
    let (mut list, mut open, mut at) = (Vec::new(), Vec::new(), 0);
    while data.get(at..at + 4) == Some(b"OggS") {
        let Some(count) = data.get(at + 26).map(|count| usize::from(*count)) else { break };
        let Some(sizes) = data.get(at + 27..at + 27 + count) else { break };
        let mut from = at + 27 + count;
        for size in sizes {
            let Some(piece) = data.get(from..from + usize::from(*size)) else { return list };
            open.extend_from_slice(piece);
            from += usize::from(*size);
            if *size < 255 {
                list.push(std::mem::take(&mut open));
            }
        }
        at = from;
    }
    list
}

fn ogg(data: &[u8]) -> Result<Vec<i16>, String> {
    let packets = packets(data);
    if !packets.first().is_some_and(|head| head.starts_with(b"OpusHead")) {
        return Err("só entendo áudio do WhatsApp (ogg/opus) e wav".into());
    }
    let mut decoder = opus::Decoder::new(RATE, opus::Channels::Mono).map_err(|_| "o áudio não abriu")?;
    let mut out = Vec::new();
    // Two packets of notes come before the sound.
    for packet in packets.iter().skip(2) {
        let mut piece = [0_i16; 1_920];
        // A piece with a defect is a short silence, and not the end.
        if let Ok(size) = decoder.decode(packet, &mut piece, false) {
            out.extend_from_slice(&piece[..size]);
        }
    }
    Ok(out)
}

fn wave(data: &[u8]) -> Result<Vec<i16>, String> {
    let word = |at: usize| Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?));
    let long = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    let (mut at, mut form) = (12, None);
    while let (Some(name), Some(size)) = (data.get(at..at + 4), long(at + 4)) {
        let from = at + 8;
        match name {
            b"fmt " => form = Some((word(from), word(from + 2), long(from + 4), word(from + 14))),
            b"data" => {
                let Some((Some(1), Some(channels @ 1..=2), Some(rate @ 8_000..=96_000), Some(16))) = form else { break };
                let body = &data[from..data.len().min(from.saturating_add(size as usize))];
                let one: Vec<i32> = body
                    .chunks_exact(2 * usize::from(channels))
                    .map(|frame| frame.chunks_exact(2).map(|pair| i32::from(i16::from_le_bytes([pair[0], pair[1]]))).sum::<i32>() / i32::from(channels))
                    .collect();
                let count = one.len() as u64 * u64::from(RATE) / u64::from(rate);
                return Ok((0..count).map(|index| one[(index * u64::from(rate) / u64::from(RATE)) as usize] as i16).collect());
            }
            _ => {}
        }
        at = from + size as usize + size as usize % 2;
    }
    Err("esse wav está em um formato que não entendo".into())
}

/// Pieces that the model can hear, cut where there is less sound.
pub fn parts(samples: &[i16]) -> Vec<&[i16]> {
    let (mut list, mut rest) = (Vec::new(), samples);
    while rest.len() > PART {
        let block = RATE as usize / 10;
        let power = |at: usize| rest[at..at + block].iter().map(|s| u64::from(s.unsigned_abs())).sum::<u64>();
        let cut = (PART * 3 / 5 / block..PART / block - 1).map(|n| n * block).min_by_key(|at| power(*at)).unwrap_or(PART) + block / 2;
        let (first, others) = rest.split_at(cut);
        list.push(first);
        rest = others;
    }
    if rest.len() > RATE as usize / 5 {
        list.push(rest);
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(packets: &[Vec<u8>]) -> Vec<u8> {
        let (mut sizes, mut body) = (Vec::new(), Vec::new());
        for packet in packets {
            sizes.extend(std::iter::repeat_n(255_u8, packet.len() / 255));
            sizes.push((packet.len() % 255) as u8);
            body.extend(packet);
        }
        [&b"OggS"[..], &[0; 22], &[sizes.len() as u8], &sizes, &body].concat()
    }

    #[test]
    fn hears_a_voice_message_and_a_wave() {
        let tone: Vec<i16> = (0..RATE as usize * 2).map(|n| ((n as f32 * 0.2).sin() * 9_000.0) as i16).collect();
        let mut encoder = opus::Encoder::new(RATE, opus::Channels::Mono, opus::Application::Voip).unwrap();
        let mut file = page(&[b"OpusHead________".to_vec(), b"OpusTags________".to_vec()]);
        for block in tone.chunks_exact(320).collect::<Vec<_>>().chunks(20) {
            file.extend(page(&block.iter().map(|part| encoder.encode_vec(part, 400).unwrap()).collect::<Vec<_>>()));
        }
        let folder = std::env::temp_dir();
        let path = folder.join(format!("ossk-audio-{}.ogg", std::process::id()));
        std::fs::write(&path, &file).unwrap();
        let heard = samples(&path).unwrap();
        assert_eq!(heard.len(), tone.len());
        assert!(heard[8_000..9_000].iter().map(|s| s.unsigned_abs()).max().unwrap() > 6_000);
        std::fs::write(&path, &file[..file.len() / 2]).unwrap();
        assert!(samples(&path).is_ok());
        for bad in [&b"nada"[..], b"OggS", b"RIFF____WAVE"] {
            std::fs::write(&path, bad).unwrap();
            assert!(samples(&path).is_err());
        }
        let _ = std::fs::remove_file(&path);
        let wav = wave(&std::fs::read("testes/clicar.wav").unwrap()).unwrap();
        assert!(wav.len() > RATE as usize / 2);
    }

    #[test]
    fn a_long_message_is_cut_in_a_pause() {
        let mut long = vec![5_000_i16; RATE as usize * 40];
        long[RATE as usize * 20..RATE as usize * 21].fill(0);
        let parts = parts(&long);
        assert_eq!((parts.len(), parts.iter().map(|part| part.len()).sum::<usize>()), (2, long.len()));
        assert!((20 * RATE as usize..21 * RATE as usize).contains(&parts[0].len()));
    }
}
