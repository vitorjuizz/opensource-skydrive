#![windows_subsystem = "windows"]
//! The windows of the assistant. This thread only draws and listens to the person;
//! reading, thinking and acting happen on another one, so Stop always answers.

#[cfg(not(windows))]
fn main() {
    eprintln!("Este programa funciona só no Windows.");
}

#[cfg(windows)]
fn main() {
    // Chrome starts this program to talk with the extension.
    if std::env::args().nth(1).is_some_and(|first| first == assistente::bridge::ORIGIN) {
        return assistente::bridge::relay();
    }
    app::run();
}

#[cfg(windows)]
mod app;
