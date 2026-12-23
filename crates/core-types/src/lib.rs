//! Stable, dependency-free contracts shared by all OpenSource SkyDrive crates.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correlation {
    pub session_id: String,
    pub action_id: String,
    pub correlation_id: String,
}

impl Correlation {
    pub fn validate(&self) -> Result<(), ContractError> {
        for (name, value) in [
            ("session_id", &self.session_id),
            ("action_id", &self.action_id),
            ("correlation_id", &self.correlation_id),
        ] {
            if value.trim().is_empty() {
                return Err(ContractError::MissingCorrelation(name));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capability {
    WindowEnumeration,
    WindowObservation,
    AccessibilityTree,
    GuideOverlay,
    PhysicalTakeoverSignal,
    InputInjection,
    NetworkListener,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowRef {
    pub id: String,
    pub title: String,
    pub process: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibleElement {
    pub id: String,
    pub role: String,
    pub name: String,
    pub bounds: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub id: String,
    pub window: WindowRef,
    pub elements: Vec<AccessibleElement>,
    pub capabilities: Vec<Capability>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionKind {
    Observe,
    Guide,
    Click,
    TypeText,
    KeyCombo,
    Delete,
    Send,
    Purchase,
    Install,
}

/// Ordered from lowest to highest risk; the order is part of the contract.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskClass {
    ReadOnly,
    ReversibleWrite,
    Consequential,
    Sensitive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionProposal {
    pub correlation: Correlation,
    pub kind: ActionKind,
    /// Untrusted hint. It can raise the class of the kind, never lower it.
    pub risk: RiskClass,
    pub basis_observation_id: String,
    pub target_id: Option<String>,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionStatus {
    Allowed,
    Blocked,
    Stale,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionResult {
    pub correlation: Correlation,
    pub status: ActionStatus,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRequest {
    pub correlation: Correlation,
    pub risk: RiskClass,
    pub observation_id: String,
    pub target_fingerprint: String,
    pub expires_at_unix_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContractError {
    MissingCorrelation(&'static str),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correlation_requires_all_three_identifiers() {
        let c = Correlation { session_id: "s".into(), action_id: "".into(), correlation_id: "c".into() };
        assert_eq!(c.validate(), Err(ContractError::MissingCorrelation("action_id")));
    }
}
