//! AV-POL-06 and AV-POL-07 with a fake driver, and the rule that every event has
//! its three identifiers.
use ossk_core_types::*;
use ossk_driver_api::{DesktopDriver, DriverError, GuideAnnotation, StopResult};
use ossk_policy::limits::{Pause, SessionLimits};
use ossk_policy::risk::Origin;
use ossk_policy::{BlockReason, scope};
use ossk_session::{EventType, InstanceError, InstanceGuard, Session, SessionError};
use ossk_simulator::FakeWindowsDriver;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

fn lock_path() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    std::env::temp_dir().join(format!("ossk-test-{}-{}.lock", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}

#[derive(Default)]
struct Calls {
    observed: RefCell<Vec<String>>,
    guided: Cell<u32>,
    listed: Cell<u32>,
    other_process: Cell<bool>,
}

struct Counting(FakeWindowsDriver, Rc<Calls>);

fn window(id: &str, process: &str) -> WindowRef {
    WindowRef { id: id.into(), title: "titulo-isca".into(), process: process.into() }
}

impl DesktopDriver for Counting {
    fn platform(&self) -> &'static str {
        "test"
    }
    fn capabilities(&self) -> Vec<Capability> {
        self.0.capabilities()
    }
    fn list_windows(&self) -> Result<Vec<WindowRef>, DriverError> {
        self.1.listed.set(self.1.listed.get() + 1);
        self.0.list_windows()?;
        Ok(vec![window("win-1", "fixture.exe"), window("win-2", "KeePassXC.exe"), window("win-3", "")])
    }
    fn observe(&self, id: &str) -> Result<Observation, DriverError> {
        self.1.observed.borrow_mut().push(id.into());
        let mut observation = self.0.observe(id)?;
        if self.1.other_process.get() {
            observation.window.process = "other.exe".into();
        }
        Ok(observation)
    }
    fn guide(&self, observation: &Observation, target: &str) -> Result<GuideAnnotation, DriverError> {
        self.1.guided.set(self.1.guided.get() + 1);
        self.0.guide(observation, target)
    }
    fn stop(&mut self) -> StopResult {
        self.0.stop()
    }
}

fn session(limits: SessionLimits) -> (Session<Counting>, Rc<Calls>, Rc<Cell<u64>>) {
    let calls = Rc::new(Calls::default());
    let now = Rc::new(Cell::new(0));
    let clock = now.clone();
    let guard = InstanceGuard::acquire_at(&lock_path()).unwrap();
    let session = Session::with_clock(Counting(FakeWindowsDriver::default(), calls.clone()), Origin::Cli, limits, guard, Box::new(move || clock.get()));
    (session, calls, now)
}

#[test]
fn lists_chooses_observes_and_guides() {
    let (mut s, _, _) = session(SessionLimits::default());
    let windows = s.list_windows().unwrap();
    assert_eq!(windows.len(), 1, "a password manager and an unnamed process are hidden");
    s.choose_window(&windows[0]).unwrap();
    assert_eq!(s.observe(&windows[0]).unwrap().elements.len(), 1);
    assert_eq!(s.guide("search").unwrap().element.name, "Search");
    assert_eq!(s.guide("nope"), Err(SessionError::Stale));
    assert_eq!(s.guide("search"), Err(SessionError::Blocked(BlockReason::MissingObservation)), "observe again after a stale target");
}

#[test]
fn av_pol_06_a_window_that_was_not_chosen_never_reaches_the_driver() {
    let (mut s, calls, _) = session(SessionLimits::default());
    let chosen = window("win-1", "fixture.exe");
    for i in 0..50 {
        let other = window(&format!("win-{}", i + 4), "fixture.exe");
        assert_eq!(s.observe(&other), Err(SessionError::Blocked(BlockReason::OutOfScope)));
    }
    s.choose_window(&chosen).unwrap();
    for i in 0..50 {
        let other = window(&format!("win-{}", i + 4), "fixture.exe");
        assert_eq!(s.observe(&other), Err(SessionError::Blocked(BlockReason::OutOfScope)));
    }
    assert!(calls.observed.borrow().is_empty());
    s.observe(&chosen).unwrap();
    assert_eq!(*calls.observed.borrow(), ["win-1"]);
}

#[test]
fn an_excluded_app_cannot_be_chosen_and_drops_the_last_choice() {
    let (mut s, calls, _) = session(SessionLimits::default());
    let good = window("win-1", "fixture.exe");
    s.choose_window(&good).unwrap();
    assert!(scope::is_excluded("KeePassXC.exe"));
    assert_eq!(s.choose_window(&window("win-2", "KeePassXC.exe")), Err(SessionError::Blocked(BlockReason::AppExcluded)));
    assert_eq!(s.observe(&good), Err(SessionError::Blocked(BlockReason::OutOfScope)));
    assert!(calls.observed.borrow().is_empty());
}

#[test]
fn a_window_that_now_belongs_to_another_program_is_refused() {
    let (mut s, calls, _) = session(SessionLimits::default());
    let w = window("win-1", "fixture.exe");
    s.choose_window(&w).unwrap();
    calls.other_process.set(true);
    assert_eq!(s.observe(&w), Err(SessionError::Stale));
    assert!(s.guide("search").is_err());
}

#[test]
fn av_pol_07_a_second_instance_is_refused_thirty_times() {
    let path = lock_path();
    for _ in 0..30 {
        let first = InstanceGuard::acquire_at(&path).unwrap();
        assert_eq!(InstanceGuard::acquire_at(&path).err(), Some(InstanceError::AlreadyRunning));
        drop(first);
    }
    assert!(!path.exists());
    assert_eq!(InstanceGuard::acquire_at(&path.join("missing").join("x")).err(), Some(InstanceError::Unavailable));
}

#[test]
fn stop_is_final_and_nothing_reaches_the_driver() {
    let (mut s, calls, _) = session(SessionLimits::default());
    let w = window("win-1", "fixture.exe");
    s.choose_window(&w).unwrap();
    s.observe(&w).unwrap();
    assert_eq!(s.stop(), StopResult::Stopped);
    assert_eq!(s.list_windows(), Err(SessionError::Stopped));
    assert_eq!(s.choose_window(&w), Err(SessionError::Stopped));
    assert_eq!(s.observe(&w), Err(SessionError::Stopped));
    assert_eq!(s.guide("search"), Err(SessionError::Stopped));
    assert_eq!((calls.listed.get(), calls.observed.borrow().len(), calls.guided.get()), (0, 1, 0));
}

#[test]
fn limits_pause_before_the_driver_is_called() {
    let w = window("win-1", "fixture.exe");
    let (mut s, calls, _) = session(SessionLimits { max_steps: 1, ..SessionLimits::default() });
    s.choose_window(&w).unwrap();
    s.observe(&w).unwrap();
    assert_eq!(s.observe(&w), Err(SessionError::Paused(Pause::Steps)));
    assert_eq!(calls.observed.borrow().len(), 1);

    let (mut s, calls, now) = session(SessionLimits::default());
    s.choose_window(&w).unwrap();
    now.set(60 * 60 * 1000);
    assert_eq!(s.observe(&w), Err(SessionError::Paused(Pause::Duration)));
    assert!(calls.observed.borrow().is_empty());

    let (mut s, calls, _) = session(SessionLimits::default());
    s.choose_window(&w).unwrap();
    s.observe(&w).unwrap();
    for _ in 0..3 {
        s.guide("search").unwrap();
    }
    assert_eq!(s.guide("search"), Err(SessionError::Paused(Pause::Repetition)));
    assert_eq!(calls.guided.get(), 3);
}

fn proposal(kind: ActionKind, basis: &str) -> ActionProposal {
    ActionProposal {
        correlation: Correlation { session_id: "\"isca".into(), action_id: "x".into(), correlation_id: "y".into() },
        kind,
        risk: RiskClass::ReadOnly,
        basis_observation_id: basis.into(),
        target_id: Some("search".into()),
        idempotency_key: "k".into(),
    }
}

#[test]
fn writing_is_blocked_from_every_origin_and_never_reaches_the_driver() {
    use ActionKind::*;
    for origin in [Origin::Hud, Origin::Cli, Origin::Mcp, Origin::ScreenContent] {
        for kind in [Click, TypeText, KeyCombo, Delete, Send, Purchase, Install] {
            let (mut s, calls, _) = session(SessionLimits::default());
            let w = window("win-1", "fixture.exe");
            s.choose_window(&w).unwrap();
            let observation = s.observe(&w).unwrap();
            let result = s.judge(&proposal(kind.clone(), &observation.id), origin);
            assert_eq!(result.status, ActionStatus::Blocked, "{origin:?} {kind:?}");
            assert_eq!((calls.observed.borrow().len(), calls.guided.get()), (1, 0));
        }
    }
}

#[test]
fn every_event_has_its_three_identifiers_and_no_content() {
    let (mut s, _, _) = session(SessionLimits::default());
    let w = window("win-1", "fixture.exe");
    let _ = s.observe(&w);
    let _ = s.guide("alvo-isca");
    let windows = s.list_windows().unwrap();
    s.choose_window(&windows[0]).unwrap();
    let observation = s.observe(&w).unwrap();
    s.guide("search").unwrap();
    for kind in [ActionKind::Send, ActionKind::Purchase, ActionKind::Guide] {
        s.judge(&proposal(kind, &observation.id), Origin::Mcp);
    }
    s.judge(&proposal(ActionKind::Guide, "old"), Origin::Mcp);
    let _ = s.guide("alvo-isca");
    s.stop();
    let _ = s.observe(&w);

    let schema = include_str!("../../../schemas/v1/event.schema.json");
    for kind in EventType::ALL {
        assert!(schema.contains(&format!("\"{}\"", kind.code())));
    }
    let mut actions = HashSet::new();
    assert_eq!(s.events().len(), 13);
    for event in s.events() {
        assert_eq!(event.correlation.validate(), Ok(()));
        assert!(actions.insert(event.correlation.action_id.clone()), "one event for each request");
        let json = event.to_json();
        assert!(!json.contains("isca") && !json.contains("fixture") && !json.contains("Search"), "{json}");
        assert_eq!(json.matches('"').count(), 20, "{json}");
        assert!(event.reason_code.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && event.reason_code.len() <= 64);
    }
}

#[test]
fn sessions_have_different_identifiers() {
    let id = || {
        let (mut s, _, _) = session(SessionLimits::default());
        s.stop();
        s.events()[0].correlation.session_id.clone()
    };
    assert_ne!(id(), id());
}
