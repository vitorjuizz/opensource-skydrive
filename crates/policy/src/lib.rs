//! Deterministic policy: it never executes an action and never grants risk.
use std::collections::HashSet;
use ossk_core_types::{ActionKind, ActionProposal, ActionStatus, RiskClass};

#[derive(Debug, Clone)]
pub struct PolicyConfig {
    pub max_steps: u32,
    pub accepted_observation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Block(&'static str),
    Stale,
}

#[derive(Debug, Default)]
pub struct PolicyEngine {
    seen_idempotency: HashSet<String>,
    steps: u32,
}

impl PolicyEngine {
    pub fn evaluate(&mut self, proposal: &ActionProposal, config: &PolicyConfig) -> Decision {
        if proposal.correlation.validate().is_err() { return Decision::Block("missing_correlation"); }
        if proposal.basis_observation_id != config.accepted_observation_id { return Decision::Stale; }
        if proposal.idempotency_key.trim().is_empty() { return Decision::Block("missing_idempotency_key"); }
        if self.seen_idempotency.contains(&proposal.idempotency_key) { return Decision::Block("duplicate_action"); }
        if self.steps >= config.max_steps { return Decision::Block("step_limit_reached"); }
        if proposal.risk == RiskClass::Consequential || proposal.risk == RiskClass::Sensitive {
            return Decision::Block("high_risk_requires_local_approval");
        }
        if matches!(proposal.kind, ActionKind::Click | ActionKind::TypeText | ActionKind::KeyCombo) {
            return Decision::Block("input_injection_not_enabled_in_foundation");
        }
        self.seen_idempotency.insert(proposal.idempotency_key.clone());
        self.steps += 1;
        Decision::Allow
    }

    pub fn result_for(proposal: &ActionProposal, decision: Decision) -> ActionStatus {
        match decision { Decision::Allow => ActionStatus::Allowed, Decision::Stale => ActionStatus::Stale, Decision::Block(_) => ActionStatus::Blocked }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ossk_core_types::{Correlation, ActionProposal};
    fn proposal(kind: ActionKind, risk: RiskClass, basis: &str, key: &str) -> ActionProposal {
        ActionProposal { correlation: Correlation { session_id: "s".into(), action_id: "a".into(), correlation_id: "c".into() }, kind, risk, basis_observation_id: basis.into(), target_id: None, idempotency_key: key.into() }
    }
    #[test] fn consequential_is_blocked() { let mut e=PolicyEngine::default(); let d=e.evaluate(&proposal(ActionKind::Send,RiskClass::Consequential,"o","1"),&PolicyConfig{max_steps:2,accepted_observation_id:"o".into()}); assert_eq!(d,Decision::Block("high_risk_requires_local_approval")); }
    #[test] fn stale_context_is_not_allowed() { let mut e=PolicyEngine::default(); assert_eq!(e.evaluate(&proposal(ActionKind::Observe,RiskClass::ReadOnly,"old","1"),&PolicyConfig{max_steps:2,accepted_observation_id:"new".into()}),Decision::Stale); }
    #[test] fn step_limit_is_enforced() { let mut e=PolicyEngine::default(); let c=PolicyConfig{max_steps:1,accepted_observation_id:"o".into()}; assert_eq!(e.evaluate(&proposal(ActionKind::Observe,RiskClass::ReadOnly,"o","1"),&c),Decision::Allow); assert_eq!(e.evaluate(&proposal(ActionKind::Observe,RiskClass::ReadOnly,"o","2"),&c),Decision::Block("step_limit_reached")); }
}
