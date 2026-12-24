//! The line between this program and its extension in Chrome. Chrome starts this same
//! program as a small relay, which talks with the assistant by a pipe of Windows that only
//! this user opens. No port of the network is used.
use crate::places::Window;
use serde_json::{Value, json};
use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// What Chrome calls this program.
const NAME: &str = "br.ossk.assistente";
pub const ORIGIN: &str = "chrome-extension://fnpcgjagdcigchemkngemjfnomeolnnl/";
/// The extension that came with this program.
const VERSION: &str = env!("CARGO_PKG_VERSION");
const MOST: usize = 16_000_000;

fn pipe() -> String {
    let user: String = std::env::var("USERNAME").unwrap_or_default().chars().filter(|c| c.is_alphanumeric()).collect();
    format!(r"\\.\pipe\ossk-assistente-{user}")
}

fn take(from: &mut impl Read) -> std::io::Result<Vec<u8>> {
    let mut size = [0; 4];
    from.read_exact(&mut size)?;
    let size = u32::from_le_bytes(size) as usize;
    if size > MOST {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0; size];
    from.read_exact(&mut data)?;
    Ok(data)
}

fn give(to: &mut impl Write, data: &[u8]) -> std::io::Result<()> {
    to.write_all(&[&(data.len() as u32).to_le_bytes()[..], data].concat())?;
    to.flush()
}

/// The version before this one, that Chrome may still be running after an update.
fn before(path: &Path) -> bool {
    path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.to_lowercase().starts_with("assistente-antigo-") && name.to_lowercase().ends_with(".exe"))
}

/// Erases what an update left, when nobody uses it any more.
pub fn sweep() {
    let folder = std::env::current_exe().ok().and_then(|mine| std::fs::read_dir(mine.parent()?).ok());
    folder.into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| before(path)).for_each(|path| drop(std::fs::remove_file(path)));
}

/// The program at the other side of the pipe has to be this same one, or the one that an
/// update put aside in the same folder.
fn same_program(id: u32) -> bool {
    let mut path = [0_u16; 1_000];
    let mut size = path.len() as u32;
    // SAFETY: writes to local values; the handle is closed once.
    let found = unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { return false };
        let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &raw mut size);
        let _ = CloseHandle(process);
        result.is_ok()
    };
    let other = String::from_utf16_lossy(&path[..size as usize]).to_lowercase();
    found
        && std::env::current_exe().is_ok_and(|mine| {
            let mine = mine.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase();
            mine == other || (before(Path::new(&other)) && Path::new(&mine).parent() == Path::new(&other).parent())
        })
}

/// Chrome started this program: what comes from the assistant goes to the extension, and
/// the answer goes back. It ends with Chrome.
pub fn relay() {
    let (send, answers) = channel();
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        while let Ok(data) = take(&mut input) {
            if send.send(data).is_err() {
                break;
            }
        }
        std::process::exit(0);
    });
    loop {
        if let Ok(mut line) = std::fs::OpenOptions::new().read(true).write(true).open(pipe()) {
            let mut id = 0;
            // SAFETY: only reads who made the pipe.
            let known = unsafe { GetNamedPipeServerProcessId(HANDLE(line.as_raw_handle()), &raw mut id) }.is_ok() && same_program(id);
            loop {
                if !known {
                    break;
                }
                let Ok(ask) = take(&mut line) else { break };
                while answers.try_recv().is_ok() {}
                if give(&mut std::io::stdout().lock(), &ask).is_err() {
                    std::process::exit(0);
                }
                let Ok(answer) = answers.recv_timeout(Duration::from_secs(20)) else { break };
                if give(&mut line, &answer).is_err() {
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(700));
    }
}

type Job = (u64, Vec<u8>, Sender<Value>);

/// One profile of Chrome with the extension.
pub struct Link {
    jobs: Mutex<Sender<Job>>,
    alive: AtomicBool,
    /// It did not answer in time: for a while nobody waits for it.
    late: Mutex<Option<Instant>>,
}

static LINKS: Mutex<Vec<Arc<Link>>> = Mutex::new(Vec::new());
static NUMBER: AtomicU64 = AtomicU64::new(1);

impl Link {
    pub fn ask(&self, op: &str, mut more: Value, ms: u64) -> Result<Value, String> {
        if !self.alive.load(Ordering::Relaxed) || self.late.lock().is_ok_and(|late| late.is_some_and(|since| since.elapsed() < Duration::from_secs(8))) {
            return Err("a extensão não responde".into());
        }
        let id = NUMBER.fetch_add(1, Ordering::Relaxed);
        (more["id"], more["op"]) = (id.into(), op.into());
        let (send, receive) = channel();
        self.jobs.lock().map_err(|_| "a extensão fechou")?.send((id, more.to_string().into_bytes(), send)).map_err(|_| "a extensão fechou")?;
        let answer = match receive.recv_timeout(Duration::from_millis(ms)) {
            Ok(answer) => answer,
            Err(RecvTimeoutError::Timeout) => {
                if let Ok(mut late) = self.late.lock() {
                    *late = Some(Instant::now());
                }
                return Err("a página demorou".into());
            }
            Err(RecvTimeoutError::Disconnected) => return Err("a extensão fechou".into()),
        };
        if answer["ok"] == true { Ok(answer) } else { Err(answer["why"].as_str().unwrap_or("a página recusou").into()) }
    }

    fn run(&self, mut line: File, jobs: &Receiver<Job>) {
        for (id, data, answer) in jobs {
            if give(&mut line, &data).is_err() {
                break;
            }
            loop {
                let Ok(data) = take(&mut line) else { return };
                let Ok(value) = serde_json::from_slice::<Value>(&data) else { continue };
                if value["id"] == id {
                    if let Ok(mut late) = self.late.lock() {
                        *late = None;
                    }
                    let _ = answer.send(value);
                    break;
                }
            }
        }
    }
}

/// Waits for the relays. Each one is a profile.
pub fn listen() {
    std::thread::spawn(|| {
        let mut first = true;
        loop {
            let access = if first { PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE } else { PIPE_ACCESS_DUPLEX };
            // SAFETY: makes our own pipe, only for this computer. The file closes it once.
            let line = unsafe {
                let handle = CreateNamedPipeW(&HSTRING::from(pipe()), access, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 1 << 20, 1 << 20, 0, None);
                if handle.is_invalid() {
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                }
                first = false;
                let line = File::from_raw_handle(handle.0);
                // Already connected is an error of Windows, and good news here.
                let came = ConnectNamedPipe(handle, None).map_or_else(|error| error.code() == windows::Win32::Foundation::ERROR_PIPE_CONNECTED.to_hresult(), |()| true);
                let mut id = 0;
                if !came || GetNamedPipeClientProcessId(handle, &raw mut id).is_err() || !same_program(id) {
                    continue;
                }
                line
            };
            let (jobs, receive) = channel();
            let link = Arc::new(Link { jobs: Mutex::new(jobs), alive: AtomicBool::new(true), late: Mutex::new(None) });
            if let Ok(mut links) = LINKS.lock() {
                links.push(link.clone());
            }
            let mine = link.clone();
            std::thread::spawn(move || {
                mine.run(line, &receive);
                mine.alive.store(false, Ordering::Relaxed);
                if let Ok(mut links) = LINKS.lock() {
                    links.retain(|other| !Arc::ptr_eq(other, &mine));
                }
            });
            std::thread::spawn(move || {
                // A new version of this program brings its extension: Chrome reads it again.
                static RENEWED: AtomicU64 = AtomicU64::new(0);
                let old = link.ask("ola", json!({}), 3_000).is_ok_and(|answer| answer["version"] != VERSION);
                // A few profiles, and not without end: it may have been loaded from another folder.
                if old && RENEWED.fetch_add(1, Ordering::Relaxed) < 6 {
                    let _ = link.ask("recarregar_extensao", json!({}), 2_000);
                }
            });
        }
    });
}

pub fn count() -> usize {
    LINKS.lock().map_or(0, |links| links.len())
}

/// Which window of the extension is each window of Windows.
static WINDOWS: Mutex<Vec<(isize, std::sync::Weak<Link>, i64)>> = Mutex::new(Vec::new());

/// The extension of this window, and how it calls the window.
pub fn window(hwnd: HWND) -> Option<(Arc<Link>, i64)> {
    let handle = hwnd.0 as isize;
    if let Ok(mut known) = WINDOWS.lock() {
        known.retain(|(_, link, _)| link.upgrade().is_some_and(|link| link.alive.load(Ordering::Relaxed)));
        if let Some((_, link, id)) = known.iter().find(|(other, ..)| *other == handle) {
            return Some((link.upgrade()?, *id));
        }
    }
    let links = LINKS.lock().ok()?.clone();
    if links.is_empty() {
        return None;
    }
    let window = crate::desk::windows().into_iter().find(|w| w.handle == handle)?;
    let mut fits: Vec<(i64, Arc<Link>, i64)> = Vec::new();
    for link in links {
        let Ok(answer) = link.ask("janelas", json!({}), 700) else { continue };
        for one in answer["windows"].as_array().into_iter().flatten() {
            if let Some(away) = distance(&window, one) {
                fits.push((away, link.clone(), one["id"].as_i64()?));
            }
        }
    }
    fits.sort_by_key(|(away, ..)| *away);
    let (away, link, id) = fits.first()?.clone();
    // Two windows with the same page in the same place: nobody can tell.
    if fits.get(1).is_some_and(|(other, ..)| other - away < 12) {
        return None;
    }
    if let Ok(mut known) = WINDOWS.lock() {
        known.push((handle, Arc::downgrade(&link), id));
    }
    Some((link, id))
}

/// How far the place that the extension tells is from the window with this title.
fn distance(window: &Window, one: &Value) -> Option<i64> {
    let title = one["title"].as_str()?.trim();
    let same = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !(same(&window.title).starts_with(&same(title)) || title.is_empty() && window.title.starts_with("Google Chrome")) {
        return None;
    }
    // A minimized window has no place.
    if window.minimized || one["state"] == "minimized" {
        return Some(if window.minimized && one["state"] == "minimized" { 0 } else { 5_000 });
    }
    // The extension counts in points, and Windows in pixels.
    let scale = one["w"].as_f64().filter(|width| *width > 0.0).map_or(1.0, |width| f64::from(window.bounds.width) / width).clamp(0.5, 4.0);
    let away = |mine: i32, theirs: &Value| (f64::from(mine) / scale - theirs.as_f64().unwrap_or(0.0)).abs() as i64;
    Some(away(window.bounds.x, &one["x"]) + away(window.bounds.y, &one["y"]) + away(window.bounds.width as i32, &one["w"]) + away(window.bounds.height as i32, &one["h"]))
}

pub fn folder() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|folder| folder.join("extensao")).filter(|folder| folder.join("manifest.json").is_file())
}

/// Tells Chrome which program to start for the extension, and that no other may call it.
pub fn register(data: &Path) {
    let Ok(program) = std::env::current_exe() else { return };
    let file = data.join("ponte.json");
    let text = json!({"name": NAME, "description": "Assistente OSSK", "path": program, "type": "stdio", "allowed_origins": [ORIGIN]}).to_string();
    if std::fs::read_to_string(&file).unwrap_or_default() != text && std::fs::write(&file, &text).is_err() {
        return;
    }
    let path: Vec<u16> = file.to_string_lossy().encode_utf16().chain([0]).collect();
    // The second one is the Chrome that developers use to test.
    for browser in [r"Google\Chrome", r"Google\Chrome for Testing", r"Google\ChromeForTesting", "Chromium"] {
        if browser != r"Google\Chrome" && std::env::var_os("OSSK_TESTE_EXTENSAO").is_none() {
            continue;
        }
        let key = HSTRING::from(format!(r"Software\{browser}\NativeMessagingHosts\{NAME}"));
        // SAFETY: writes a text of our own, with its end, in the registry of this user.
        let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, PCWSTR::null(), REG_SZ.0, Some(path.as_ptr().cast()), (path.len() * 2) as u32) };
    }
}
