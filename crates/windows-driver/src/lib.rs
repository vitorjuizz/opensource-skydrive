//! Read-only, guide-only Windows driver.
//!
//! It lists windows, reads the UI Automation tree of one window and says where a
//! control is. It has no way to click, type, scroll, change focus, use the
//! clipboard or open a connection. See `docs/WINDOWS-DRIVER.md`.
//!
//! Names of controls and window titles are private data of the user. This crate
//! never logs or stores them; it only returns them to the caller.

mod driver;
pub mod tree;
#[cfg(windows)]
mod win32;

pub use driver::{ScanReport, WindowDetails, WindowsDriver};
