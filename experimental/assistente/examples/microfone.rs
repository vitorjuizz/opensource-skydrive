//! Shows for a while what the open microphone finds: sentences, by volume.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use assistente::voice::{Step, Stream, microphone};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    static ON: AtomicBool = AtomicBool::new(true);
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(14));
        ON.store(false, Ordering::Relaxed);
    });
    let (mut stream, start) = (Stream::default(), Instant::now());
    let result = microphone(&ON, |block| {
        let step = stream.push(block);
        if !matches!(step, Step::Quiet | Step::Speaking) {
            println!("{:.1} s {step:?}, {} ms", start.elapsed().as_secs_f32(), stream.samples.len() / 16);
        }
    });
    println!("{result:?} after {:.1} s", start.elapsed().as_secs_f32());
}
