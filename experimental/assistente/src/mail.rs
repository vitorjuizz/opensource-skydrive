//! A second keyboard for pages: the keys go as messages to the window of the page, not
//! to the keyboard of Windows. The person goes on typing in another window.
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

/// Where the engine of Chrome receives input in this window.
pub fn page(root: HWND) -> Option<HWND> {
    unsafe extern "system" fn look(hwnd: HWND, found: LPARAM) -> BOOL {
        let mut class = [0_u16; 64];
        // SAFETY: reads a name into a local value; `found` lives during the call.
        unsafe {
            let size = GetClassNameW(hwnd, &mut class) as usize;
            let page = String::from_utf16_lossy(&class[..size]) == "Chrome_RenderWidgetHostHWND" && IsWindowVisible(hwnd).as_bool();
            if page {
                *(found.0 as *mut HWND) = hwnd;
            }
            (!page).into()
        }
    }
    let mut found = HWND::default();
    // SAFETY: as above.
    let _ = unsafe { EnumChildWindows(Some(root), Some(look), LPARAM(&raw mut found as isize)) };
    (!found.is_invalid()).then_some(found)
}

fn post(page: HWND, message: u32, w: usize, l: isize) -> bool {
    // SAFETY: a message to a window; it fails when the window no longer exists.
    unsafe { PostMessageW(Some(page), message, WPARAM(w), LPARAM(l)) }.is_ok()
}

pub fn click(page: HWND, x: i32, y: i32) -> bool {
    let mut at = POINT { x, y };
    // SAFETY: writes to a local value.
    unsafe {
        let _ = ScreenToClient(page, &raw mut at);
    }
    let place = ((at.y as u16 as isize) << 16) | at.x as u16 as isize;
    let sent = post(page, WM_MOUSEMOVE, 0, place) && post(page, WM_LBUTTONDOWN, 1, place) && post(page, WM_LBUTTONUP, 0, place);
    std::thread::sleep(Duration::from_millis(60));
    sent
}

/// The mouse passes, and what only shows up under it comes up.
pub fn hover(page: HWND, x: i32, y: i32) -> bool {
    let mut at = POINT { x, y };
    // SAFETY: writes to a local value.
    unsafe {
        let _ = ScreenToClient(page, &raw mut at);
    }
    let place = |x: i32| ((at.y as u16 as isize) << 16) | x as u16 as isize;
    post(page, WM_MOUSEMOVE, 0, place(at.x - 2)) && post(page, WM_MOUSEMOVE, 0, place(at.x))
}

pub fn text(page: HWND, text: &str) -> bool {
    text.encode_utf16().all(|unit| post(page, WM_CHAR, unit.into(), 1))
}

/// One key, without ctrl or alt: those are read from the real keyboard.
pub fn key(page: HWND, code: u16) -> bool {
    post(page, WM_KEYDOWN, code.into(), 1) && post(page, WM_KEYUP, code.into(), 0xC000_0001_u32 as i32 as isize)
}
