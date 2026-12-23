//! One read-only session: every request passes through the policy, reads only the
//! window the person chose and leaves an event.
//!
//! Events stay in memory. There is no journal yet, so nothing that changes the
//! computer can be enabled here.
mod event;
mod instance;

pub use event::{Event, EventType};
pub use instance::{InstanceError, InstanceGuard};

use ossk_core_types::{ActionKind, ActionProposal, ActionResult, ActionStatus, Correlation, Observation, RiskClass, WindowRef};
use ossk_driver_api::{DesktopDriver, DriverError, GuideAnnotation, StopResult};
use ossk_policy::limits::{LimitTracker, Pause, SessionLimits, Step};
use ossk_policy::risk::{Context, Intent, Origin};
use ossk_policy::scope::{Resource, Scope, is_excluded};
use ossk_policy::{BlockReason, Decision, PolicyConfig, PolicyEngine};
use std::hash::{BuildHasher, RandomState};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    Blocked(BlockReason),
    Paused(Pause),
    /// The target or the window changed: observe again.
    Stale,
    Driver(&'static str),
    Stopped,
}

impl SessionError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Blocked(reason) => reason.code(),
            Self::Paused(_) => BlockReason::SessionPaused.code(),
            Self::Stale => "stale_observation",
            Self::Driver(code) => code,
            Self::Stopped => "stopped",
        }
    }
}

type Clock = Box<dyn Fn() -> u64>;

pub struct Session<D: DesktopDriver> {
    driver: D,
    policy: PolicyEngine,
    limits: LimitTracker,
    scope: Scope,
    origin: Origin,
    clock: Clock,
    session_id: String,
    count: u64,
    observation: Option<Observation>,
    events: Vec<Event>,
    stopped: bool,
    _instance: InstanceGuard,
}

impl<D: DesktopDriver> Session<D> {
    pub fn new(driver: D, origin: Origin, limits: SessionLimits, instance: InstanceGuard) -> Self {
        let start = Instant::now();
        Self::with_clock(driver, origin, limits, instance, Box::new(move || start.elapsed().as_millis() as u64))
    }

    pub fn with_clock(driver: D, origin: Origin, limits: SessionLimits, instance: InstanceGuard, clock: Clock) -> Self {
        let limits = LimitTracker::new(limits, clock());
        Self {
            driver,
            policy: PolicyEngine::default(),
            limits,
            scope: Scope::default(),
            origin,
            clock,
            session_id: new_id(),
            count: 0,
            observation: None,
            events: Vec::new(),
            stopped: false,
            _instance: instance,
        }
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    fn correlation(&mut self) -> Correlation {
        self.count += 1;
        Correlation { session_id: self.session_id.clone(), action_id: format!("act-{}", self.count), correlation_id: format!("cor-{}-{}", self.session_id, self.count) }
    }

    fn record(&mut self, correlation: Correlation, event_type: EventType, reason_code: &'static str) {
        self.events.push(Event { correlation, event_type, reason_code });
    }

    fn refuse<T>(&mut self, correlation: Correlation, error: SessionError) -> Result<T, SessionError> {
        let event_type = match error {
            SessionError::Blocked(_) | SessionError::Paused(_) => EventType::Blocked,
            SessionError::Stale => EventType::Stale,
            SessionError::Stopped => EventType::Stopped,
            SessionError::Driver(_) => EventType::Failed,
        };
        self.record(correlation, event_type, error.code());
        Err(error)
    }

    fn driver_failed<T>(&mut self, correlation: Correlation, error: DriverError) -> Result<T, SessionError> {
        let error = match error {
            DriverError::Stopped => SessionError::Stopped,
            DriverError::WindowNotFound | DriverError::ElementNotFound => SessionError::Stale,
            DriverError::UnsupportedPlatform => SessionError::Driver("unsupported_platform"),
            DriverError::CapabilityUnavailable(code) => SessionError::Driver(code),
        };
        self.observation = None;
        self.refuse(correlation, error)
    }

    /// Windows the person may choose from. Excluded apps do not appear.
    pub fn list_windows(&mut self) -> Result<Vec<WindowRef>, SessionError> {
        let correlation = self.correlation();
        if self.stopped {
            return self.refuse(correlation, SessionError::Stopped);
        }
        // The list changes by itself, so asking for it again is not a loop.
        let state = self.count.to_string();
        if let Err(pause) = self.limits.step(&Step { action: "list", state: &state, ..Step::default() }, (self.clock)()) {
            return self.refuse(correlation, SessionError::Paused(pause));
        }
        match self.driver.list_windows() {
            Ok(mut windows) => {
                windows.retain(|window| !is_excluded(&window.process));
                self.record(correlation, EventType::Observed, "windows_listed");
                Ok(windows)
            }
            Err(error) => self.driver_failed(correlation, error),
        }
    }

    /// Call only after the person chose this window. It replaces the last choice.
    pub fn choose_window(&mut self, window: &WindowRef) -> Result<(), SessionError> {
        let correlation = self.correlation();
        if self.stopped {
            return self.refuse(correlation, SessionError::Stopped);
        }
        self.observation = None;
        if is_excluded(&window.process) {
            self.scope = Scope::default();
            return self.refuse(correlation, SessionError::Blocked(BlockReason::AppExcluded));
        }
        self.scope.choose_window(&window.id);
        self.record(correlation, EventType::Observed, "window_chosen");
        Ok(())
    }

    pub fn observe(&mut self, window: &WindowRef) -> Result<Observation, SessionError> {
        let correlation = self.correlation();
        self.allow(&correlation, ActionKind::Observe, window, None)?;
        match self.driver.observe(&window.id) {
            // The identifier could belong to another program by now.
            Ok(observation) if observation.window.process != window.process => self.driver_failed(correlation, DriverError::WindowNotFound),
            Ok(observation) => {
                self.observation = Some(observation.clone());
                self.record(correlation, EventType::Observed, "window_observed");
                Ok(observation)
            }
            Err(error) => self.driver_failed(correlation, error),
        }
    }

    /// Says where a control of the last observation is. Nothing is pressed.
    pub fn guide(&mut self, target_id: &str) -> Result<GuideAnnotation, SessionError> {
        let correlation = self.correlation();
        let Some(observation) = self.observation.clone() else {
            let error = if self.stopped { SessionError::Stopped } else { SessionError::Blocked(BlockReason::MissingObservation) };
            return self.refuse(correlation, error);
        };
        self.allow(&correlation, ActionKind::Guide, &observation.window, Some(target_id))?;
        match self.driver.guide(&observation, target_id) {
            Ok(guide) => {
                self.record(correlation, EventType::Guided, "target_located");
                Ok(guide)
            }
            Err(error) => self.driver_failed(correlation, error),
        }
    }

    fn allow(&mut self, correlation: &Correlation, kind: ActionKind, window: &WindowRef, target: Option<&str>) -> Result<(), SessionError> {
        if self.stopped {
            return self.refuse(correlation.clone(), SessionError::Stopped);
        }
        let basis = self.basis();
        let action = format!("{kind:?}:{}:{}", window.id, target.unwrap_or_default());
        let now = (self.clock)();
        if let Err(pause) = self.limits.step(&Step { action: &action, state: &basis, ..Step::default() }, now) {
            return self.refuse(correlation.clone(), SessionError::Paused(pause));
        }
        let proposal = ActionProposal {
            correlation: correlation.clone(),
            kind,
            risk: RiskClass::ReadOnly,
            basis_observation_id: basis,
            target_id: target.map(Into::into),
            idempotency_key: correlation.action_id.clone(),
        };
        match self.decide(&proposal, window, self.origin) {
            Decision::Allow => Ok(()),
            Decision::Stale => self.refuse(correlation.clone(), SessionError::Stale),
            Decision::Block(reason) => self.refuse(correlation.clone(), SessionError::Blocked(reason)),
        }
    }

    /// The first request of a session has no observation to be based on.
    fn basis(&self) -> String {
        self.observation.as_ref().map_or_else(|| format!("none-{}", self.session_id), |observation| observation.id.clone())
    }

    fn decide(&mut self, proposal: &ActionProposal, window: &WindowRef, origin: Origin) -> Decision {
        // Steps are counted by `limits`; the engine keeps its own refusals.
        let config = PolicyConfig { max_steps: u32::MAX, accepted_observation_id: self.basis() };
        let mut context = Context::new(Intent::from(&proposal.kind), origin, self.scope.allows(Resource::Window(&window.id)));
        context.process = Some(&window.process);
        // Secure desktops are not listed by the driver.
        context.secure_dialog = Some(false);
        self.policy.evaluate_in_context(proposal, &config, &context)
    }

    /// A request written by someone else, such as an agent. It is judged and
    /// recorded, and never reaches the driver: this session has no way to act.
    pub fn judge(&mut self, proposal: &ActionProposal, origin: Origin) -> ActionResult {
        let correlation = self.correlation();
        let window = self.observation.as_ref().map(|observation| observation.window.clone()).unwrap_or(WindowRef { id: String::new(), title: String::new(), process: String::new() });
        let mut own = proposal.clone();
        if own.correlation.validate().is_ok() {
            // Identifiers from outside do not enter the events.
            own.correlation = correlation.clone();
        }
        let step = Step { action: "judge", state: &correlation.action_id, ..Step::default() };
        let now = (self.clock)();
        let decision = if self.stopped {
            self.record(correlation.clone(), EventType::Stopped, "stopped");
            return ActionResult { correlation, status: ActionStatus::Cancelled, reason: "stopped".into() };
        } else if self.limits.step(&step, now).is_err() && proposal.kind != ActionKind::Purchase {
            Decision::Block(BlockReason::SessionPaused)
        } else {
            self.decide(&own, &window, origin)
        };
        let (event_type, reason) = match decision {
            Decision::Allow => (EventType::Observed, "allowed"),
            Decision::Stale => (EventType::Stale, "stale_observation"),
            Decision::Block(reason) => (EventType::Blocked, reason.code()),
        };
        self.record(correlation.clone(), event_type, reason);
        ActionResult { correlation, ..PolicyEngine::result_for(&own, decision) }
    }

    /// Final for this session.
    pub fn stop(&mut self) -> StopResult {
        let correlation = self.correlation();
        self.stopped = true;
        self.observation = None;
        self.scope = Scope::default();
        self.record(correlation, EventType::Stopped, "stopped");
        self.driver.stop()
    }
}

/// Unique enough to tell sessions apart. It is not a secret and proves nothing.
fn new_id() -> String {
    let (a, b) = (RandomState::new().hash_one(1_u8), RandomState::new().hash_one(2_u8));
    format!("ses-{a:016x}{b:016x}")
}
