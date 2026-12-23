//! Reads a real window through a session. The person has to be at the terminal
//! and to agree before the controls of a window are read.
use ossk_core_types::WindowRef;
use ossk_driver_api::DesktopDriver;
use ossk_policy::limits::SessionLimits;
use ossk_policy::risk::Origin;
use ossk_session::{InstanceError, InstanceGuard, Session, SessionError};
use std::io::{BufRead, IsTerminal, Write};

const USAGE: &str = "usage: ossk-cli windows [list | observe WINDOW | guide WINDOW TARGET]";

#[cfg(windows)]
fn driver() -> Result<windows_driver::WindowsDriver, String> {
    windows_driver::WindowsDriver::new().map_err(|error| format!("error: {error:?}"))
}

#[cfg(not(windows))]
fn driver() -> Result<ossk_simulator::FakeWindowsDriver, String> {
    Err("error: unsupported_platform".into())
}

pub fn run(args: &[&str]) -> Result<String, String> {
    if !matches!(args, ["list"] | ["observe", _] | ["guide", _, _]) {
        return Err(USAGE.into());
    }
    let driver = driver()?;
    // A program that captures this output would receive the text of the window.
    if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
        return Err("error: interactive_terminal_required".into());
    }
    let instance = InstanceGuard::acquire().map_err(|error| match error {
        InstanceError::AlreadyRunning => "error: second_instance",
        InstanceError::Unavailable => "error: instance_check_unavailable",
    })?;
    execute(args, driver, instance, &mut std::io::stdin().lock(), &mut std::io::stdout())
}

fn execute<D: DesktopDriver>(args: &[&str], driver: D, instance: InstanceGuard, input: &mut dyn BufRead, output: &mut dyn Write) -> Result<String, String> {
    let mut session = Session::new(driver, Origin::Cli, SessionLimits::default(), instance);
    let result = steps(args, &mut session, input, output);
    session.stop();
    result.map_err(|error| format!("error: {}", error.code()))
}

fn steps<D: DesktopDriver>(args: &[&str], session: &mut Session<D>, input: &mut dyn BufRead, output: &mut dyn Write) -> Result<String, SessionError> {
    let windows = session.list_windows()?;
    let Some(id) = args.get(1) else {
        let lines: Vec<String> = windows.iter().map(|w| format!("{}  {}  \"{}\"", w.id, printable(&w.process), printable(&w.title))).collect();
        return Ok(lines.join("\n"));
    };
    let window = windows.iter().find(|window| window.id == *id).ok_or(SessionError::Stale)?;
    if !agrees(window, input, output) {
        return Ok("Nada foi lido.".into());
    }
    session.choose_window(window)?;
    let observation = session.observe(window)?;
    match args.get(2) {
        Some(target) => Ok(printable(&session.guide(target)?.message)),
        None => {
            let lines: Vec<String> =
                observation.elements.iter().map(|e| format!("{}  {}  \"{}\"  {},{} {}x{}", e.id, e.role, printable(&e.name), e.bounds.x, e.bounds.y, e.bounds.width, e.bounds.height)).collect();
            Ok(format!("{}\n{} controles. Nada foi gravado ou enviado.", lines.join("\n"), lines.len()))
        }
    }
}

/// Only the whole word counts. Anything else, or no answer, is a refusal.
fn agrees(window: &WindowRef, input: &mut dyn BufRead, output: &mut dyn Write) -> bool {
    let question = format!("Ler os controles de \"{}\" ({})? Os textos aparecem neste terminal. Digite sim: ", printable(&window.title), printable(&window.process));
    let mut answer = String::new();
    write!(output, "{question}").is_ok() && output.flush().is_ok() && input.read_line(&mut answer).is_ok() && answer.trim().eq_ignore_ascii_case("sim")
}

/// Text of a window could carry terminal commands or reverse the reading order.
fn printable(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ossk_simulator::FakeWindowsDriver;

    fn try_with(name: &str, args: &[&str], answer: &str) -> (Result<String, String>, String) {
        let path = std::env::temp_dir().join(format!("ossk-cli-{}-{name}.lock", std::process::id()));
        let mut output = Vec::new();
        let result = execute(args, FakeWindowsDriver::default(), InstanceGuard::acquire_at(&path).unwrap(), &mut answer.as_bytes(), &mut output);
        (result, String::from_utf8(output).unwrap())
    }

    #[test]
    fn list_does_not_ask_and_shows_no_controls() {
        let (result, asked) = try_with("list", &["list"], "");
        assert_eq!(result.unwrap(), "win-1  fixture.exe  \"Fixture Browser\"");
        assert!(asked.is_empty());
    }

    #[test]
    fn nothing_is_read_without_the_whole_word() {
        for (index, answer) in ["", "\n", "s\n", "não\n", "sim, mas\n", "yes\n"].iter().enumerate() {
            let (result, asked) = try_with(&format!("no{index}"), &["observe", "win-1"], answer);
            assert_eq!(result.unwrap(), "Nada foi lido.");
            assert!(asked.contains("Fixture Browser"));
        }
    }

    #[test]
    fn observes_and_guides_after_consent() {
        let text = try_with("observe", &["observe", "win-1"], "sim\n").0.unwrap();
        assert!(text.contains("search  Edit  \"Search\"  40,20 360x32") && text.contains("1 controles"));
        assert!(try_with("guide", &["guide", "win-1", "search"], "SIM\r\n").0.is_ok());
        assert_eq!(try_with("target", &["guide", "win-1", "x"], "sim\n").0, Err("error: stale_observation".into()));
        assert_eq!(try_with("window", &["observe", "x"], "sim\n").0, Err("error: stale_observation".into()));
    }

    #[test]
    fn terminal_commands_in_a_title_are_removed() {
        assert_eq!(printable("a\u{1b}[2Jb\u{202e}c\nd é"), "a[2Jbcd é");
    }

    #[test]
    fn a_captured_output_is_refused() {
        // The tests run without a terminal, as an agent would.
        let error = run(&["list"]).unwrap_err();
        assert!(["error: unsupported_platform", "error: interactive_terminal_required"].contains(&error.as_str()), "{error}");
        assert_eq!(run(&["click", "x"]), Err(USAGE.into()));
    }
}
