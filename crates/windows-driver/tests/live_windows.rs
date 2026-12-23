//! Reads a real window. Needs Windows with a desktop, so it runs only when asked:
//! `cargo test -p windows-driver --test live_windows -- --ignored`
#![cfg(windows)]
use ossk_driver_api::{DesktopDriver, DriverError};
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use windows_driver::WindowsDriver;
use windows_driver::tree::PROTECTED_NAME;

struct Fixture(Child);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "opens a window of its own on the desktop"]
fn reads_and_guides_in_a_real_window_without_changing_it() {
    let title = format!("OSSK fixture {}", std::process::id());
    let marker = std::env::temp_dir().join(format!("ossk-fixture-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/window.ps1");
    let mut fixture = Fixture(
        Command::new("powershell")
            .args([
                "-NoProfile",
                "-STA",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                script,
            ])
            .args(["-Title", &title, "-Marker"])
            .arg(&marker)
            .spawn()
            .unwrap(),
    );

    let mut driver = WindowsDriver::new().unwrap();
    let start = Instant::now();
    let window = loop {
        if let Some(found) = driver
            .list_windows()
            .unwrap()
            .into_iter()
            .find(|w| w.title == title)
        {
            break found;
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "the fixture did not open"
        );
        std::thread::sleep(Duration::from_millis(250));
    };
    assert_eq!(window.process.to_lowercase(), "powershell.exe");
    std::thread::sleep(Duration::from_secs(1));

    let details = driver.window_details(&window.id).unwrap();
    assert!(details.bounds.width > 100 && details.dpi >= 96);

    let (observation, report) = driver.observe_with_report(&window.id).unwrap();
    println!("{} controls, {report:?}", observation.elements.len());
    assert!(!report.truncated);
    let text = format!("{observation:?}");
    for bait in ["conteudo-isca", "segredo-isca", "rotulo-isca"] {
        assert!(!text.contains(bait), "{bait}");
    }
    assert!(
        observation
            .elements
            .iter()
            .any(|e| e.role == "Edit" && e.name == "Nome")
    );
    assert!(
        observation
            .elements
            .iter()
            .any(|e| e.role == "Edit" && e.name == PROTECTED_NAME)
    );
    let save = observation
        .elements
        .iter()
        .find(|e| e.name == "Salvar")
        .unwrap();
    assert_eq!(save.role, "Button");
    let (inside, target) = (&details.bounds, &save.bounds);
    assert!(target.x >= inside.x && target.y >= inside.y);
    assert!(target.x + target.width as i32 <= inside.x + inside.width as i32);
    assert!(target.y + target.height as i32 <= inside.y + inside.height as i32);

    let guide = driver.guide(&observation, &save.id).unwrap();
    assert_eq!(&guide.element, save);
    assert!(guide.message.contains("Salvar"));
    assert!(!marker.exists(), "the window was changed");

    fixture.0.kill().unwrap();
    fixture.0.wait().unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(
        driver.guide(&observation, &save.id),
        Err(DriverError::WindowNotFound)
    );

    driver.stop();
    assert_eq!(driver.list_windows(), Err(DriverError::Stopped));
}
