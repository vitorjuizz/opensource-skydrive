//! What was done, with the hour and a small picture of the window, for seven days. It
//! stays in the folder of this program.
use crate::places::Window;
use std::path::Path;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

const DAYS: u64 = 7;

pub fn clean(folder: &Path) {
    for entry in std::fs::read_dir(folder.join("historico")).into_iter().flatten().flatten() {
        let old = entry.metadata().and_then(|data| data.modified()).ok().and_then(|time| time.elapsed().ok()).is_some_and(|age| age > Duration::from_secs(DAYS * 86_400));
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Of a bank, of passwords or of the government: no picture.
pub fn private(window: HWND) -> bool {
    let mut title = [0_u16; 300];
    // SAFETY: writes to a local value.
    let size = unsafe { GetWindowTextW(window, &mut title) }.max(0) as usize;
    let process = crate::desk::windows().into_iter().find(|w| w.handle == window.0 as isize).map(|w| w.process).unwrap_or_default();
    crate::guard::sensitive(&ossk_core_types::WindowRef { id: String::new(), title: String::from_utf16_lossy(&title[..size]), process })
}

pub fn keep(folder: &Path, asked: &str, did: &[String], said: &str, seen: Option<&Window>) {
    if did.is_empty() && said.is_empty() {
        return;
    }
    let place = folder.join("historico");
    if std::fs::create_dir_all(&place).is_err() {
        return;
    }
    // SAFETY: only reads the clock.
    let now = unsafe { GetLocalTime() };
    let day = format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay);
    let hour = format!("{:02}h{:02}m{:02}", now.wHour, now.wMinute, now.wSecond);
    let secret = |text: &str| if crate::guard::secret(text) { "[possível segredo ocultado]".into() } else { crate::local::masked(text).replace(['\r', '\n'], " ") };
    let mut text = format!("{hour}  {}\r\n", secret(asked));
    did.iter().for_each(|step| text.push_str(&format!("    {}\r\n", secret(step))));
    if !said.is_empty() {
        text.push_str(&format!("    resposta: {}\r\n", secret(said)));
    }
    if let Some(window) = seen.filter(|w| !did.is_empty() && !w.minimized && !private(HWND(w.handle as *mut _))) {
        let name = format!("{day} {hour}.jpg");
        if crate::sight::take(HWND(window.handle as *mut _), &place.join(&name)).is_some() {
            text.push_str(&format!("    imagem: {name}\r\n"));
        }
    }
    let file = place.join(format!("{day}.txt"));
    let old = std::fs::read_to_string(&file).unwrap_or("\u{feff}".into());
    let _ = std::fs::write(file, format!("{old}{text}\r\n"));
}
