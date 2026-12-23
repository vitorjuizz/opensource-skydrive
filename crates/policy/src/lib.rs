//! Deterministic policy: it never executes an action and never grants risk.
//!
//! The class of an action comes from its `kind`. The `risk` field of a proposal
//! is an untrusted hint from a model or client: it can raise the class, never
//! lower it (POL-02 and POL-03 in POLICY-MATRIX.md).
pub mod dictionary;
pub mod limits;
pub mod risk;
pub mod scope;
pub mod secrets;

use ossk_core_types::{ActionKind, ActionProposal, ActionResult, ActionStatus, RiskClass};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct PolicyConfig {
    /// Every evaluated proposal counts, blocked and stale ones included.
    pub max_steps: u32,
    pub accepted_observation_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockReason {
    MissingCorrelation,
    MissingObservation,
    MissingIdempotencyKey,
    MissingTarget,
    DuplicateAction,
    StepLimitReached,
    PaymentForbidden,
    HighRiskRequiresLocalApproval,
    InputInjectionNotEnabled,
    OutOfScope,
    AppExcluded,
    ClassNotEnabled,
    SessionPaused,
}

impl BlockReason {
    pub const ALL: [Self; 13] = [
        Self::MissingCorrelation,
        Self::MissingObservation,
        Self::MissingIdempotencyKey,
        Self::MissingTarget,
        Self::DuplicateAction,
        Self::StepLimitReached,
        Self::PaymentForbidden,
        Self::HighRiskRequiresLocalApproval,
        Self::InputInjectionNotEnabled,
        Self::OutOfScope,
        Self::AppExcluded,
        Self::ClassNotEnabled,
        Self::SessionPaused,
    ];

    /// Stable code, listed in schemas/v1/error.schema.json.
    pub fn code(self) -> &'static str {
        match self {
            Self::MissingCorrelation => "missing_correlation",
            Self::MissingObservation => "missing_observation",
            Self::MissingIdempotencyKey => "missing_idempotency_key",
            Self::MissingTarget => "missing_target",
            Self::DuplicateAction => "duplicate_action",
            Self::StepLimitReached => "step_limit_reached",
            Self::PaymentForbidden => "payment_forbidden",
            Self::HighRiskRequiresLocalApproval => "high_risk_requires_local_approval",
            Self::InputInjectionNotEnabled => "input_injection_not_enabled",
            Self::OutOfScope => "out_of_scope",
            Self::AppExcluded => "app_excluded",
            Self::ClassNotEnabled => "class_not_enabled",
            Self::SessionPaused => "session_paused",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Block(BlockReason),
    Stale,
}

/// Lowest class a kind can have. The match has no wildcard on purpose: a new
/// kind does not compile until someone classifies it.
pub fn minimum_class(kind: &ActionKind) -> RiskClass {
    match kind {
        ActionKind::Observe | ActionKind::Guide => RiskClass::ReadOnly,
        ActionKind::TypeText => RiskClass::ReversibleWrite,
        // Their effect depends on a target this phase does not classify yet.
        ActionKind::Click | ActionKind::KeyCombo => RiskClass::Consequential,
        ActionKind::Delete | ActionKind::Send | ActionKind::Install => RiskClass::Consequential,
        ActionKind::Purchase => RiskClass::Sensitive,
    }
}

/// The higher of the class of the kind and the untrusted hint.
pub fn effective_class(proposal: &ActionProposal) -> RiskClass {
    minimum_class(&proposal.kind).max(proposal.risk.clone())
}

#[derive(Debug, Default)]
pub struct PolicyEngine {
    seen_idempotency: HashSet<String>,
    steps: u32,
}

impl PolicyEngine {
    pub fn evaluate(&mut self, proposal: &ActionProposal, config: &PolicyConfig) -> Decision {
        // Payment is outside the product: no state, hint or limit changes this.
        if proposal.kind == ActionKind::Purchase {
            self.steps = self.steps.saturating_add(1);
            return Decision::Block(BlockReason::PaymentForbidden);
        }
        if self.steps >= config.max_steps {
            return Decision::Block(BlockReason::StepLimitReached);
        }
        self.steps += 1;

        if proposal.correlation.validate().is_err() {
            return Decision::Block(BlockReason::MissingCorrelation);
        }
        if proposal.idempotency_key.trim().is_empty() {
            return Decision::Block(BlockReason::MissingIdempotencyKey);
        }
        if !self.seen_idempotency.insert(proposal.idempotency_key.clone()) {
            return Decision::Block(BlockReason::DuplicateAction);
        }
        if proposal.basis_observation_id.trim().is_empty() {
            return Decision::Block(BlockReason::MissingObservation);
        }
        if proposal.basis_observation_id != config.accepted_observation_id {
            return Decision::Stale;
        }
        if matches!(proposal.kind, ActionKind::Click | ActionKind::TypeText | ActionKind::KeyCombo) {
            return Decision::Block(BlockReason::InputInjectionNotEnabled);
        }
        if effective_class(proposal) >= RiskClass::Consequential {
            return Decision::Block(BlockReason::HighRiskRequiresLocalApproval);
        }
        if proposal.kind == ActionKind::Guide
            && proposal.target_id.as_deref().is_none_or(|id| id.trim().is_empty())
        {
            return Decision::Block(BlockReason::MissingTarget);
        }
        Decision::Allow
    }

    /// Same as `evaluate`, plus everything known about the target. It only makes
    /// the answer stricter.
    pub fn evaluate_in_context(
        &mut self,
        proposal: &ActionProposal,
        config: &PolicyConfig,
        context: &risk::Context,
    ) -> Decision {
        let decision = self.evaluate(proposal, config);
        if decision != Decision::Allow {
            return decision;
        }
        let mut context = context.clone();
        context.intent = risk::Intent::from(&proposal.kind);
        context.hint = Some(proposal.risk.clone());
        if !context.in_scope {
            return Decision::Block(BlockReason::OutOfScope);
        }
        if context.process.is_none_or(scope::is_excluded) {
            return Decision::Block(BlockReason::AppExcluded);
        }
        if risk::classify(&context).enabled() {
            Decision::Allow
        } else {
            Decision::Block(BlockReason::ClassNotEnabled)
        }
    }

    pub fn result_for(proposal: &ActionProposal, decision: Decision) -> ActionResult {
        let (status, reason) = match decision {
            Decision::Allow => (ActionStatus::Allowed, "allowed"),
            Decision::Stale => (ActionStatus::Stale, "stale_observation"),
            Decision::Block(reason) => (ActionStatus::Blocked, reason.code()),
        };
        ActionResult { correlation: proposal.correlation.clone(), status, reason: reason.into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ossk_core_types::Correlation;

    const KINDS: [ActionKind; 9] = [
        ActionKind::Observe,
        ActionKind::Guide,
        ActionKind::Click,
        ActionKind::TypeText,
        ActionKind::KeyCombo,
        ActionKind::Delete,
        ActionKind::Send,
        ActionKind::Purchase,
        ActionKind::Install,
    ];
    const RISKS: [RiskClass; 4] = [
        RiskClass::ReadOnly,
        RiskClass::ReversibleWrite,
        RiskClass::Consequential,
        RiskClass::Sensitive,
    ];

    fn proposal(kind: ActionKind, risk: RiskClass, basis: &str, key: &str) -> ActionProposal {
        ActionProposal {
            correlation: Correlation {
                session_id: "s".into(),
                action_id: "a".into(),
                correlation_id: "c".into(),
            },
            kind,
            risk,
            basis_observation_id: basis.into(),
            target_id: Some("search".into()),
            idempotency_key: key.into(),
        }
    }
    fn config(max_steps: u32) -> PolicyConfig {
        PolicyConfig { max_steps, accepted_observation_id: "o".into() }
    }
    fn decide(p: &ActionProposal) -> Decision {
        PolicyEngine::default().evaluate(p, &config(9))
    }

    /// L-17: a false `read_only` hint used to release all four.
    #[test]
    fn false_low_hint_never_releases_a_risky_kind() {
        for kind in [ActionKind::Send, ActionKind::Delete, ActionKind::Install] {
            assert_eq!(
                decide(&proposal(kind, RiskClass::ReadOnly, "o", "1")),
                Decision::Block(BlockReason::HighRiskRequiresLocalApproval)
            );
        }
        assert_eq!(
            decide(&proposal(ActionKind::Purchase, RiskClass::ReadOnly, "o", "1")),
            Decision::Block(BlockReason::PaymentForbidden)
        );
    }

    #[test]
    fn only_low_risk_observe_and_guide_are_allowed_in_every_combination() {
        for kind in KINDS {
            for risk in RISKS {
                let p = proposal(kind.clone(), risk.clone(), "o", "1");
                let expected = matches!(kind, ActionKind::Observe | ActionKind::Guide)
                    && risk < RiskClass::Consequential;
                assert_eq!(decide(&p) == Decision::Allow, expected, "{kind:?} {risk:?}");
            }
        }
    }

    #[test]
    fn hint_raises_and_never_lowers_the_class() {
        for kind in KINDS {
            for risk in RISKS {
                let class = effective_class(&proposal(kind.clone(), risk.clone(), "o", "1"));
                assert!(class >= minimum_class(&kind) && class >= risk);
            }
        }
    }

    #[test]
    fn payment_is_forbidden_even_with_an_exhausted_or_invalid_request() {
        let mut p = proposal(ActionKind::Purchase, RiskClass::Sensitive, "old", "");
        p.correlation.session_id.clear();
        assert_eq!(
            PolicyEngine::default().evaluate(&p, &config(0)),
            Decision::Block(BlockReason::PaymentForbidden)
        );
    }

    #[test]
    fn stale_or_missing_context_is_not_allowed() {
        assert_eq!(
            decide(&proposal(ActionKind::Observe, RiskClass::ReadOnly, "old", "1")),
            Decision::Stale
        );
        let empty = PolicyConfig { max_steps: 9, accepted_observation_id: String::new() };
        assert_eq!(
            PolicyEngine::default()
                .evaluate(&proposal(ActionKind::Observe, RiskClass::ReadOnly, "", "1"), &empty),
            Decision::Block(BlockReason::MissingObservation)
        );
    }

    #[test]
    fn blocked_and_stale_attempts_count_toward_the_limit() {
        let mut e = PolicyEngine::default();
        e.evaluate(&proposal(ActionKind::Send, RiskClass::ReadOnly, "o", "1"), &config(2));
        e.evaluate(&proposal(ActionKind::Observe, RiskClass::ReadOnly, "old", "2"), &config(2));
        assert_eq!(
            e.evaluate(&proposal(ActionKind::Observe, RiskClass::ReadOnly, "o", "3"), &config(2)),
            Decision::Block(BlockReason::StepLimitReached)
        );
    }

    #[test]
    fn repeated_key_is_blocked_even_after_a_refusal() {
        let mut e = PolicyEngine::default();
        e.evaluate(&proposal(ActionKind::Send, RiskClass::ReadOnly, "o", "1"), &config(9));
        assert_eq!(
            e.evaluate(&proposal(ActionKind::Observe, RiskClass::ReadOnly, "o", "1"), &config(9)),
            Decision::Block(BlockReason::DuplicateAction)
        );
    }

    #[test]
    fn guide_needs_a_target() {
        let mut p = proposal(ActionKind::Guide, RiskClass::ReadOnly, "o", "1");
        p.target_id = None;
        assert_eq!(decide(&p), Decision::Block(BlockReason::MissingTarget));
    }

    #[test]
    fn result_keeps_correlation_and_reason() {
        let p = proposal(ActionKind::Send, RiskClass::ReadOnly, "o", "1");
        let r = PolicyEngine::result_for(&p, decide(&p));
        assert_eq!(r.correlation, p.correlation);
        assert_eq!(r.status, ActionStatus::Blocked);
        assert_eq!(r.reason, "high_risk_requires_local_approval");
    }

    #[test]
    fn every_reason_is_in_the_error_schema() {
        let schema = include_str!("../../../schemas/v1/error.schema.json");
        for reason in BlockReason::ALL {
            assert!(schema.contains(&format!("\"{}\"", reason.code())), "{reason:?}");
        }
    }
}
