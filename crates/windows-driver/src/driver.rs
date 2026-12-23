//! The driver. Everything specific to Windows is behind `Backend`, so these rules
//! are tested on any system.
use crate::tree::{self, ConversionReport, PROTECTED_NAME, RawNode};
use ossk_core_types::{Capability, Observation, Rect, WindowRef};
use ossk_driver_api::{DesktopDriver, DriverError, GuideAnnotation, StopResult};
use std::sync::atomic::{AtomicU64, Ordering};

/// Metadata of a window. The title is private data of the user.
#[derive(Clone, PartialEq, Eq)]
pub struct WindowDetails {
    pub window: WindowRef,
    /// In physical pixels of the screen.
    pub bounds: Rect,
    pub dpi: u32,
    pub foreground: bool,
}

/// How complete an observation is. Counts only, never content.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanReport {
    pub conversion: ConversionReport,
    /// A limit of nodes, depth or time was reached: controls may be missing.
    pub truncated: bool,
}

pub(crate) struct Scan {
    pub(crate) root: RawNode,
    pub(crate) truncated: bool,
}

/// The only operations the driver can ask of the system. All of them read.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) trait Backend {
    fn accessibility_available(&self) -> bool;
    fn list_windows(&self) -> Result<Vec<WindowRef>, DriverError>;
    fn window_details(&self, window_id: &str) -> Result<WindowDetails, DriverError>;
    fn scan(&self, window_id: &str) -> Result<Scan, DriverError>;
}

static NEXT_OBSERVATION: AtomicU64 = AtomicU64::new(1);

pub struct WindowsDriver {
    backend: Box<dyn Backend>,
    accessibility: bool,
    stopped: bool,
}

impl WindowsDriver {
    /// Fails with `UnsupportedPlatform` on any system other than Windows.
    #[cfg(windows)]
    pub fn new() -> Result<Self, DriverError> {
        Ok(Self::with_backend(Box::new(
            crate::win32::Win32Backend::new(),
        )))
    }

    /// Fails with `UnsupportedPlatform` on any system other than Windows.
    #[cfg(not(windows))]
    pub fn new() -> Result<Self, DriverError> {
        Err(DriverError::UnsupportedPlatform)
    }

    #[cfg(any(windows, test))]
    fn with_backend(backend: Box<dyn Backend>) -> Self {
        let accessibility = backend.accessibility_available();
        Self {
            backend,
            accessibility,
            stopped: false,
        }
    }

    fn ensure_running(&self) -> Result<(), DriverError> {
        if self.stopped {
            Err(DriverError::Stopped)
        } else {
            Ok(())
        }
    }

    fn ensure_accessibility(&self) -> Result<(), DriverError> {
        self.ensure_running()?;
        if self.accessibility {
            Ok(())
        } else {
            Err(DriverError::CapabilityUnavailable("accessibility_tree"))
        }
    }

    /// Position, scale and state of a window. Works without UI Automation.
    pub fn window_details(&self, window_id: &str) -> Result<WindowDetails, DriverError> {
        self.ensure_running()?;
        self.backend.window_details(window_id)
    }

    /// Same as `observe`, plus how complete the result is.
    pub fn observe_with_report(
        &self,
        window_id: &str,
    ) -> Result<(Observation, ScanReport), DriverError> {
        self.ensure_accessibility()?;
        let before = self.backend.window_details(window_id)?;
        let scan = self.backend.scan(window_id)?;
        // The window may have moved, closed or changed page during the scan.
        let after = self.backend.window_details(window_id)?;
        if before.window != after.window || before.bounds != after.bounds || before.dpi != after.dpi
        {
            return Err(DriverError::CapabilityUnavailable(
                "window_changed_during_scan",
            ));
        }
        let (elements, conversion) = tree::convert(&scan.root);
        let observation = Observation {
            id: format!(
                "win-{:x}-{}",
                std::process::id(),
                NEXT_OBSERVATION.fetch_add(1, Ordering::Relaxed)
            ),
            window: after.window,
            elements,
            capabilities: self.capabilities(),
        };
        Ok((
            observation,
            ScanReport {
                conversion,
                truncated: scan.truncated,
            },
        ))
    }
}

impl DesktopDriver for WindowsDriver {
    fn platform(&self) -> &'static str {
        "windows"
    }

    /// `GuideOverlay` is not here: the driver says where a control is and draws
    /// nothing. `PhysicalTakeoverSignal` is not here either.
    fn capabilities(&self) -> Vec<Capability> {
        let mut capabilities = vec![Capability::WindowEnumeration];
        if self.accessibility {
            capabilities.push(Capability::WindowObservation);
            capabilities.push(Capability::AccessibilityTree);
        }
        capabilities
    }

    fn list_windows(&self) -> Result<Vec<WindowRef>, DriverError> {
        self.ensure_running()?;
        self.backend.list_windows()
    }

    fn observe(&self, window_id: &str) -> Result<Observation, DriverError> {
        self.observe_with_report(window_id)
            .map(|(observation, _)| observation)
    }

    /// Reads the window again and answers only if the target is still the same:
    /// same window and title, identifier, role, name and position. Otherwise it
    /// returns `ElementNotFound`, and the caller has to observe again.
    fn guide(
        &self,
        observation: &Observation,
        target_id: &str,
    ) -> Result<GuideAnnotation, DriverError> {
        self.ensure_accessibility()?;
        let target = observation
            .elements
            .iter()
            .find(|e| e.id == target_id)
            .ok_or(DriverError::ElementNotFound)?;
        let now = self.observe(&observation.window.id)?;
        if now.window != observation.window || !now.elements.contains(target) {
            return Err(DriverError::ElementNotFound);
        }
        let Rect {
            x,
            y,
            width,
            height,
        } = target.bounds;
        let subject = match target.name.as_str() {
            "" => format!("{} sem nome", target.role),
            PROTECTED_NAME => format!("{} protegido: só você preenche", target.role),
            name => format!("{} \"{name}\"", target.role),
        };
        Ok(GuideAnnotation {
            element: target.clone(),
            message: format!(
                "{subject}, em x={x}, y={y}, {width}x{height} px. Nenhuma ação foi feita."
            ),
        })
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
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    struct State {
        accessibility: bool,
        details: RefCell<WindowDetails>,
        root: RefCell<RawNode>,
        move_during_scan: Cell<bool>,
        scans: Cell<u32>,
    }
    struct Fake(Rc<State>);

    impl Backend for Fake {
        fn accessibility_available(&self) -> bool {
            self.0.accessibility
        }
        fn list_windows(&self) -> Result<Vec<WindowRef>, DriverError> {
            Ok(vec![self.0.details.borrow().window.clone()])
        }
        fn window_details(&self, id: &str) -> Result<WindowDetails, DriverError> {
            let details = self.0.details.borrow().clone();
            if details.window.id == id {
                Ok(details)
            } else {
                Err(DriverError::WindowNotFound)
            }
        }
        fn scan(&self, _: &str) -> Result<Scan, DriverError> {
            self.0.scans.set(self.0.scans.get() + 1);
            if self.0.move_during_scan.get() {
                self.0.details.borrow_mut().bounds.x += 10;
            }
            Ok(Scan {
                root: self.0.root.borrow().clone(),
                truncated: true,
            })
        }
    }

    fn button(id: i32, name: &str) -> RawNode {
        RawNode {
            runtime_id: vec![42, id],
            control_type: 50_000,
            name: Some(name.into()),
            bounds: Some([10, 20, 90, 44]),
            is_password: Some(false),
            is_offscreen: Some(false),
            children: vec![],
        }
    }

    fn driver(accessibility: bool) -> (WindowsDriver, Rc<State>) {
        let state = Rc::new(State {
            accessibility,
            details: RefCell::new(WindowDetails {
                window: WindowRef {
                    id: "w1".into(),
                    title: "Janela".into(),
                    process: "fixture.exe".into(),
                },
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 400,
                    height: 300,
                },
                dpi: 96,
                foreground: true,
            }),
            root: RefCell::new(RawNode {
                children: vec![button(1, "Salvar")],
                ..button(0, "")
            }),
            move_during_scan: Cell::new(false),
            scans: Cell::new(0),
        });
        (
            WindowsDriver::with_backend(Box::new(Fake(state.clone()))),
            state,
        )
    }

    #[test]
    fn observes_and_guides() {
        let (d, _) = driver(true);
        assert_eq!(d.list_windows().unwrap().len(), 1);
        let (o, report) = d.observe_with_report("w1").unwrap();
        assert!(report.truncated);
        let g = d.guide(&o, "uia-2a.1").unwrap();
        assert_eq!(
            g.element.bounds,
            Rect {
                x: 10,
                y: 20,
                width: 80,
                height: 24
            }
        );
        assert_eq!(
            g.message,
            "Button \"Salvar\", em x=10, y=20, 80x24 px. Nenhuma ação foi feita."
        );
    }

    #[test]
    fn each_observation_has_its_own_id() {
        let (d, _) = driver(true);
        assert_ne!(d.observe("w1").unwrap().id, d.observe("w1").unwrap().id);
    }

    #[test]
    fn guide_refuses_a_target_that_changed() {
        type Change = fn(&State);
        let changes: [Change; 6] = [
            |s| s.root.borrow_mut().children.clear(),
            |s| s.root.borrow_mut().children[0].name = Some("Excluir".into()),
            |s| s.root.borrow_mut().children[0].bounds = Some([11, 20, 91, 44]),
            |s| s.root.borrow_mut().children[0].runtime_id = vec![42, 9],
            |s| s.root.borrow_mut().children[0].control_type = 50_004,
            |s| s.details.borrow_mut().window.title = "Outra página".into(),
        ];
        for (index, change) in changes.iter().enumerate() {
            let (d, state) = driver(true);
            let o = d.observe("w1").unwrap();
            change(&state);
            assert_eq!(
                d.guide(&o, "uia-2a.1"),
                Err(DriverError::ElementNotFound),
                "{index}"
            );
        }
    }

    #[test]
    fn guide_refuses_an_unknown_target_and_a_closed_window() {
        let (d, state) = driver(true);
        let o = d.observe("w1").unwrap();
        assert_eq!(d.guide(&o, "nope"), Err(DriverError::ElementNotFound));
        state.details.borrow_mut().window.id = "w2".into();
        assert_eq!(d.guide(&o, "uia-2a.1"), Err(DriverError::WindowNotFound));
        assert_eq!(d.observe("w1"), Err(DriverError::WindowNotFound));
    }

    #[test]
    fn window_that_moves_during_the_scan_is_refused() {
        let (d, state) = driver(true);
        state.move_during_scan.set(true);
        assert_eq!(
            d.observe("w1"),
            Err(DriverError::CapabilityUnavailable(
                "window_changed_during_scan"
            ))
        );
    }

    #[test]
    fn missing_accessibility_is_a_safe_error_and_is_not_declared() {
        let (d, state) = driver(false);
        assert_eq!(d.capabilities(), [Capability::WindowEnumeration]);
        assert!(d.list_windows().is_ok() && d.window_details("w1").is_ok());
        let error = Err(DriverError::CapabilityUnavailable("accessibility_tree"));
        assert_eq!(d.observe("w1"), error);
        assert_eq!(state.scans.get(), 0);
    }

    #[test]
    fn only_read_capabilities_are_declared() {
        let (d, _) = driver(true);
        assert_eq!(
            d.capabilities(),
            [
                Capability::WindowEnumeration,
                Capability::WindowObservation,
                Capability::AccessibilityTree
            ]
        );
    }

    #[test]
    fn nothing_is_read_after_stop() {
        let (mut d, state) = driver(true);
        let o = d.observe("w1").unwrap();
        let scans = state.scans.get();
        assert_eq!(d.stop(), StopResult::Stopped);
        assert_eq!(d.stop(), StopResult::AlreadyStopped);
        assert_eq!(d.list_windows(), Err(DriverError::Stopped));
        assert_eq!(d.observe("w1"), Err(DriverError::Stopped));
        assert_eq!(d.guide(&o, "uia-2a.1"), Err(DriverError::Stopped));
        assert!(d.window_details("w1").is_err());
        assert_eq!(state.scans.get(), scans);
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_fail_explicitly() {
        assert_eq!(
            WindowsDriver::new().err(),
            Some(DriverError::UnsupportedPlatform)
        );
    }
}
