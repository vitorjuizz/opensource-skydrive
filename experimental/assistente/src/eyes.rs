//! The real computer behind `agent::Desktop`. Reading is done by the read-only
//! driver; menus, which Windows opens as windows without a title, are read here.
use crate::agent::{Desktop, Hand, POINT_ID, Picture};
use crate::easy::{self, Today};
use crate::files::{self, Job};
use crate::places::{Monitor, Profile, Window};
use crate::quiet::Quiet;
use crate::web::Web;
use crate::{desk, guard, hands, local, mail, papers};
use ossk_core_types::{AccessibleElement, Observation, Rect, WindowRef};
use ossk_driver_api::{DesktopDriver, DriverError};
use ossk_policy::dictionary::normalize;
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;
use windows_driver::WindowsDriver;
use windows_driver::tree::{self, RawNode};

const BROWSERS: [&str; 3] = ["chrome.exe", "msedge.exe", "brave.exe"];

/// Last window in front that is not ours. The window thread keeps it.
pub static FRONT: AtomicIsize = AtomicIsize::new(0);

pub type Apps = Arc<Mutex<Vec<(String, String)>>>;

/// What the window of this app does while a step runs.
pub trait Stage {
    fn mark(&self, place: &Rect);
    /// The person is using the mouse or the keyboard.
    fn person_took(&self);
    /// Circles the target and explains.
    fn show(&self, place: &Rect, text: &str);
    /// Our window covers the target: it moves to another corner.
    fn step_aside(&self, place: &Rect);
    fn note(&self, place: Option<&Rect>, text: &str);
    fn check(&self, text: &str);
    fn wipe(&self);
}

pub struct Computer {
    driver: WindowsDriver,
    client: Option<IUIAutomation2>,
    apps: Apps,
    started: u64,
    stage: Box<dyn Stage>,
    quiet: Option<Quiet>,
    /// Windows that already answered once.
    read: Vec<String>,
    /// The last files that were moved, to undo.
    moves: files::Moves,
    /// What was open before the last opening, and what came after it.
    before: Vec<isize>,
    fresh: Option<Window>,
    /// What the person had in front, where the mouse was, and what came forward.
    lent: Option<(isize, POINT, isize)>,
    /// The page where a text was written behind the person.
    wrote: Option<isize>,
    web: Web,
    /// The title in front before the last opening.
    title: String,
}

fn handle(id: &str) -> Option<HWND> {
    let hex = id.strip_prefix("hwnd-").or(id.strip_prefix("pop-"))?.split('-').next()?;
    usize::from_str_radix(hex, 16).ok().map(|value| HWND(value as *mut c_void))
}

fn explain(error: DriverError) -> String {
    match error {
        DriverError::WindowNotFound => "a janela fechou ou mudou",
        DriverError::ElementNotFound => "a tela mudou",
        DriverError::CapabilityUnavailable("window_changed_during_scan") => "a janela mudou durante a leitura",
        DriverError::CapabilityUnavailable("window_not_responding") => "o programa não está respondendo",
        DriverError::CapabilityUnavailable("accessibility_timeout" | "accessibility_busy") => "o programa demorou demais para responder",
        _ => "o programa não deixou ler os controles",
    }
    .into()
}

impl Computer {
    /// On the thread that will use it.
    pub fn new(apps: Apps, stage: Box<dyn Stage>) -> Result<Self, String> {
        // SAFETY: prepares COM for this thread, which ends with the program.
        let client = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance::<_, IUIAutomation2>(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()
        };
        if let Some(client) = &client {
            // SAFETY: limits of our own client.
            unsafe {
                let _ = client.SetConnectionTimeout(1_000);
                let _ = client.SetTransactionTimeout(1_000);
            }
        }
        Ok(Self {
            driver: WindowsDriver::new().map_err(explain)?,
            client,
            apps,
            started: 0,
            stage,
            quiet: Quiet::new().ok(),
            read: Vec::new(),
            moves: Vec::new(),
            before: Vec::new(),
            fresh: None,
            lent: None,
            wrote: None,
            web: Web::default(),
            title: String::new(),
        })
    }

    pub fn begin(&mut self, started: u64) {
        self.started = started;
        self.lent = None;
    }

    fn borrow(&mut self, target: HWND) {
        let mut at = POINT::default();
        // SAFETY: only reads which window is in front and where the mouse is.
        let front = unsafe {
            let _ = GetCursorPos(&raw mut at);
            GetForegroundWindow()
        };
        let (front, at) = self.lent.map_or((front.0 as isize, at), |(front, at, _)| (front, at));
        self.lent = Some((front, at, target.0 as isize));
    }

    /// Menus and lists that the window opened on top of itself.
    fn popups(&self, window: &WindowRef) -> Vec<Observation> {
        let (Some(main), Some(client)) = (handle(&window.id), &self.client) else { return Vec::new() };
        popup_windows(main).into_iter().filter_map(|popup| read_popup(client, popup)).map(|(id, elements)| Observation { id, window: window.clone(), elements, capabilities: Vec::new() }).collect()
    }

    /// A page of Chrome that the extension can move.
    fn paged(window: &WindowRef) -> Option<HWND> {
        handle(&window.id).filter(|root| BROWSERS.contains(&window.process.to_lowercase().as_str()) && Web::has(*root))
    }

    fn paged_window(window: &Window) -> Option<HWND> {
        Some(desk::hwnd(window)).filter(|root| BROWSERS.contains(&window.process.to_lowercase().as_str()) && Web::has(*root))
    }

    /// The page opened in a window that was already there.
    fn opened_in(&mut self, window: &Window) {
        self.fresh = Some(window.clone());
        self.web.settled = true;
    }

    fn remember(&mut self) {
        self.title = front_title();
        self.before = desk::windows().iter().map(|w| w.handle).collect();
        self.fresh = None;
    }

    /// The pointer shows the place only when it can be seen there.
    fn point(&self, root: HWND, place: &Rect) {
        let (x, y) = hands::center(place);
        if hands::window_at(x, y) == root {
            self.stage.mark(place);
        }
    }

    fn at_front(&mut self, window: &WindowRef) -> Result<HWND, String> {
        let hwnd = handle(&window.id).ok_or("janela desconhecida")?;
        self.borrow(hwnd);
        // SAFETY: asks Windows to bring a window forward and reads which one is.
        unsafe {
            for turn in 0..4 {
                if GetForegroundWindow() == hwnd {
                    break;
                }
                // While the person types, Windows may refuse the first time.
                if turn > 0 {
                    hands::nudge();
                }
                let _ = SetForegroundWindow(hwnd);
                for _ in 0..15 {
                    if GetForegroundWindow() == hwnd {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
            if GetForegroundWindow() == hwnd { Ok(hwnd) } else { Err("não consegui trazer a janela para a frente".into()) }
        }
    }
}

impl Desktop for Computer {
    fn front(&mut self) -> Option<WindowRef> {
        let prefix = format!("hwnd-{:x}-", FRONT.load(Ordering::Relaxed) as usize);
        self.driver.list_windows().ok()?.into_iter().find(|window| window.id.starts_with(&prefix))
    }

    fn observe(&mut self, window: &WindowRef) -> Result<Observation, String> {
        if BROWSERS.contains(&window.process.to_lowercase().as_str()) {
            if let Some(seen) = handle(&window.id).and_then(|root| self.web.observe(root, window)) {
                return Ok(seen);
            }
        }
        let mut result = self.driver.observe(&window.id);
        // Browsers and new apps start to answer after the first question.
        for turn in 0..6 {
            // A browser answers first only with its own buttons.
            let whole = |o: &Observation| {
                o.elements.len() > 12 && {
                    let page = o.elements.iter().position(|e| e.role == "Document");
                    !BROWSERS.contains(&o.window.process.to_lowercase().as_str()) || page.is_some_and(|page| page + 1 < o.elements.len())
                }
            };
            if result.as_ref().is_ok_and(whole) || hands::STOP.now() != self.started {
                break;
            }
            if turn == 1 && BROWSERS.contains(&window.process.to_lowercase().as_str()) {
                if let Some(hidden) = handle(&window.id).and_then(|h| desk::windows().into_iter().find(|w| w.handle == h.0 as isize && w.covered)) {
                    desk::wake(&hidden);
                }
            }
            // A window that was already read is not starting: a small one is just small.
            let browser = BROWSERS.contains(&window.process.to_lowercase().as_str());
            if !browser && self.read.contains(&window.id) && result.as_ref().is_ok_and(|o| !o.elements.is_empty()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(if turn < 2 { 120 } else { 350 }));
            let again = self.driver.observe(&window.id);
            if again.is_ok() || result.is_err() {
                result = again;
            }
        }
        let mut observation = result.map_err(explain)?;
        if !self.read.contains(&window.id) {
            self.read.push(window.id.clone());
        }
        if observation.window.process != window.process {
            return Err("a janela agora é de outro programa".into());
        }
        // What is on top comes first.
        let known = |new: &AccessibleElement| observation.elements.iter().any(|e| e.role == new.role && e.name == new.name && e.bounds == new.bounds);
        let mut elements: Vec<_> = self.popups(window).into_iter().flat_map(|popup| popup.elements).filter(|new| !known(new)).collect();
        elements.append(&mut observation.elements);
        observation.elements = elements;
        Ok(observation)
    }

    fn locate(&mut self, observation: &Observation, index: usize) -> Result<Rect, String> {
        let wanted = observation.elements.get(index).ok_or("alvo desconhecido")?;
        if crate::web::mine(&wanted.id) {
            self.web.place(&wanted.id).ok_or("a tela mudou")?;
        }
        let (root, found) = if wanted.id == POINT_ID {
            // Only a place of the picture: there is no control to look for again.
            (handle(&observation.window.id).ok_or("janela desconhecida")?, vec![wanted.clone()])
        } else if crate::web::mine(&wanted.id) {
            let root = handle(&observation.window.id).ok_or("janela desconhecida")?;
            (root, self.web.observe(root, &observation.window).ok_or("a tela mudou")?.elements)
        } else if wanted.id.starts_with("pop-") {
            let popup = handle(&wanted.id).ok_or("alvo desconhecido")?;
            let elements = self.client.as_ref().and_then(|client| read_popup(client, popup)).map(|(_, elements)| elements).ok_or("o menu fechou")?;
            (popup, elements)
        } else {
            let now = self.driver.observe(&observation.window.id).map_err(explain)?;
            if now.window.process != observation.window.process {
                return Err("a janela agora é de outro programa".into());
            }
            (handle(&observation.window.id).ok_or("janela desconhecida")?, now.elements)
        };
        // It may have moved, but has to be the same control with the same words.
        let element = found.into_iter().find(|e| e.id == wanted.id && e.role == wanted.role && e.name == wanted.name).ok_or("a tela mudou")?;
        if !wanted.id.starts_with("pop-") {
            // The first click on a window that is behind may only bring it forward.
            self.at_front(&observation.window)?;
        }
        let (x, y) = hands::center(&element.bounds);
        // The items of a menu may belong to the window and be drawn on another one.
        let reaches = |x, y| {
            let top = hands::window_at(x, y);
            top == root || popup_windows(root).contains(&top)
        };
        if !reaches(x, y) {
            self.stage.step_aside(&element.bounds);
            // Some programs take a while to come up after a card closes.
            let until = Instant::now() + Duration::from_millis(1_500);
            while !reaches(x, y) {
                if Instant::now() > until || hands::STOP.now() != self.started {
                    return Err(match desk::owner(hands::window_at(x, y)) {
                        Some(program) => format!("o alvo está coberto por {program}"),
                        None => "o alvo está fora da tela".into(),
                    });
                }
                // SAFETY: as in `at_front`. It changes only the order of the windows.
                unsafe {
                    let _ = SetForegroundWindow(root);
                    let _ = SetWindowPos(root, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS);
                }
                std::thread::sleep(Duration::from_millis(150));
            }
        }
        self.stage.mark(&element.bounds);
        Ok(element.bounds)
    }

    fn click(&mut self, _: &WindowRef, place: &Rect, double: bool) -> Result<(), String> {
        let (x, y) = hands::center(place);
        let root = hands::window_at(x, y);
        self.borrow(root);
        hands::click(self.started, place, double, || hands::window_at(x, y) == root)
    }

    fn type_text(&mut self, window: &WindowRef, text: &str) -> Result<(), String> {
        let hwnd = self.at_front(window)?;
        // SAFETY: only reads which window is in front.
        hands::type_text(self.started, text, mail::page(hwnd).is_some(), || unsafe { GetForegroundWindow() } == hwnd)
    }

    fn key(&mut self, window: &WindowRef, keys: &str) -> Result<(), String> {
        // "win+d" is for Windows, and with nothing in front a key is for the desktop.
        if !window.id.is_empty() {
            self.at_front(window)?;
        }
        hands::key(self.started, keys)
    }

    fn give_back(&mut self) {
        let Some((front, at, target)) = self.lent.take() else { return };
        // SAFETY: only reads which window is in front.
        let now = unsafe { GetForegroundWindow() }.0 as isize;
        if hands::taken() || hands::STOP.now() != self.started {
            return;
        }
        if front != target && now == target {
            if let Some(window) = desk::windows().into_iter().find(|w| w.handle == front && !w.minimized) {
                let _ = desk::bring(&window);
            }
        }
        hands::put(at.x, at.y);
    }

    fn write_behind(&mut self, observation: &Observation, index: usize, text: &str) -> Result<(), Hand> {
        let needed = |why: &str| Hand::Needed(why.into());
        let root = handle(&observation.window.id).ok_or(needed("janela desconhecida"))?;
        if let Some(wanted) = observation.elements.get(index).filter(|e| crate::web::mine(&e.id)) {
            self.point(root, &wanted.bounds);
            self.web.write(&wanted.id, text, true)?;
            self.wrote = Some(root.0 as isize);
            return Ok(());
        }
        let page = mail::page(root).ok_or(needed("não é uma página"))?;
        let quiet = self.quiet.as_ref().ok_or(needed("sem acessibilidade"))?;
        let wanted = observation.elements.get(index).ok_or(needed("alvo desconhecido"))?;
        let live = quiet.find(root, &wanted.id).map_err(|why| needed(&why))?;
        // An empty field of a page may keep a mark that nobody sees.
        let plain = |text: &str| {
            text.split(|c: char| c.is_whitespace() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{fffc}')).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
        };
        let read = || quiet.value(&live).map(|value| plain(&value)).unwrap_or_default();
        // An old draft has to be selected first, and that takes the real keyboard.
        let before = read();
        if text.contains(['\n', '\r']) || !(before.is_empty() || before == plain(&wanted.name)) {
            return Err(needed("já há um texto no campo"));
        }
        let place = Quiet::bounds(&live).ok_or(needed("o campo não está à vista"))?;
        self.point(root, &place);
        let (x, y) = hands::center(&place);
        // SAFETY: only reads which window is in front.
        let front = || unsafe { GetForegroundWindow() }.0 as isize;
        let before_front = front();
        // First without the click, that makes Chrome come to the front.
        for touch in [false, true] {
            // SAFETY: asks the page to put its own cursor in the field.
            let ready = if touch { mail::click(page, x, y) } else { unsafe { live.SetFocus() }.is_ok() };
            std::thread::sleep(Duration::from_millis(40));
            let sent = ready && mail::text(page, text);
            let mut arrived = false;
            // A long text takes longer to show, and a second try would mix the two.
            for _ in 0..if sent { 24 + text.chars().count() / 3 } else { 0 } {
                std::thread::sleep(Duration::from_millis(25));
                arrived = read() == plain(text);
                if arrived || (read() != before && touch) {
                    break;
                }
            }
            if front() != before_front && before_front != root.0 as isize {
                if let Some(window) = desk::windows().into_iter().find(|w| w.handle == before_front && !w.minimized) {
                    let _ = desk::bring(&window);
                }
            }
            if arrived {
                self.wrote = Some(root.0 as isize);
                return Ok(());
            }
            // A part arrived: another try would write it twice.
            if read() != before {
                break;
            }
        }
        if read() == before { Err(needed("a página ignorou")) } else { Err(Hand::Failed(format!("o campo ficou com outro texto, de {} letras", read().chars().count()))) }
    }

    fn enter_behind(&mut self, window: &WindowRef) -> Result<(), Hand> {
        let root = handle(&window.id).filter(|root| self.wrote.take() == Some(root.0 as isize)).ok_or(Hand::Needed("não escrevi aqui".into()))?;
        let page = mail::page(root).ok_or(Hand::Needed("não é uma página".into()))?;
        if Self::paged(window).is_some() && self.web.enter() == Ok(true) {
            return Ok(());
        }
        if mail::key(page, 13) { Ok(()) } else { Err(Hand::Needed("a página não recebeu".into())) }
    }

    fn note(&mut self, place: Option<&Rect>, text: &str) {
        self.stage.note(place, text);
    }

    fn check(&mut self, text: &str) {
        self.stage.check(text);
    }

    fn wipe(&mut self) {
        self.stage.wipe();
    }

    fn table(&mut self, observation: &Observation, cell: &str, text: &str) -> Result<(), String> {
        let window = &observation.window;
        if !cell.is_empty() {
            let named = |e: &&AccessibleElement| matches!(e.role.as_str(), "Edit" | "ComboBox") && ["caixa de nome", "name box"].iter().any(|name| normalize(&e.name).contains(name));
            let place = observation.elements.iter().find(named).ok_or("não achei a caixa que diz a célula; abra a planilha na frente")?;
            let root = handle(&window.id).ok_or("a janela fechou")?;
            let quiet = self.quiet.as_ref().ok_or("sem acessibilidade")?;
            let live = quiet.find(root, &place.id)?;
            self.at_front(window)?;
            // SAFETY: gives the keyboard to the field of the program that is in front.
            unsafe { live.SetFocus() }.map_err(|_| "a planilha não deixou escolher a célula")?;
            std::thread::sleep(Duration::from_millis(80));
            hands::key(self.started, "ctrl+a")?;
            self.type_text(window, cell)?;
            hands::key(self.started, "enter")?;
            std::thread::sleep(Duration::from_millis(150));
        }
        let before = crate::clip::read().ok().flatten();
        crate::clip::write(text)?;
        let done = self.key(window, "ctrl+v");
        // The program takes a moment to read what is copied.
        std::thread::sleep(Duration::from_millis(500));
        if let Some(before) = before {
            let _ = crate::clip::write(&before);
        }
        done
    }

    fn print(&mut self, place: Option<&Rect>) -> Result<String, String> {
        let pictures = files::known().into_iter().find(|(name, _)| *name == "imagens").map(|(_, path)| path).ok_or("não achei a pasta Imagens")?;
        let folder = ["Capturas de tela", "Screenshots"].iter().map(|name| pictures.join(name)).find(|path| path.is_dir()).unwrap_or_else(|| pictures.join("Capturas de tela"));
        std::fs::create_dir_all(&folder).map_err(|_| "não consegui abrir a pasta Imagens")?;
        // SAFETY: only reads the clock.
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let name = format!("Print {:04}-{:02}-{:02} {:02}{:02}{:02}-{:03}.png", now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond, now.wMilliseconds);
        // The window may still be coming to the front.
        if place.is_some() {
            std::thread::sleep(Duration::from_millis(250));
        }
        crate::sight::print(HWND(FRONT.load(Ordering::Relaxed) as *mut c_void), &folder.join(&name), place)?;
        Ok(format!("Print copiado e salvo em Imagens: {name}. Para colar, diga \"cole aqui\" ou Ctrl+V."))
    }

    fn search(&mut self, window: Option<&WindowRef>, name: &str, words: &str) -> Result<String, String> {
        Ok(crate::sheet::search(&crate::sheet::rows(&spreadsheet(window, name)?, None)?, words))
    }

    fn sheet(&mut self, window: Option<&WindowRef>, name: &str, order: &str) -> Result<String, String> {
        let from = spreadsheet(window, name)?;
        let (path, said) = crate::sheet::organize(&from, order)?;
        if path.as_os_str().is_empty() {
            return Ok(format!("Em {}, {said}.", from.file_name().and_then(|name| name.to_str()).unwrap_or("sua planilha")));
        }
        self.remember();
        launch(&path)?;
        Ok(format!("Criei e abri {} ({said}). O original não mudou.", path.file_name().and_then(|name| name.to_str()).unwrap_or("a planilha")))
    }

    fn create_sheet(&mut self, name: &str, text: &str, chart: bool) -> Result<String, String> {
        let folder = files::known().into_iter().find(|(name, _)| *name == "documentos").map(|(_, path)| path).ok_or("não achei a pasta Documentos")?;
        let (path, said) = crate::sheet::create(&folder, name, text, chart)?;
        self.remember();
        launch(&path)?;
        Ok(format!("Criei e abri {} em Documentos ({said}).", path.file_name().and_then(|name| name.to_str()).unwrap_or("a planilha")))
    }

    fn pages(&mut self, names: &[String], order: &str) -> Result<String, String> {
        let folders = folders();
        let list: Vec<PathBuf> = names.iter().map(|name| papers::find_among(name, &folders, &["pdf"]).ok_or(format!("não achei o PDF {name}"))).collect::<Result<_, _>>()?;
        let new = crate::pages::work(&list, order)?;
        let name = |path: &PathBuf| path.file_name().and_then(|name| name.to_str()).unwrap_or("o PDF").to_string();
        Ok(match &new[..] {
            [one] => format!("Criei {}. Os originais não mudaram.", name(one)),
            many => format!("Criei {} arquivos, de {} a {}. O original não mudou.", many.len(), name(&many[0]), name(&many[many.len() - 1])),
        })
    }

    fn transcribe(&mut self, name: &str) -> Result<String, String> {
        let path = if name.is_empty() {
            let downloads = files::known().into_iter().find(|(name, _)| *name == "downloads").map(|(_, path)| path).ok_or("não achei a pasta Downloads")?;
            papers::newest_among(&downloads, &crate::audio::KINDS).ok_or("não há áudio em Downloads; baixe a mensagem de voz primeiro")?
        } else {
            papers::find_among(name, &folders(), &crate::audio::KINDS).ok_or(format!("não achei o áudio {name}"))?
        };
        let program = std::env::current_exe().ok().and_then(|path| Some(path.parent()?.join("voz").join("ouvido.exe"))).ok_or("não achei o reconhecimento de voz")?;
        let models = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("não achei a pasta do assistente")?).join("OSSK Assistente").join("modelo");
        let model = [crate::voice::FRESH, crate::voice::CAREFUL, crate::voice::QUICK].into_iter().find(|model| models.join(model.name).is_file());
        let model = model.ok_or("falta o modelo de voz deste computador; desligue \"Voz pelo ChatGPT\" uma vez e ligue o microfone para baixar")?;
        let samples = crate::audio::samples(&path)?;
        let mut ears = crate::voice::Ears::open(&program, &models, &model)?;
        let mut out = String::new();
        for part in crate::audio::parts(&samples) {
            if hands::STOP.now() != self.started {
                return Err("parado".into());
            }
            out.push_str(&ears.transcribe(part)?);
            out.push(' ');
        }
        if out.trim().is_empty() { Err("não entendi nenhuma palavra nesse áudio".into()) } else { Ok(out.trim().into()) }
    }

    fn rename(&mut self, name: &str, to: &str) -> Result<String, String> {
        let from = papers::find_any(name, &folders()).ok_or(format!("não achei o arquivo {name}"))?;
        let (from, to) = files::rename(&from, to)?;
        let said = format!("Agora se chama {}. Para voltar, diga \"desfaça\".", to.file_name().and_then(|name| name.to_str()).unwrap_or("assim"));
        self.moves = vec![(from, to)];
        Ok(said)
    }

    fn hover(&mut self, observation: &Observation, index: usize) -> Result<(), String> {
        let wanted = observation.elements.get(index).ok_or("alvo desconhecido")?;
        let root = handle(&observation.window.id).ok_or("a janela fechou")?;
        let page = mail::page(root).ok_or("essa janela não é uma página")?;
        let place = if crate::web::mine(&wanted.id) { Some(wanted.bounds.clone()) } else { Quiet::bounds(&self.quiet.as_ref().ok_or("sem acessibilidade")?.find(root, &wanted.id)?) };
        let (x, y) = place.map(|place| hands::center(&place)).ok_or("a mensagem não está à vista")?;
        if mail::hover(page, x, y) { Ok(()) } else { Err("a página não recebeu o mouse".into()) }
    }

    fn restore(&mut self, window: &Window) -> Result<(), String> {
        desk::restore(window)
    }

    fn document(&mut self, name: &str) -> Result<String, String> {
        let path = if name.is_empty() {
            let downloads = files::known().into_iter().find(|(name, _)| *name == "downloads").map(|(_, path)| path).ok_or("não achei a pasta Downloads")?;
            papers::newest(&downloads).ok_or("não há documento em Downloads")?
        } else {
            papers::find_any(name, &folders()).ok_or(format!("não achei o arquivo {name}"))?
        };
        self.remember();
        launch(&path)?;
        Ok(path.file_name().and_then(|name| name.to_str()).unwrap_or(name).into())
    }

    fn ticks(&mut self, observation: &Observation) -> Vec<(usize, bool)> {
        if observation.elements.first().is_some_and(|e| crate::web::mine(&e.id)) {
            return self.web.ticks(observation);
        }
        if !observation.elements.iter().any(|e| matches!(e.role.as_str(), "CheckBox" | "RadioButton")) {
            return Vec::new();
        }
        let list = handle(&observation.window.id).and_then(|root| Some(self.quiet.as_ref()?.ticks(root))).unwrap_or_default();
        observation.elements.iter().enumerate().filter_map(|(index, e)| Some((index, list.iter().find(|(id, _)| *id == e.id)?.1))).collect()
    }

    fn close_tabs(&mut self, window: &Window, name: &str) -> Result<usize, String> {
        if let Some(root) = Self::paged_window(window) {
            let tabs = self.web.tabs(root)?;
            let list: Vec<i64> = tabs.iter().filter(|tab| crate::places::resembles(name, &tab.title) || crate::places::same_site(name, &tab.url)).map(|tab| tab.id).collect();
            if list.len() == tabs.len() {
                // Without a tab the window would close.
                self.web.open(root, "https://www.google.com/")?;
            }
            if !list.is_empty() {
                self.web.close(root, &list)?;
            }
            return Ok(list.len());
        }
        let quiet = self.quiet.as_ref().ok_or("sem acessibilidade")?;
        let mut count = 0;
        while count < 60 && hands::STOP.now() == self.started {
            match quiet.close_tab(desk::hwnd(window), name, true) {
                Ok(Some(_)) => count += 1,
                Ok(None) => break,
                Err(why) if count == 0 => return Err(why),
                Err(_) => break,
            }
        }
        Ok(count)
    }

    fn read_text(&mut self, window: Option<&WindowRef>, name: &str) -> Result<String, String> {
        if !name.is_empty() {
            return papers::read(&papers::find(name, &folders()).ok_or(format!("não achei {name} em Downloads, Documentos nem na área de trabalho"))?);
        }
        let window = window.ok_or("nenhuma janela na frente")?;
        let root = handle(&window.id).ok_or("a janela fechou")?;
        if let Some((url, text)) = Self::paged(window).and_then(|root| self.web.text(root).ok()) {
            if !url.to_lowercase().ends_with(".pdf") && text.trim().len() > 20 {
                return Ok(text);
            }
        }
        let quiet = self.quiet.as_ref().ok_or("sem acessibilidade")?;
        // A PDF of this computer, in Chrome or in its own program.
        let address = if BROWSERS.contains(&window.process.to_lowercase().as_str()) { quiet.page(root).and_then(|(_, address)| address) } else { None };
        let file = address.filter(|address| address.to_lowercase().ends_with(".pdf")).and_then(|address| files::from_url(&address)).filter(|path| path.is_file());
        let named = || {
            window
                .title
                .to_lowercase()
                .find(".pdf")
                .and_then(|end| window.title.get(..end + 4))
                .and_then(|name| papers::find(name.rsplit(['\\', '/']).next()?.trim_start_matches(['*', ' ']), &folders()))
        };
        if let Some(path) = file.or_else(named) {
            return papers::read(&path);
        }
        quiet.whole_text(root).ok_or("essa janela não informa o texto; use olhar".into())
    }

    fn open_item(&mut self, name: &str) -> Result<String, String> {
        let public = std::env::var_os("PUBLIC").map(|path| PathBuf::from(path).join("Desktop"));
        let desktops = files::known().into_iter().filter(|(name, _)| *name == "area de trabalho").map(|(_, path)| path).chain(public);
        let wanted = crate::places::sound(name);
        let mut found: Vec<(bool, PathBuf)> = desktops
            .flat_map(|folder| std::fs::read_dir(folder).into_iter().flatten().flatten())
            .filter_map(|entry| {
                let title = crate::places::sound(entry.path().file_stem()?.to_str()?);
                (title == wanted || format!(" {title} ").contains(&format!(" {wanted} "))).then(|| (title != wanted, entry.path()))
            })
            .collect();
        found.sort();
        let path = match &found[..] {
            [] => return Err(format!("não achei {name} na área de trabalho")),
            [(_, one)] | [(false, one), ..] => one.clone(),
            _ => return Err(format!("há mais de um ícone com {name}; diga o nome inteiro")),
        };
        self.remember();
        Command::new(system("explorer.exe")).arg(&path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "o Windows não abriu")?;
        Ok(name.into())
    }

    fn scroll(&mut self, window: &WindowRef, down: bool, amount: u32) -> Result<(), String> {
        let hwnd = self.at_front(window)?;
        let mut area = RECT::default();
        // SAFETY: writes to a local value.
        unsafe { GetWindowRect(hwnd, &raw mut area) }.map_err(|_| "a janela fechou")?;
        let place = Rect { x: area.left, y: area.top, width: (area.right - area.left).max(0) as u32, height: (area.bottom - area.top).max(0) as u32 };
        self.stage.step_aside(&place);
        hands::scroll(self.started, hands::center(&place), down, amount)
    }

    fn open_app(&mut self, name: &str) -> Result<String, String> {
        let app = {
            let apps = self.apps.lock().map_err(|_| "lista de programas indisponível")?;
            if apps.is_empty() {
                return Err("ainda estou carregando a lista de programas".into());
            }
            local::choose_app(&apps, name).cloned().ok_or(format!("não achei o programa {name}"))?
        };
        self.remember();
        start("explorer.exe", &[&format!(r"shell:AppsFolder\{}", app.1)])?;
        Ok(app.0)
    }

    fn key_behind(&mut self, window: &WindowRef, keys: &str) -> Result<(), Hand> {
        let needed = || Hand::Needed(String::new());
        let root = Self::paged(window).ok_or_else(needed)?;
        let done = match keys {
            "f5" | "ctrl+r" => self.web.go(root, "recarregar"),
            "alt+esquerda" => self.web.go(root, "voltar"),
            "alt+direita" => self.web.go(root, "avancar"),
            "ctrl+shift+t" => self.web.go(root, "reabrir"),
            "pagedown" | "pageup" => return self.web.scroll(root, keys == "pagedown", 7),
            _ => return Err(needed()),
        };
        done.map_err(|_| needed())
    }

    fn open_site(&mut self, address: &str) -> Result<(), String> {
        // In the Chrome that is on top, the page opens at once.
        let chrome = desk::windows().into_iter().find(|w| w.process == "chrome.exe" && !w.minimized);
        if let Some((window, root)) = chrome.and_then(|window| Some((window.clone(), Self::paged_window(&window)?))) {
            if self.web.open(root, address).is_ok() {
                self.opened_in(&window);
                return Ok(());
            }
        }
        self.remember();
        start(r"System32\rundll32.exe", &["url.dll,FileProtocolHandler", address])
    }

    fn switch(&mut self, name: &str) -> Result<(), String> {
        let wanted = normalize(name);
        let window = self
            .driver
            .list_windows()
            .map_err(explain)?
            .into_iter()
            .find(|w| !wanted.is_empty() && !crate::guard::private_window(w) && normalize(&w.title).contains(&wanted))
            .ok_or("não achei essa janela aberta")?;
        let hwnd = self.at_front(&window)?;
        self.lent = None;
        FRONT.store(hwnd.0 as isize, Ordering::Relaxed);
        Ok(())
    }

    fn show(&mut self, place: &Rect, text: &str) {
        self.stage.show(place, text);
    }

    fn shares(&self) -> bool {
        true
    }

    fn quietly(&mut self, observation: &Observation, index: usize, text: Option<&str>) -> Result<(), Hand> {
        let needed = |why: &str| Hand::Needed(why.into());
        if let Some(wanted) = observation.elements.get(index).filter(|e| crate::web::mine(&e.id)) {
            let root = handle(&observation.window.id).ok_or(needed("janela desconhecida"))?;
            self.point(root, &wanted.bounds);
            if hands::STOP.now() != self.started {
                return Err(Hand::Failed("parado".into()));
            }
            if let Some(text) = text {
                let before = self.web.written(&wanted.id).unwrap_or_default();
                self.web.write(&wanted.id, text, guard::replaces(&wanted.role, &wanted.name, &before))?;
                self.wrote = Some(root.0 as isize);
                return Ok(());
            }
            let changed = self.web.press(&wanted.id)?;
            // A line that only obeys a real mouse. A button may have worked without a sign,
            // and a second click would do it twice.
            if !changed && matches!(wanted.role.as_str(), "ListItem" | "DataItem" | "TreeItem" | "Custom") && wanted.bounds.width > 0 {
                let (x, y) = hands::center(&wanted.bounds);
                if let Some(page) = mail::page(root) {
                    mail::click(page, x, y);
                }
            }
            return Ok(());
        }
        let quiet = self.quiet.as_ref().ok_or(needed("sem acessibilidade"))?;
        let wanted = observation.elements.get(index).ok_or(needed("alvo desconhecido"))?;
        let root = handle(&observation.window.id).ok_or(needed("janela desconhecida"))?;
        let live = quiet.find(root, &wanted.id).map_err(|why| needed(&why))?;
        // SAFETY: reads the name of the control again: the screen may have changed.
        let name = unsafe { live.CurrentName() }.map(|name| tree::clean_name(&String::from_utf16_lossy(&name))).unwrap_or_default();
        if name != wanted.name {
            return Err(Hand::Failed("a tela mudou".into()));
        }
        if let Some(place) = Quiet::bounds(&live) {
            self.point(root, &place);
            std::thread::sleep(Duration::from_millis(hands::pace(120)));
        }
        if hands::STOP.now() != self.started {
            return Err(Hand::Failed("parado".into()));
        }
        match text {
            Some(text) => quiet.write(&live, text, guard::replaces(&wanted.role, &wanted.name, &quiet.value(&live).unwrap_or_default())),
            // The lines of a page say that they were chosen and do nothing: only the mouse
            // that the page sees opens a conversation.
            None if matches!(wanted.role.as_str(), "ListItem" | "DataItem" | "TreeItem" | "Custom" | "Group") && mail::page(root).is_some() => {
                let names = |o: &Observation| o.elements.iter().map(|e| (e.role.clone(), e.name.clone(), e.bounds.clone())).collect::<Vec<_>>();
                let before = self.driver.observe(&observation.window.id).map(|o| names(&o)).unwrap_or_default();
                let pressed = quiet.press(&live);
                if matches!(pressed, Err(Hand::Failed(_))) {
                    return pressed;
                }
                let changed = |driver: &WindowsDriver, time: u64| {
                    let until = Instant::now() + Duration::from_millis(time);
                    loop {
                        if driver.observe(&observation.window.id).is_ok_and(|o| names(&o) != before) {
                            return true;
                        }
                        if Instant::now() > until {
                            return false;
                        }
                        std::thread::sleep(Duration::from_millis(60));
                    }
                };
                if pressed.is_ok() && changed(&self.driver, 350) {
                    return Ok(());
                }
                let page = mail::page(root).ok_or(needed("a página fechou"))?;
                let (x, y) = Quiet::bounds(&live).map(|place| hands::center(&place)).ok_or(needed("não está à vista"))?;
                // SAFETY: only reads which window is in front.
                let front = unsafe { GetForegroundWindow() }.0 as isize;
                let sent = mail::click(page, x, y);
                let done = sent && changed(&self.driver, 700);
                // SAFETY: as above.
                if front != root.0 as isize && unsafe { GetForegroundWindow() }.0 as isize != front {
                    if let Some(window) = desk::windows().into_iter().find(|w| w.handle == front && !w.minimized) {
                        let _ = desk::bring(&window);
                    }
                }
                if done { Ok(()) } else { Err(needed("a página ignorou o clique")) }
            }
            None => quiet.press(&live),
        }
    }

    fn quiet_scroll(&mut self, window: &WindowRef, down: bool, amount: u32) -> Result<(), Hand> {
        let root = handle(&window.id).ok_or(Hand::Needed("janela desconhecida".into()))?;
        if Self::paged(window).is_some() {
            match self.web.scroll(root, down, amount) {
                Err(Hand::Needed(_)) => {}
                done => return done,
            }
        }
        let scrollers = self.quiet.as_ref().and_then(|quiet| quiet.scrollers(root).ok()).unwrap_or_default();
        let (scroller, (from, _), hidden) = scrollers.iter().find_map(|s| Some((s, s.position()?, s.hidden()?))).ok_or(Hand::Needed("nada que role por trás".into()))?;
        self.point(root, &scroller.bounds);
        if amount == u32::MAX {
            return scroller.go(if down { 100.0 } else { 0.0 }).map_err(Hand::Failed);
        }
        let total = f64::from(amount) * 100.0 / hidden * 100.0 * if down { 1.0 } else { -1.0 };
        for step in 1..=16 {
            if hands::STOP.now() != self.started {
                return Err(Hand::Failed("parado".into()));
            }
            // Fast at first and soft at the end.
            let part = 1.0 - (1.0 - f64::from(step) / 16.0).powi(3);
            scroller.go(from + total * part).map_err(Hand::Failed)?;
            std::thread::sleep(Duration::from_millis(hands::pace(16)));
        }
        Ok(())
    }

    fn windows(&mut self) -> Vec<Window> {
        desk::windows()
    }

    fn profiles(&mut self) -> Vec<Profile> {
        desk::profiles()
    }

    fn monitors(&mut self) -> Vec<Monitor> {
        desk::monitors()
    }

    fn enter(&mut self, window: &Window) -> Result<WindowRef, String> {
        let now = desk::windows().into_iter().find(|w| w.handle == window.handle && w.process == window.process).ok_or("a janela fechou")?;
        if now.minimized {
            desk::uncover(&now);
        }
        let prefix = format!("hwnd-{:x}-", window.handle as usize);
        self.driver.list_windows().map_err(explain)?.into_iter().find(|w| w.id.starts_with(&prefix)).ok_or("não consegui abrir a janela minimizada".into())
    }

    fn copied(&mut self) -> Result<Option<String>, String> {
        crate::clip::read()
    }

    fn picture(&mut self, window: &WindowRef) -> Option<Picture> {
        crate::sight::take(handle(&window.id)?, &std::env::temp_dir().join(format!("ossk-olhar-{}.jpg", std::process::id())))
    }

    fn sees(&self) -> bool {
        true
    }

    fn pointer(&mut self) -> Option<(i32, i32)> {
        let mut at = POINT::default();
        // SAFETY: writes to a local value.
        unsafe { GetCursorPos(&raw mut at) }.ok()?;
        Some((at.x, at.y))
    }

    fn copy_text(&mut self, text: &str) -> Result<(), String> {
        crate::clip::write(text)
    }

    fn results(&mut self) {
        std::thread::sleep(Duration::from_millis(500));
    }

    fn tabs(&mut self, window: &Window, choose: Option<&str>) -> Result<Vec<String>, String> {
        if let Some(root) = Self::paged_window(window) {
            let tabs = self.web.tabs(root)?;
            if let Some(name) = choose {
                let fits = |tab: &&crate::web::Tab| crate::places::resembles(name, &tab.title) || crate::places::same_site(name, &tab.url);
                let id = tabs.iter().find(fits).map(|tab| tab.id).ok_or("não achei essa aba")?;
                self.web.choose(root, id)?;
            }
            return Ok(tabs.into_iter().map(|tab| tab.title).collect());
        }
        self.quiet.as_ref().ok_or("sem acessibilidade")?.tabs(desk::hwnd(window), choose)
    }

    fn files(&mut self, job: &Job) -> Result<Option<String>, String> {
        let here = desk::windows().iter().filter(|w| w.process == "explorer.exe" && !w.minimized).find_map(|w| files::explorer_folder(w.handle));
        let known = files::known();
        let open = "abra primeiro, no Explorador, a pasta onde os arquivos estão";
        match job {
            Job::Open(name) => {
                let path = files::find_folder(name, here.as_deref(), &known)?;
                self.remember();
                let system = std::env::var_os("SYSTEMROOT").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
                Command::new(system.join("explorer.exe")).arg(&path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "o Explorador não abriu")?;
                Ok(Some(format!("Abri {}.", path.file_name().and_then(|name| name.to_str()).unwrap_or(name))))
            }
            Job::Move { what, to } => {
                let here = here.ok_or(open)?;
                let target = files::find_folder(to, Some(&here), &known)?;
                let Some((moves, said)) = files::carry(&here, what, &target)? else { return Ok(None) };
                self.moves = moves;
                Ok(Some(said))
            }
            Job::Tidy => {
                let folder = known.iter().find(|(name, _)| *name == "downloads").map(|(_, path)| path.clone()).ok_or("não achei a pasta Downloads")?;
                let (moves, said) = files::tidy(&folder)?;
                self.moves = moves;
                Ok(Some(said))
            }
            Job::Create(name) => {
                let path = files::create(&here.ok_or(open)?, name)?;
                Ok(Some(format!("Criei a pasta {}.", path.file_name().and_then(|name| name.to_str()).unwrap_or(name))))
            }
            Job::Undo if self.moves.is_empty() => Err("não há mudança de arquivos para desfazer".into()),
            Job::Undo => Ok(Some(files::undo(std::mem::take(&mut self.moves)))),
        }
    }

    fn resize(&mut self, window: &Window, size: local::Size) -> Result<(), String> {
        desk::resize(window, size)
    }

    fn today(&mut self) -> Option<Today> {
        // SAFETY: only reads the clock.
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        Some(Today { year: now.wYear.into(), month: now.wMonth.into(), day: now.wDay.into(), hour: now.wHour.into(), minute: now.wMinute.into() })
    }

    fn panel(&mut self, address: &str) -> Result<(), String> {
        if !easy::PANELS.iter().any(|(_, known)| *known == address) {
            return Err("não conheço essa página".into());
        }
        self.remember();
        start(r"System32\rundll32.exe", &["url.dll,FileProtocolHandler", address])
    }

    fn lock(&mut self) -> Result<(), String> {
        start(r"System32\rundll32.exe", &["user32.dll,LockWorkStation"])
    }

    fn links(&mut self, observation: &Observation) -> Vec<(usize, String)> {
        observation.elements.iter().enumerate().filter(|(_, e)| crate::web::mine(&e.id)).filter_map(|(index, e)| Some((index, self.web.link(&e.id)?))).collect()
    }

    fn address(&mut self, window: &WindowRef) -> Option<String> {
        self.web.url(Self::paged(window)?)
    }

    fn open_tab_of(&mut self, host: &str) -> bool {
        let chrome = desk::windows().into_iter().find(|w| w.process == "chrome.exe" && !w.minimized);
        let Some((window, root)) = chrome.and_then(|window| Some((window.clone(), Self::paged_window(&window)?))) else { return false };
        let of = |url: &str| url.split_once("://").map(|(_, rest)| rest.split('/').next().unwrap_or_default()).is_some_and(|found| found.strip_prefix("www.").unwrap_or(found) == host);
        let Some(tab) = self.web.tabs(root).ok().and_then(|tabs| tabs.iter().find(|tab| tab.active && of(&tab.url)).or(tabs.iter().find(|tab| of(&tab.url))).map(|tab| tab.id)) else { return false };
        if self.web.choose(root, tab).is_err() {
            return false;
        }
        self.opened_in(&window);
        true
    }

    fn step_tab(&mut self, window: &Window, forward: bool) -> Result<String, String> {
        if let Some(root) = Self::paged_window(window) {
            let tabs = self.web.tabs(root)?;
            let at = tabs.iter().position(|tab| tab.active).ok_or("não achei a aba atual")?;
            let next = &tabs[(at + if forward { 1 } else { tabs.len() - 1 }) % tabs.len()];
            self.web.choose(root, next.id)?;
            return Ok(next.title.clone());
        }
        self.quiet.as_ref().ok_or("sem acessibilidade")?.step_tab(desk::hwnd(window), forward)
    }

    fn sound(&mut self, sound: local::Sound) -> Result<(), String> {
        hands::sound(sound)
    }

    fn move_files(&mut self, window: &WindowRef, names: &[String], folder: &str) -> Result<String, String> {
        let window = handle(&window.id).ok_or("janela desconhecida")?;
        let here = crate::files::explorer_folder(window.0 as isize).ok_or("não consegui saber qual pasta está aberta")?;
        crate::files::organize(&here, names, folder)
    }

    fn close_tab(&mut self, window: &Window, name: &str) -> Result<Option<String>, String> {
        if let Some(root) = Self::paged_window(window) {
            let tabs = self.web.tabs(root)?;
            let Some(id) = crate::web::pick(&tabs, name)? else { return Ok(None) };
            if tabs.len() == 1 {
                return Err("é a única aba, e fechá-la fecharia o navegador".into());
            }
            self.web.close(root, &[id])?;
            return Ok(tabs.into_iter().find(|tab| tab.id == id).map(|tab| tab.title));
        }
        self.quiet.as_ref().ok_or("sem acessibilidade")?.close_tab(desk::hwnd(window), name, false)
    }

    fn written(&mut self, observation: &Observation, index: usize) -> Option<String> {
        let quiet = self.quiet.as_ref()?;
        let wanted = observation.elements.get(index)?;
        if crate::web::mine(&wanted.id) {
            return self.web.written(&wanted.id).filter(|text| *text != wanted.name);
        }
        let live = quiet.find(handle(&observation.window.id)?, &wanted.id).ok()?;
        quiet.value(&live).map(|text| text.trim().to_string()).filter(|text| *text != wanted.name)
    }

    fn copy_link(&mut self, observation: &Observation, index: usize) -> Result<(), String> {
        let wanted = observation.elements.get(index).ok_or("alvo desconhecido")?;
        let written = wanted.name.split_whitespace().map(|word| word.trim_matches(['(', ')', '<', '>', '"', ',', '.'])).find(|word| guard::is_link(word)).map(Into::into);
        let inside = || {
            if crate::web::mine(&wanted.id) {
                return self.web.link(&wanted.id).filter(|address| guard::is_link(address));
            }
            let quiet = self.quiet.as_ref()?;
            let live = quiet.find(handle(&observation.window.id)?, &wanted.id).ok()?;
            quiet.value(&live).filter(|address| guard::is_link(address))
        };
        crate::clip::write(&written.or_else(inside).ok_or("esse controle não tem um link")?)
    }

    fn copy_address(&mut self, window: &WindowRef) -> Result<(), String> {
        if let Some(address) = Self::paged(window).and_then(|root| self.web.url(root)).filter(|address| guard::is_link(address)) {
            return crate::clip::write(&address);
        }
        let (root, quiet) = (handle(&window.id).ok_or("a janela fechou")?, self.quiet.as_ref().ok_or("sem acessibilidade")?);
        for _ in 0..8 {
            if let Some(address) = quiet.page(root).and_then(|(_, address)| address).filter(|address| guard::is_link(address)) {
                return crate::clip::write(&address);
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        Err("não consegui ler o endereço dessa página".into())
    }

    fn knows_app(&mut self, name: &str) -> bool {
        self.apps.lock().is_ok_and(|apps| apps.is_empty() || local::choose_app(&apps, name).is_some())
    }

    fn bring(&mut self, window: &Window) -> Result<(), String> {
        self.lent = None;
        desk::bring(window)
    }

    fn move_window(&mut self, window: &Window, monitor: &Monitor) -> Result<(), String> {
        desk::move_to(window, monitor)
    }

    fn close_window(&mut self, window: &Window) -> Result<(), String> {
        desk::close(window)
    }

    fn minimize(&mut self, window: &Window) {
        desk::minimize(window);
    }

    fn open_profile(&mut self, profile: &Profile, address: Option<&str>) -> Result<(), String> {
        let same = |w: &Window| w.profile.as_ref().is_some_and(|folder| folder.replace(' ', "") == profile.folder.replace(' ', ""));
        if let (Some(address), Some(window)) = (address, desk::windows().into_iter().find(|w| same(w) && !w.minimized)) {
            if Self::paged_window(&window).is_some_and(|root| self.web.open(root, address).is_ok()) {
                self.opened_in(&window);
                return Ok(());
            }
        }
        self.remember();
        let chrome = desk::chrome().ok_or("não achei o Chrome instalado")?;
        let folder = format!("--profile-directory={}", profile.folder);
        // Without an address, a new window; with it, a page in the window that is open.
        let args = [folder.as_str(), address.unwrap_or("--new-window")];
        Command::new(chrome).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(|_| "o Chrome não abriu".into())
    }

    fn opened(&mut self) -> Option<Window> {
        self.fresh.take()
    }

    fn present(&mut self, window: &Window) -> bool {
        !hands::typing() && desk::bring(window).is_ok()
    }

    fn yielded(&mut self) -> Option<bool> {
        let _ = hands::taken().then(|| self.stage.person_took());
        hands::yielded(self.started)
    }

    fn settle(&mut self, opened: bool) {
        if std::mem::take(&mut self.web.settled) {
            return std::thread::sleep(Duration::from_millis(15));
        }
        if !opened {
            return std::thread::sleep(Duration::from_millis(hands::pace(320).max(50)));
        }
        let front = FRONT.load(Ordering::Relaxed);
        let deadline = Instant::now() + Duration::from_secs(7);
        while Instant::now() < deadline && hands::STOP.now() == self.started {
            let windows = desk::windows();
            if let Some(window) = windows.iter().find(|w| !self.before.contains(&w.handle)) {
                self.fresh = Some(window.clone());
                break;
            }
            // It was already open, and came forward by itself.
            let now = FRONT.load(Ordering::Relaxed);
            // The page may also open in the window that was in front.
            if now != front || (!self.title.is_empty() && front_title() != self.title) {
                self.fresh = windows.into_iter().find(|w| w.handle == now);
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(hands::pace(200)));
    }
}

/// Where the documents of a person are, the folder that is open first.
fn folders() -> Vec<PathBuf> {
    let here = desk::windows().iter().filter(|w| w.process == "explorer.exe" && !w.minimized).find_map(|w| files::explorer_folder(w.handle));
    let mut list: Vec<PathBuf> =
        here.into_iter().chain(files::known().into_iter().filter(|(name, _)| matches!(*name, "downloads" | "documentos" | "area de trabalho")).map(|(_, path)| path)).collect();
    list.dedup();
    list
}

/// The spreadsheet that was named, or the one that a window shows by its title.
fn spreadsheet(window: Option<&WindowRef>, name: &str) -> Result<PathBuf, String> {
    let find = |name: &str| papers::find_among(name, &folders(), &crate::sheet::KINDS);
    if !name.is_empty() {
        return find(name).ok_or(format!("não achei a planilha {name} em Downloads, Documentos nem na área de trabalho"));
    }
    let titles = window.map(|w| w.title.clone()).into_iter().chain(desk::windows().into_iter().map(|w| w.title));
    titles
        .filter(|title| [".csv", ".xls", "excel", "planilhas", "sheets", "calc"].iter().any(|word| title.to_lowercase().contains(word)))
        .find_map(|title| find(title.split(" - ").next()?.trim_start_matches(['*', ' '])))
        .ok_or("não sei qual é o arquivo da planilha; diga o nome dele".into())
}

/// Opens a document in the program that the person uses for it.
fn launch(path: &std::path::Path) -> Result<(), String> {
    if !papers::is_document(path) {
        return Err("só abro documentos, não programas".into());
    }
    Command::new(system("explorer.exe")).arg(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(|_| "o Windows não abriu".into())
}

fn system(program: &str) -> PathBuf {
    std::env::var_os("SYSTEMROOT").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join(program)
}

fn start(program: &str, args: &[&str]) -> Result<(), String> {
    Command::new(system(program)).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(|_| "não consegui abrir".into())
}

/// Programs of the Start menu, including the ones from the Store.
pub fn load_apps(apps: &Apps) {
    let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-StartApps | ForEach-Object { $_.Name + \"`t\" + $_.AppID }";
    let output =
        Command::new(system(r"System32\WindowsPowerShell\v1.0\powershell.exe")).args(["-NoProfile", "-NonInteractive", "-Command", script]).creation_flags(0x0800_0000).stdin(Stdio::null()).output();
    if let (Ok(output), Ok(mut apps)) = (output, apps.lock()) {
        *apps = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.trim_start_matches('\u{feff}').split_once('\t'))
            .map(|(name, id)| (name.trim().to_string(), id.trim().to_string()))
            .collect();
    }
}

fn front_title() -> String {
    let mut title = [0_u16; 300];
    // SAFETY: writes to a local value.
    let size = unsafe { GetWindowTextW(HWND(FRONT.load(Ordering::Relaxed) as *mut c_void), &mut title) }.max(0) as usize;
    String::from_utf16_lossy(&title[..size])
}

fn popup_windows(main: HWND) -> Vec<HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> BOOL {
        // SAFETY: the vector below is alive during EnumWindows, on this thread.
        unsafe { &mut *(list.0 as *mut Vec<HWND>) }.push(hwnd);
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    let mut owner = 0;
    // SAFETY: see `collect`. The other calls only read the state of windows.
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&raw mut all as isize));
        GetWindowThreadProcessId(main, Some(&raw mut owner));
    }
    all.into_iter()
        .filter(|hwnd| {
            let (mut pid, mut cloaked, mut area) = (0, 0_u32, RECT::default());
            // SAFETY: writes to local values of the right size.
            unsafe {
                GetWindowThreadProcessId(*hwnd, Some(&raw mut pid));
                pid == owner
                    && *hwnd != main
                    && IsWindowVisible(*hwnd).as_bool()
                    && (GetWindowTextLengthW(*hwnd) == 0 || is_menu(*hwnd))
                    && DwmGetWindowAttribute(*hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4).is_ok()
                    && cloaked == 0
                    && GetWindowRect(*hwnd, &raw mut area).is_ok()
                    && area.right - area.left > 30
                    && area.bottom - area.top > 16
                    && WINDOW_EX_STYLE(GetWindowLongPtrW(*hwnd, GWL_EXSTYLE) as u32) & WS_EX_TRANSPARENT == WINDOW_EX_STYLE(0)
            }
        })
        .take(4)
        .collect()
}

/// A menu may have a title that nobody sees: it has no title bar.
fn is_menu(hwnd: HWND) -> bool {
    // SAFETY: only reads the style of the window.
    let style = WINDOW_STYLE(unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32);
    style.contains(WS_POPUP) && !style.contains(WS_CAPTION)
}

fn read_popup(client: &IUIAutomation2, popup: HWND) -> Option<(String, Vec<AccessibleElement>)> {
    // SAFETY: asks UI Automation for a copy of the small tree of this window.
    let root = unsafe {
        let cache = client.CreateCacheRequest().ok()?;
        for property in [UIA_ControlTypePropertyId, UIA_NamePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsPasswordPropertyId, UIA_IsOffscreenPropertyId] {
            cache.AddProperty(property).ok()?;
        }
        cache.SetTreeScope(TreeScope_Subtree).ok()?;
        client.ElementFromHandleBuildCache(popup, &cache).ok()?
    };
    let mut left = 400;
    let (mut elements, _) = tree::convert(&copy(&root, 0, &mut left));
    let prefix = format!("pop-{:x}", popup.0 as usize);
    for element in &mut elements {
        element.id = format!("{prefix}-{}", element.id);
    }
    // A shadow or an empty frame is not a menu.
    elements.iter().any(|e| !e.name.is_empty()).then_some((prefix, elements))
}

fn copy(element: &IUIAutomationElement, depth: u32, left: &mut u32) -> RawNode {
    // SAFETY: reads what is already copied to this process.
    unsafe {
        let password = element.CachedIsPassword().ok().map(|value| value.as_bool());
        let mut node = RawNode {
            runtime_id: Vec::new(),
            control_type: element.CachedControlType().map_or(0, |kind| kind.0),
            name: None,
            bounds: element.CachedBoundingRectangle().ok().map(|r| [r.left, r.top, r.right, r.bottom]),
            is_password: password,
            is_offscreen: element.CachedIsOffscreen().ok().map(|value| value.as_bool()),
            children: Vec::new(),
        };
        if password != Some(false) {
            return node;
        }
        node.name = element.CachedName().ok().map(|name| String::from_utf16_lossy(&name));
        if depth < 12 {
            if let Ok(children) = element.GetCachedChildren() {
                for index in 0..children.Length().unwrap_or(0) {
                    if *left == 0 {
                        break;
                    }
                    *left -= 1;
                    if let Ok(child) = children.GetElement(index) {
                        node.children.push(copy(&child, depth + 1, left));
                    }
                }
            }
        }
        node
    }
}
