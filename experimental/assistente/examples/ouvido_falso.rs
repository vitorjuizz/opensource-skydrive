//! Stands in for ouvido.exe where the model cannot be downloaded. The longer the
//! sound, the more words of the next line of falas.txt it gives.
use std::io::{Read, Write};

fn main() {
    let lines = std::fs::read_to_string(std::env::current_exe().unwrap().with_file_name("falas.txt")).unwrap();
    let mut lines = lines.lines();
    let (mut input, mut output) = (std::io::stdin().lock(), std::io::stdout());
    let (mut now, mut before) = (lines.next().unwrap_or_default(), 0);
    writeln!(output, "pronto").unwrap();
    output.flush().unwrap();
    let mut count = [0; 4];
    while input.read_exact(&mut count).is_ok() {
        let count = u32::from_le_bytes(count) as usize;
        let mut data = vec![0; count * 2];
        input.read_exact(&mut data).unwrap();
        if count < before {
            now = lines.next().unwrap_or_default();
        }
        before = count;
        let words: Vec<&str> = now.split(' ').collect();
        let part = if count > 34_000 { words.len() } else { (words.len() * count / 34_000).max(1) };
        writeln!(output, "{}", words[..part].join(" ")).unwrap();
        output.flush().unwrap();
    }
}
