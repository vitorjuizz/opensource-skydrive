//! Offline deterministic Windows-shaped driver for tests and demos.
use ossk_core_types::{AccessibleElement, Capability, Observation, Rect, WindowRef};
use ossk_driver_api::{DesktopDriver, DriverError, GuideAnnotation, StopResult};

pub struct FakeWindowsDriver { stopped: bool }
impl Default for FakeWindowsDriver { fn default() -> Self { Self { stopped: false } } }
impl FakeWindowsDriver {
    fn window() -> WindowRef { WindowRef { id: "win-1".into(), title: "Fixture Browser".into(), process: "fixture.exe".into() } }
    fn element() -> AccessibleElement { AccessibleElement { id: "search".into(), role: "Edit".into(), name: "Search".into(), bounds: Rect { x: 40, y: 20, width: 360, height: 32 } } }
}
impl DesktopDriver for FakeWindowsDriver {
    fn platform(&self) -> &'static str { "windows-simulator" }
    fn capabilities(&self) -> Vec<Capability> { vec![Capability::WindowEnumeration, Capability::WindowObservation, Capability::AccessibilityTree, Capability::GuideOverlay, Capability::PhysicalTakeoverSignal] }
    fn list_windows(&self) -> Result<Vec<WindowRef>, DriverError> { Ok(vec![Self::window()]) }
    fn observe(&self, id: &str) -> Result<Observation, DriverError> { if id != "win-1" { return Err(DriverError::WindowNotFound); } Ok(Observation { id: "obs-1".into(), window: Self::window(), elements: vec![Self::element()], capabilities: self.capabilities() }) }
    fn guide(&self, observation: &Observation, target_id: &str) -> Result<GuideAnnotation, DriverError> { observation.elements.iter().find(|e| e.id == target_id).cloned().map(|element| GuideAnnotation { element, message: "Target identified; no input was injected.".into() }).ok_or(DriverError::ElementNotFound) }
    fn stop(&mut self) -> StopResult { if self.stopped { StopResult::AlreadyStopped } else { self.stopped=true; StopResult::Stopped } }
}
#[cfg(test)] mod tests { use super::*; #[test] fn guide_is_non_mutating() { let d=FakeWindowsDriver::default(); let o=d.observe("win-1").unwrap(); assert_eq!(d.guide(&o,"search").unwrap().element.name,"Search"); assert!(!d.capabilities().contains(&Capability::InputInjection)); } }
