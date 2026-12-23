//! Runs whole read-only sessions on the fixture windows of `scripts/g0_windows.ps1`
//! and prints counts. It never prints or saves text of a window.
//!
//! usage: g0_session ROUNDS TITLE...
//! `OSSK_BAITS` holds words that must never come out of a protected field or value.

#[cfg(not(windows))]
fn main() {
    eprintln!("error: unsupported_platform");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    use ossk_policy::limits::SessionLimits;
    use ossk_policy::risk::Origin;
    use ossk_session::{InstanceError, InstanceGuard, Session, SessionError};
    use std::time::Instant;
    use windows_driver::WindowsDriver;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let rounds: u32 = args[0].parse().expect("rounds");
    let baits: Vec<String> = std::env::var("OSSK_BAITS").expect("OSSK_BAITS").split(',').map(Into::into).collect();
    assert!(baits.iter().all(|bait| bait.len() > 8));

    let mut failed = false;
    for title in &args[1..] {
        let (mut sessions, mut controls, mut guided, mut refused, mut protected, mut leaks, mut slowest) = (0, 0, 0, 0, 0, 0, 0);
        let mut roles = std::collections::BTreeMap::new();
        for _ in 0..rounds {
            let guard = InstanceGuard::acquire().expect("instance");
            assert_eq!(InstanceGuard::acquire().err(), Some(InstanceError::AlreadyRunning));
            let mut session = Session::new(WindowsDriver::new().expect("driver"), Origin::Cli, SessionLimits::default(), guard);
            let windows = session.list_windows().expect("list");
            let window = windows.iter().find(|window| &window.title == title).expect("fixture window");
            assert_eq!(session.observe(window).err().map(SessionError::code), Some("out_of_scope"));
            session.choose_window(window).expect("choose");
            let mut observation = session.observe(window);
            // Browsers start their accessibility support at the first reading.
            for _ in 0..4 {
                if observation.as_ref().is_ok_and(|o| o.elements.len() > 20) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
                observation = session.observe(window);
            }
            let observation = observation.unwrap_or_else(|error| panic!("{title}: {}", error.code()));
            let text = format!("{observation:?}");
            leaks += baits.iter().filter(|bait| text.contains(bait.as_str())).count();
            sessions += 1;
            controls = observation.elements.len();
            protected = observation.elements.iter().filter(|element| element.name == windows_driver::tree::PROTECTED_NAME).count();
            roles.clear();
            for element in &observation.elements {
                *roles.entry(element.role.clone()).or_insert(0) += 1;
            }
            for element in &observation.elements {
                let start = Instant::now();
                match session.guide(&element.id) {
                    Ok(guide) => {
                        guided += 1;
                        leaks += baits.iter().filter(|bait| guide.message.contains(bait.as_str())).count();
                    }
                    Err(error) => {
                        refused += 1;
                        eprintln!("{title}: {} refused: {}", element.role, error.code());
                        session.choose_window(window).expect("choose");
                        session.observe(window).expect("observe again");
                    }
                }
                slowest = slowest.max(start.elapsed().as_millis());
            }
            session.stop();
            assert_eq!(session.list_windows().err(), Some(SessionError::Stopped));
            assert!(session.events().iter().all(|event| event.correlation.validate().is_ok()));
            assert!(session.events().iter().all(|event| baits.iter().all(|bait| !event.to_json().contains(bait.as_str()))));
        }
        println!(
            "{{\"window\":\"{title}\",\"sessions\":{sessions},\"controls\":{controls},\"guided\":{guided},\"refused\":{refused},\"protected\":{protected},\"leaks\":{leaks},\"slowest_ms\":{slowest},\"roles\":{roles:?}}}"
        );
        failed |= leaks > 0 || guided == 0;
    }
    std::process::exit(i32::from(failed));
}
