//! Everything that is open, on every monitor: windows in front, covered or minimized,
//! and the profiles of Chrome. Looks only when asked, and only at names and places.
use crate::places::{Monitor, Profile, Window};
use ossk_core_types::Rect;
use std::path::PathBuf;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, PROPERTYKEY, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW, MonitorFromWindow};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PWSTR};

pub fn hwnd(window: &Window) -> HWND {
    HWND(window.handle as *mut _)
}

fn rect(area: &RECT) -> Rect {
    Rect { x: area.left, y: area.top, width: (area.right - area.left).max(0) as u32, height: (area.bottom - area.top).max(0) as u32 }
}

pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        // SAFETY: the vector below is alive during the call, on this thread.
        unsafe { &mut *(list.0 as *mut Vec<HMONITOR>) }.push(monitor);
        true.into()
    }
    let mut handles: Vec<HMONITOR> = Vec::new();
    // SAFETY: see `collect`; the second call writes to a local value of the given size.
    let mut found: Vec<Monitor> = unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&raw mut handles as isize));
        handles
            .into_iter()
            .filter_map(|handle| {
                let mut info = MONITORINFOEXW { monitorInfo: MONITORINFO { cbSize: size_of::<MONITORINFOEXW>() as u32, ..Default::default() }, ..Default::default() };
                GetMonitorInfoW(handle, (&raw mut info).cast()).as_bool().then(|| {
                    let device = String::from_utf16_lossy(&info.szDevice);
                    Monitor {
                        handle: handle.0 as isize,
                        number: device.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0),
                        primary: info.monitorInfo.dwFlags & 1 != 0,
                        whole: rect(&info.monitorInfo.rcMonitor),
                        work: rect(&info.monitorInfo.rcWork),
                    }
                })
            })
            .collect()
    };
    found.sort_by_key(|monitor| monitor.number);
    for (index, monitor) in found.iter_mut().enumerate() {
        monitor.number = index + 1;
    }
    found
}

/// Windows of programs, the one on top first. Minimized ones are here too.
pub fn windows() -> Vec<Window> {
    unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> BOOL {
        // SAFETY: as above.
        unsafe { &mut *(list.0 as *mut Vec<HWND>) }.push(hwnd);
        true.into()
    }
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: see `collect`.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut handles as isize)) };
    let monitors = monitors();
    let mut found: Vec<Window> = handles.into_iter().filter_map(|hwnd| describe(hwnd, &monitors)).collect();
    for index in 0..found.len() {
        let (above, rest) = found.split_at_mut(index);
        rest[0].covered = !rest[0].minimized && crate::places::covered(&rest[0].bounds, above.iter().filter(|w| !w.minimized).map(|w| &w.bounds));
    }
    found
}

fn describe(hwnd: HWND, monitors: &[Monitor]) -> Option<Window> {
    let (mut title, mut class, mut cloaked, mut pid, mut area) = ([0_u16; 512], [0_u16; 100], 0_u32, 0_u32, RECT::default());
    // SAFETY: reads the state of a window into local values of the given sizes.
    unsafe {
        let style = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32);
        if !IsWindowVisible(hwnd).as_bool() || style.contains(WS_EX_TOOLWINDOW) || style.contains(WS_EX_NOACTIVATE) {
            return None;
        }
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
        if cloaked != 0 || pid == std::process::id() {
            return None;
        }
        let length = GetWindowTextW(hwnd, &mut title) as usize;
        if length == 0 {
            return None;
        }
        let title = windows_driver::tree::clean_name(&String::from_utf16_lossy(&title[..length]));
        let size = GetClassNameW(hwnd, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..size]);
        if class == "Progman" || class == "WorkerW" {
            return None;
        }
        // The frame that is seen, without the shadow.
        if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut area).cast(), size_of::<RECT>() as u32).is_err() {
            GetWindowRect(hwnd, &raw mut area).ok()?;
        }
        let minimized = IsIconic(hwnd).as_bool();
        let near = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST).0 as isize;
        let process = program(pid);
        let profile = if process == "chrome.exe" { profile_of(hwnd) } else { None };
        Some(Window {
            handle: hwnd.0 as isize,
            title,
            process,
            monitor: monitors.iter().find(|m| m.handle == near).map_or(1, |m| m.number),
            minimized,
            maximized: IsZoomed(hwnd).as_bool(),
            covered: false,
            bounds: rect(&area),
            profile,
        })
    }
}

/// File of the program that has this window.
pub fn owner(window: HWND) -> Option<String> {
    let mut pid = 0;
    // SAFETY: only reads who has the window.
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) };
    Some(program(pid)).filter(|name| pid != 0 && !name.is_empty())
}

fn program(pid: u32) -> String {
    let mut path = [0_u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: only the right to query; the handle is closed here.
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &raw mut length);
        let _ = CloseHandle(process);
        if named.is_err() {
            return String::new();
        }
    }
    String::from_utf16_lossy(&path[..length as usize]).rsplit('\\').next().unwrap_or_default().to_lowercase()
}

fn property(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: the value and the text belong to us and are freed once.
    unsafe {
        let mut value = store.GetValue(key).ok()?;
        let text = PropVariantToStringAlloc(&raw const value).ok();
        let _ = PropVariantClear(&raw mut value);
        let text = text?;
        let result = text.to_string().ok();
        CoTaskMemFree(Some(text.0.cast()));
        result.filter(|text| !text.is_empty())
    }
}

/// What Chrome tells Windows about this window, to group it in the task bar.
pub fn identity(hwnd: HWND) -> (Option<String>, Option<String>) {
    // SAFETY: opens the public properties of a window for reading.
    let Ok(store) = (unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd) }) else { return (None, None) };
    (property(&store, &PKEY_AppUserModel_ID), property(&store, &PKEY_AppUserModel_RelaunchCommand))
}

fn profile_of(hwnd: HWND) -> Option<String> {
    let (id, command) = identity(hwnd);
    crate::places::profile_folder(id.as_deref(), command.as_deref())
}

fn chrome_data() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Google").join("Chrome").join("User Data"))
}

/// Names and folders of the profiles, from the list that Chrome keeps.
pub fn profiles() -> Vec<Profile> {
    chrome_data().and_then(|folder| std::fs::read_to_string(folder.join("Local State")).ok()).map(|text| crate::places::profiles(&text)).unwrap_or_default()
}

pub fn chrome() -> Option<PathBuf> {
    ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|folder| PathBuf::from(folder).join("Google").join("Chrome").join("Application").join("chrome.exe"))
        .find(|path| path.is_file())
}

pub fn front() -> isize {
    // SAFETY: only reads.
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Gives the keyboard to a window. Only when the person asked to see it.
pub fn bring(window: &Window) -> Result<(), String> {
    let target = hwnd(window);
    // SAFETY: asks Windows to show a window and reads which one is in front.
    unsafe {
        if IsIconic(target).as_bool() {
            let _ = ShowWindowAsync(target, SW_RESTORE);
            for _ in 0..25 {
                if !IsIconic(target).as_bool() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        for _ in 0..4 {
            crate::hands::nudge();
            let _ = SetForegroundWindow(target);
            for _ in 0..8 {
                std::thread::sleep(Duration::from_millis(10));
                if front() == window.handle {
                    // Another program may still take the front back.
                    std::thread::sleep(Duration::from_millis(50));
                    if front() == window.handle {
                        return Ok(());
                    }
                }
            }
        }
        // At least visible, above the others.
        let _ = SetWindowPos(target, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    Err("o Windows não deixou trazer a janela; ela está piscando na barra de tarefas".into())
}

/// Shows a minimized window without giving it the keyboard, behind the one in use.
pub fn uncover(window: &Window) {
    let target = hwnd(window);
    // SAFETY: changes how a window is shown, without activating it.
    unsafe {
        let front = GetForegroundWindow();
        let _ = ShowWindowAsync(target, SW_SHOWNOACTIVATE);
        for _ in 0..60 {
            if !IsIconic(target).as_bool() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = SetWindowPos(target, Some(front), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}

/// Chrome sleeps in a window that was never seen, and does not tell its controls.
/// Behind the others, where nobody sees, it opens again and wakes.
pub fn wake(window: &Window) {
    minimize(window);
    std::thread::sleep(Duration::from_millis(120));
    uncover(window);
}

/// The same as its own button: the program may still ask about what was not saved.
pub fn close(window: &Window) -> Result<(), String> {
    let target = hwnd(window);
    // SAFETY: a message to a window; it fails when the window no longer exists.
    unsafe { PostMessageW(Some(target), WM_CLOSE, WPARAM(0), LPARAM(0)) }.map_err(|_| "a janela não aceitou")?;
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(60));
        // SAFETY: only reads whether it is still there, and seen.
        if unsafe { !IsWindow(Some(target)).as_bool() || !IsWindowVisible(target).as_bool() } {
            return Ok(());
        }
    }
    Err("ela continua aberta; veja se está perguntando se quer salvar".into())
}

pub fn minimize(window: &Window) {
    // SAFETY: as above.
    let _ = unsafe { ShowWindowAsync(hwnd(window), SW_SHOWMINNOACTIVE) };
}

/// Back to how it was, without giving the keyboard to the window.
pub fn restore(before: &Window) -> Result<(), String> {
    let target = hwnd(before);
    // SAFETY: changes the place of a window that exists; it fails when it does not.
    unsafe {
        if before.minimized {
            let _ = ShowWindowAsync(target, SW_SHOWMINNOACTIVE);
            return Ok(());
        }
        let _ = ShowWindow(target, SW_SHOWNOACTIVATE);
        std::thread::sleep(Duration::from_millis(250));
        let r = &before.bounds;
        SetWindowPos(target, None, r.x, r.y, r.width as i32, r.height as i32, SWP_NOZORDER | SWP_NOACTIVATE).map_err(|_| "a janela fechou")?;
        if before.maximized {
            let _ = ShowWindowAsync(target, SW_MAXIMIZE);
        }
    }
    Ok(())
}

/// Changes the size without giving the keyboard to the window.
pub fn resize(window: &Window, size: crate::local::Size) -> Result<(), String> {
    use crate::local::Size;
    let target = hwnd(window);
    let work = monitors().into_iter().find(|m| m.number == window.monitor).map(|m| m.work).ok_or("não achei a tela dessa janela")?;
    // SAFETY: changes the place of a window that exists; it fails when it does not.
    unsafe {
        if size == Size::Full {
            let _ = ShowWindowAsync(target, SW_MAXIMIZE);
            return Ok(());
        }
        let _ = ShowWindowAsync(target, SW_SHOWNOACTIVATE);
        if size == Size::Normal {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(300));
        let half = work.width as i32 / 2;
        let x = if size == Size::Left { work.x } else { work.x + half };
        SetWindowPos(target, Some(HWND_TOP), x, work.y, half, work.height as i32, SWP_NOACTIVATE).map_err(|_| "o programa não deixou mudar o tamanho".into())
    }
}

/// Moves without giving the keyboard to the window. A maximized one stays maximized.
pub fn move_to(window: &Window, target: &Monitor) -> Result<(), String> {
    let monitors = monitors();
    let from = monitors.iter().find(|m| m.number == window.monitor).unwrap_or(target);
    let target_window = hwnd(window);
    let before = front();
    // SAFETY: changes the place of a window, without activating it.
    unsafe {
        if window.minimized || window.maximized {
            let _ = ShowWindow(target_window, SW_SHOWNOACTIVATE);
            std::thread::sleep(Duration::from_millis(300));
        }
        let mut area = RECT::default();
        GetWindowRect(target_window, &raw mut area).map_err(|_| "a janela fechou")?;
        let place = crate::places::moved(&rect(&area), &from.work, &target.work);
        SetWindowPos(target_window, None, place.x, place.y, place.width as i32, place.height as i32, SWP_NOZORDER | SWP_NOACTIVATE).map_err(|_| "o programa não deixou mover a janela")?;
        if window.maximized {
            let _ = PostMessageW(Some(target_window), WM_SYSCOMMAND, windows::Win32::Foundation::WPARAM(SC_MAXIMIZE as usize), LPARAM(0));
            std::thread::sleep(Duration::from_millis(300));
            if front() != before {
                let _ = SetForegroundWindow(HWND(before as *mut _));
            }
        }
        if MonitorFromWindow(target_window, MONITOR_DEFAULTTONEAREST).0 as isize == target.handle { Ok(()) } else { Err("a janela não ficou na outra tela".into()) }
    }
}
