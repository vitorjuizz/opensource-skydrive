//! Types slowly into whatever is in front, to see a real hand stop it.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use assistente::hands::{self, STOP};
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG};
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(500));
        println!("começou");
        let started = STOP.now();
        let result = hands::type_text(started, &"abc ".repeat(400), false, || true);
        println!("{result:?} depois: {:?}", hands::yielded(started));
        std::process::exit(0);
    });
    assert!(hands::install_hooks());
    let mut event = MSG::default();
    // SAFETY: the message loop that the hooks need.
    unsafe {
        while GetMessageW(&raw mut event, None, 0, 0).as_bool() {
            DispatchMessageW(&raw const event);
        }
    }
}
