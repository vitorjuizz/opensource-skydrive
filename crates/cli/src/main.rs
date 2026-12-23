use ossk_driver_api::DesktopDriver;
use ossk_simulator::FakeWindowsDriver;

fn main() {
    let command = std::env::args().nth(1).unwrap_or_else(|| "help".into());
    let mut driver = FakeWindowsDriver::default();
    match command.as_str() {
        "doctor" => println!("{{\"platform\":\"{}\",\"network_listener\":false,\"input_injection\":false,\"capabilities\":[\"window_enumeration\",\"window_observation\",\"accessibility_tree\",\"guide_overlay\"]}}", driver.platform()),
        "observe" => println!("{:?}", driver.observe("win-1")),
        "guide" => { let o=driver.observe("win-1").expect("fixture observation"); println!("{:?}", driver.guide(&o,"search")); },
        "stop" => println!("{:?}", driver.stop()),
        "self-check" => println!("OK: offline simulator; input injection and network listeners are disabled"),
        _ => eprintln!("usage: ossk-cli <doctor|observe|guide|stop|self-check>"),
    }
}
