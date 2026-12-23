//! Temporary: measures what works behind the person, on a real Windows.
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() {
    use assistente::{desk, places::Window, quiet::Quiet};
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    unsafe { let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    println!("monitors {:?}", desk::monitors());
    println!("profiles {:?}", desk::profiles());
    let chrome = desk::chrome().expect("chrome");
    let page = format!("file:///{}", std::env::current_dir().unwrap().join("testes/leitura.html").to_string_lossy().replace('\\', "/"));
    let open = |profile: &str, page: &str| Command::new(&chrome).args([&format!("--profile-directory={profile}"), "--no-first-run", "--no-default-browser-check", page]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let find = |test: &dyn Fn(&Window) -> bool, seconds: u64| -> Option<Window> {
        let end = Instant::now() + Duration::from_secs(seconds);
        loop {
            if let Some(w) = desk::windows().into_iter().find(|w| test(w)) { return Some(w); }
            if Instant::now() > end { return None; }
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    open("Default", &page);
    let reading = find(&|w| w.title.contains("OSSK Leitura"), 40).expect("page");
    wait(4000);
    println!("identity {:?}", desk::identity(HWND(reading.handle as *mut _)));
    // The stand-in of WhatsApp: a window with a field, where a person types without stopping.
    let zap = Command::new("powershell").args(["-NoProfile", "-STA", "-Command", r"Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.Text='Conversa'; $f.WindowState='Maximized'; $t=New-Object Windows.Forms.TextBox; $t.Multiline=$true; $t.Dock='Fill'; $f.Controls.Add($t); $t.Add_TextChanged({[IO.File]::WriteAllText('conversa.txt',$t.Text)}); $f.Add_Shown({$f.Activate();$t.Focus()}); [void]$f.ShowDialog()"]).spawn().unwrap();
    let talk = find(&|w| w.title == "Conversa", 30).expect("form");
    unsafe {
        let (mut r, _) = (Default::default(), ());
        let _ = GetWindowRect(HWND(talk.handle as *mut _), &raw mut r);
        let _ = SetCursorPos((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let click = |f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
        SendInput(&[click(MOUSEEVENTF_LEFTDOWN), click(MOUSEEVENTF_LEFTUP)], size_of::<INPUT>() as i32);
    }
    wait(800);
    println!("front is the conversation: {}", desk::front() == talk.handle);
    let (typing, sent, lost) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let cursor = || { let mut p = POINT::default(); let _ = unsafe { GetCursorPos(&raw mut p) }; (p.x, p.y) };
    let home = cursor();
    {
        let (typing, sent, lost, mine) = (typing.clone(), sent.clone(), lost.clone(), talk.handle);
        std::thread::spawn(move || {
            while typing.load(Ordering::Relaxed) {
                let n = sent.load(Ordering::Relaxed);
                let key = if n % 7 == 6 { b' ' } else { b'A' + (n % 26) as u8 };
                let k = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(key.into()), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
                unsafe { SendInput(&[k(false), k(true)], size_of::<INPUT>() as i32) };
                sent.store(n + 1, Ordering::Relaxed);
                if desk::front() != mine { lost.fetch_add(1, Ordering::Relaxed); }
                std::thread::sleep(Duration::from_millis(35));
            }
        });
    }
    let expected = |n: usize| (0..n).map(|n| if n % 7 == 6 { ' ' } else { (b'a' + (n % 26) as u8) as char }).collect::<String>();
    let check = |name: &str| {
        std::thread::sleep(Duration::from_millis(400));
        let written = std::fs::read_to_string("conversa.txt").unwrap_or_default().to_lowercase();
        let n = written.chars().count();
        println!("  [{name}] typed {} got {} same sequence {} lost focus {} cursor still {} front {:?}", sent.load(Ordering::Relaxed), n, written == expected(n), lost.swap(0, Ordering::Relaxed), cursor() == home, desk::windows().iter().find(|w| w.handle == desk::front()).map(|w| w.title.clone()));
    };
    let title = |handle: isize| desk::windows().into_iter().find(|w| w.handle == handle).map(|w| w.title).unwrap_or_default();
    let quiet = Quiet::new().unwrap();
    let driver = windows_driver::WindowsDriver::new().unwrap();
    use ossk_driver_api::DesktopDriver;
    let act = |window: &Window, label: &str| {
        let h = HWND(window.handle as *mut _);
        let started = Instant::now();
        let seen = driver.list_windows().unwrap().into_iter().find(|w| w.id.starts_with(&format!("hwnd-{:x}-", window.handle)));
        let Some(seen) = seen else { println!("{label}: the driver does not see it"); return };
        let observation = driver.observe(&seen.id);
        println!("{label}: observe {:?} {:?}", observation.as_ref().map(|o| o.elements.len()).map_err(|e| format!("{e:?}")), started.elapsed());
        let Ok(observation) = observation else { return };
        for (role, name) in [("Button", "Marcar"), ("Edit", "Busca"), ("Hyperlink", "Ir ao fim")] {
            let Some(e) = observation.elements.iter().find(|e| e.role == role && e.name == name) else { println!("  no {name}"); continue };
            let started = Instant::now();
            let result = quiet.find(h, &e.id).and_then(|live| { let found = started.elapsed(); let r = if role == "Edit" { quiet.write(&live, "bolo de fubá").map(|()| "escrever") } else { quiet.press(&live) }; r.map(|r| (r, found)) });
            let done = started.elapsed();
            std::thread::sleep(Duration::from_millis(500));
            println!("  {name}: {result:?} in {done:?}, title now [{}]", title(window.handle));
        }
        for (i, s) in quiet.scrollers(h).unwrap_or_default().iter().enumerate() {
            println!("  scroller {i} {:?} at {:?} hidden {:?}", s.bounds, s.position(), s.hidden());
            let started = Instant::now();
            for step in 0..30 { let _ = s.go(10.0 + f64::from(step) * 0.05); }
            let took = started.elapsed();
            std::thread::sleep(Duration::from_millis(500));
            println!("  30 steps in {took:?}, at {:?}, title [{}]", s.position(), title(window.handle));
            let started = Instant::now();
            let lines = quiet.lines(h, &s.bounds);
            println!("  lines in {:?}: {:?}", started.elapsed(), lines.map(|l| (l.len(), l.into_iter().take(4).collect::<Vec<_>>())));
        }
        check(label);
    };
    let now = |handle: isize| desk::windows().into_iter().find(|w| w.handle == handle).unwrap();
    println!("state {:?}", now(reading.handle));
    act(&now(reading.handle), "covered");
    desk::minimize(&reading); wait(700);
    println!("state {:?}", now(reading.handle));
    println!("minimized scrollers {:?}", quiet.scrollers(HWND(reading.handle as *mut _)).map(|l| l.len()));
    act(&now(reading.handle), "minimized");
    desk::uncover(&reading); wait(700);
    println!("state {:?}", now(reading.handle));
    check("uncover");
    act(&now(reading.handle), "after uncover");
    // Wheel message, without the mouse.
    let b = now(reading.handle).bounds;
    let before = title(reading.handle);
    unsafe { let _ = PostMessageW(Some(HWND(reading.handle as *mut _)), WM_MOUSEWHEEL, windows::Win32::Foundation::WPARAM(((-240i32) as u32 as usize) << 16), windows::Win32::Foundation::LPARAM((((b.y + 400) << 16) | (b.x + 300)) as isize)); }
    wait(900);
    println!("wheel message: [{before}] -> [{}]", title(reading.handle));
    check("wheel");
    // A profile that is closed, while the person types.
    let started = Instant::now();
    open("Profile 1", "about:blank");
    let other = find(&|w| w.process == "chrome.exe" && w.handle != reading.handle && w.title != "Conversa", 30);
    println!("closed profile open in {:?}: {other:?}", started.elapsed());
    wait(2500); check("open closed profile");
    if let Some(o) = &other { println!("identity {:?} title [{}]", desk::identity(HWND(o.handle as *mut _)), title(o.handle)); }
    let started = Instant::now();
    open("Default", "https://example.com/");
    wait(3500); println!("new tab in an open profile, title [{}] {:?}", title(reading.handle), started.elapsed()); check("new tab in open profile");
    // Opening an app through explorer.
    let _ = Command::new("explorer.exe").arg(r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App").spawn();
    let _ = Command::new("explorer.exe").arg("notepad.exe").spawn();
    wait(4000); check("open an app by explorer");
    println!("open: {:#?}", desk::windows().iter().map(|w| format!("{} [{}] m{} min={} cov={} {:?}", w.process, w.title, w.monitor, w.minimized, w.covered, w.profile)).collect::<Vec<_>>());
    if let Some(m) = desk::monitors().last() {
        for w in [now(reading.handle)] { println!("move {:?} -> {:?}", desk::move_to(&w, m), now(w.handle)); }
        check("move");
        unsafe { let _ = ShowWindow(HWND(reading.handle as *mut _), SW_SHOWMAXIMIZED); } wait(900); check("maximize by us (control: should lose)");
        println!("move maximized {:?} -> {:?}", desk::move_to(&now(reading.handle), m), now(reading.handle)); check("move maximized");
    }
    typing.store(false, Ordering::Relaxed);
    let mut zap = zap; let _ = zap.kill();
    let _ = Command::new("taskkill").args(["/F", "/IM", "chrome.exe"]).stdout(Stdio::null()).status();
}
