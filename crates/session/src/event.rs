//! Events of a session. They hold identifiers and codes, never content.
use ossk_core_types::Correlation;

/// The values of `event_type` in schemas/v1/event.schema.json.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    Observed,
    Guided,
    Blocked,
    Stale,
    Stopped,
    Failed,
}

impl EventType {
    pub const ALL: [Self; 6] = [Self::Observed, Self::Guided, Self::Blocked, Self::Stale, Self::Stopped, Self::Failed];

    pub fn code(self) -> &'static str {
        match self {
            Self::Observed => "observed",
            Self::Guided => "guided",
            Self::Blocked => "blocked",
            Self::Stale => "stale",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub correlation: Correlation,
    pub event_type: EventType,
    pub reason_code: &'static str,
}

impl Event {
    /// Every value is made by this crate from letters, digits, `-` and `_`.
    pub fn to_json(&self) -> String {
        let Correlation { session_id, action_id, correlation_id } = &self.correlation;
        format!(
            "{{\"session_id\":\"{session_id}\",\"action_id\":\"{action_id}\",\"correlation_id\":\"{correlation_id}\",\"event_type\":\"{}\",\"reason_code\":\"{}\"}}",
            self.event_type.code(),
            self.reason_code
        )
    }
}
