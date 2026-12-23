//! What the person copied. Read only for a request to paste, and never sent to the
//! model, that only hears what kind of thing it is.
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::core::w;

const TEXT: u32 = 13; // CF_UNICODETEXT

struct Open;
impl Open {
    /// Another program may hold it for a moment.
    fn new() -> Result<Self, String> {
        for _ in 0..20 {
            // SAFETY: closed when this value ends.
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Self);
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        Err("outro programa está usando a área de transferência".into())
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: it was opened by this value.
        let _ = unsafe { CloseClipboard() };
    }
}

/// `None` when nothing was copied, or it is not text.
pub fn read() -> Result<Option<String>, String> {
    let _open = Open::new()?;
    // SAFETY: the memory belongs to Windows and is only read while it is locked.
    unsafe {
        // Password managers mark what they copy.
        for mark in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")] {
            if IsClipboardFormatAvailable(RegisterClipboardFormatW(mark)).is_ok() {
                return Err("o que está copiado foi marcado como secreto pelo programa de origem".into());
            }
        }
        let Ok(data) = GetClipboardData(TEXT) else { return Ok(None) };
        let memory = HGLOBAL(data.0);
        let start = GlobalLock(memory).cast::<u16>();
        if start.is_null() {
            return Ok(None);
        }
        let units = std::slice::from_raw_parts(start, GlobalSize(memory) / 2);
        let end = units.iter().position(|unit| *unit == 0).unwrap_or(units.len());
        let text = String::from_utf16_lossy(&units[..end]);
        let _ = GlobalUnlock(memory);
        Ok(Some(text).filter(|text| !text.trim().is_empty()))
    }
}

pub fn write(text: &str) -> Result<(), String> {
    let failed = |_| "não consegui copiar".to_string();
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let _open = Open::new()?;
    // SAFETY: the memory has the size of the text, and is of Windows after the last call.
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2).map_err(failed)?;
        let start = GlobalLock(memory).cast::<u16>();
        if start.is_null() {
            return Err("não consegui copiar".into());
        }
        std::ptr::copy_nonoverlapping(units.as_ptr(), start, units.len());
        let _ = GlobalUnlock(memory);
        EmptyClipboard().map_err(failed)?;
        SetClipboardData(TEXT, Some(HANDLE(memory.0))).map(|_| ()).map_err(failed)
    }
}
