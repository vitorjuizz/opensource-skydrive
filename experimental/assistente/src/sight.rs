//! A picture of one window, for what has no name: small drawings, arrows, colors.
use crate::agent::Picture;
use std::path::Path;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, HPALETTE, ReleaseDC, SelectObject};
use windows::Win32::Graphics::GdiPlus::*;
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
use windows::core::{GUID, PCWSTR};

static JPEG: GUID = GUID::from_u128(0x557cf401_1a04_11d3_9a73_0000f81ef32e);
/// The program draws itself, also behind others.
const FULL: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);
const WIDEST: i32 = 1_400;

/// The monitor of a window, as it is seen. Goes to a PNG file and to the clipboard.
/// With a place, only what is inside of it.
pub fn print(window: HWND, file: &Path, place: Option<&ossk_core_types::Rect>) -> Result<(), String> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Graphics::Gdi::{BitBlt, GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow, SRCCOPY};
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    static PNG: GUID = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
    let path: Vec<u16> = file.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    // SAFETY: every object is made here and freed once; the picture belongs to Windows
    // after it is in the clipboard.
    unsafe {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY), &raw mut info).as_bool() {
            return Err("não achei a tela".into());
        }
        let mut r = info.rcMonitor;
        if let Some(place) = place {
            // The picture may go out of the screen, and there is nothing to take there.
            r.left = r.left.max(place.x);
            r.top = r.top.max(place.y);
            r.right = r.right.min(place.x + place.width as i32);
            r.bottom = r.bottom.min(place.y + place.height as i32);
            if r.right - r.left < 8 || r.bottom - r.top < 8 {
                return Err("essa parte não está à vista".into());
            }
        }
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        let screen = GetDC(None);
        let (memory, bitmap) = (CreateCompatibleDC(Some(screen)), CreateCompatibleBitmap(screen, width, height));
        let old = SelectObject(memory, bitmap.into());
        let drawn = BitBlt(memory, 0, 0, width, height, Some(screen), r.left, r.top, SRCCOPY).is_ok();
        SelectObject(memory, old);
        let mut picture: *mut GpBitmap = std::ptr::null_mut();
        GdipCreateBitmapFromHBITMAP(bitmap, HPALETTE::default(), &raw mut picture);
        let saved = drawn && !picture.is_null() && GdipSaveImageToFile(picture.cast(), PCWSTR(path.as_ptr()), &raw const PNG, std::ptr::null()) == Status(0);
        if !picture.is_null() {
            GdipDisposeImage(picture.cast());
        }
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        let mut given = false;
        if saved && OpenClipboard(None).is_ok() {
            const BITMAP: u32 = 2;
            given = EmptyClipboard().is_ok() && SetClipboardData(BITMAP, Some(HANDLE(bitmap.0))).is_ok();
            let _ = CloseClipboard();
        }
        if !given {
            let _ = DeleteObject(bitmap.into());
        }
        if saved { Result::Ok(()) } else { Err("não consegui guardar o print".into()) }
    }
}

pub fn take(window: HWND, file: &Path) -> Option<Picture> {
    let mut place = RECT::default();
    // SAFETY: writes to a local value.
    unsafe { GetWindowRect(window, &raw mut place) }.ok()?;
    let (width, height) = (place.right - place.left, place.bottom - place.top);
    if !(50..=10_000).contains(&width) || !(50..=10_000).contains(&height) {
        return None;
    }
    let scale = (f64::from(WIDEST) / f64::from(width.max(height))).min(1.0);
    let small = ((f64::from(width) * scale) as i32, (f64::from(height) * scale) as i32);
    let path: Vec<u16> = file.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    // SAFETY: every object is made here, used only here, and freed once.
    let saved = unsafe {
        let screen = GetDC(None);
        let (memory, bitmap) = (CreateCompatibleDC(Some(screen)), CreateCompatibleBitmap(screen, width, height));
        let old = SelectObject(memory, bitmap.into());
        let drawn = PrintWindow(window, memory, FULL).as_bool();
        SelectObject(memory, old);
        let mut full: *mut GpBitmap = std::ptr::null_mut();
        let mut thumb: *mut GpBitmap = std::ptr::null_mut();
        let mut graphics: *mut GpGraphics = std::ptr::null_mut();
        GdipCreateBitmapFromHBITMAP(bitmap, HPALETTE::default(), &raw mut full);
        const RGB24: i32 = 0x0002_1808;
        GdipCreateBitmapFromScan0(small.0, small.1, 0, RGB24, None, &raw mut thumb);
        let mut saved = false;
        if drawn && !full.is_null() && !thumb.is_null() {
            GdipGetImageGraphicsContext(thumb.cast(), &raw mut graphics);
            GdipSetInterpolationMode(graphics, InterpolationModeHighQualityBicubic);
            GdipDrawImageRectI(graphics, full.cast(), 0, 0, small.0, small.1);
            GdipDeleteGraphics(graphics);
            saved = GdipSaveImageToFile(thumb.cast(), PCWSTR(path.as_ptr()), &raw const JPEG, std::ptr::null()) == Status(0);
        }
        if !full.is_null() {
            GdipDisposeImage(full.cast());
        }
        if !thumb.is_null() {
            GdipDisposeImage(thumb.cast());
        }
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        saved
    };
    saved.then(|| Picture { file: file.into(), left: place.left, top: place.top, scale, width: small.0, height: small.1 })
}
