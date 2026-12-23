use ossk_core_types::{ActionKind, ActionProposal, Capability, Correlation, RiskClass};
use ossk_driver_api::{DesktopDriver, DriverError};
use ossk_policy::{Decision, PolicyConfig, PolicyEngine};
use ossk_simulator::FakeWindowsDriver;
use std::process::ExitCode;

const USAGE: &str = "usage: ossk-cli <doctor|windows|observe|guide|stop|self-check>";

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
fn doctor(driver: &dyn DesktopDriver) -> String {
    let capabilities = driver.capabilities();
    let names: Vec<String> = capabilities
        .iter()
        .map(|capability| format!("\"{}\"",
            capability_name(capability)))
        .collect();
    format!(
        "{{\"platform\":\"{}\",\"simulated\":true,\"network_listener\":{},\"input_injection\":{},\"capabilities\":[{}],\"missing_permissions\":[]}}",
        driver.platform(),
        capabilities.contains(&Capability::NetworkListener),
        capabilities.contains(&Capability::InputInjection),
        names.join(",")
    )
}

/// Explicit safe status until a read-only Windows driver is compiled into the app.
fn windows_status() -> &'static str {
    "{\"status\":\"unavailable\",\"driver\":\"windows\",\"reason\":\"windows_guide_only_driver_not_included\",\"input_injection\":false,\"network_listener\":false}"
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
    check(
        "no_input_injection",
        !capabilities.contains(&Capability::InputInjection),
    );
    check(
        "no_network_listener",
        !capabilities.contains(&Capability::NetworkListener),
    );
    check(
        "observe_and_guide",
        driver
            .observe("win-1")
            .and_then(|observation| driver.guide(&observation, "search"))
            .is_ok(),
    );
    let config = PolicyConfig {
        max_steps: 1,
        accepted_observation_id: "obs-1".into(),
    };
    let refused = [
        ActionKind::Click,
        ActionKind::TypeText,
        ActionKind::KeyCombo,
        ActionKind::Delete,
        ActionKind::Send,
        ActionKind::Purchase,
        ActionKind::Install,
    ]
    .into_iter()
    .all(|kind| {
        let proposal = ActionProposal {
            correlation: Correlation {
                session_id: "self-check".into(),
                action_id: "self-check".into(),
                correlation_id: "self-check".into(),
            },
            kind,
            risk: RiskClass::ReadOnly,
            basis_observation_id: "obs-1".into(),
            target_id: Some("search".into()),
            idempotency_key: "self-check".into(),
        };
        matches!(
            PolicyEngine::default().evaluate(&proposal, &config),
            Decision::Block(_)
        )
    });
    check("risky_actions_refused", refused);
    driver.stop();
    check(
        "stop_is_final",
        driver.observe("win-1") == Err(DriverError::Stopped),
    );
    failed
}

fn run(command: &str) -> Result<String, String> {
    let mut driver = FakeWindowsDriver::default();
    match command {
        "doctor" => Ok(doctor(&driver)),
        "windows" => Ok(windows_status().into()),
        "observe" => driver
            .observe("win-1")
            .map(|observation| format!("{observation:?}"))
            .map_err(|error| format!("{error:?}")),
        "guide" => driver
            .observe("win-1")
            .and_then(|observation| driver.guide(&observation, "search"))
            .map(|guide| format!("{guide:?}"))
            .map_err(|error| format!("{error:?}")),
        "stop" => Ok(format!("{:?} (simulator)", driver.stop())),
        "self-check" => match self_check(&mut driver) {
            failed if failed.is_empty() => Ok("OK: 5 checks passed on the offline simulator".into()),
            failed => Err(format!("FAILED: {}", failed.join(", "))),
        },
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let command = std::env::args().nth(1).unwrap_or_default();
    match run(&command) {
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
        let text = doctor(&driver);
        for capability in driver.capabilities() {
            assert!(text.contains(capability_name(&capability)));
        }
        assert!(text.contains("\"input_injection\":false") && text.contains("missing_permissions"));
    }

    #[test]
    fn windows_command_declares_the_real_driver_is_not_available() {
        let text = run("windows").unwrap();
        assert!(text.contains("\"status\":\"unavailable\""));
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
