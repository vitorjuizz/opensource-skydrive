//! Limits of a session (POL-10, S-12) and restrictions of a project (POL-08).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionLimits {
    pub max_steps: u32,
    pub max_duration_ms: u64,
    pub max_images: u32,
    /// Percent of the quota of the plan this session may use.
    pub max_quota_percent: u32,
    /// Times the same action may repeat with no change observed.
    pub max_repeats: u32,
}

impl Default for SessionLimits {
    /// No image and no provider exist at this stage.
    fn default() -> Self {
        Self { max_steps: 200, max_duration_ms: 60 * 60 * 1000, max_images: 0, max_quota_percent: 0, max_repeats: 3 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidRestriction {
    pub line: usize,
}

impl SessionLimits {
    /// Applies `name = value` lines of a project. A value above the current one
    /// has no effect. Any line that is not understood refuses the whole file.
    pub fn restricted_by(self, text: &str) -> Result<Self, InvalidRestriction> {
        let mut limits = self;
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let error = InvalidRestriction { line: index + 1 };
            let (name, value) = line.split_once('=').ok_or(error.clone())?;
            let value: u64 = value.trim().parse().map_err(|_| error.clone())?;
            let small = u32::try_from(value).unwrap_or(u32::MAX);
            match name.trim() {
                "max_steps" => limits.max_steps = limits.max_steps.min(small),
                "max_duration_ms" => limits.max_duration_ms = limits.max_duration_ms.min(value),
                "max_images" => limits.max_images = limits.max_images.min(small),
                "max_quota_percent" => limits.max_quota_percent = limits.max_quota_percent.min(small),
                "max_repeats" => limits.max_repeats = limits.max_repeats.min(small),
                _ => return Err(error),
            }
        }
        Ok(limits)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    Steps,
    Duration,
    Images,
    Quota,
    Repetition,
    /// The clock went back: the duration can no longer be trusted.
    Clock,
}

#[derive(Debug, Clone, Default)]
pub struct Step<'a> {
    pub images: u32,
    pub quota_percent: u32,
    /// What identifies the action, and what the screen showed before it.
    pub action: &'a str,
    pub state: &'a str,
}

/// Counts what a session used. A pause is final for that session.
#[derive(Debug, Clone)]
pub struct LimitTracker {
    limits: SessionLimits,
    started_ms: u64,
    last_ms: u64,
    steps: u32,
    images: u32,
    quota_percent: u32,
    last: Option<(String, String)>,
    repeats: u32,
    paused: Option<Pause>,
}

impl LimitTracker {
    pub fn new(limits: SessionLimits, now_ms: u64) -> Self {
        Self { limits, started_ms: now_ms, last_ms: now_ms, steps: 0, images: 0, quota_percent: 0, last: None, repeats: 0, paused: None }
    }

    pub fn paused(&self) -> Option<Pause> {
        self.paused
    }

    /// Call before each step. `Err` means that the step must not happen.
    pub fn step(&mut self, step: &Step, now_ms: u64) -> Result<(), Pause> {
        if let Some(pause) = self.paused {
            return Err(pause);
        }
        let same = self.last.as_ref().is_some_and(|(action, state)| action == step.action && state == step.state);
        let repeats = if same { self.repeats.saturating_add(1) } else { 1 };
        let images = self.images.saturating_add(step.images);
        let quota = self.quota_percent.saturating_add(step.quota_percent);
        let pause = if now_ms < self.last_ms {
            Some(Pause::Clock)
        } else if now_ms - self.started_ms >= self.limits.max_duration_ms {
            Some(Pause::Duration)
        } else if self.steps >= self.limits.max_steps {
            Some(Pause::Steps)
        } else if images > self.limits.max_images {
            Some(Pause::Images)
        } else if quota > self.limits.max_quota_percent {
            Some(Pause::Quota)
        } else if repeats > self.limits.max_repeats {
            Some(Pause::Repetition)
        } else {
            None
        };
        if let Some(pause) = pause {
            self.paused = Some(pause);
            return Err(pause);
        }
        (self.steps, self.images, self.quota_percent, self.last_ms, self.repeats) = (self.steps + 1, images, quota, now_ms, repeats);
        if !same {
            self.last = Some((step.action.into(), step.state.into()));
        }
        Ok(())
    }
}
