//! Offline deterministic Windows-shaped driver for tests and demos.
use ossk_core_types::{AccessibleElement, Capability, Observation, Rect, WindowRef};
use ossk_driver_api::{DesktopDriver, DriverError, GuideAnnotation, StopResult};

#[derive(Default)]
pub struct FakeWindowsDriver {
    stopped: bool,
}

impl FakeWindowsDriver {
    fn window() -> WindowRef {
        WindowRef {
            id: "win-1".into(),
            title: "Fixture Browser".into(),
            process: "fixture.exe".into(),
        }
    }
    fn element() -> AccessibleElement {
        AccessibleElement {
            id: "search".into(),
            role: "Edit".into(),
            name: "Search".into(),
            bounds: Rect { x: 40, y: 20, width: 360, height: 32 },
        }
    }
    fn ensure_running(&self) -> Result<(), DriverError> {
        if self.stopped { Err(DriverError::Stopped) } else { Ok(()) }
    }
}

impl DesktopDriver for FakeWindowsDriver {
    fn platform(&self) -> &'static str {
        "windows-simulator"
    }
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            Capability::WindowEnumeration,
            Capability::WindowObservation,
            Capability::AccessibilityTree,
            Capability::GuideOverlay,
            Capability::PhysicalTakeoverSignal,
        ]
    }
    fn list_windows(&self) -> Result<Vec<WindowRef>, DriverError> {
        self.ensure_running()?;
        Ok(vec![Self::window()])
    }
    fn observe(&self, id: &str) -> Result<Observation, DriverError> {
        self.ensure_running()?;
        if id != "win-1" {
            return Err(DriverError::WindowNotFound);
        }
        Ok(Observation {
            id: "obs-1".into(),
            window: Self::window(),
            elements: vec![Self::element()],
            capabilities: self.capabilities(),
        })
    }
    fn guide(
        &self,
        observation: &Observation,
        target_id: &str,
    ) -> Result<GuideAnnotation, DriverError> {
        self.ensure_running()?;
        let element = observation
            .elements
            .iter()
            .find(|e| e.id == target_id)
            .cloned()
            .ok_or(DriverError::ElementNotFound)?;
        Ok(GuideAnnotation { element, message: "Target identified; no input was injected.".into() })
    }
    fn stop(&mut self) -> StopResult {
        if std::mem::replace(&mut self.stopped, true) {
            StopResult::AlreadyStopped
        } else {
            StopResult::Stopped
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_is_non_mutating() {
        let d = FakeWindowsDriver::default();
        let o = d.observe("win-1").unwrap();
        assert_eq!(d.guide(&o, "search").unwrap().element.name, "Search");
        assert_eq!(d.observe("win-1").unwrap(), o);
        assert!(!d.capabilities().contains(&Capability::InputInjection));
    }

    #[test]
    fn nothing_works_after_stop() {
        let mut d = FakeWindowsDriver::default();
        let o = d.observe("win-1").unwrap();
        assert_eq!(d.stop(), StopResult::Stopped);
        assert_eq!(d.stop(), StopResult::AlreadyStopped);
        assert_eq!(d.list_windows(), Err(DriverError::Stopped));
        assert_eq!(d.observe("win-1"), Err(DriverError::Stopped));
        assert_eq!(d.guide(&o, "search"), Err(DriverError::Stopped));
    }
}
