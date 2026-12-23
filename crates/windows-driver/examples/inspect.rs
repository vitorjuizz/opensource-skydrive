//! Lists windows, reads one and says where a control is. Never acts on them.
//!
//! The text of the window is printed in this terminal because the person asked
//! for it. Nothing is saved or sent.
use ossk_driver_api::{DesktopDriver, DriverError};
use std::process::ExitCode;
use windows_driver::WindowsDriver;

const USAGE: &str =
    "usage: inspect <doctor | list | details WINDOW | observe WINDOW | guide WINDOW TARGET>";

fn run(args: &[&str]) -> Result<(), DriverError> {
    let driver = WindowsDriver::new()?;
    match args {
        ["doctor"] => println!("{}: {:?}", driver.platform(), driver.capabilities()),
        ["list"] => {
            for window in driver.list_windows()? {
                println!("{}  {}  \"{}\"", window.id, window.process, window.title);
            }
        }
        ["details", id] => {
            let d = driver.window_details(id)?;
            println!("\"{}\" ({})", d.window.title, d.window.process);
            println!(
                "{:?}, {} dpi, foreground: {}",
                d.bounds, d.dpi, d.foreground
            );
        }
        ["observe", id] => {
            let (observation, report) = driver.observe_with_report(id)?;
            for e in &observation.elements {
                println!("{}  {}  \"{}\"  {:?}", e.id, e.role, e.name, e.bounds);
            }
            println!("{} controls, {report:?}", observation.elements.len());
        }
        ["guide", id, target] => {
            println!("{}", driver.guide(&driver.observe(id)?, target)?.message);
        }
        _ => println!("{USAGE}"),
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:?}");
            ExitCode::from(2)
        }
    }
}
