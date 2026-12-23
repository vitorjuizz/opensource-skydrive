mod real;

use ossk_core_types::{ActionKind, ActionProposal, Capability, Correlation, RiskClass};
use ossk_driver_api::{DesktopDriver, DriverError};
use ossk_policy::{Decision, PolicyConfig, PolicyEngine};
use ossk_simulator::FakeWindowsDriver;
use std::process::ExitCode;

const USAGE: &str = "usage: ossk-cli <doctor | windows [list | observe WINDOW | guide WINDOW TARGET] | observe | guide | stop | self-check>";

fn capability_name(capability: &Capability) -> &'static str {
    match capability {
        Capability::WindowEnumeration => "window_enumeration",
        Capability::WindowObservation => "window_observation",
        Capability::AccessibilityTree => "accessibility_tree",
        Capability::GuideOverlay => "guide_overlay",
        Capability::PhysicalTakeoverSignal => "physical_takeover_signal",
        Capability::InputInjection => "input_injection",
        Capability::NetworkListener => "network_listener",
    }
}

/// Built from what the driver declares, never from fixed text.
fn doctor(driver: &dyn DesktopDriver, simulated: bool) -> String {
    let capabilities = driver.capabilities();
    let names: Vec<String> = capabilities.iter().map(|capability| format!("\"{}\"", capability_name(capability))).collect();
    format!(
        "{{\"platform\":\"{}\",\"simulated\":{},\"network_listener\":{},\"input_injection\":{},\"capabilities\":[{}],\"missing_permissions\":[]}}",
        driver.platform(),
        simulated,
        capabilities.contains(&Capability::NetworkListener),
        capabilities.contains(&Capability::InputInjection),
        names.join(",")
    )
}

/// Reports the driver that is actually compiled. It only constructs the
/// read-only driver; it never opens a window, injects input or starts a listener.
#[cfg(windows)]
fn windows_status() -> String {
    match windows_driver::WindowsDriver::new() {
        Ok(driver) => doctor(&driver, false),
        Err(error) => format!("{{\"status\":\"unavailable\",\"driver\":\"windows\",\"reason\":\"{error:?}\",\"input_injection\":false,\"network_listener\":false}}"),
    }
}

#[cfg(not(windows))]
fn windows_status() -> String {
    "{\"status\":\"unavailable\",\"driver\":\"windows\",\"reason\":\"unsupported_platform\",\"input_injection\":false,\"network_listener\":false}".into()
}

/// Runs the checks it reports. Returns the names of the ones that failed.
fn self_check(driver: &mut dyn DesktopDriver) -> Vec<&'static str> {
    let mut failed = Vec::new();
    let mut check = |name, ok: bool| {
        if !ok {
            failed.push(name);
        }
    };
    let capabilities = driver.capabilities();
    check("no_input_injection", !capabilities.contains(&Capability::InputInjection));
    check("no_network_listener", !capabilities.contains(&Capability::NetworkListener));
    check("observe_and_guide", driver.observe("win-1").and_then(|observation| driver.guide(&observation, "search")).is_ok());
    let config = PolicyConfig { max_steps: 1, accepted_observation_id: "obs-1".into() };
    let refused = [ActionKind::Click, ActionKind::TypeText, ActionKind::KeyCombo, ActionKind::Delete, ActionKind::Send, ActionKind::Purchase, ActionKind::Install].into_iter().all(|kind| {
        let proposal = ActionProposal {
            correlation: Correlation { session_id: "self-check".into(), action_id: "self-check".into(), correlation_id: "self-check".into() },
            kind,
            risk: RiskClass::ReadOnly,
            basis_observation_id: "obs-1".into(),
            target_id: Some("search".into()),
            idempotency_key: "self-check".into(),
        };
        matches!(PolicyEngine::default().evaluate(&proposal, &config), Decision::Block(_))
    });
    check("risky_actions_refused", refused);
    driver.stop();
    check("stop_is_final", driver.observe("win-1") == Err(DriverError::Stopped));
    failed
}

fn run(command: &str) -> Result<String, String> {
    let mut driver = FakeWindowsDriver::default();
    match command {
        "doctor" => Ok(doctor(&driver, true)),
        "windows" => Ok(windows_status()),
        "observe" => driver.observe("win-1").map(|observation| format!("{observation:?}")).map_err(|error| format!("{error:?}")),
        "guide" => driver.observe("win-1").and_then(|observation| driver.guide(&observation, "search")).map(|guide| format!("{guide:?}")).map_err(|error| format!("{error:?}")),
        "stop" => Ok(format!("{:?} (simulator)", driver.stop())),
        "self-check" => match self_check(&mut driver) {
            failed if failed.is_empty() => Ok("OK: 5 checks passed on the offline simulator".into()),
            failed => Err(format!("FAILED: {}", failed.join(", "))),
        },
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["windows", rest @ ..] if !rest.is_empty() => real::run(rest),
        [command] => run(command),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(text) => {
            eprintln!("{text}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doctor_lists_every_declared_capability() {
        let driver = FakeWindowsDriver::default();
        let text = doctor(&driver, true);
        for capability in driver.capabilities() {
            assert!(text.contains(capability_name(&capability)));
        }
        assert!(text.contains("\"input_injection\":false") && text.contains("missing_permissions"));
    }

    #[cfg(not(windows))]
    #[test]
    fn windows_command_fails_explicitly_off_windows() {
        let text = run("windows").unwrap();
        assert!(text.contains("\"status\":\"unavailable\""));
        assert!(text.contains("\"reason\":\"unsupported_platform\""));
        assert!(text.contains("\"input_injection\":false"));
        assert!(text.contains("\"network_listener\":false"));
    }

    #[cfg(windows)]
    #[test]
    fn windows_command_reports_the_compiled_read_only_driver() {
        let text = run("windows").unwrap();
        assert!(text.contains("\"platform\":\"windows\""));
        assert!(text.contains("\"simulated\":false"));
        assert!(text.contains("\"input_injection\":false"));
        assert!(text.contains("\"network_listener\":false"));
    }

    #[test]
    fn self_check_passes_on_a_good_driver_and_fails_on_a_stopped_one() {
        assert!(self_check(&mut FakeWindowsDriver::default()).is_empty());
        let mut stopped = FakeWindowsDriver::default();
        stopped.stop();
        assert_eq!(self_check(&mut stopped), ["observe_and_guide"]);
    }

    #[test]
    fn unknown_command_is_an_error() {
        assert!(run("xyz").is_err() && run("").is_err());
        assert!(run("self-check").is_ok());
    }
}
