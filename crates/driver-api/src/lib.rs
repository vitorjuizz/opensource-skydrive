//! Driver boundary. Foundation intentionally exposes no input-injection trait.
use ossk_core_types::{AccessibleElement, Capability, Observation, WindowRef};

pub trait DesktopDriver {
    fn platform(&self) -> &'static str;
    fn capabilities(&self) -> Vec<Capability>;
    fn list_windows(&self) -> Result<Vec<WindowRef>, DriverError>;
    fn observe(&self, window_id: &str) -> Result<Observation, DriverError>;
    fn guide(&self, observation: &Observation, target_id: &str) -> Result<GuideAnnotation, DriverError>;
    /// Final: after it, every other operation returns `DriverError::Stopped`.
    fn stop(&mut self) -> StopResult;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideAnnotation { pub element: AccessibleElement, pub message: String }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopResult { Stopped, AlreadyStopped }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriverError { UnsupportedPlatform, Stopped, WindowNotFound, ElementNotFound, CapabilityUnavailable(&'static str) }
