//! Reads windows and their UI Automation tree. The only module with unsafe code.
//!
//! Every call here reads. The two exceptions change settings of this process
//! alone: the DPI mode of the scan thread and the time limits of its own UI
//! Automation client.
#![allow(unsafe_code)]

use crate::driver::{Backend, Scan, WindowDetails};
use crate::tree::RawNode;
use ossk_core_types::{Rect, WindowRef};
use ossk_driver_api::DriverError;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::Win32::System::Ole::SafeArrayDestroy;
use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationElement, IUIAutomationTreeWalker, UIA_BoundingRectanglePropertyId, UIA_ControlTypePropertyId, UIA_IsOffscreenPropertyId,
    UIA_IsPasswordPropertyId, UIA_NamePropertyId,
};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetThreadDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindowVisible};
use windows::core::{BOOL, Interface, PWSTR};

const MAX_NODES: usize = 3_000;
const MAX_DEPTH: usize = 40;
/// Time to read the tree. When it ends, what was read is returned as truncated.
const SCAN_BUDGET: Duration = Duration::from_secs(3);
/// Time to wait for the thread, for a window that stops answering in one call.
const THREAD_BUDGET: Duration = Duration::from_secs(6);
/// Limit of each request to the other application.
const UIA_TIMEOUT_MS: u32 = 1_000;

pub(crate) struct Win32Backend {
    /// A scan that never came back. Another one is refused while it lives.
    scanning: Arc<AtomicBool>,
}

impl Win32Backend {
    pub(crate) fn new() -> Self {
        Self { scanning: Arc::new(AtomicBool::new(false)) }
    }

    /// Runs `work` on its own thread: known COM and DPI modes, and a time limit
    /// even if the other application hangs.
    fn on_thread<T: Send + 'static>(&self, work: impl FnOnce() -> Result<T, DriverError> + Send + 'static) -> Result<T, DriverError> {
        if self.scanning.swap(true, Ordering::AcqRel) {
            return Err(DriverError::CapabilityUnavailable("accessibility_busy"));
        }
        let guard = Busy(self.scanning.clone());
        let (sender, receiver) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("windows-driver-read".into()).spawn(move || {
            let result = work();
            // Free before answering, or the next call could find it busy.
            drop(guard);
            let _ = sender.send(result);
        });
        if spawned.is_err() {
            return Err(DriverError::CapabilityUnavailable("read_thread"));
        }
        receiver.recv_timeout(THREAD_BUDGET).unwrap_or(Err(DriverError::CapabilityUnavailable("accessibility_timeout")))
    }
}

struct Busy(Arc<AtomicBool>);
impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl Backend for Win32Backend {
    fn accessibility_available(&self) -> bool {
        self.on_thread(|| Reader::open().map(|_| ())).is_ok()
    }

    fn list_windows(&self) -> Result<Vec<WindowRef>, DriverError> {
        Ok(visible_windows()?.into_iter().map(|(_, window)| window).collect())
    }

    fn window_details(&self, window_id: &str) -> Result<WindowDetails, DriverError> {
        let hwnd = find(window_id)?;
        let _pixels = PhysicalPixels::enter();
        let mut area = RECT::default();
        // SAFETY: `area` is a valid place to write one RECT. A handle that is no
        // longer a window makes the calls fail.
        let (measured, dpi, foreground) = unsafe { (GetWindowRect(hwnd, &mut area), GetDpiForWindow(hwnd), GetForegroundWindow() == hwnd) };
        if measured.is_err() || dpi == 0 {
            return Err(DriverError::WindowNotFound);
        }
        let size = |from: i32, to: i32| u32::try_from(i64::from(to) - i64::from(from)).unwrap_or(0);
        Ok(WindowDetails {
            window: describe(hwnd).ok_or(DriverError::WindowNotFound)?,
            bounds: Rect { x: area.left, y: area.top, width: size(area.left, area.right), height: size(area.top, area.bottom) },
            dpi,
            foreground,
        })
    }

    fn scan(&self, window_id: &str) -> Result<Scan, DriverError> {
        let hwnd = find(window_id)?;
        // SAFETY: only reads the state of the window.
        if unsafe { IsHungAppWindow(hwnd) }.as_bool() {
            return Err(DriverError::CapabilityUnavailable("window_not_responding"));
        }
        let address = hwnd.0 as usize;
        self.on_thread(move || Reader::open()?.read(HWND(address as *mut c_void)))
    }
}

/// Coordinates in physical pixels for this thread, whatever the mode of the
/// process. Gives the thread its previous mode back at the end.
struct PhysicalPixels(DPI_AWARENESS_CONTEXT);
impl PhysicalPixels {
    fn enter() -> Self {
        // SAFETY: changes only the calling thread.
        Self(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}
impl Drop for PhysicalPixels {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: gives back the mode that this thread had.
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

fn find(window_id: &str) -> Result<HWND, DriverError> {
    visible_windows()?.into_iter().find(|(_, window)| window.id == window_id).map(|(hwnd, _)| hwnd).ok_or(DriverError::WindowNotFound)
}

/// Windows a person can see: visible, not minimized, not hidden by the system,
/// with a title, and not of this process.
fn visible_windows() -> Result<Vec<(HWND, WindowRef)>, DriverError> {
    unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector below, alive and not used elsewhere during
        // EnumWindows, which calls this on the same thread.
        unsafe { &mut *(list.0 as *mut Vec<HWND>) }.push(hwnd);
        true.into()
    }
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: see `collect`.
    unsafe { EnumWindows(Some(collect), LPARAM(&raw mut handles as isize)) }.map_err(|_| DriverError::CapabilityUnavailable("window_enumeration"))?;
    Ok(handles.into_iter().filter(|hwnd| is_on_screen(*hwnd)).filter_map(|hwnd| describe(hwnd).map(|window| (hwnd, window))).collect())
}

fn is_on_screen(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: reads the state of a window; `cloaked` has the size that is given.
    unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() && DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32).is_ok() && cloaked == 0 }
}

fn describe(hwnd: HWND) -> Option<WindowRef> {
    let mut buffer = [0u16; 512];
    let mut pid = 0u32;
    // SAFETY: both write inside the given places. For a window of another process
    // GetWindowTextW reads the stored title and does not wait for its application.
    let length = unsafe {
        GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
        GetWindowTextW(hwnd, &mut buffer)
    };
    let length = usize::try_from(length).ok()?.min(buffer.len());
    if length == 0 || pid == 0 || pid == std::process::id() {
        return None;
    }
    let title = crate::tree::clean_name(&String::from_utf16_lossy(&buffer[..length]));
    let (process, started) = process_info(pid);
    // The start time keeps an id from meaning another window after Windows gives
    // the same handle and process number to someone else.
    let id = format!("hwnd-{:x}-{pid:x}-{started:x}", hwnd.0 as usize);
    (!title.is_empty()).then_some(WindowRef { id, title, process })
}

/// File name, without the path, which may hold the name of the user, and start time.
fn process_info(pid: u32) -> (String, u64) {
    // SAFETY: asks only for the right to query, and the handle is closed below.
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return ("unknown".into(), 0);
    };
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: `handle` is open; every pointer is to a local value of the right size.
    let (named, timed) = unsafe {
        let named = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &raw mut length);
        let timed = GetProcessTimes(handle, &raw mut created, &raw mut exited, &raw mut kernel, &raw mut user);
        let _ = CloseHandle(handle);
        (named, timed)
    };
    let name = named
        .ok()
        .map(|()| String::from_utf16_lossy(&path[..(length as usize).min(path.len())]))
        .and_then(|full| full.rsplit(['\\', '/']).next().map(str::to_owned))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "unknown".into());
    let started = timed.map_or(0, |()| (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime));
    (name, started)
}

struct ComThread;
impl ComThread {
    fn enter() -> Result<Self, DriverError> {
        // SAFETY: paired with CoUninitialize in `drop`, on the same thread.
        if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok() { Ok(Self) } else { Err(DriverError::CapabilityUnavailable("accessibility_tree")) }
    }
}
impl Drop for ComThread {
    fn drop(&mut self) {
        // SAFETY: exists only if CoInitializeEx worked on this thread.
        unsafe { CoUninitialize() };
    }
}

/// Fields are dropped in this order, so COM is closed last.
struct Reader {
    walker: IUIAutomationTreeWalker,
    cache: IUIAutomationCacheRequest,
    client: IUIAutomation2,
    _pixels: PhysicalPixels,
    _com: ComThread,
}

impl Reader {
    /// Asks only for the five properties the conversion uses. The value of a
    /// control is not one of them.
    fn open() -> Result<Self, DriverError> {
        let com = ComThread::enter()?;
        let pixels = PhysicalPixels::enter();
        // SAFETY: COM is ready on this thread, and the calls only prepare our client.
        let opened = unsafe {
            (|| {
                let client: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
                client.SetConnectionTimeout(UIA_TIMEOUT_MS)?;
                client.SetTransactionTimeout(UIA_TIMEOUT_MS)?;
                let cache = client.CreateCacheRequest()?;
                for property in [UIA_ControlTypePropertyId, UIA_NamePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsPasswordPropertyId, UIA_IsOffscreenPropertyId] {
                    cache.AddProperty(property)?;
                }
                let walker = client.ControlViewWalker()?;
                windows::core::Result::Ok((walker, cache, client))
            })()
        };
        let (walker, cache, client) = opened.map_err(|_| DriverError::CapabilityUnavailable("accessibility_tree"))?;
        Ok(Self { walker, cache, client, _pixels: pixels, _com: com })
    }

    fn read(&self, hwnd: HWND) -> Result<Scan, DriverError> {
        // SAFETY: a handle that is no longer a window makes the call fail.
        let root = unsafe { self.client.ElementFromHandleBuildCache(hwnd, &self.cache) }.map_err(|_| DriverError::CapabilityUnavailable("accessibility_window"))?;
        let mut limits = Limits { nodes: MAX_NODES, deadline: Instant::now() + SCAN_BUDGET, truncated: false };
        let root = self.node(&root, 0, &mut limits)?;
        Ok(Scan { root, truncated: limits.truncated })
    }

    fn node(&self, element: &IUIAutomationElement, depth: usize, limits: &mut Limits) -> Result<RawNode, DriverError> {
        // SAFETY: reads properties already copied to this process.
        let mut node = unsafe {
            RawNode {
                runtime_id: self.runtime_id(element),
                control_type: element.CachedControlType().map_or(0, |kind| kind.0),
                name: None,
                bounds: element.CachedBoundingRectangle().ok().map(|r| [r.left, r.top, r.right, r.bottom]),
                is_password: element.CachedIsPassword().ok().map(|value| value.as_bool()),
                is_offscreen: element.CachedIsOffscreen().ok().map(|value| value.as_bool()),
                children: Vec::new(),
            }
        };
        // A protected field, or one that may be, gives neither name nor children.
        if node.is_password != Some(false) {
            return Ok(node);
        }
        // SAFETY: as above.
        node.name = unsafe { element.CachedName() }.ok().map(|name| String::from_utf16_lossy(&name));
        if depth >= MAX_DEPTH {
            limits.truncated = true;
            return Ok(node);
        }
        let mut next = self.first_child(element)?;
        while let Some(child) = next {
            if !limits.take() {
                break;
            }
            node.children.push(self.node(&child, depth + 1, limits)?);
            next = self.next_sibling(&child)?;
        }
        Ok(node)
    }

    /// A branch ending normally is represented by a null UIA element or S_FALSE.
    /// Every other provider failure is an incomplete, unsafe observation and must
    /// make the whole scan fail rather than look like a complete tree.
    fn first_child(&self, element: &IUIAutomationElement) -> Result<Option<IUIAutomationElement>, DriverError> {
        // SAFETY: reads the next element and the cached properties only.
        let result = unsafe { self.walker.GetFirstChildElementBuildCache(element, &self.cache) };
        traversal_element(result)
    }

    fn next_sibling(&self, element: &IUIAutomationElement) -> Result<Option<IUIAutomationElement>, DriverError> {
        // SAFETY: reads the next element and the cached properties only.
        let result = unsafe { self.walker.GetNextSiblingElementBuildCache(element, &self.cache) };
        traversal_element(result)
    }

    fn runtime_id(&self, element: &IUIAutomationElement) -> Vec<i32> {
        // SAFETY: the array belongs to us and is destroyed once. The copy made by
        // UI Automation has `count` numbers and is freed once.
        unsafe {
            let Ok(array) = element.GetRuntimeId() else {
                return Vec::new();
            };
            if array.is_null() {
                return Vec::new();
            }
            let mut numbers: *mut i32 = std::ptr::null_mut();
            let count = self.client.IntSafeArrayToNativeArray(array, &raw mut numbers);
            let id = match count.map(usize::try_from) {
                Ok(Ok(count)) if !numbers.is_null() => std::slice::from_raw_parts(numbers, count).to_vec(),
                _ => Vec::new(),
            };
            CoTaskMemFree(Some(numbers.cast()));
            let _ = SafeArrayDestroy(array);
            id
        }
    }
}

/// A TreeWalker returns no element at the end of a branch. Some providers use a
/// null interface and others return S_FALSE. Do not turn any other HRESULT into
/// a successful end-of-branch.
fn traversal_element(result: windows::core::Result<IUIAutomationElement>) -> Result<Option<IUIAutomationElement>, DriverError> {
    match result {
        Ok(element) if element.is_null() => Ok(None),
        Ok(element) => Ok(Some(element)),
        Err(error) if error.code().0 == 1 => Ok(None), // S_FALSE
        Err(_) => Err(DriverError::CapabilityUnavailable("accessibility_traversal_failed")),
    }
}

#[cfg(test)]
mod traversal_tests {
    use super::traversal_element;
    use ossk_driver_api::DriverError;
    use windows::core::{Error, HRESULT};

    #[test]
    fn only_s_false_is_a_normal_end_of_branch() {
        let no_child: windows::core::Result<windows::Win32::UI::Accessibility::IUIAutomationElement> = Err(Error::from_hresult(HRESULT(1)));
        assert!(matches!(traversal_element(no_child), Ok(None)));

        let failed: windows::core::Result<windows::Win32::UI::Accessibility::IUIAutomationElement> = Err(Error::from_hresult(HRESULT(-1)));
        assert!(matches!(traversal_element(failed), Err(DriverError::CapabilityUnavailable("accessibility_traversal_failed"))));
    }
}

struct Limits {
    nodes: usize,
    deadline: Instant,
    truncated: bool,
}
impl Limits {
    fn take(&mut self) -> bool {
        if self.nodes == 0 || Instant::now() >= self.deadline {
            self.truncated = true;
            return false;
        }
        self.nodes -= 1;
        true
    }
}
