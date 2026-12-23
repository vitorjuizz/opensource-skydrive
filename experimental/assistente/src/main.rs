#![windows_subsystem = "windows"]
//! The windows of the assistant. This thread only draws and listens to the person;
//! reading, thinking and acting happen on another one, so Stop always answers.

#[cfg(not(windows))]
fn main() {
    eprintln!("Este programa funciona só no Windows.");
}

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(windows)]
mod app;
