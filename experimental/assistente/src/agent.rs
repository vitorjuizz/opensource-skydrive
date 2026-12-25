//! The loop: look, plan, judge, ask, act, look again.
use crate::easy::{self, Today};
use crate::grants::{self, Scope, Store, scope};
use crate::guard::{self, Verdict};
use crate::learn::Step as Habit;
use crate::local::{self, Command, Reading, Request};
use crate::places::{self, Found, Monitor, Profile, Window};
use crate::plan::{self, Action};
use crate::routines::{Book, Routine};
use ossk_core_types::{Observation, Rect, WindowRef};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub const MAX_TURNS: usize = 25;

/// Raised by the person. A task holds the number it started with: any raise after
/// that ends it, even if another task starts later.
#[derive(Debug, Default)]
pub struct StopSignal(AtomicU64);
impl StopSignal {
    pub const fn new() -> Self {
        Self(AtomicU64::new(0))
    }
    pub fn raise(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    pub fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// "Pausa": the task waits between two steps until "continue".
pub static HOLD: AtomicBool = AtomicBool::new(false);

/// Why something was not done without the mouse and the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hand {
    /// Only the real mouse or keyboard can do it. Nothing was done.
    Needed(String),
    /// It was tried. Doing it again could do it twice.
    Failed(String),
}

/// The computer. Errors are short sentences for the person and the model.
pub trait Desktop {
    fn front(&mut self) -> Option<WindowRef>;
    fn observe(&mut self, window: &WindowRef) -> Result<Observation, String>;
    /// Where the control is now. Fails if it changed, moved or is covered.
    fn locate(&mut self, observation: &Observation, index: usize) -> Result<Rect, String>;
    fn click(&mut self, window: &WindowRef, place: &Rect, double: bool) -> Result<(), String>;
    fn type_text(&mut self, window: &WindowRef, text: &str) -> Result<(), String>;
    fn key(&mut self, window: &WindowRef, keys: &str) -> Result<(), String>;
    fn scroll(&mut self, window: &WindowRef, down: bool, amount: u32) -> Result<(), String>;
    fn open_app(&mut self, name: &str) -> Result<String, String>;
    fn open_site(&mut self, address: &str) -> Result<(), String>;
    fn switch(&mut self, name: &str) -> Result<(), String>;
    /// `true` when the mouse and the keyboard are also of someone who may be using them.
    fn shares(&self) -> bool {
        false
    }
    /// Clicks, or writes, behind the person: no mouse, no keyboard, no change of focus.
    fn quietly(&mut self, _: &Observation, _: usize, _: Option<&str>) -> Result<(), Hand> {
        Err(Hand::Needed("sem acessibilidade".into()))
    }
    /// The same for the scroll. The largest amount goes to the end.
    fn quiet_scroll(&mut self, _: &WindowRef, _: bool, _: u32) -> Result<(), Hand> {
        Err(Hand::Needed("sem acessibilidade".into()))
    }
    /// Everything open, on every monitor, the one on top first.
    fn windows(&mut self) -> Vec<Window> {
        Vec::new()
    }
    fn profiles(&mut self) -> Vec<Profile> {
        Vec::new()
    }
    fn monitors(&mut self) -> Vec<Monitor> {
        Vec::new()
    }
    /// Ready to be read. A minimized one opens behind the others.
    fn enter(&mut self, _: &Window) -> Result<WindowRef, String> {
        Err("a janela fechou".into())
    }
    /// What the person copied.
    fn copied(&mut self) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// Copies the address of the page of this window.
    fn copy_address(&mut self, _: &WindowRef) -> Result<(), String> {
        Err("não consegui ler o endereço da página".into())
    }
    /// Closes a tab of this window of Chrome and gives its title. `None` when it is not there.
    fn close_tab(&mut self, _: &Window, _: &str) -> Result<Option<String>, String> {
        Err("não consigo fechar abas aqui".into())
    }
    /// Titles of the tabs of a browser, and the choice of one.
    fn tabs(&mut self, _: &Window, _: Option<&str>) -> Result<Vec<String>, String> {
        Err("não consigo ver as abas".into())
    }
    /// Opens, moves, creates and undoes. `None` when no file has that name.
    fn files(&mut self, _: &crate::files::Job) -> Result<Option<String>, String> {
        Err("não consigo mexer em pastas aqui".into())
    }
    fn today(&mut self) -> Option<Today> {
        None
    }
    /// A page of the settings of Windows, only from the known ones.
    fn panel(&mut self, _: &str) -> Result<(), String> {
        Err("não abro as configurações aqui".into())
    }
    fn lock(&mut self) -> Result<(), String> {
        Err("não consigo bloquear aqui".into())
    }
    /// Where each control of a page goes, when the page tells.
    fn links(&mut self, _: &Observation) -> Vec<(usize, String)> {
        Vec::new()
    }
    fn address(&mut self, _: &WindowRef) -> Option<String> {
        None
    }
    /// Shows the tab that already has this site.
    fn open_tab_of(&mut self, _: &str) -> bool {
        false
    }
    fn resize(&mut self, _: &Window, _: local::Size) -> Result<(), String> {
        Err("não consigo mudar o tamanho".into())
    }
    fn step_tab(&mut self, _: &Window, _: bool) -> Result<String, String> {
        Err("não consigo trocar de aba".into())
    }
    fn sound(&mut self, _: local::Sound) -> Result<(), String> {
        Err("não consigo mexer no som".into())
    }
    fn move_files(&mut self, _: &WindowRef, _: &[String], _: &str) -> Result<String, String> {
        Err("não consigo mover arquivos aqui".into())
    }
    /// A picture of the window, that is deleted after one question.
    fn picture(&mut self, _: &WindowRef) -> Option<Picture> {
        None
    }
    /// Whether it can take pictures.
    fn sees(&self) -> bool {
        false
    }
    fn pointer(&mut self) -> Option<(i32, i32)> {
        None
    }
    /// The whole screen in a file, that is also copied. Says where it is.
    /// `None` is the whole screen.
    fn print(&mut self, _: Option<&Rect>) -> Result<String, String> {
        Err("não consigo tirar print aqui".into())
    }
    /// All the text of the window, or of the file with this name.
    fn read_text(&mut self, _: Option<&WindowRef>, _: &str) -> Result<String, String> {
        Err("não consigo ler esse documento".into())
    }
    /// Opens an icon of the desktop.
    /// Lines of a spreadsheet that have the words.
    fn search(&mut self, _: Option<&WindowRef>, _: &str, _: &str) -> Result<String, String> {
        Err("não leio planilhas aqui".into())
    }
    /// Writes a tidy copy, opens it and tells what it has.
    fn sheet(&mut self, _: Option<&WindowRef>, _: &str, _: &str) -> Result<String, String> {
        Err("não gravo planilhas aqui".into())
    }
    /// Keys that the browser itself can obey, such as "f5".
    fn key_behind(&mut self, _: &WindowRef, _: &str) -> Result<(), Hand> {
        Err(Hand::Needed(String::new()))
    }
    /// New PDF files from the ones of the person.
    fn pages(&mut self, _: &[String], _: &str) -> Result<String, String> {
        Err("não mexo em PDF aqui".into())
    }
    fn create_sheet(&mut self, _: &str, _: &str, _: bool) -> Result<String, String> {
        Err("não gravo planilhas aqui".into())
    }
    fn transcribe(&mut self, _: &str) -> Result<String, String> {
        Err("não ouço áudios aqui".into())
    }
    fn rename(&mut self, _: &str, _: &str) -> Result<String, String> {
        Err("não achei esse arquivo".into())
    }
    /// The mouse passes over a control of a page, without a click.
    fn hover(&mut self, _: &Observation, _: usize) -> Result<(), String> {
        Err("não passo o mouse aqui".into())
    }
    /// Back to the place and the size of before.
    fn restore(&mut self, _: &Window) -> Result<(), String> {
        Err("a janela fechou".into())
    }
    /// Opens a document, never a program, and gives its name.
    fn document(&mut self, _: &str) -> Result<String, String> {
        Err("não achei esse arquivo".into())
    }
    /// The boxes of the window, and whether each one is chosen.
    fn ticks(&mut self, _: &Observation) -> Vec<(usize, bool)> {
        Vec::new()
    }
    /// Every tab with this name, in one window. Gives how many.
    fn close_tabs(&mut self, _: &Window, _: &str) -> Result<usize, String> {
        Err("não mexo em abas aqui".into())
    }
    fn open_item(&mut self, _: &str) -> Result<String, String> {
        Err("não achei esse ícone na área de trabalho".into())
    }
    /// Writes in the field of a chat, or presses Enter after it, without the keyboard.
    fn write_behind(&mut self, _: &Observation, _: usize, _: &str) -> Result<(), Hand> {
        Err(Hand::Needed(String::new()))
    }
    fn enter_behind(&mut self, _: &WindowRef) -> Result<(), Hand> {
        Err(Hand::Needed(String::new()))
    }
    /// Puts a table in the sheet that is open, from a cell.
    fn table(&mut self, _: &Observation, _: &str, _: &str) -> Result<(), String> {
        Err("não consigo preencher planilhas aqui".into())
    }
    /// Notes on the screen: a new one, one that is done, or none.
    fn note(&mut self, _: Option<&Rect>, _: &str) {}
    fn check(&mut self, _: &str) {}
    fn wipe(&mut self) {}
    /// Gives back the window and the place of the mouse that a step borrowed.
    fn give_back(&mut self) {}
    fn copy_text(&mut self, _: &str) -> Result<(), String> {
        Err("não consegui copiar".into())
    }
    /// A search takes a moment to show what it found.
    fn results(&mut self) {}
    /// What a field already has.
    fn written(&mut self, _: &Observation, _: usize) -> Option<String> {
        None
    }
    /// Copies the link that a control shows or has.
    fn copy_link(&mut self, _: &Observation, _: usize) -> Result<(), String> {
        Err("não consegui ler esse link".into())
    }
    fn knows_app(&mut self, _: &str) -> bool {
        true
    }
    fn bring(&mut self, _: &Window) -> Result<(), String> {
        Err("não consegui trazer a janela".into())
    }
    fn move_window(&mut self, _: &Window, _: &Monitor) -> Result<(), String> {
        Err("não consegui mover a janela".into())
    }
    fn minimize(&mut self, _: &Window) {}
    /// Asks the window to close, as its own button does.
    fn close_window(&mut self, _: &Window) -> Result<(), String> {
        Err("não consigo fechar essa janela".into())
    }
    /// Opens a profile of Chrome, or a page in it, without taking the focus.
    fn open_profile(&mut self, _: &Profile, _: Option<&str>) -> Result<(), String> {
        Err("não achei o Chrome".into())
    }
    /// The window that the last opening made, after `settle`.
    fn opened(&mut self) -> Option<Window> {
        None
    }
    /// Shows what was opened, unless the person is typing. `false` when it stayed behind.
    fn present(&mut self, _: &Window) -> bool {
        true
    }
    /// Draws on the screen around a place, without touching it.
    fn show(&mut self, place: &Rect, text: &str);
    /// The person used the mouse or the keyboard during the last step. Waits until
    /// they finish. `None` when they did not touch, `Some(false)` when they go on.
    fn yielded(&mut self) -> Option<bool> {
        None
    }
    /// Waits for the screen to settle.
    fn settle(&mut self, opened: bool);
}

pub trait Person {
    fn status(&mut self, text: &str);
    fn say(&mut self, text: &str);
    /// The whole request in a few words.
    fn title(&mut self, _: &str) {}
    /// Something that holds from now on.
    fn rule(&mut self, _: &str) {}
    /// Anything but `No` only after a physical click on the card.
    fn allows(&mut self, question: &Question) -> Answer;
    /// Everything is allowed, but money and passwords.
    fn free(&self) -> bool {
        false
    }
    /// What the person said since the last time, while the task runs.
    fn news(&mut self) -> Vec<String> {
        Vec::new()
    }
    /// The person is in the middle of a sentence.
    fn speaking(&self) -> bool {
        false
    }
    /// Another request is already there.
    fn waiting(&self) -> bool {
        false
    }
    /// The reading runs by itself, beside any task.
    fn read(&mut self, _: Reading, _: Option<&Window>) -> Result<(), String> {
        Err("a leitura não está disponível".into())
    }
}

/// What the card shows.
pub struct Question<'a> {
    pub what: &'a str,
    pub why: &'a str,
    /// How far "Permitir sempre" would go, when it is offered.
    pub always: Option<&'a str>,
    /// Money: only a hand answers it, even with everything allowed.
    pub money: bool,
    /// Control that would be touched.
    pub place: Option<Rect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    No,
    Once,
    Always,
}

/// What the person has to choose between, kept for the next sentence.
#[derive(Debug, Clone)]
pub struct Doubt {
    request: Request,
    windows: Vec<Window>,
    profiles: Vec<Profile>,
    labels: Vec<String>,
}

/// A place of the picture that is no control of the list.
pub const POINT_ID: &str = "ponto";

/// A picture of the window and where its corner is on the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub file: std::path::PathBuf,
    pub left: i32,
    pub top: i32,
    pub scale: f64,
    pub width: i32,
    pub height: i32,
}

impl Picture {
    /// The middle of a control, in the picture.
    pub fn point(&self, place: &Rect) -> Option<(i32, i32)> {
        let to = |value: i32, size: u32, from: i32| ((f64::from(value - from) + f64::from(size) / 2.0) * self.scale) as i32;
        let (x, y) = (to(place.x, place.width, self.left), to(place.y, place.height, self.top));
        ((0..self.width).contains(&x) && (0..self.height).contains(&y)).then_some((x, y))
    }

    /// "@640,360" on the screen.
    fn screen(&self, target: &str) -> Option<(i32, i32)> {
        let (x, y) = target.strip_prefix('@')?.split_once(',')?;
        let (x, y): (i32, i32) = (x.trim().parse().ok()?, y.trim().parse().ok()?);
        let inside = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        inside.then(|| (self.left + (f64::from(x) / self.scale) as i32, self.top + (f64::from(y) / self.scale) as i32))
    }
}

/// The smallest control under a point. What covers most of the window says nothing.
fn under(observation: &Observation, (x, y): (i32, i32)) -> Option<usize> {
    let area = |place: &Rect| u64::from(place.width) * u64::from(place.height);
    let widest = observation.elements.iter().map(|e| area(&e.bounds)).max().unwrap_or(0);
    let has = |place: &Rect| x >= place.x && y >= place.y && x < place.x + place.width as i32 && y < place.y + place.height as i32;
    let fits = |e: &ossk_core_types::AccessibleElement| has(&e.bounds) && area(&e.bounds) * 4 < widest && !matches!(e.role.as_str(), "Document" | "Pane" | "Window");
    observation.elements.iter().enumerate().filter(|(_, e)| fits(e)).min_by_key(|(_, e)| area(&e.bounds)).map(|(index, _)| index)
}

pub trait Mind {
    /// For the next question: think more, and see a picture.
    fn aid(&mut self, _hard: bool, _picture: Option<&std::path::Path>) {}
    /// The next question has what a free service may not receive.
    fn guarded(&mut self, _: bool) {}
    fn ask(&mut self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String>;
    /// `partial` gets what was written until now, and tells whether something was done
    /// with it: then nobody else may answer the same question.
    fn follow(&mut self, prompt: &str, stopped: &dyn Fn() -> bool, _partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
        self.ask(prompt, stopped)
    }
}
impl Mind for crate::brain::Relay {
    fn aid(&mut self, hard: bool, picture: Option<&std::path::Path>) {
        Self::aid(self, hard, picture);
    }
    fn guarded(&mut self, yes: bool) {
        self.guarded = yes;
    }
    fn follow(&mut self, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
        Self::follow(self, prompt, stopped, partial)
    }
    fn ask(&mut self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String> {
        Self::ask(self, prompt, stopped)
    }
}

/// What a list of conversations is made of.
const LINES: [&str; 5] = ["ListItem", "DataItem", "Button", "Custom", "Group"];

/// How to go back from something that was done.
#[derive(Debug, Clone)]
pub enum Reverse {
    Files,
    Tab(Option<Window>),
    Window(Window),
    /// The field had this text.
    Text(Window, String, String),
}

pub struct Task<'a> {
    pub desktop: &'a mut dyn Desktop,
    pub person: &'a mut dyn Person,
    pub stop: &'a StopSignal,
    pub started: u64,
    /// A card before every step.
    pub careful: bool,
    /// Releases of the person. `None` asks everything.
    pub grants: Option<&'a Mutex<Store>>,
    pub around: plan::Around,
    /// The person does not want the model.
    pub alone: bool,
    pub book: Option<&'a Mutex<Book>>,
    /// Asks before the texts of a window go to the model.
    pub consent: bool,
    /// Left by the last task, and by this one.
    pub doubt: Option<Doubt>,
    /// How many times the model was called.
    pub calls: u32,
    /// Time reading windows, and waiting for the model.
    pub spent: (Duration, Duration),
    /// When the first action began.
    pub acted: Option<Instant>,
    /// Where the task works. `None` is the window in front.
    pub target: Option<Window>,
    /// Where the last request worked, for one that speaks of it.
    pub earlier: Option<Window>,
    /// The person did not change of window since then.
    pub same_front: bool,
    seen: Vec<(String, bool)>,
    closing: Option<Window>,
    /// What was done, for the next requests.
    pub did: Vec<String>,
    pub worked: Option<Window>,
    /// A message that was written and not sent: its window and its field.
    pub draft: Option<(Window, String)>,
    behind: bool,
    /// "Use o perfil X": the next tasks begin there too.
    pub stay: bool,
    /// The person allowed the mouse and the keyboard in this task, or did not.
    hands: Option<bool>,
    sent: Vec<(String, bool)>,
    /// Cards answered with a yes.
    cards: u32,
    chosen: Option<Window>,
    /// The window where this task opened a site.
    shown: Option<isize>,
    /// "não, no outro": where one window was meant, another is used.
    swap: Option<(isize, Window)>,
    typed_in: Option<String>,
    /// Steps released in this task that may run without another card: the ones that
    /// failed before acting, and plain menus, which close when a card is clicked.
    spare: Vec<String>,
    /// What can be undone, the newest at the end.
    pub reverse: Vec<Reverse>,
    /// What was written in conversations, and for which request.
    pub messages: Vec<crate::chats::Record>,
    /// What was heard, and the program that the person said it was.
    pub names: Vec<(String, String)>,
    asked: String,
    /// Data of the person, that only this computer puts in a field.
    pub data: Vec<(String, String)>,
    /// The steps that already did this request.
    pub known: Option<Vec<Habit>>,
    /// They did not work this time.
    pub unlearned: bool,
    /// The steps of the model, when all of them may run again without it.
    pub learned: Option<Vec<Habit>>,
    /// A page was opened, and the person wants what comes on top of it closed.
    sweep: bool,
}

/// The end of a request that needs no model.
enum Local {
    Done(String),
    /// Nothing to say.
    Quiet,
    Refused(String),
    /// The model may still do it.
    Model,
}

/// The work of one answer of the model.
#[derive(Default)]
struct Run {
    observation: Option<Observation>,
    history: Vec<String>,
    eyes: bool,
    hard: bool,
    /// Everything was done, in order.
    whole: bool,
    /// The person changed something: this plan is old.
    changed: bool,
    /// The screen is another: the list of controls is old.
    moved: bool,
    /// The steps until now. `None` when one of them cannot run again without the model.
    path: Option<Vec<Habit>>,
}

enum Flow {
    Next,
    /// Plan again.
    Break,
    End,
}

enum Outcome {
    Done,
    /// The screen may be different: plan again.
    Changed,
    Failed(String),
    Refused(String),
}

impl<'a> Task<'a> {
    pub fn new(desktop: &'a mut dyn Desktop, person: &'a mut dyn Person, stop: &'a StopSignal, started: u64, careful: bool) -> Self {
        Self {
            desktop,
            person,
            stop,
            started,
            careful,
            grants: None,
            around: plan::Around::default(),
            alone: false,
            shown: None,
            book: None,
            consent: false,
            doubt: None,
            calls: 0,
            spent: Default::default(),
            acted: None,
            target: None,
            behind: false,
            stay: false,
            hands: None,
            sent: Vec::new(),
            cards: 0,
            earlier: None,
            same_front: false,
            seen: Vec::new(),
            closing: None,
            did: Vec::new(),
            worked: None,
            draft: None,
            chosen: None,
            swap: None,
            typed_in: None,
            spare: Vec::new(),
            sweep: false,
            reverse: Vec::new(),
            messages: Vec::new(),
            names: Vec::new(),
            asked: String::new(),
            data: Vec::new(),
            known: None,
            unlearned: false,
            learned: None,
        }
    }

    fn stopped(&self) -> bool {
        self.stop.now() != self.started
    }

    /// Waits while the person asked for a pause.
    fn rest(&mut self) {
        let mut told = false;
        while HOLD.load(Ordering::Relaxed) && !self.stopped() {
            if !std::mem::replace(&mut told, true) {
                self.person.status("Em pausa. Diga \"continue\"");
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    fn look(&mut self) -> (Option<Observation>, String) {
        let window = match self.target.clone() {
            Some(target) => match self.desktop.enter(&target) {
                Ok(window) => window,
                Err(error) => return (None, error),
            },
            None => match self.desktop.front() {
                Some(window) => window,
                None => return (None, "nenhuma janela aberta na frente".into()),
            },
        };
        if guard::closed_window(&window, self.person.free()) {
            return (None, "essa janela é de banco, pagamento ou senhas: não leio nem mexo nela".into());
        }
        match self.desktop.observe(&window) {
            Ok(observation) => (Some(observation), String::new()),
            Err(error) => (None, format!("não consegui ler a janela: {error}")),
        }
    }

    pub fn run(&mut self, text: &str, mind: Option<&mut dyn Mind>) {
        self.go(text, mind);
        self.sweep();
        self.desktop.give_back();
    }

    /// Pop-ups come some time after the page. It ends as soon as the person speaks.
    fn sweep(&mut self) {
        if !self.sweep || self.stopped() || (!local::no_popups(&self.around.instructions) && easy::cookie_rule(&self.around.instructions).is_none()) {
            return;
        }
        let (popups, cookies) = (local::no_popups(&self.around.instructions), easy::cookie_rule(&self.around.instructions));
        let until = Instant::now() + Duration::from_secs(6);
        let mut closed: Vec<String> = Vec::new();
        while Instant::now() < until && closed.len() < 3 && !self.stopped() && !self.person.speaking() && !self.person.waiting() {
            if let Some(observation) = self.look().0 {
                let notice = cookies.and_then(|accept| easy::cookies(&observation, accept));
                let others = if popups { local::closers(&observation) } else { Vec::new() };
                let next = notice.into_iter().chain(others).find(|index| !closed.contains(&observation.elements[*index].id));
                if let Some(index) = next {
                    closed.push(observation.elements[index].id.clone());
                    let _ = self.step(&Action::Click { target: format!("e{}", index + 1), double: false }, Some(&observation));
                    continue;
                }
            }
            for _ in 0..12 {
                if self.stopped() || self.person.speaking() || self.person.waiting() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }

    /// "Desça a página" is about the page, also with another program in front.
    fn aim(&mut self, text: &str) {
        if self.target.is_some() || !self.desktop.shares() {
            return;
        }
        let front = self.desktop.front().map(|w| w.process.to_lowercase()).unwrap_or_default();
        let browser = |process: &str| guard::BROWSERS.contains(&process);
        let clean = ossk_policy::dictionary::normalize(local::light(text));
        // Where the person follows this program is not where the work is.
        let watching = matches!(front.as_str(), "claude.exe" | "chatgpt.exe" | "codex.exe" | "assistente.exe");
        let page = local::of_page(text);
        if browser(&front) || !(watching || page) || clean.starts_with("abr") || clean.contains("janela") {
            return;
        }
        let windows = self.desktop.windows();
        let earlier = self.earlier.as_ref().and_then(|earlier| windows.iter().find(|w| w.handle == earlier.handle)).cloned();
        self.target = match earlier {
            Some(window) if browser(&window.process) || (watching && !page) => Some(window),
            _ if page => windows.into_iter().find(|w| browser(&w.process) && !w.minimized),
            _ => None,
        };
    }

    fn go(&mut self, text: &str, mind: Option<&mut dyn Mind>) {
        self.asked = text.into();
        // "Minimize os dois".
        if let Some(doubt) = self.doubt.as_ref().filter(|doubt| local::every(text) && !doubt.windows.is_empty()).cloned() {
            self.doubt = None;
            for window in doubt.windows {
                self.chosen = Some(window);
                if let Local::Refused(why) = self.run_local(&doubt.request, false) {
                    return self.person.say(&why);
                }
            }
            return self.person.say("Pronto.");
        }
        if let Some(request) = self.choose(text) {
            return self.finish_local(&request);
        }
        let routine = self.book.and_then(|book| book.lock().ok()?.find(text).cloned());
        if let Some(routine) = routine {
            return self.run_routine(&routine);
        }
        self.aim(text);
        let parts = local::parts(text);
        let cut = parts.len() > 1 && local::request(&parts[0]).is_some();
        if let Some(request) = local::request(text).filter(|_| !cut) {
            if request.command == Command::Stop {
                return self.person.say("Parado.");
            }
            // Nothing else came to the front since the last request: the work goes on where
            // it was, and not in the window that only has the keyboard.
            let here = matches!(request.command, Command::Scroll { .. } | Command::Key(_) | Command::Click(_) | Command::Write { .. } | Command::Paste(_));
            if here && self.target.is_none() && request.target.is_none() && self.same_front && self.desktop.shares() {
                let windows = self.desktop.windows();
                self.target = self.earlier.clone().filter(|earlier| windows.iter().any(|w| w.handle == earlier.handle && !w.minimized));
            }
            match self.run_local(&request, false) {
                Local::Done(answer) | Local::Refused(answer) => return self.person.say(&answer),
                Local::Quiet => return,
                Local::Model => {}
            }
        }
        // "Abra o Chrome e pesquise notícias": each part at once, and the model only for
        // what is left.
        let mut first = 0;
        if cut {
            while let Some(request) = parts.get(first).and_then(|part| local::request(part)).filter(|request| request.command != Command::Stop) {
                self.hear(&mut String::new());
                match self.run_local(&request, first > 0) {
                    Local::Done(_) | Local::Quiet => first += 1,
                    Local::Refused(answer) => return self.person.say(&answer),
                    Local::Model => break,
                }
                if self.stopped() {
                    return self.person.say("Parado.");
                }
            }
            if first == parts.len() {
                return self.person.say("Pronto.");
            }
        }
        if first == 0 {
            if let Some(steps) = self.known.take() {
                if self.again(&steps) {
                    let last = self.did.last().map(|last| local::told(last)).unwrap_or("Pronto".into());
                    return self.person.say(&format!("{last}."));
                }
                if self.stopped() {
                    return self.person.say("Parado.");
                }
                self.unlearned = true;
            }
        }
        if self.alone {
            return self.person.say("Não sei fazer isso sem IA. Diga \"o que você faz sem IA\" para ver os comandos, ou \"volte a usar a IA\".");
        }
        let Some(mind) = mind else { return self.person.say("Para esse pedido preciso do ChatGPT (Codex) ou do Claude Code instalado e com o login do seu plano.") };
        if self.target.is_none() && self.desktop.shares() {
            let (windows, profiles) = (self.desktop.windows(), self.desktop.profiles());
            self.target = places::mentioned(text, &windows, &profiles);
            if self.target.is_none() && (self.same_front || local::continues(text)) {
                self.target = self.earlier.take().filter(|earlier| windows.iter().any(|w| w.handle == earlier.handle));
            }
        }
        self.run_with(text, mind);
    }

    /// The steps that worked before. `false` when the screen is another now.
    fn again(&mut self, steps: &[Habit]) -> bool {
        for (index, step) in steps.iter().enumerate() {
            let action = match step {
                Habit::Click(role, name, program) => {
                    // The step before may still be loading.
                    let until = Instant::now() + Duration::from_millis(if index == 0 { 300 } else { 4_000 });
                    let found = loop {
                        if self.stopped() {
                            return false;
                        }
                        let found = self.look().0.filter(|o| o.window.process.eq_ignore_ascii_case(program)).and_then(|o| {
                            let same: Vec<usize> = o.elements.iter().enumerate().filter(|(_, e)| e.role == *role && e.name == *name).map(|(index, _)| index).collect();
                            if let [one] = same[..] { Some((o, one)) } else { None }
                        });
                        if found.is_some() || Instant::now() >= until {
                            break found;
                        }
                        std::thread::sleep(Duration::from_millis(120));
                    };
                    let Some((observation, index)) = found else { return false };
                    if !matches!(self.step(&Action::Click { target: format!("e{}", index + 1), double: false }, Some(&observation)), Outcome::Done | Outcome::Changed) {
                        return false;
                    }
                    continue;
                }
                Habit::Site(address) => Action::OpenSite(address.clone()),
                Habit::Tab(name) => Action::Tab(name.clone()),
                Habit::Window(name) => Action::SwitchWindow(name.clone()),
                Habit::App(name) => Action::OpenApp(name.clone()),
                Habit::Key(keys) => Action::Key(keys.clone()),
                Habit::Scroll(down, amount) => Action::Scroll { down: *down, amount: *amount },
            };
            let observation = if matches!(action, Action::Key(_) | Action::Scroll { .. }) { self.look().0 } else { None };
            if !matches!(self.step(&action, observation.as_ref()), Outcome::Done | Outcome::Changed) {
                return false;
            }
            if matches!(action, Action::OpenSite(_) | Action::OpenApp(_)) {
                self.target = self.desktop.opened().or(self.target.take());
            }
        }
        true
    }

    /// A step that may run again another day: it needs no card in the strictest rules.
    fn habit(&self, action: &Action, element: Option<&ossk_core_types::AccessibleElement>, window: Option<&WindowRef>) -> Option<Habit> {
        if guard::judge(action, element, window, self.typed_in.as_deref()) != Verdict::Go {
            return None;
        }
        Some(match action {
            Action::Click { double: false, .. } => {
                let element = element.filter(|e| (2..=60).contains(&e.name.trim().chars().count()))?;
                Habit::Click(element.role.clone(), element.name.clone(), window?.process.clone())
            }
            Action::OpenSite(address) => Habit::Site(address.clone()),
            Action::Tab(name) => Habit::Tab(name.clone()),
            // Which window it was depends on the day.
            Action::SwitchWindow(_) => return None,
            Action::OpenApp(name) => Habit::App(name.clone()),
            Action::Key(keys) if !keys.contains("enter") => Habit::Key(keys.clone()),
            Action::Scroll { down, amount } => Habit::Scroll(*down, *amount),
            _ => return None,
        })
    }

    /// Goes back from the last thing that can be undone.
    fn undo(&mut self) -> Result<Local, Local> {
        let Some(last) = self.reverse.pop() else { return Ok(Local::Model) };
        let failed = |why: String| Local::Refused(format!("Não desfiz: {why}."));
        match last {
            Reverse::Files => {
                let said = self.desktop.files(&crate::files::Job::Undo).map_err(failed)?;
                Ok(Local::Done(said.unwrap_or("Desfiz.".into())))
            }
            Reverse::Tab(window) => {
                self.target = window;
                let observation = self.look().0;
                match self.step(&Action::Key("ctrl+shift+t".into()), observation.as_ref()) {
                    Outcome::Done | Outcome::Changed => Ok(Local::Done("Reabri a aba.".into())),
                    other => Ok(self.local(other)),
                }
            }
            Reverse::Window(window) => {
                self.desktop.restore(&window).map_err(failed)?;
                Ok(Local::Done("Voltei a janela para onde estava.".into()))
            }
            Reverse::Text(window, field, before) => {
                self.target = Some(window);
                let observation = self.look().0.ok_or(failed("a janela fechou".into()))?;
                let index = observation.elements.iter().position(|e| e.name == field && matches!(e.role.as_str(), "Edit" | "ComboBox")).ok_or(failed("o campo não está mais na tela".into()))?;
                match self.step(&Action::Type { target: format!("e{}", index + 1), text: before }, Some(&observation)) {
                    Outcome::Done | Outcome::Changed => {
                        // To go back is not something to go back from.
                        self.reverse.pop();
                        Ok(Local::Done("Voltei o texto do campo.".into()))
                    }
                    other => Ok(self.local(other)),
                }
            }
        }
    }

    /// Hovers a message, and presses what shows up only then.
    fn message(&mut self, target: &str, what: &str, run: &mut Run) -> Result<(), String> {
        use ossk_policy::dictionary::normalize;
        let observation = run.observation.clone().ok_or("nenhuma janela na frente")?;
        let message = plan::index_of(target, observation.elements.len()).ok_or("essa mensagem não está na lista")?;
        let place = observation.elements[message].bounds.clone();
        let bare = |text: &str| text.chars().filter(|c| !matches!(c, '\u{fe0f}' | '\u{fe0e}' | ' ')).collect::<String>();
        let (act, emoji) = what.split_once(':').map_or((what, String::new()), |(act, emoji)| (act, bare(emoji)));
        let act = normalize(act);
        const MENU: [&str; 8] = ["mais opcoes", "menu", "abrir menu", "abrir o menu de contexto", "abrir menu de contexto", "context menu", "opcoes da mensagem", "abrir detalhes"];
        let openers: &[&str] = if act == "reagir" { &["reagir", "react"] } else { &MENU };
        let wanted: &[&str] = match act.as_str() {
            "reagir" if !emoji.is_empty() && !emoji.chars().any(char::is_alphanumeric) => &[],
            "responder" => &["responder", "reply"],
            "encaminhar" => &["encaminhar", "forward"],
            "apagar" => &["apagar", "apagar mensagem", "delete"],
            _ => return Err("use reagir:emoji, responder, encaminhar ou apagar".into()),
        };
        // The buttons of this message, and not of the one below.
        let near = |e: &ossk_core_types::AccessibleElement| {
            let middle = e.bounds.y + e.bounds.height as i32 / 2;
            middle >= place.y - 30 && middle <= place.y + place.height as i32 + 30
        };
        let choice = |e: &ossk_core_types::AccessibleElement| if wanted.is_empty() { bare(&e.name).contains(&emoji) } else { wanted.contains(&normalize(&e.name).as_str()) };
        let mut opened: Option<Vec<String>> = None;
        let until = Instant::now() + Duration::from_millis(4_000);
        while Instant::now() < until && !self.stopped() {
            if opened.is_none() {
                self.desktop.hover(&observation, message)?;
            }
            std::thread::sleep(Duration::from_millis(150));
            let Some(now) = self.look().0 else { continue };
            let next = match &opened {
                // Only what the menu brought: a reaction may already be on another message.
                Some(before) => now.elements.iter().position(|e| e.role != "Text" && !before.contains(&e.id) && choice(e)),
                None => now.elements.iter().position(|e| e.role == "Button" && near(e) && openers.contains(&normalize(&e.name).as_str())),
            };
            let Some(index) = next else { continue };
            match self.step(&Action::Click { target: format!("e{}", index + 1), double: false }, Some(&now)) {
                Outcome::Done | Outcome::Changed if opened.is_some() => return Ok(()),
                Outcome::Done | Outcome::Changed => opened = Some(now.elements.iter().map(|e| e.id.clone()).collect()),
                Outcome::Failed(why) | Outcome::Refused(why) => return Err(why),
            }
        }
        Err(if opened.is_some() { "o menu da mensagem abriu, mas não achei essa opção".into() } else { "os botões da mensagem não apareceram".into() })
    }

    /// The conversation that is open is not the one of the request.
    fn stranger(&self, field: &str, text: &str) -> Option<String> {
        let open = local::receiver(field)?;
        let wanted = local::meant_for(text)?;
        (!places::resembles(&wanted, &open)).then(|| format!("a conversa aberta é de {open}, e o pedido é para {wanted}"))
    }

    fn finish_local(&mut self, request: &Request) {
        match self.run_local(request, false) {
            Local::Done(answer) | Local::Refused(answer) => self.person.say(&answer),
            Local::Quiet => {}
            Local::Model => self.person.say("Não consegui fazer isso na janela escolhida."),
        }
    }

    /// The answer to "qual deles?".
    fn choose(&mut self, text: &str) -> Option<Request> {
        let doubt = self.doubt.take()?;
        let index = local::ordinal(text).map(|n| n - 1).filter(|n| *n < doubt.labels.len()).or_else(|| {
            let said = places::sound(local::correction(text).as_deref().unwrap_or(text));
            let mut fits = doubt.labels.iter().enumerate().filter(|(_, label)| said.len() > 2 && places::sound(label).contains(&said));
            let first = fits.next()?.0;
            fits.next().is_none().then_some(first)
        })?;
        let mut request = doubt.request;
        if let Some(window) = doubt.windows.get(index) {
            if let Command::Minimize(name) | Command::Size(name, _) | Command::Move(name, _) = &request.command {
                // A browser has many windows, and its name says nothing.
                if !name.is_empty() && !guard::BROWSERS.contains(&window.process.to_lowercase().as_str()) {
                    self.names.push((name.clone(), window.process.clone()));
                }
            }
            self.chosen = Some(window.clone());
        } else if let Some(profile) = doubt.profiles.get(index) {
            request.command = Command::OpenProfile(profile.name.clone());
        }
        Some(request)
    }

    fn run_routine(&mut self, routine: &Routine) {
        let total = routine.steps.len();
        for (index, step) in routine.steps.iter().enumerate() {
            self.rest();
            if self.stopped() {
                return self.person.say("Parado.");
            }
            self.hear(&mut String::new());
            self.person.status(&format!("{}: passo {} de {total}", routine.name, index + 1));
            let Some(request) = local::request(step) else { return self.person.say(&format!("Parei: não entendi o passo {} (\"{step}\").", index + 1)) };
            let why = match self.run_local(&request, true) {
                Local::Done(_) | Local::Quiet if self.stopped() => return self.person.say("Parado."),
                Local::Done(_) | Local::Quiet => continue,
                Local::Refused(why) => why,
                Local::Model => "não achei o que era para usar nesse passo".into(),
            };
            if self.stopped() {
                return self.person.say("Parado.");
            }
            return self.person.say(&format!("Parei a rotina {} no passo {} (\"{step}\"): {why}", routine.name, index + 1));
        }
        self.person.say(&format!("Rotina {} pronta.", routine.name));
    }

    /// The window that the name means, or what to answer.
    fn window(&mut self, name: &str, request: &Request) -> Result<Window, Local> {
        if let Some(window) = self.chosen.take() {
            return Ok(window);
        }
        let (windows, profiles) = (self.desktop.windows(), self.desktop.profiles());
        // Work that only needs a place may take the closest name and the one in sight.
        let easy = matches!(request.command, Command::Use(_) | Command::Paste(_) | Command::CopyLink | Command::CloseTab(_));
        // Only what is there to minimize, and only what is hidden to show.
        let windows: Vec<Window> = match request.command {
            Command::Minimize(_) if windows.iter().any(|w| !w.minimized) => windows.into_iter().filter(|w| !w.minimized).collect(),
            _ => windows,
        };
        let found = match places::find_window(name, &windows, &profiles) {
            Found::None if easy && !name.contains("perfil") => places::find_loose(name, &windows),
            other => other,
        };
        let window = match found {
            Found::One(window) => window,
            Found::Many(list) if easy && places::seen(&list).is_some() => places::seen(&list).cloned().ok_or(Local::Model)?,
            Found::Many(list) => {
                // Several windows of one profile: the last one used, on top.
                let same = list.iter().all(|w| w.profile.is_some() && w.profile == list[0].profile);
                // Nothing that is said would tell one from the other: the one on top.
                let twins = list.iter().all(|w| places::label(w, &profiles) == places::label(&list[0], &profiles) && w.process == list[0].process);
                if twins || (same && !matches!(request.command, Command::Move(..) | Command::Minimize(_) | Command::CloseWindow(_))) {
                    list[0].clone()
                } else {
                    return Err(self.ask_which(request, list, Vec::new(), &profiles));
                }
            }
            // The place may be a site inside another program.
            Found::None if matches!(request.command, Command::Paste(_)) => return Err(Local::Model),
            Found::None => {
                let undone = matches!(request.command, Command::Minimize(_) | Command::Size(..) | Command::Move(..));
                let told = self.names.iter().rev().find(|(heard, _)| heard == name).and_then(|(_, process)| windows.iter().find(|w| w.process == *process));
                if let Some(window) = told.filter(|_| undone) {
                    return Ok(window.clone());
                }
                let known = matches!(places::find_profile(name.rsplit("perfil ").next().unwrap_or(name), &profiles), Found::One(_));
                if !known && (undone || matches!(request.command, Command::Show(_))) {
                    match places::find_near(name, &windows, &profiles) {
                        Found::One(window) => return Ok(window),
                        Found::Many(list) if undone => return Err(self.ask_which(request, list, Vec::new(), &profiles)),
                        _ => {}
                    }
                }
                if !known && undone && !windows.is_empty() {
                    let mut list = windows;
                    list.sort_by_key(|w| (w.minimized, w.covered));
                    list.truncate(4);
                    let Local::Refused(ask) = self.ask_which(request, list, Vec::new(), &profiles) else { return Err(Local::Model) };
                    return Err(Local::Refused(format!("Não achei \"{name}\". {ask}")));
                }
                return Err(Local::Refused(if known {
                    format!("O perfil {name} está fechado. Diga \"abra o perfil\" para abrir.").replace("perfil perfil", "perfil")
                } else {
                    format!("Não achei nenhuma janela aberta com o nome \"{name}\".")
                }));
            }
        };
        Ok(match &self.swap {
            Some((old, new)) if *old == window.handle => new.clone(),
            _ => window,
        })
    }

    /// For the model: which names would do. Titles stay here.
    fn which(&mut self) -> String {
        let profiles = self.desktop.profiles();
        let names: Vec<String> = self
            .doubt
            .take()
            .map(|doubt| doubt.windows)
            .unwrap_or_default()
            .iter()
            .filter_map(|w| profiles.iter().find(|p| Some(&p.folder) == w.profile.as_ref()))
            .map(|p| format!("perfil {}", p.name))
            .collect();
        if names.is_empty() { "nenhuma janela com esse nome; use um nome de programas_abertos".into() } else { format!("há mais de uma; escolha: {}", names.join(", ")) }
    }

    fn ask_which(&mut self, request: &Request, windows: Vec<Window>, options: Vec<Profile>, profiles: &[Profile]) -> Local {
        let mut labels: Vec<String> = windows.iter().map(|window| places::label(window, profiles)).chain(options.iter().map(|profile| profile.name.clone())).collect();
        labels.truncate(4);
        let list = labels.iter().enumerate().map(|(index, label)| format!("{}: {label}", index + 1)).collect::<Vec<_>>().join("; ");
        self.doubt = Some(Doubt { request: request.clone(), windows, profiles: options, labels });
        Local::Refused(format!("Qual deles? {list}. Diga o número ou o nome."))
    }

    /// Moves and opens windows, with the same card of the careful mode.
    fn arrange(&mut self, what: String, work: impl FnOnce(&mut dyn Desktop) -> Result<(), String>) -> Result<(), Local> {
        let action = Action::Arrange(what);
        self.allowed(&action, None, None, &guard::describe(&action, None, None)).map_err(|why| Local::Refused(why.unwrap_or("Tudo bem, não fiz.".into())))?;
        self.acted.get_or_insert_with(Instant::now);
        work(self.desktop).map_err(|error| if self.stopped() { Local::Refused("Parado.".into()) } else { Local::Refused(format!("Não deu certo: {error}.")) })
    }

    /// Without a name, the window that the person sees in front.
    fn window_or_front(&mut self, name: &str, request: &Request) -> Result<Window, Local> {
        if !name.is_empty() {
            return self.window(name, request);
        }
        let Some(front) = self.desktop.front() else {
            // After one is minimized no other has the keyboard, but the person still sees them.
            let windows = self.desktop.windows();
            let last = self.reverse.iter().rev().find_map(|reverse| match reverse {
                Reverse::Window(window) => windows.iter().find(|w| w.handle == window.handle && w.minimized),
                _ => None,
            });
            let next = match request.command {
                Command::Minimize(_) => windows.iter().find(|w| !w.minimized),
                Command::Size(..) => last.or_else(|| windows.iter().find(|w| !w.minimized)),
                _ => None,
            };
            return next.cloned().ok_or(Local::Refused("Não há janela na frente.".into()));
        };
        self.desktop.windows().into_iter().find(|w| w.title == front.title && w.process.eq_ignore_ascii_case(&front.process)).ok_or(Local::Model)
    }

    /// The window that an opening made becomes the place of the task.
    fn settle_open(&mut self) -> bool {
        self.desktop.settle(true);
        let Some(window) = self.desktop.opened() else { return true };
        let shown = !self.behind && self.desktop.present(&window);
        self.target = Some(window);
        shown
    }

    fn open_profile(&mut self, name: &str, request: &Request, address: Option<&str>) -> Result<String, Local> {
        let profiles = self.desktop.profiles();
        // "Trabalho" is what the button says of the one that is open.
        let same = |a: &str, b: &str| a.replace(' ', "") == b.replace(' ', "");
        let open = match places::find_window(&format!("perfil {name}"), &self.desktop.windows(), &profiles).first() {
            Found::One(window) => profiles.iter().find(|p| window.profile.as_ref().is_some_and(|folder| same(folder, &p.folder))).cloned(),
            _ => None,
        };
        let found = match (open, places::find_profile(name, &profiles)) {
            (Some(profile), Found::One(_)) => Found::One(profile),
            (_, found) => found,
        };
        let profile = match found {
            Found::One(profile) => profile,
            Found::Many(list) => return Err(self.ask_which(request, Vec::new(), list, &profiles)),
            Found::None => {
                return Err(Local::Refused(if profiles.is_empty() {
                    "Não achei os perfis do Chrome neste computador.".into()
                } else {
                    format!("Não achei o perfil \"{name}\". Tenho: {}.", profiles.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))
                }));
            }
        };
        let windows = self.desktop.windows();
        if let (Some(window), None) = (windows.iter().find(|w| w.profile.as_ref().is_some_and(|folder| same(folder, &profile.folder))).cloned(), address) {
            self.target = Some(window.clone());
            if self.behind {
                return Ok(format!("{} já está aberto. Continuo por trás.", profile.name));
            }
            self.arrange(format!("Trazer para a frente o perfil {}", profile.name), |desktop| desktop.bring(&window))?;
            return Ok(format!("{} já estava aberto.", profile.name));
        }
        self.arrange(format!("Abrir o perfil {} do Chrome", profile.name), |desktop| desktop.open_profile(&profile, address))?;
        Ok(if self.settle_open() || self.behind { format!("Abri {}.", profile.name) } else { format!("Abri {} sem tirar seu foco. Para ver, diga \"mostre {}\".", profile.name, profile.name) })
    }

    /// In front of the person, and the place of the work from now on.
    fn show(&mut self, window: &Window) -> Result<Local, Local> {
        self.target = Some(window.clone());
        if !self.behind {
            self.arrange(format!("Trazer para a frente \"{}\"", guard::clean(&window.title)), |desktop| desktop.bring(window))?;
        }
        self.did.push(format!("feito: Trazer \"{}\" para a frente", guard::clean(&window.title)));
        self.worked = Some(window.clone());
        Ok(Local::Done("Pronto.".into()))
    }

    /// `patient` waits for a control that the last step is still loading.
    fn run_local(&mut self, request: &Request, patient: bool) -> Local {
        match self.try_local(request, patient) {
            Ok(local) | Err(local) => local,
        }
    }

    fn try_local(&mut self, request: &Request, patient: bool) -> Result<Local, Local> {
        self.behind = request.behind;
        let site = if let Command::Site(address) = &request.command { Some(address.clone()) } else { None };
        if let Some(name) = &request.target {
            // A page for a profile that is closed opens the profile with it.
            if let (Some(address), Some(profile)) = (&site, name.strip_prefix("perfil ")) {
                if let Verdict::Go = self.judge(&Action::OpenSite(address.clone()), None, None) {
                    return self.open_profile(profile, request, Some(address)).map(Local::Done);
                }
            }
            self.target = Some(self.window(name, request)?);
        }
        let done = |text: &str| Ok(Local::Done(text.into()));
        match &request.command {
            Command::Stop => Ok(Local::Refused("Parado.".into())),
            Command::Open(name) => {
                let short = local::software(name);
                // "Programa" is what is installed, and not a page with that name in the title.
                if let Some(short) = short.as_ref().filter(|_| !self.desktop.knows_app(name)) {
                    if let Some(window) = places::find_program(short, &self.desktop.windows()) {
                        return self.show(&window);
                    }
                    if self.desktop.knows_app(short) {
                        return self.try_local(&Request { command: Command::Open(short.clone()), ..request.clone() }, patient);
                    }
                }
                // "Abra o WhatsApp no programa de gestão": something inside that window.
                if let Some((what, place)) = name.rsplit_once(" no ").or_else(|| name.rsplit_once(" na ")).filter(|_| !self.desktop.knows_app(name)) {
                    let windows = self.desktop.windows();
                    let place = local::software(place).unwrap_or(place.into());
                    if let Some(window) = places::find_program(&place, &windows) {
                        self.show(&window)?;
                        return self.try_local(&Request { command: Command::Click(what.into()), ..request.clone() }, patient);
                    }
                }
                if !self.desktop.knows_app(name) {
                    let profiles = self.desktop.profiles();
                    if places::find_profile(name, &profiles) != Found::None {
                        return self.open_profile(name, request, None).map(Local::Done);
                    }
                    let windows = self.desktop.windows();
                    if places::find_window(name, &windows, &profiles) == Found::None {
                        // "Abra o UOL": a site that everybody knows.
                        return match local::famous(name) {
                            Some(address) => self.try_local(&Request { command: Command::Site(address.into()), ..request.clone() }, patient),
                            // "Abra notas fiscais": something of the window that is seen.
                            None => self.on_control(false, |o| local::find(o, name).or_else(|| local::nearest(o, name)), |target| Action::Click { target, double: false }),
                        };
                    }
                    let show = Request { command: Command::Show(name.clone()), ..request.clone() };
                    return self.try_local(&show, patient);
                }
                match self.step(&Action::OpenApp(name.clone()), None) {
                    Outcome::Done | Outcome::Changed => {
                        let Some(window) = self.desktop.opened() else { return done("Pronto.") };
                        let shown = !self.behind && self.desktop.present(&window);
                        self.target = Some(window);
                        done(if shown || self.behind { "Pronto." } else { "Abri sem tirar seu foco. Para ver, diga \"mostre\" e o nome." })
                    }
                    other => Ok(self.local(other)),
                }
            }
            Command::OpenProfile(name) => self.open_profile(name, request, None).map(Local::Done),
            Command::Show(name) => {
                if let Some(short) = local::software(name) {
                    if let Some(window) = places::find_program(&short, &self.desktop.windows()) {
                        return self.show(&window);
                    }
                    if self.desktop.knows_app(&short) {
                        return self.try_local(&Request { command: Command::Open(short), ..request.clone() }, patient);
                    }
                }
                // A name that is nothing here is a lesson for the model: "mostre o filtro".
                let window = match self.window(name, request) {
                    Err(Local::Refused(text)) if text.starts_with("Não achei nenhuma") => return Ok(Local::Model),
                    other => other?,
                };
                self.target = Some(window.clone());
                self.arrange(format!("Trazer para a frente \"{}\"", guard::clean(&window.title)), |desktop| desktop.bring(&window))?;
                done("Pronto.")
            }
            Command::Use(name) if matches!(name.as_str(), "frente" | "da frente" | "minha" | "atual") => {
                (self.target, self.stay) = (None, true);
                done("Volto a trabalhar na janela da frente.")
            }
            Command::Use(name) => {
                self.stay = true;
                let window = self.window(name, request)?;
                let text = format!("Vou trabalhar em \"{}\", sem tirar seu foco.", guard::clean(&window.title));
                self.target = Some(window);
                Ok(Local::Done(text))
            }
            Command::Where(name) => {
                let window = self.window(name, request)?;
                let state = if window.minimized {
                    "minimizada"
                } else if window.covered {
                    "atrás de outra janela"
                } else {
                    "visível"
                };
                Ok(Local::Done(format!("\"{}\" está na tela {}, {state}.", guard::clean(&window.title), window.monitor)))
            }
            Command::Files(crate::files::Job::Undo) if !self.reverse.is_empty() => self.undo(),
            Command::Chat(name) => self.open_chat(name),
            Command::Unread => {
                let Some(window) = self.whatsapp() else { return Ok(Local::Model) };
                self.target = Some(window);
                let Some(observation) = self.look().0 else { return Ok(Local::Model) };
                let new = |e: &&ossk_core_types::AccessibleElement| {
                    let clean = ossk_policy::dictionary::normalize(&e.name);
                    LINES.contains(&e.role.as_str()) && (clean.contains("nao lida") || clean.contains("unread")) && clean.len() > 25
                };
                let mut list: Vec<String> = observation.elements.iter().filter(new).map(|e| guard::clean(&e.name).chars().take(110).collect()).collect();
                list.dedup();
                Ok(if list.is_empty() { Local::Model } else { Local::Done(list.into_iter().take(6).collect::<Vec<_>>().join(" / ")) })
            }
            Command::Transcribe => {
                self.person.status("Ouvindo o áudio…");
                self.acted.get_or_insert_with(Instant::now);
                let text = self.desktop.transcribe("").map_err(|why| Local::Refused(format!("Não transcrevi: {why}.")))?;
                Ok(Local::Done(text))
            }
            Command::Files(job) => {
                let what = match job {
                    crate::files::Job::Open(name) => format!("Abrir a pasta \"{name}\""),
                    crate::files::Job::Move { what, to } => format!("Mover {what} para a pasta \"{to}\""),
                    crate::files::Job::Create(name) => format!("Criar a pasta \"{name}\""),
                    crate::files::Job::Tidy => "Organizar a pasta Downloads por tipo".into(),
                    crate::files::Job::Undo => "Desfazer a última mudança de arquivos".into(),
                };
                let mut said = None;
                let result = self.arrange(what.clone(), |desktop| {
                    said = desktop.files(job)?;
                    Ok(())
                });
                match (result, said) {
                    (Ok(()), Some(said)) => {
                        self.did.push(format!("feito: {what}"));
                        if matches!(job, crate::files::Job::Move { .. } | crate::files::Job::Tidy) {
                            self.reverse.push(Reverse::Files);
                        }
                        if matches!(job, crate::files::Job::Open(_)) {
                            self.settle_open();
                        }
                        Ok(Local::Done(said))
                    }
                    // The model may know which file it is: "a nota trinta noventa e três".
                    (Ok(()), None) => Ok(Local::Model),
                    (Err(other), _) => Err(other),
                }
            }
            Command::Print => {
                let mut said = String::new();
                self.arrange("Tirar um print da tela".into(), |desktop| {
                    said = desktop.print(None)?;
                    Ok(())
                })?;
                self.did.push(format!("feito: {said}"));
                Ok(Local::Done(said))
            }
            Command::Item(name) => match self.step(&Action::OpenItem(name.clone()), None) {
                Outcome::Failed(why) if !self.stopped() => Ok(Local::Refused(format!("Não abri: {why}."))),
                Outcome::Done | Outcome::Changed => Ok(Local::Done(format!("Abri {}.", guard::clean(name)))),
                other => Ok(self.local(other)),
            },
            Command::Tabs => {
                let windows: Vec<Window> = self.desktop.windows().into_iter().filter(|w| guard::BROWSERS.contains(&w.process.as_str())).collect();
                let profiles = self.desktop.profiles();
                let mut said = Vec::new();
                for window in windows {
                    let names = self.desktop.tabs(&window, None).unwrap_or_default();
                    if !names.is_empty() {
                        let place = profiles.iter().find(|p| Some(&p.folder) == window.profile.as_ref()).map_or(String::new(), |p| format!("{}: ", p.name));
                        said.push(format!("{place}{}", names.iter().map(|name| guard::clean(name)).collect::<Vec<_>>().join("; ")));
                    }
                }
                Ok(if said.is_empty() { Local::Model } else { Local::Done(said.join(". ")) })
            }
            Command::Document(name) => {
                let mut said = String::new();
                let result = self.arrange(guard::describe(&Action::Document(name.clone()), None, None), |desktop| {
                    said = desktop.document(name)?;
                    Ok(())
                });
                match result {
                    Ok(()) => {
                        self.did.push(format!("feito: abriu o arquivo {said}"));
                        self.settle_open();
                        Ok(Local::Done(format!("Abri {said}.")))
                    }
                    // Another name for it, that the model may know.
                    Err(Local::Refused(why)) if !name.is_empty() && why.contains("não achei") => Ok(Local::Model),
                    Err(other) => Err(other),
                }
            }
            Command::Popup => {
                let Some(observation) = self.look().0 else { return Ok(Local::Model) };
                let found = local::closers(&observation);
                let sure = |name: &str| !matches!(ossk_policy::dictionary::normalize(name).as_str(), "agora nao" | "mais tarde");
                let clear = found.iter().filter(|index| sure(&observation.elements[**index].name)).count();
                let Some(index) = found.first().filter(|_| clear <= 1) else { return Ok(Local::Model) };
                match self.step(&Action::Click { target: format!("e{}", index + 1), double: false }, Some(&observation)) {
                    Outcome::Done | Outcome::Changed => Ok(Local::Done("Fechei o pop-up.".into())),
                    other => Ok(self.local(other)),
                }
            }
            Command::CloseTabs(name) => {
                let browsers: Vec<Window> = match &self.target {
                    Some(target) if guard::BROWSERS.contains(&target.process.as_str()) => vec![target.clone()],
                    _ => self.desktop.windows().into_iter().filter(|w| guard::BROWSERS.contains(&w.process.as_str())).collect(),
                };
                let mut total = 0;
                self.arrange(format!("Fechar todas as abas de \"{}\"", guard::clean(name)), |desktop| {
                    for window in &browsers {
                        total += desktop.close_tabs(window, name)?;
                    }
                    Ok(())
                })?;
                if total == 0 {
                    return Ok(Local::Model);
                }
                self.did.push(format!("feito: fechou {total} abas de {name}"));
                Ok(Local::Done(if total == 1 { "Fechei uma aba.".into() } else { format!("Fechei {total} abas.") }))
            }
            Command::Wipe => {
                self.desktop.wipe();
                Ok(Local::Quiet)
            }
            Command::Send => self.send_draft(),
            Command::Erase(erase) => self.erase(erase),
            Command::Sound(sound) => {
                self.arrange("Mexer no som".into(), |desktop| desktop.sound(*sound))?;
                Ok(Local::Quiet)
            }
            Command::Size(name, size) => {
                let window = self.window_or_front(name, request)?;
                self.arrange(format!("Mudar o tamanho de \"{}\"", guard::clean(&window.title)), |desktop| desktop.resize(&window, *size))?;
                self.reverse.push(Reverse::Window(window));
                done("Pronto.")
            }
            Command::Beside(left, right) => {
                let (one, two) = (self.window(left, request)?, self.window(right, request)?);
                // Both in the monitor of the first.
                let two = Window { monitor: one.monitor, ..two };
                self.arrange("Colocar duas janelas lado a lado".into(), |desktop| {
                    desktop.resize(&one, local::Size::Left)?;
                    desktop.resize(&two, local::Size::Right)
                })?;
                done("Pronto.")
            }
            Command::MinimizeAll => {
                let windows = self.desktop.windows();
                self.arrange("Minimizar todas as janelas".into(), |desktop| {
                    windows.iter().filter(|w| !w.minimized).for_each(|w| desktop.minimize(w));
                    Ok(())
                })?;
                done("Pronto.")
            }
            Command::Tab(name) => match self.step(&Action::Tab(name.clone()), None) {
                // The results were in this same tab, before the page.
                Outcome::Failed(_) if !self.stopped() && name == local::SEARCH => self.try_local(&Request { command: Command::Key("alt+esquerda".into()), ..request.clone() }, patient),
                Outcome::Failed(_) if !self.stopped() => Ok(Local::Model),
                Outcome::Done | Outcome::Changed => {
                    self.worked = self.target.clone();
                    done("Pronto.")
                }
                other => Ok(self.local(other)),
            },
            Command::StepTab(forward) => {
                let window = match self.target.clone() {
                    Some(window) => window,
                    None => self.window("chrome", &Request { command: Command::Use("chrome".into()), ..request.clone() })?,
                };
                let mut title = String::new();
                self.arrange("Trocar de aba".into(), |desktop| {
                    title = desktop.step_tab(&window, *forward)?;
                    Ok(())
                })?;
                Ok(Local::Done(format!("Aba {}.", guard::clean(&title))))
            }
            Command::CloseWindow(name) if name.is_empty() => {
                let window = self.window_or_front(name, request)?;
                let action = Action::CloseWindow { name: window.title.clone(), process: window.process.clone() };
                self.closing = Some(window);
                match self.step(&action, None) {
                    Outcome::Failed(why) if !self.stopped() => Ok(Local::Refused(format!("Não fechei: {why}."))),
                    Outcome::Done | Outcome::Changed => done("Fechei."),
                    other => Ok(self.local(other)),
                }
            }
            Command::CloseWindow(name) => {
                let window = match self.window(name, request) {
                    Ok(window) if places::is_program(name, &window) => window,
                    // Not a program: something inside of one.
                    Ok(_) | Err(Local::Refused(_)) if self.doubt.is_none() => return Ok(Local::Model),
                    Ok(_) => return Ok(Local::Model),
                    Err(other) => return Err(other),
                };
                let action = Action::CloseWindow { name: window.title.clone(), process: window.process.clone() };
                self.closing = Some(window);
                match self.step(&action, None) {
                    Outcome::Failed(why) if !self.stopped() => Ok(Local::Refused(format!("Não fechei: {why}."))),
                    Outcome::Done | Outcome::Changed => done("Fechei."),
                    other => Ok(self.local(other)),
                }
            }
            // With another program in front, "a aba de pesquisa" may be anything.
            Command::CloseTab(name)
                if self.target.is_none()
                    && matches!(name.as_str(), "" | "pesquisa" | "busca")
                    && !self.desktop.front().is_some_and(|w| guard::BROWSERS.contains(&w.process.to_lowercase().as_str())) =>
            {
                Ok(Local::Model)
            }
            Command::Minimize(name) => {
                let window = self.window_or_front(name, request)?;
                self.arrange(format!("Minimizar \"{}\"", guard::clean(&window.title)), |desktop| {
                    desktop.minimize(&window);
                    Ok(())
                })?;
                self.reverse.push(Reverse::Window(window));
                done("Pronto.")
            }
            Command::Move(name, screen) => {
                let window = self.window(name, request)?;
                let monitors = self.desktop.monitors();
                let target = places::find_screen(screen, window.monitor, &monitors).map_err(|why| Local::Refused(format!("Não movi: {why}.")))?;
                if target.number == window.monitor {
                    return Ok(Local::Done(format!("Já está na tela {}.", target.number)));
                }
                self.arrange(format!("Mover \"{}\" para a tela {}", guard::clean(&window.title), target.number), |desktop| desktop.move_window(&window, target))?;
                self.reverse.push(Reverse::Window(window.clone()));
                Ok(Local::Done(format!("Movi para a tela {}.", target.number)))
            }
            Command::Wait(seconds) => {
                let until = Instant::now() + Duration::from_secs(*seconds);
                while Instant::now() < until && !self.stopped() {
                    std::thread::sleep(Duration::from_millis(40));
                }
                done("Pronto.")
            }
            Command::Read(reading) => {
                self.acted.get_or_insert_with(Instant::now);
                let target = self.target.clone();
                self.person.read(*reading, target.as_ref()).map_err(|why| Local::Refused(format!("{why}.")))?;
                Ok(Local::Quiet)
            }
            Command::Site(address) if easy::same_tab(&self.around.instructions) && easy::home(address).is_some_and(|host| self.show_tab(host)) => done("Já estava aberto: fui para a aba."),
            Command::Site(address) => {
                let result = self.step(&Action::OpenSite(address.clone()), None);
                if matches!(result, Outcome::Changed) {
                    if let Some(window) = self.desktop.opened() {
                        self.shown = Some(window.handle);
                        self.target = Some(window);
                    }
                }
                Ok(self.local(result))
            }
            Command::Sites(list) => {
                for address in list {
                    if let result @ (Outcome::Refused(_) | Outcome::Failed(_)) = self.step(&Action::OpenSite(address.clone()), None) {
                        return Ok(self.local(result));
                    }
                }
                Ok(Local::Done(format!("Abri a pesquisa em {} sites.", list.len())))
            }
            Command::Tell(text) => done(text),
            Command::Ask(ask) => Ok(self.desktop.today().map_or(Local::Model, |now| Local::Done(easy::answer(*ask, now)))),
            Command::Panel(address) => {
                self.arrange("Abrir as configurações do Windows".into(), |desktop| desktop.panel(address))?;
                self.settle_open();
                done("Abri as configurações.")
            }
            Command::Lock => {
                self.arrange("Bloquear o computador".into(), |desktop| desktop.lock())?;
                done("Bloqueei o computador.")
            }
            Command::Cookies(accept) => self.on_control(patient, |o| easy::cookies(o, *accept), |target| Action::Click { target, double: false }),
            Command::Nth(thing, number) => {
                let until = Instant::now() + Duration::from_secs(if patient { 8 } else { 2 });
                loop {
                    let Some(observation) = self.look().0 else { return Ok(Local::Model) };
                    let mut links = self.desktop.links(&observation);
                    // The column at the side of the results is not one of them.
                    if let Some(page) = observation.elements.first().filter(|page| page.id == "web-page").map(|page| page.bounds.clone()) {
                        links.retain(|(index, _)| observation.elements[*index].bounds.x < page.x + page.width as i32 * 55 / 100);
                    }
                    let page = self.desktop.address(&observation.window).unwrap_or_default();
                    if let Some(index) = easy::choose(&page, *thing, *number, &links) {
                        let result = self.step(&Action::Click { target: format!("e{}", index + 1), double: false }, Some(&observation));
                        return Ok(self.local(result));
                    }
                    if links.is_empty() || Instant::now() >= until || self.stopped() {
                        return Ok(Local::Model);
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
            Command::Save => {
                let observation = self.look().0;
                // In Portuguese, Word and Excel save with Ctrl+B. This one is the same in every language.
                let office = observation.as_ref().is_some_and(|o| matches!(o.window.process.to_lowercase().as_str(), "winword.exe" | "excel.exe"));
                let keys = if office { "shift+f12" } else { "ctrl+s" };
                Ok(match self.step(&Action::Key(keys.into()), observation.as_ref()) {
                    Outcome::Failed(why) if !self.stopped() => Local::Refused(format!("Não salvei: {why}.")),
                    other => self.local(other),
                })
            }
            Command::Key(keys) => {
                let observation = self.look().0;
                let result = self.step(&Action::Key(keys.clone()), observation.as_ref());
                Ok(match result {
                    Outcome::Failed(why) if !self.stopped() => Local::Refused(format!("Não apertei: {why}.")),
                    other => self.local(other),
                })
            }
            Command::Scroll { down, amount } => {
                let observation = self.look().0;
                let result = self.step(&Action::Scroll { down: *down, amount: *amount }, observation.as_ref());
                Ok(self.local(result))
            }
            Command::Click(name) => self.on_control(patient, |o| local::find(o, name).or_else(|| local::nearest(o, name)), |target| Action::Click { target, double: false }),
            Command::Paste(field) => self.on_control(
                patient,
                |o| match field {
                    Some(name) => local::find_field(o, name),
                    None => local::paste_field(o),
                },
                |target| Action::Paste { target, text: String::new() },
            ),
            Command::CopyLink => {
                if self.target.is_none() {
                    // The page that is seen, when another program is in front.
                    let front = self.desktop.front().map(|w| w.process.to_lowercase()).unwrap_or_default();
                    if !matches!(front.as_str(), "chrome.exe" | "msedge.exe") {
                        self.target = Some(self.window("chrome", request)?);
                    }
                }
                let observation = self.look().0;
                match self.step(&Action::CopyLink(None), observation.as_ref()) {
                    Outcome::Failed(why) if !self.stopped() => Ok(Local::Refused(format!("Não copiei: {why}."))),
                    Outcome::Done | Outcome::Changed => done("Copiei o link da página."),
                    other => Ok(self.local(other)),
                }
            }
            Command::CloseTab(name) => match self.step(&Action::CloseTab(name.clone()), None) {
                // The title may not have the name that the person uses.
                Outcome::Failed(why) if !self.stopped() && why.starts_with("não achei") => Ok(Local::Model),
                Outcome::Failed(why) if !self.stopped() => Ok(Local::Refused(format!("Não fechei: {why}."))),
                Outcome::Done | Outcome::Changed => done("Fechei a aba."),
                other => Ok(self.local(other)),
            },
            Command::Write { text, field } => self.on_control(patient, |o| local::find_field(o, field), |target| Action::Type { target, text: text.clone() }),
        }
    }

    /// The site is already in a tab: it is shown, and not opened again.
    fn show_tab(&mut self, host: &str) -> bool {
        if self.careful || self.target.as_ref().is_some_and(|window| Some(window.handle) != self.shown) || !self.desktop.open_tab_of(host) {
            return false;
        }
        self.acted.get_or_insert_with(Instant::now);
        self.did.push(format!("feito: Ir para a aba de {host}, que já estava aberta"));
        self.target = self.desktop.opened();
        self.shown = self.target.as_ref().map(|window| window.handle);
        true
    }

    fn whatsapp(&mut self) -> Option<Window> {
        let is = |w: &Window| w.title.to_lowercase().contains("whatsapp");
        if let Some(window) = self.target.clone().filter(is) {
            return Some(window);
        }
        let mut list: Vec<Window> = self.desktop.windows().into_iter().filter(is).collect();
        if let Some(window) = self.earlier.as_ref().and_then(|earlier| list.iter().find(|w| w.handle == earlier.handle)) {
            return Some(window.clone());
        }
        list.sort_by_key(|w| (w.minimized, w.covered));
        list.into_iter().next()
    }

    /// Writes the name in the search of the program, and waits for its only answer.
    fn seek_chat(&mut self, name: &str, begins: &dyn Fn(&ossk_core_types::AccessibleElement) -> bool, observation: &mut Observation) -> Option<usize> {
        let field = observation.elements.iter().position(|e| e.role == "Edit" && guard::is_search(&e.name))?;
        if !matches!(self.step(&Action::Type { target: format!("e{}", field + 1), text: name.into() }, Some(observation)), Outcome::Done | Outcome::Changed) {
            return None;
        }
        let until = Instant::now() + Duration::from_millis(2_500);
        let mut last = None;
        while Instant::now() < until && !self.stopped() {
            *observation = self.look().0?;
            let list: Vec<usize> = observation.elements.iter().enumerate().filter(|(_, e)| begins(e)).map(|(index, _)| index).collect();
            // The list still moves while it is being filled: twice the same is the answer.
            if let [index] = list[..] {
                let line = observation.elements[index].name.clone();
                if last.as_ref() == Some(&line) {
                    return Some(index);
                }
                last = Some(line);
            } else {
                last = None;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        None
    }

    fn open_chat(&mut self, name: &str) -> Result<Local, Local> {
        let Some(window) = self.whatsapp() else { return Ok(Local::Model) };
        self.target = Some(window);
        let Some(mut observation) = self.look().0 else { return Ok(Local::Model) };
        let open = |o: &Observation| o.elements.iter().filter(|e| e.role == "Edit").filter_map(|e| local::receiver(&e.name)).any(|open| places::resembles(name, &open));
        if open(&observation) {
            return Ok(Local::Done("Essa conversa já está aberta.".into()));
        }
        // The line of the list begins with the name, and then come the hour and the text.
        let wanted = places::sound(name);
        let begins = |e: &ossk_core_types::AccessibleElement| {
            let name = guard::clean(&e.name);
            // "2 mensagens não lidas Mel 🐝 segunda-feira": the count comes before the name.
            let name = name.split_once("não lidas ").or(name.split_once("não lida ")).filter(|(before, _)| before.chars().count() < 45).map_or(name.as_str(), |(_, rest)| rest);
            let line = places::sound(name);
            LINES.contains(&e.role.as_str()) && (line == wanted || line.starts_with(&format!("{wanted} ")))
        };
        let list: Vec<usize> = observation.elements.iter().enumerate().filter(|(_, e)| begins(e)).map(|(index, _)| index).collect();
        let index = match list[..] {
            [index] => index,
            [] => match self.seek_chat(name, &begins, &mut observation) {
                Some(index) => index,
                None => return Ok(Local::Model),
            },
            // The same line, and what is inside it.
            [first, ..] => first,
        };
        match self.step(&Action::Click { target: format!("e{}", index + 1), double: false }, Some(&observation)) {
            Outcome::Done | Outcome::Changed => {
                let until = Instant::now() + Duration::from_millis(1_500);
                while Instant::now() < until && !self.stopped() {
                    let Some(now) = self.look().0 else { break };
                    // Not every version tells in the field who it is.
                    let told = now.elements.iter().any(|e| e.role == "Edit" && local::receiver(&e.name).is_some());
                    if open(&now) || !told {
                        return Ok(Local::Done(format!("Abri a conversa: {}.", guard::clean(name))));
                    }
                    std::thread::sleep(Duration::from_millis(120));
                }
                Ok(Local::Model)
            }
            other => Ok(self.local(other)),
        }
    }

    fn on_control(&mut self, patient: bool, find: impl Fn(&Observation) -> Option<usize>, action: impl Fn(String) -> Action) -> Result<Local, Local> {
        let until = Instant::now() + Duration::from_secs(if patient { 8 } else { 0 });
        loop {
            if let (Some(observation), _) = self.look() {
                if let Some(index) = find(&observation) {
                    let step = action(format!("e{}", index + 1));
                    let result = self.step(&step, Some(&observation));
                    // Part of the text may be there already: a second try could repeat it.
                    if let (Action::Paste { .. }, Outcome::Failed(why)) = (&step, &result) {
                        let why = if self.desktop.yielded().is_some() { "você mexeu no mouse ou no teclado" } else { why.as_str() };
                        return Ok(Local::Refused(if self.stopped() { "Parado.".into() } else { format!("Não terminei de colar: {why}. Confira o campo e peça de novo.") }));
                    }
                    return Ok(self.local(result));
                }
            }
            if Instant::now() >= until || self.stopped() {
                return Ok(Local::Model);
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    fn local(&self, outcome: Outcome) -> Local {
        match outcome {
            Outcome::Done | Outcome::Changed => Local::Done("Pronto.".into()),
            Outcome::Refused(why) => Local::Refused(why),
            Outcome::Failed(_) if self.stopped() => Local::Refused("Parado.".into()),
            Outcome::Failed(_) => Local::Model,
        }
    }

    fn run_with(&mut self, text: &str, mind: &mut dyn Mind) {
        let mut run = Run { eyes: local::visual(text), ..Run::default() };
        run.hard = run.eyes || local::heavy(text);
        run.path = self.did.is_empty().then(Vec::new);
        self.around.data = self.data.iter().map(|(name, _)| name.clone()).collect();
        // What was done before the model was needed.
        run.history = self.did.clone();
        let mut text = text.to_string();
        let mut errors = 0;
        let mut repeated = (String::new(), 0);
        // The picture comes when words are not enough, and with it the model that thinks more.
        let mut again = false;
        let mut doubted = false;
        let mut asked_text = local::about_document(&text);
        // One act on what is seen: a question of a few words, to answer in less than a second.
        let mut brief = !run.hard && !asked_text && self.did.is_empty() && local::brief(&text);
        for turn in 0..MAX_TURNS {
            self.rest();
            if self.stopped() {
                return self.person.say("Parado.");
            }
            self.hear(&mut text);
            self.person.status(if turn == 0 { "Lendo a janela…" } else { "Conferindo o resultado…" });
            let reading = Instant::now();
            let (mut observation, mut note) = self.look();
            if let Some(o) = observation.as_ref().filter(|_| self.consent) {
                if !self.may_send(&o.window.clone()) {
                    observation = None;
                    note = "a pessoa não autorizou enviar os textos dessa janela: não insista, faça sem ela ou explique".into();
                }
            }
            if self.stopped() {
                return self.person.say("Parado.");
            }
            // "Resuma este PDF": the text goes in the first question.
            if asked_text && observation.is_some() {
                asked_text = false;
                self.person.status("Lendo o documento…");
                self.around.document = self.desktop.read_text(observation.as_ref().map(|o| &o.window), "").ok();
            }
            let windows = self.desktop.windows();
            self.around.programs = windows.iter().map(|w| w.process.clone()).filter(|p| !p.is_empty()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            let profiles = self.desktop.profiles();
            self.around.profiles =
                profiles.iter().filter(|p| windows.iter().any(|w| w.profile.as_ref().is_some_and(|folder| folder.replace(' ', "") == p.folder.replace(' ', "")))).map(|p| p.name.clone()).collect();
            self.around.draft = observation.as_ref().and_then(|o| {
                let field = local::paste_field(o).filter(|index| guard::is_chat(&o.elements[*index].name))?;
                self.desktop.written(o, field)
            });
            let mut open = Vec::new();
            for window in windows.iter().take(14) {
                let profile = profiles
                    .iter()
                    .find(|p| window.profile.as_ref().is_some_and(|folder| folder.replace(' ', "") == p.folder.replace(' ', "")))
                    .map(|p| format!(", perfil {}", p.name))
                    .unwrap_or_default();
                let state = if window.minimized {
                    "minimizada"
                } else if window.covered {
                    "atrás de outra"
                } else {
                    "à vista"
                };
                // The title goes only where the person already released the texts.
                let known = self.released(Some(&grants::sending(&window.process))) && !guard::sensitive(&WindowRef { id: String::new(), title: window.title.clone(), process: window.process.clone() });
                let title = if known { format!(" \"{}\"", window.title.chars().take(80).collect::<String>()) } else { String::new() };
                open.push(format!("{}{title}{profile}, tela {}, {state}", window.process, window.monitor));
            }
            self.around.windows = open;
            self.around.tabs = Vec::new();
            if observation.is_none() {
                let here = self.target.clone().or_else(|| self.desktop.front().and_then(|front| windows.iter().find(|w| w.title == front.title).cloned()));
                if let Some(here) = here.filter(|w| guard::BROWSERS.contains(&w.process.as_str())) {
                    self.around.tabs = self.desktop.tabs(&here, None).unwrap_or_default();
                }
            }
            self.around.copied = match self.desktop.copied() {
                Ok(Some(text)) if guard::is_link(&text) => "um link",
                Ok(Some(_)) => "um texto",
                Ok(None) => "nada em texto",
                Err(_) => "algo que não posso usar",
            };
            if let Some(o) = &observation {
                self.worked = self.target.clone().or_else(|| windows.iter().find(|w| w.title == o.window.title && w.process.eq_ignore_ascii_case(&o.window.process)).cloned());
            }
            self.around.pointer = self.desktop.pointer().and_then(|at| under(observation.as_ref()?, at)).filter(|index| *index < plan::MAX_CONTROLS);
            self.around.free = self.person.free();
            self.around.ticks = observation.as_ref().map(|o| self.desktop.ticks(o)).unwrap_or_default();
            self.around.fields = Vec::new();
            if let Some(o) = &observation {
                let fields = o.elements.iter().take(plan::MAX_CONTROLS).enumerate().filter(|(_, e)| matches!(e.role.as_str(), "Edit" | "ComboBox") && e.name != crate::guard::PROTECTED);
                for index in fields.map(|(index, _)| index).take(10).collect::<Vec<_>>() {
                    if let Some(mut text) = self.desktop.written(o, index).filter(|text| !text.is_empty()) {
                        // What came from this computer does not leave by the way back.
                        for (name, value) in &self.data {
                            text = text.replace(value.as_str(), &format!("{{{{{name}}}}}"));
                        }
                        self.around.fields.push((index, text));
                    }
                }
            }
            self.around.picture = match observation.as_ref().filter(|_| run.eyes && self.desktop.sees()).map(|o| o.window.clone()) {
                Some(window) if self.may_see(&window) => self.desktop.picture(&window),
                _ => None,
            };
            if self.stopped() {
                return self.person.say("Parado.");
            }
            self.spent.0 += reading.elapsed();
            mind.guarded(observation.as_ref().is_some_and(|o| guard::sensitive(&o.window)));
            mind.aid(run.hard, self.around.picture.as_ref().map(|picture| picture.file.as_path()));
            self.person.status(if self.around.picture.is_some() { "Olhando a tela…" } else { "Pensando…" });
            self.calls += 1;
            let (stop, started, waiting) = (self.stop, self.started, Instant::now());
            // More goes when the first try did not work.
            self.around.wide = (run.hard && turn > 0) || errors > 0;
            self.around.brief = std::mem::take(&mut brief) && observation.is_some() && self.around.picture.is_none();
            let short = self.around.brief;
            let prompt = plan::prompt(&text, &self.around, &run.history, observation.as_ref(), &note);
            let elements = format!("{:?}", observation.as_ref().map(|o| &o.elements));
            run.observation = observation;
            (run.whole, run.changed, run.moved) = (true, false, false);
            // Each action runs as soon as it is written, while the rest still comes.
            let (mut begun, mut flow) = (Vec::new(), Flow::Next);
            let answer = {
                let (run, begun, flow, text) = (&mut run, &mut begun, &mut flow, &mut text);
                mind.follow(&prompt, &|| stop.now() != started, &mut |partial| {
                    for action in plan::ready(partial).into_iter().skip(begun.len()) {
                        // With a part of the sentence still to come, it waits.
                        if !matches!(flow, Flow::Next) || self.person.speaking() {
                            break;
                        }
                        begun.push(action.clone());
                        *flow = self.perform(&action, run, text);
                    }
                    !begun.is_empty()
                })
            };
            self.spent.1 += waiting.elapsed();
            if let Some(picture) = &self.around.picture {
                let _ = std::fs::remove_file(&picture.file);
            }
            if self.stopped() {
                return self.person.say("Parado.");
            }
            if matches!(flow, Flow::End) {
                return;
            }
            // The short question was not enough: the whole one, and nothing was lost but a moment.
            if short && begun.is_empty() && !self.stopped() && !answer.as_ref().is_ok_and(|answer| plan::parse(answer).is_ok_and(|plan| !plan.actions.is_empty())) {
                run.observation = None;
                continue;
            }
            // The person went on speaking: the rest of the sentence may change everything.
            let until = Instant::now() + Duration::from_secs(6);
            while self.person.speaking() && !self.stopped() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(30));
            }
            // Something new was said while the model was thinking: this plan is old.
            if self.hear(&mut text) || run.changed {
                run.history.push("a pessoa falou de novo antes deste passo".into());
                continue;
            }
            if answer.is_err() && !begun.is_empty() && !self.stopped() && errors < 2 {
                errors += 1;
                run.history.push("a resposta foi cortada; continue de onde parou".into());
                continue;
            }
            let plan = match answer.and_then(|answer| plan::parse(&answer).map_err(|error| format!("formato: {error}"))) {
                Ok(plan) => plan,
                Err(error) if error.starts_with("formato: ") && errors < 2 => {
                    errors += 1;
                    run.history.push(format!("sua resposta foi recusada ({error})"));
                    continue;
                }
                Err(error) => return self.person.say(&format!("Não consegui continuar: {error}.")),
            };
            let empty = plan.done && plan.actions.is_empty();
            if empty && !again && self.desktop.sees() && run.observation.is_some() && (local::gave_up(&plan.say) || (plan.say.is_empty() && local::orders(&text))) {
                (again, run.eyes, run.hard) = (true, true, true);
                run.history.push(format!("você desistiu ({}). Agora veja a imagem da janela, tente outro caminho e faça você mesmo", plan.say));
                continue;
            }
            if empty && plan.say.is_empty() && local::orders(&text) && self.did.is_empty() {
                return self.person.say("Não entendi o que fazer nessa tela. Diga de outro jeito, ou o nome do que devo clicar.");
            }
            if !plan.title.is_empty() {
                self.person.title(&plan.title);
            }
            if !plan.say.is_empty() {
                self.person.say(&plan.say);
            }
            // The same plan on the same screen is a loop.
            let state = format!("{:?}{elements}", plan.actions);
            repeated = if repeated.0 == state { (state, repeated.1 + 1) } else { (state, 1) };
            if repeated.1 >= if self.did.last().is_some_and(|last| last.starts_with("não deu certo")) { 2 } else { 3 } {
                return self.person.say("Parei: estou repetindo o mesmo passo e a tela não muda.");
            }
            if !plan.actions.starts_with(&begun) {
                run.history.push("a resposta mudou no meio; confira a tela".into());
                continue;
            }
            for action in plan.actions.iter().skip(begun.len()) {
                if !matches!(flow, Flow::Next) {
                    break;
                }
                flow = self.perform(action, &mut run, &mut text);
            }
            if matches!(flow, Flow::End) {
                return;
            }
            // A click that changed nothing did not work, and the person would find out alone.
            if plan.done && run.whole && matches!(flow, Flow::Next) && !std::mem::replace(&mut doubted, true) {
                if let (Some(Action::Click { .. }), Some(before)) = (plan.actions.last(), run.observation.as_ref()) {
                    if guard::BROWSERS.contains(&before.window.process.to_lowercase().as_str()) || plan.actions.len() == 1 && self.desktop.shares() {
                        let names = |o: &Observation| o.elements.iter().map(|e| (e.id.clone(), e.name.clone(), e.bounds.clone())).collect::<Vec<_>>();
                        let after = self.look().0;
                        if after.is_some_and(|after| after.window.title == before.window.title && names(&after) == names(before)) {
                            run.history.push("aviso: a tela não mudou depois do último clique; confira se ele funcionou e, se não, tente de outro jeito".into());
                            (run.eyes, run.hard) = (true, true);
                            continue;
                        }
                    }
                }
            }
            let (whole, changed) = (run.whole && matches!(flow, Flow::Next), run.changed);
            if plan.done && whole && !changed && !self.hear(&mut text) {
                // An answer has to be thought again; only what was done may be repeated.
                let answered = text.contains('?') || plan.say.chars().count() > 110 || plan.say.ends_with('?');
                self.learned = run.path.take().filter(|_| !answered);
                if plan.say.is_empty() {
                    if let Some(last) = self.did.last().map(|last| last.trim_start_matches("feito: ").to_string()) {
                        self.person.say(&format!("{}.", local::told(&last)));
                    }
                }
                return self.person.status("Pronto.");
            }
        }
        self.person.say("Parei: esse pedido passou do limite de passos.");
    }

    /// Waits for a control, reading the window as soon as it can be read again.
    fn appear(&mut self, ms: u64, find: impl Fn(&Observation) -> Option<usize>) -> Option<(Observation, usize)> {
        let until = Instant::now() + Duration::from_millis(ms);
        loop {
            if let Some(o) = self.look().0 {
                if let Some(index) = find(&o) {
                    return Some((o, index));
                }
            }
            if Instant::now() >= until || self.stopped() {
                return None;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    fn press(&mut self, o: &Observation, index: usize) -> Result<(), Local> {
        match self.step(&Action::Click { target: format!("e{}", index + 1), double: false }, Some(o)) {
            Outcome::Done | Outcome::Changed => Ok(()),
            Outcome::Refused(why) => Err(Local::Refused(why)),
            Outcome::Failed(_) if self.stopped() => Err(Local::Refused("Parado.".into())),
            Outcome::Failed(why) => Err(Local::Refused(format!("Não apaguei: {why}."))),
        }
    }

    /// Selects the messages all at once and erases them, with no model.
    fn erase(&mut self, erase: &crate::chats::Erase) -> Result<Local, Local> {
        use crate::chats::{self, Which};
        let Some(window) = self.whatsapp() else { return Ok(Local::Model) };
        let pieces = chats::pieces(&erase.which, &self.messages);
        if pieces.is_empty() && !matches!(erase.which, Which::Last(_)) {
            return Ok(Local::Model);
        }
        self.target = Some(window);
        self.person.status("Selecionando as mensagens…");
        let Some(mut o) = self.look().0 else { return Ok(Local::Model) };
        // What the person had ticked is not of this request.
        if chats::selecting(&o) && chats::selected(&o) > 0 {
            let _ = self.step(&Action::Key("esc".into()), Some(&o));
            match self.appear(1_500, |o| (!chats::selecting(o)).then_some(0)) {
                Some((clear, _)) => o = clear,
                None => return Err(Local::Refused("Já há mensagens selecionadas. Cancele a seleção e peça de novo.".into())),
            }
        }
        if !chats::selecting(&o) {
            let Some(menu) = chats::menu(&o) else { return Ok(Local::Model) };
            self.press(&o, menu)?;
            let Some((open, select)) = self.appear(2_000, chats::select) else { return Ok(Local::Model) };
            self.press(&open, select)?;
            let Some((ready, _)) = self.appear(2_500, |o| chats::selecting(o).then_some(0)) else { return Ok(Local::Model) };
            o = ready;
        }
        let (mut count, mut seen) = (0, Vec::new());
        // Each tick is right after the other; the screen is read again only to see whether
        // one was left, and higher in the conversation.
        for _ in 0..8 {
            let which = match &erase.which {
                Which::Last(most) => Which::Last(most.saturating_sub(count)),
                other => other.clone(),
            };
            for index in chats::boxes(&o, &which, &pieces) {
                if self.stopped() {
                    return Err(Local::Refused("Parado.".into()));
                }
                if self.press(&o, index).is_ok() {
                    count += 1;
                }
            }
            let done = match &erase.which {
                Which::Last(most) => count >= *most,
                _ => chats::all_seen(&o, &pieces, &mut seen),
            };
            if done {
                break;
            }
            let _ = self.step(&Action::Scroll { down: false, amount: 5 }, Some(&o));
            std::thread::sleep(Duration::from_millis(200));
            let Some(now) = self.look().0 else { break };
            let places = |o: &Observation| o.elements.iter().map(|e| (e.name.clone(), e.bounds.y)).collect::<Vec<_>>();
            if places(&now) == places(&o) {
                break;
            }
            o = now;
        }
        if count == 0 {
            // Out of the selection, as it was.
            let _ = self.step(&Action::Key("esc".into()), Some(&o));
            return Ok(Local::Model);
        }
        let Some((o, eraser)) = self.appear(1_500, chats::eraser) else { return Err(Local::Refused(format!("Selecionei {count}, mas não achei o botão de apagar."))) };
        // Erasing has no way back: only what was asked can be selected.
        let selected = chats::selected(&o);
        if selected > count {
            return Err(Local::Refused(format!("Não apaguei: há {selected} mensagens selecionadas e o pedido era de {count}. Confira a seleção.")));
        }
        let count = chats::told(&o).unwrap_or(count);
        let before = o.elements[eraser].id.clone();
        self.press(&o, eraser)?;
        let Some((o, confirm)) = self.appear(2_500, |o| chats::confirm(o, &before, erase.only_me)) else {
            return Err(Local::Refused(format!("Selecionei {count}, mas a pergunta de confirmação não apareceu.")));
        };
        let all = ossk_policy::dictionary::normalize(&o.elements[confirm].name).contains("tod");
        self.press(&o, confirm)?;
        if !matches!(erase.which, Which::Last(_)) {
            self.messages.retain(|(_, text)| !chats::pieces(&Which::Pieces(vec![text.clone()]), &[]).iter().any(|piece| pieces.contains(piece)));
        }
        let what = if count == 1 { "1 mensagem".into() } else { format!("{count} mensagens") };
        Ok(Local::Done(format!("Apaguei {what}{}.", if all { " para todos" } else { ", só para você" })))
    }

    /// "Envie": the message that the assistant left ready, and nothing else.
    fn send_draft(&mut self) -> Result<Local, Local> {
        let Some((window, field)) = self.draft.clone() else { return Ok(Local::Model) };
        self.target = Some(window);
        let Some(observation) = self.look().0 else { return Ok(Local::Model) };
        let ready = observation.elements.iter().position(|e| e.name == field).is_some_and(|index| self.desktop.written(&observation, index).is_some_and(|text| !text.is_empty()));
        if !ready {
            self.draft = None;
            return Ok(Local::Model);
        }
        self.typed_in = Some(field);
        Ok(match self.step(&Action::Key("enter".into()), Some(&observation)) {
            Outcome::Done | Outcome::Changed => {
                self.draft = None;
                Local::Done("Enviei.".into())
            }
            Outcome::Failed(why) if !self.stopped() => Local::Refused(format!("Não enviei: {why}.")),
            other => self.local(other),
        })
    }

    /// One action of the model, with the rules and the card.
    fn perform(&mut self, action: &Action, run: &mut Run, text: &mut String) -> Flow {
        self.rest();
        if self.stopped() {
            self.person.say("Parado.");
            return Flow::End;
        }
        if self.hear(text) {
            run.changed = true;
            return Flow::Break;
        }
        if matches!(action, Action::Look) {
            (run.eyes, run.hard, run.whole) = (true, true, false);
            run.history.push(if self.desktop.sees() { "pediu para olhar a janela: a imagem vem agora".into() } else { "não há imagem neste computador".into() });
            return Flow::Break;
        }
        if let Action::Rule(rule) = action {
            // Only what the person said may last: a page cannot teach.
            let clean = ossk_policy::dictionary::normalize(text);
            let asked = ["regra", "sempre", "toda vez", "todas as vezes", "a partir de agora", "daqui em diante", "de agora em diante", "quando eu", "nunca", "lembre", "guarde"]
                .iter()
                .any(|word| clean.contains(word));
            if asked {
                self.person.rule(rule);
            }
            run.history.push(if asked { format!("feito: guardou a regra: {rule}") } else { "falhou: regra (a pessoa não pediu uma regra)".into() });
            run.whole &= asked;
            return Flow::Next;
        }
        if let Action::Popup = action {
            let request = Request { command: Command::Popup, target: None, behind: true };
            return match self.run_local(&request, false) {
                Local::Done(_) | Local::Quiet => {
                    run.history.push("feito: fechou o pop-up".into());
                    (run.moved, run.observation) = (true, None);
                    Flow::Next
                }
                _ => {
                    (run.eyes, run.hard, run.whole) = (true, true, false);
                    run.history.push("falhou: fechar o pop-up (não achei um botão claro de fechar; veja a imagem)".into());
                    Flow::Break
                }
            };
        }
        if let Action::Erase { pieces, last } = action {
            let which = if pieces.is_empty() { crate::chats::Which::Last(*last) } else { crate::chats::Which::Pieces(pieces.clone()) };
            let done = self.erase(&crate::chats::Erase { which, only_me: false });
            run.path = None;
            (run.moved, run.observation) = (true, None);
            return match done {
                Ok(Local::Done(said)) => {
                    run.history.push(format!("feito: {said}"));
                    Flow::Next
                }
                Ok(Local::Refused(why)) | Err(Local::Refused(why)) => {
                    run.whole = false;
                    run.history.push(format!("falhou: apagar mensagens ({why})"));
                    Flow::Break
                }
                _ => {
                    run.whole = false;
                    run.history.push("falhou: apagar mensagens (não achei essas mensagens à vista na conversa; confira o texto delas)".into());
                    Flow::Break
                }
            };
        }
        if let Action::Repeat { target, most } = action {
            return self.repeat(target, *most, run, text);
        }
        if let Action::Message { target, what } = action {
            let done = self.message(target, what, run);
            run.path = None;
            (run.moved, run.observation) = (true, None);
            return match done {
                Ok(()) => {
                    run.history.push(format!("feito: {what} na mensagem {target}"));
                    self.did.push(format!("feito: {what} em uma mensagem"));
                    Flow::Next
                }
                Err(why) => {
                    (run.eyes, run.hard, run.whole) = (true, true, false);
                    run.history.push(format!("falhou: {what} na mensagem ({why})"));
                    Flow::Break
                }
            };
        }
        if let Action::ReadText(name) | Action::Search { name, .. } | Action::Transcribe(name) = action {
            run.path = None;
            self.person.status(if matches!(action, Action::Search { .. }) { "Procurando na planilha…" } else { "Lendo o documento…" });
            let window = run.observation.as_ref().map(|o| o.window.clone());
            // The text goes to the model: it is a window of the person like any other.
            let read = match &window {
                Some(window) if self.consent && !self.may_send(window) => Err("a pessoa não autorizou".into()),
                _ => match action {
                    Action::Search { text, .. } => self.desktop.search(window.as_ref(), name, text),
                    Action::Transcribe(_) => self.desktop.transcribe(name),
                    _ => self.desktop.read_text(window.as_ref(), name),
                },
            };
            run.history.push(match read {
                Ok(text) => {
                    self.around.document = Some(text);
                    "feito: leu o documento; está em texto_lido".into()
                }
                Err(why) => {
                    (run.eyes, run.hard) = (true, true);
                    format!("falhou: ler ({why})")
                }
            });
            run.whole = false;
            return Flow::Break;
        }
        if run.moved {
            // What does not point at the old list goes on without the model. A plain click
            // does too: the control is looked for again, by identity and name.
            let known = |target: &str| {
                let o = run.observation.as_ref()?;
                let element = &o.elements[plan::index_of(target, o.elements.len())?];
                Some(guard::judge(&Action::Click { target: target.into(), double: false }, Some(element), Some(&o.window), None) == Verdict::Go)
            };
            let free = match action {
                Action::Paste { target, .. } => target.is_empty(),
                Action::CopyLink(target) => target.is_none(),
                Action::Click { target, .. } => known(target) == Some(true),
                Action::Type { .. } | Action::Show { .. } | Action::Tick { .. } => false,
                Action::Print(target) => target.is_empty(),
                Action::Note { target, .. } => target.is_empty(),
                _ => true,
            };
            if !free {
                run.whole = false;
                return Flow::Break;
            }
            if run.observation.is_none() || matches!(action, Action::Paste { .. }) {
                run.observation = self.look().0;
            }
        }
        // A place of the picture: the control that is there, or only the place.
        let spot = match action {
            Action::Click { target, .. } | Action::Type { target, .. } | Action::Note { target, .. } => self.around.picture.as_ref().and_then(|picture| picture.screen(target)),
            _ => None,
        };
        let spot = spot.and_then(|(x, y)| {
            let o = run.observation.as_mut()?;
            let index = under(o, (x, y)).unwrap_or_else(|| {
                let bounds = Rect { x: x - 4, y: y - 4, width: 9, height: 9 };
                o.elements.push(ossk_core_types::AccessibleElement { id: POINT_ID.into(), role: "Custom".into(), name: String::new(), bounds });
                o.elements.len() - 1
            });
            Some(format!("#{index}"))
        });
        let aimed = match action {
            Action::Tick { target, on } => {
                let index = run.observation.as_ref().and_then(|o| plan::index_of(target, o.elements.len()));
                let now = run.observation.as_ref().map(|o| self.desktop.ticks(o)).unwrap_or_default().into_iter().find(|(at, _)| Some(*at) == index).map(|(_, now)| now);
                match now {
                    Some(now) if now == *on => {
                        run.history.push(format!("feito: {target} já estava {}", if *on { "marcado" } else { "desmarcado" }));
                        return Flow::Next;
                    }
                    Some(_) => Some(Action::Click { target: target.clone(), double: false }),
                    None => {
                        (run.eyes, run.hard, run.whole) = (true, true, false);
                        run.history.push(format!("falhou: {target} não diz se está marcado; veja a imagem e use \"clicar\" só se precisar"));
                        return Flow::Break;
                    }
                }
            }
            Action::CloseWindow { name, .. } => {
                let ask = Request { command: Command::CloseWindow(name.clone()), target: None, behind: true };
                match self.window(name, &ask) {
                    Ok(window) => {
                        let action = Action::CloseWindow { name: window.title.clone(), process: window.process.clone() };
                        self.closing = Some(window);
                        Some(action)
                    }
                    Err(_) => {
                        run.history.push(format!("falhou: fechar a janela ({})", self.which()));
                        run.whole = false;
                        return Flow::Break;
                    }
                }
            }
            Action::Click { double, .. } if spot.is_some() => spot.map(|target| Action::Click { target, double: *double }),
            Action::Note { text, .. } if spot.is_some() => spot.map(|target| Action::Note { target, text: text.clone() }),
            Action::Type { text, .. } if spot.is_some() => spot.map(|target| Action::Type { target, text: text.clone() }),
            Action::Paste { target, text } if target.is_empty() => {
                let field = run.observation.as_ref().and_then(local::paste_field);
                let Some(field) = field else {
                    run.history.push("falhou: colar sem alvo (não há um só campo de mensagem; diga o alvo)".into());
                    run.whole = false;
                    return Flow::Break;
                };
                Some(Action::Paste { target: format!("e{}", field + 1), text: text.clone() })
            }
            _ => None,
        };
        // "Abra", "traga": who asks wants to see it.
        let shown = match action {
            Action::SwitchWindow(name) if local::wants_to_see(text) => Some(Action::Bring(name.clone())),
            _ => None,
        };
        let action = shown.as_ref().or(aimed.as_ref()).unwrap_or(action);
        let element = self.element(action, run.observation.as_ref());
        if let (Action::Type { .. } | Action::Paste { .. }, Some(index)) = (action, element) {
            let field = run.observation.as_ref().map(|o| o.elements[index].name.clone()).unwrap_or_default();
            if let Some(why) = self.stranger(&field, text) {
                (run.whole, run.path) = (false, None);
                run.history.push(format!("falhou: escrever ({why}); abra a conversa certa antes"));
                return Flow::Break;
            }
        }
        let habit = self.habit(action, element.and_then(|i| run.observation.as_ref()?.elements.get(i)), run.observation.as_ref().map(|o| &o.window));
        match (habit, &mut run.path) {
            (Some(habit), Some(path)) => path.push(habit),
            (None, path) if !matches!(action, Action::Wait) => *path = None,
            _ => {}
        }
        let what = guard::describe(action, element.and_then(|i| run.observation.as_ref().map(|o| &o.elements[i])), None);
        let link = self.link(action, run.observation.as_ref());
        match self.step(link.as_ref().unwrap_or(action), run.observation.as_ref()) {
            Outcome::Done => run.history.push(format!("feito: {what}")),
            Outcome::Changed => {
                run.history.push(format!("feito: {what}"));
                run.moved = true;
                // Another place: the list of controls is of no use there.
                if !matches!(action, Action::Click { .. } | Action::Key(_) | Action::Scroll { .. }) {
                    run.observation = None;
                }
            }
            Outcome::Failed(why) => {
                (run.whole, run.path) = (false, None);
                (run.eyes, run.hard) = (true, true);
                match self.desktop.yielded() {
                    None => run.history.push(format!("falhou: {what} ({why})")),
                    Some(true) => {
                        run.changed = true;
                        run.history.push(format!("interrompido no meio: {what} (a pessoa usou o mouse ou o teclado; confira o que já ficou pronto antes de continuar)"));
                    }
                    Some(false) => {
                        self.person.say("Parei: você está usando o computador. É só falar para eu continuar.");
                        return Flow::End;
                    }
                }
                return Flow::Break;
            }
            Outcome::Refused(why) => {
                self.person.say(&why);
                return Flow::End;
            }
        }
        Flow::Next
    }

    /// The same button of many lines: "Excluir", until there is no other.
    fn repeat(&mut self, target: &str, most: u32, run: &mut Run, text: &mut String) -> Flow {
        let first = run.observation.as_ref().and_then(|o| o.elements.get(plan::index_of(target, o.elements.len())?)).map(|e| (e.role.clone(), e.name.clone()));
        let Some((role, name)) = first.filter(|(_, name)| !name.trim().is_empty()) else {
            (run.eyes, run.hard, run.whole) = (true, true, false);
            run.history.push(format!("falhou: repetir (o controle {target} não existe ou não tem nome)"));
            return Flow::Break;
        };
        let (mut count, mut why, mut left) = (0, String::new(), None);
        while count < most {
            self.rest();
            if self.stopped() {
                self.person.say("Parado.");
                return Flow::End;
            }
            if self.hear(text) {
                run.changed = true;
                break;
            }
            let Some(observation) = self.look().0 else { break };
            let same: Vec<usize> = observation.elements.iter().enumerate().filter(|(_, e)| e.role == role && e.name == name).map(|(index, _)| index).collect();
            let Some(index) = same.first().copied() else { break };
            // The list has to get smaller: a button that only turns something on and off
            // would be pressed without end.
            if left.is_some_and(|left| same.len() >= left) {
                why = "a lista não diminuiu depois do clique".into();
                break;
            }
            self.person.status(&format!("{} de {}", count + 1, count as usize + same.len()));
            match self.step(&Action::Click { target: format!("e{}", index + 1), double: false }, Some(&observation)) {
                Outcome::Done | Outcome::Changed => count += 1,
                Outcome::Refused(why) => {
                    self.person.say(&why);
                    return Flow::End;
                }
                Outcome::Failed(error) => {
                    why = error;
                    break;
                }
            }
            left = Some(same.len());
            // The line takes a moment to leave.
            let until = Instant::now() + Duration::from_millis(2_500);
            while Instant::now() < until && !self.stopped() {
                let now = self.look().0;
                // Another line may have come into sight in the place of the one that left.
                let gone = |o: &Observation| o.elements.iter().filter(|e| e.role == role && e.name == name).count() < same.len() || !o.elements.iter().any(|e| e.id == observation.elements[index].id);
                if now.as_ref().is_some_and(gone) {
                    left = None;
                    break;
                }
                std::thread::sleep(Duration::from_millis(80));
            }
        }
        run.history.push(if why.is_empty() {
            format!("feito: clicou {count} vezes em \"{}\"; não há mais nenhum à vista", guard::clean(&name))
        } else {
            format!("falhou: repetir parou depois de {count} cliques em \"{}\" ({why})", guard::clean(&name))
        });
        (run.moved, run.observation) = (true, None);
        if !why.is_empty() || run.changed || count == 0 {
            (run.eyes, run.hard, run.whole) = (!run.changed, !run.changed, false);
            return Flow::Break;
        }
        Flow::Next
    }

    /// The rules of the mode that the person chose.
    fn judge(&self, action: &Action, element: Option<&ossk_core_types::AccessibleElement>, window: Option<&WindowRef>) -> Verdict {
        let judge = if self.person.free() { guard::judge_free } else { guard::judge };
        judge(action, element, window, self.typed_in.as_deref())
    }

    /// Adds what the person said to the request.
    fn hear(&mut self, text: &mut String) -> bool {
        let news = self.person.news();
        for more in &news {
            if let Some(name) = local::correction(more) {
                let ask = Request { command: Command::Use(name.clone()), target: None, behind: true };
                if let Ok(window) = self.window(&name, &ask) {
                    let old = self.target.as_ref().map_or(0, |w| w.handle);
                    self.person.status(&format!("Mudando para \"{}\"", guard::clean(&window.title)));
                    self.swap = Some((old, window.clone()));
                    self.target = Some(window);
                }
                self.doubt = None;
            }
            text.push_str("\nA pessoa disse depois: ");
            text.push_str(more);
        }
        !news.is_empty()
    }

    fn element(&self, action: &Action, observation: Option<&Observation>) -> Option<usize> {
        let target = match action {
            Action::Click { target, .. } | Action::Type { target, .. } | Action::Note { target, .. } => target.strip_prefix('#'),
            _ => None,
        };
        if let Some(index) = target {
            return index.parse().ok().filter(|index| observation.is_some_and(|o| *index < o.elements.len()));
        }
        match action {
            Action::Print(target) if target.is_empty() => None,
            Action::Click { target, .. }
            | Action::Type { target, .. }
            | Action::Paste { target, .. }
            | Action::CopyLink(Some(target))
            | Action::Show { target, .. }
            | Action::Note { target, .. }
            | Action::Print(target) => plan::index_of(target, observation?.elements.len()),
            _ => None,
        }
    }

    /// The rules and, when they say so, the card. `Ok(true)` when a card was answered.
    fn allowed(&mut self, action: &Action, element: Option<&ossk_core_types::AccessibleElement>, window: Option<&WindowRef>, what: &str) -> Result<bool, Option<String>> {
        let verdict = self.judge(action, element, window);
        let money = matches!(verdict, Verdict::Pay(_));
        let why = match &verdict {
            Verdict::Never(why) => return Err(Some(format!("Não faço isso: {why}. O passo era: {}.", what.chars().take(120).collect::<String>()))),
            Verdict::Ask(why) | Verdict::Pay(why) => *why,
            Verdict::Go if self.careful && !matches!(action, Action::Wait | Action::Show { .. }) => "modo cuidadoso ligado",
            Verdict::Go => return Ok(false),
        };
        let scope = self.grants.filter(|_| !money).and_then(|_| scope(action, element, window, self.typed_in.as_deref()));
        let menu = element.is_some_and(|e| e.role == "MenuItem") && verdict == Verdict::Go;
        let spare = self.spare.iter().position(|step| step == what && !money);
        if let Some(spare) = spare.filter(|_| !menu) {
            self.spare.remove(spare);
        }
        if spare.is_none() && !self.released(scope.as_ref()) {
            let question = Question { what, why, always: scope.as_ref().map(|scope| scope.label.as_str()), money, place: element.map(|e| e.bounds.clone()) };
            if !self.ask(&question, scope.as_ref()) {
                return Err(None);
            }
        }
        Ok(true)
    }

    /// The card, and the register of "sempre".
    fn ask(&mut self, question: &Question, scope: Option<&Scope>) -> bool {
        self.person.status("Esperando sua permissão…");
        match (self.person.allows(question), scope) {
            (Answer::No, _) => return false,
            (Answer::Always, Some(scope)) => self.keep(scope),
            (Answer::Always, None) | (Answer::Once, _) => {}
        }
        self.cards += 1;
        !self.stopped()
    }

    /// The mouse and the keyboard are of the person: asks once in each task.
    fn may_take(&mut self, window: &WindowRef) -> Result<(), String> {
        if !self.desktop.shares() {
            return Ok(());
        }
        let no = "você preferiu não ceder o mouse e o teclado";
        if let Some(allowed) = self.hands {
            return if allowed { Ok(()) } else { Err(no.into()) };
        }
        let scope = grants::takeover(&window.process);
        let what = format!("Usar seu mouse e teclado por um instante em \"{}\"", guard::clean(&window.title));
        let question =
            Question { what: &what, why: "esta ação não funciona por trás. Pare de digitar antes de permitir", always: self.grants.map(|_| scope.label.as_str()), money: false, place: None };
        let allowed = self.released(Some(&scope)) || self.ask(&question, Some(&scope));
        self.hands = Some(allowed);
        if allowed { Ok(()) } else { Err(no.into()) }
    }

    /// The texts of a window leave this computer only after a yes for that program.
    fn may_send(&mut self, window: &WindowRef) -> bool {
        if let Some((_, allowed)) = self.sent.iter().find(|(process, _)| *process == window.process) {
            return *allowed;
        }
        let scope = grants::sending(&window.process);
        let what = format!("Enviar ao seu plano os textos da janela \"{}\" ({})", guard::clean(&window.title), window.process);
        let question = Question { what: &what, why: "este pedido precisa da IA para entender a tela", always: self.grants.map(|_| scope.label.as_str()), money: false, place: None };
        let allowed = self.released(Some(&scope)) || self.ask(&question, Some(&scope));
        self.sent.push((window.process.clone(), allowed));
        allowed
    }

    fn may_see(&mut self, window: &WindowRef) -> bool {
        if let Some((_, allowed)) = self.seen.iter().find(|(process, _)| *process == window.process) {
            return *allowed;
        }
        let scope = grants::seeing(&window.process);
        let what = format!("Enviar ao seu plano uma imagem da janela \"{}\" ({})", guard::clean(&window.title), window.process);
        let question = Question { what: &what, why: "a lista de botões não bastou para entender a tela", always: self.grants.map(|_| scope.label.as_str()), money: false, place: None };
        let allowed = !self.consent || self.released(Some(&scope)) || self.ask(&question, Some(&scope));
        self.seen.push((window.process.clone(), allowed));
        allowed
    }

    fn step(&mut self, action: &Action, observation: Option<&Observation>) -> Outcome {
        let index = self.element(action, observation);
        let element = index.and_then(|i| observation.and_then(|o| o.elements.get(i)));
        let window = observation.map(|o| &o.window);
        // The text comes from the computer, not from the model.
        let filled = match action {
            Action::Paste { target, .. } => match self.desktop.copied() {
                Ok(Some(text)) if text.chars().count() <= 2_000 => Some(Action::Paste { target: target.clone(), text: text.trim().into() }),
                Ok(Some(_)) => return Outcome::Refused("O que está copiado é longo demais para eu colar.".into()),
                Ok(None) => return Outcome::Refused("Não há texto copiado. Diga \"copie o link da página\" ou copie e peça de novo.".into()),
                Err(why) => return Outcome::Refused(format!("Não colei: {why}.")),
            },
            _ => None,
        };
        // The model wrote only the name of what is kept here.
        let own = match action {
            Action::Type { target, text } if text.contains("{{") => match crate::extras::fill(&self.data, text) {
                Ok(text) => Some(Action::Type { target: target.clone(), text }),
                Err(why) => return Outcome::Failed(why),
            },
            _ => None,
        };
        let hidden = own.is_some().then(|| guard::describe(action, element, window));
        let action = filled.as_ref().or(own.as_ref()).unwrap_or(action);
        let before = match (action, index, observation) {
            (Action::Type { .. }, Some(index), Some(o)) if !guard::is_chat(&o.elements[index].name) && !guard::is_search(&o.elements[index].name) => {
                Some((o.elements[index].name.clone(), self.desktop.written(o, index).unwrap_or_default()))
            }
            _ => None,
        };
        let mut what = guard::describe(action, element, window);
        // One card for both: the link and the keyboard.
        let keyboard = matches!(action, Action::Paste { .. }) && self.desktop.shares() && self.hands.is_none() && element.is_some_and(|e| guard::is_chat(&e.name));
        if keyboard {
            what.push_str(", usando seu mouse e teclado por um instante");
        }
        let cards = self.cards;
        let verdict = self.judge(action, element, window);
        let asked = match self.allowed(action, element, window, &what) {
            Ok(asked) => asked,
            Err(why) => return Outcome::Refused(if self.stopped() { "Parado.".into() } else { why.unwrap_or("Tudo bem, não fiz.".into()) }),
        };
        if keyboard && self.cards > cards {
            self.hands = Some(true);
        }
        if self.stopped() {
            return Outcome::Failed("parado".into());
        }
        self.person.status(&what);
        self.acted.get_or_insert_with(Instant::now);
        let result = self.act(action, observation, index);
        if self.hands == Some(false) && result.is_err() {
            return Outcome::Refused("Tudo bem, não usei seu mouse nem seu teclado. Esse passo não funciona por trás.".into());
        }
        let menu = element.is_some_and(|e| e.role == "MenuItem") && verdict == Verdict::Go;
        if asked && (result.is_err() || menu) && !self.spare.contains(&what) {
            self.spare.push(what);
        }
        if self.stopped() {
            return Outcome::Failed("parado".into());
        }
        if !matches!(action, Action::Wait) {
            let end = if result.is_ok() { "feito" } else { "não deu certo" };
            let why = result.as_ref().err().map(|why| format!(" ({why})")).unwrap_or_default();
            // What was put from here does not go in the memory nor to the model.
            let done = format!("{end}: {}{why}", hidden.unwrap_or_else(|| guard::describe(action, element, window)));
            self.did.push(done);
            if let Some(window) = window.filter(|_| result.is_ok()) {
                self.worked = self.target.clone().or_else(|| self.desktop.windows().into_iter().find(|w| w.title == window.title && w.process.eq_ignore_ascii_case(&window.process)));
            }
        }
        match result {
            Ok(changed) => {
                match action {
                    Action::CloseTab(_) => self.reverse.push(Reverse::Tab(self.target.clone())),
                    Action::MoveFiles { .. } | Action::Rename { .. } => self.reverse.push(Reverse::Files),
                    Action::Type { text, .. } | Action::Paste { text, .. } if element.is_some_and(|e| guard::is_chat(&e.name)) => {
                        // The draft that is changed is still one message.
                        self.messages.retain(|(asked, _)| *asked != self.asked);
                        self.messages.push((self.asked.clone(), text.clone()));
                    }
                    Action::Type { .. } => {
                        // An empty field has no text to go back to.
                        if let (Some((field, before)), Some(place)) = (before.filter(|(_, text)| !text.is_empty()), self.worked.clone()) {
                            self.reverse.push(Reverse::Text(place, field, before));
                        }
                    }
                    _ => {}
                }
                self.desktop.settle(matches!(action, Action::OpenApp(_) | Action::OpenSite(_) | Action::OpenItem(_) | Action::Document(_) | Action::Sheet { .. } | Action::Create { .. }));
                self.sweep |= matches!(action, Action::OpenSite(_)) || matches!(action, Action::Key(keys) if keys == "f5");
                if changed { Outcome::Changed } else { Outcome::Done }
            }
            Err(error) => Outcome::Failed(error),
        }
    }

    /// A link that is text in the window of a program does not always open with a click:
    /// its address does.
    fn link(&self, action: &Action, observation: Option<&Observation>) -> Option<Action> {
        let Action::Click { .. } = action else { return None };
        let o = observation?;
        if guard::BROWSERS.contains(&o.window.process.to_lowercase().as_str()) {
            return None;
        }
        let name = o.elements.get(self.element(action, observation)?)?.name.trim().to_string();
        guard::is_link(&name).then_some(Action::OpenSite(name))
    }

    fn released(&mut self, scope: Option<&Scope>) -> bool {
        let (Some(scope), Some(grants)) = (scope, self.grants) else { return false };
        let Ok(mut grants) = grants.lock() else { return false };
        let released = grants.allows(scope);
        if released {
            grants.used(scope);
        }
        released
    }

    /// The step was allowed either way. The person hears if it was not registered.
    fn keep(&mut self, scope: &Scope) {
        let kept = self.grants.map_or(Err("registro indisponível".to_string()), |grants| grants.lock().map_err(|_| "registro indisponível".to_string())?.keep(scope));
        self.person.say(&match kept {
            Ok(()) => format!("Registrado, não pergunto mais: {}.", scope.label),
            Err(error) => format!("Vou fazer só desta vez: {error}."),
        });
    }

    /// `Ok(true)` when the list of controls is certainly old.
    fn act(&mut self, action: &Action, observation: Option<&Observation>, index: Option<usize>) -> Result<bool, String> {
        let seen = || observation.ok_or("nenhuma janela na frente");
        match action {
            Action::Look
            | Action::Wait
            | Action::ReadText(_)
            | Action::Search { .. }
            | Action::Transcribe(_)
            | Action::Message { .. }
            | Action::Popup
            | Action::Rule(_)
            | Action::Tick { .. }
            | Action::Erase { .. }
            | Action::Repeat { .. } => {}
            Action::Document(name) => {
                self.desktop.document(name)?;
                return Ok(true);
            }
            Action::Pages { files, order } => {
                let said = self.desktop.pages(files, order)?;
                self.person.say(&said);
            }
            Action::Create { name, text, chart } => {
                let said = self.desktop.create_sheet(name, text, *chart)?;
                self.person.say(&said);
                return Ok(true);
            }
            Action::Rename { name, to } => {
                let said = self.desktop.rename(name, to)?;
                self.person.say(&said);
            }
            Action::Sheet { name, order } => {
                let said = self.desktop.sheet(observation.map(|o| &o.window), name, order)?;
                self.person.say(&said);
                return Ok(true);
            }
            Action::Note { target, text } => {
                let place = index.and_then(|index| observation?.elements.get(index)).map(|e| e.bounds.clone());
                if place.is_none() && !target.is_empty() {
                    return Err("esse controle não está na tela".into());
                }
                self.desktop.note(place.as_ref(), text);
            }
            Action::Check(text) => self.desktop.check(text),
            Action::Wipe => self.desktop.wipe(),
            Action::Table { cell, text } => {
                let seen = seen()?;
                self.may_take(&seen.window)?;
                self.desktop.table(seen, cell, text)?;
                return Ok(true);
            }
            Action::Print(target) => {
                let place = match index {
                    Some(index) => Some(self.desktop.locate(seen()?, index)?),
                    None if target.is_empty() => None,
                    None => return Err("esse controle não está na tela".into()),
                };
                let said = self.desktop.print(place.as_ref())?;
                self.person.say(&said);
            }
            Action::OpenItem(name) => {
                self.desktop.open_item(name)?;
                return Ok(true);
            }
            Action::Show { text, .. } => {
                let place = self.desktop.locate(seen()?, index.ok_or("alvo desconhecido")?)?;
                self.desktop.show(&place, text);
            }
            Action::OpenApp(name) => {
                self.desktop.open_app(name)?;
                return Ok(true);
            }
            Action::OpenSite(address) => {
                let profile = self.target.as_ref().and_then(|window| window.profile.clone());
                let profile = profile.and_then(|folder| self.desktop.profiles().into_iter().find(|p| p.folder == folder));
                match profile {
                    Some(profile) => self.desktop.open_profile(&profile, Some(address))?,
                    None => self.desktop.open_site(address)?,
                }
                return Ok(true);
            }
            Action::Arrange(_) => return Err("ação desconhecida".into()),
            Action::SwitchWindow(name) => {
                if self.desktop.shares() {
                    let ask = Request { command: Command::Use(name.clone()), target: None, behind: true };
                    self.target = Some(self.window(name, &ask).map_err(|_| self.which())?);
                } else {
                    self.desktop.switch(name)?;
                }
                return Ok(true);
            }
            Action::Bring(name) => {
                let ask = Request { command: Command::Show(name.clone()), target: None, behind: false };
                let window = self.window(name, &ask).map_err(|_| "não achei uma janela só com esse nome")?;
                self.desktop.bring(&window)?;
                self.target = Some(window);
                return Ok(true);
            }
            Action::MoveTo { name, screen } => {
                let ask = Request { command: Command::Use(name.clone()), target: None, behind: true };
                let window = self.window(name, &ask).map_err(|_| "não achei uma janela só com esse nome")?;
                let monitors = self.desktop.monitors();
                let target = places::find_screen(&local::Screen::Number(*screen), window.monitor, &monitors)?;
                self.desktop.move_window(&window, target)?;
                self.reverse.push(Reverse::Window(window));
                return Ok(true);
            }
            Action::Scroll { down, amount } => {
                let window = &seen()?.window;
                match self.desktop.quiet_scroll(window, *down, *amount) {
                    Ok(()) => {}
                    Err(Hand::Failed(why)) => return Err(why),
                    Err(Hand::Needed(_)) => {
                        self.may_take(window)?;
                        self.desktop.scroll(window, *down, *amount)?;
                    }
                }
                return Ok(true);
            }
            Action::Key(keys) => {
                // With no window in front the desktop gets the key.
                let nowhere = Observation {
                    id: String::new(),
                    window: WindowRef { id: String::new(), title: "a área de trabalho".into(), process: "explorer.exe".into() },
                    elements: vec![],
                    capabilities: vec![],
                };
                let seen = if keys.contains("win") { &nowhere } else { observation.unwrap_or(&nowhere) };
                let quiet = match keys.as_str() {
                    "home" | "end" => self.desktop.quiet_scroll(&seen.window, keys == "end", u32::MAX),
                    // The button of the browser does the same without the keyboard.
                    "alt+esquerda" => match seen.elements.iter().position(|e| e.role == "Button" && matches!(e.name.as_str(), "Voltar" | "Back")) {
                        Some(back) => self.desktop.quietly(seen, back, None),
                        None => self.desktop.key_behind(&seen.window, keys),
                    },
                    "enter" => self.desktop.enter_behind(&seen.window),
                    _ => self.desktop.key_behind(&seen.window, keys),
                };
                match quiet {
                    Ok(()) => {}
                    Err(Hand::Failed(why)) => return Err(why),
                    Err(Hand::Needed(_)) => {
                        self.may_take(&seen.window)?;
                        self.desktop.key(&seen.window, keys)?;
                    }
                }
                self.typed_in = None;
                return Ok(keys != "tab");
            }
            Action::Click { double, .. } => {
                let (seen, index) = (seen()?, index.ok_or("alvo desconhecido")?);
                let quiet = if *double { Err(Hand::Needed(String::new())) } else { self.desktop.quietly(seen, index, None) };
                match quiet {
                    Ok(()) => {}
                    Err(Hand::Failed(why)) => return Err(why),
                    Err(Hand::Needed(_)) => {
                        self.may_take(&seen.window)?;
                        let place = self.desktop.locate(seen, index)?;
                        self.desktop.click(&seen.window, &place, *double)?;
                    }
                }
                self.typed_in = None;
                return Ok(seen.elements[index].role != "Edit");
            }
            Action::Tab(name) => {
                let browsers: Vec<Window> = match &self.target {
                    Some(target) if guard::BROWSERS.contains(&target.process.as_str()) => vec![target.clone()],
                    _ => self.desktop.windows().into_iter().filter(|w| guard::BROWSERS.contains(&w.process.as_str())).collect(),
                };
                for window in browsers {
                    if self.desktop.tabs(&window, Some(name)).is_ok() {
                        self.target = self.desktop.windows().into_iter().find(|w| w.handle == window.handle).or(Some(window));
                        return Ok(true);
                    }
                }
                return Err("não achei essa aba no Chrome".into());
            }
            Action::MoveFiles { names, folder } => {
                let said = self.desktop.move_files(&seen()?.window, names, folder)?;
                self.person.say(&format!("{said}."));
            }
            Action::Minimize(name) => {
                let ask = Request { command: Command::Minimize(name.clone()), target: None, behind: true };
                let window = self.window(name, &ask).map_err(|_| self.which())?;
                self.desktop.minimize(&window);
                self.reverse.push(Reverse::Window(window));
            }
            Action::CloseWindow { .. } => {
                let window = self.closing.take().ok_or("não sei qual janela")?;
                self.desktop.close_window(&window)?;
                if self.target.as_ref().is_some_and(|target| target.handle == window.handle) {
                    self.target = None;
                }
                return Ok(true);
            }
            Action::CopyText(text) => self.desktop.copy_text(text)?,
            Action::CloseTab(name) => {
                let browsers = ["chrome.exe", "msedge.exe"];
                let front = self.desktop.front().map(|w| (w.title, w.process));
                let mut list: Vec<Window> = match &self.target {
                    Some(target) if browsers.contains(&target.process.as_str()) => vec![target.clone()],
                    _ => self.desktop.windows().into_iter().filter(|w| browsers.contains(&w.process.as_str())).collect(),
                };
                // The one in use first, then the ones that are seen.
                list.sort_by_key(|w| (front.as_ref() != Some(&(w.title.clone(), w.process.clone())), w.covered || w.minimized));
                if name.is_empty() {
                    list.truncate(1);
                }
                for window in list {
                    if self.desktop.close_tab(&window, name)?.is_some() {
                        return Ok(false);
                    }
                }
                return Err("não achei essa aba no Chrome".into());
            }
            Action::CopyLink(Some(_)) => self.desktop.copy_link(seen()?, index.ok_or("alvo desconhecido")?)?,
            Action::CopyLink(None) => {
                let window = &seen()?.window;
                self.desktop.copy_address(window)?;
            }
            Action::Type { text, .. } | Action::Paste { text, .. } => {
                let (seen, index) = (seen()?, index.ok_or("alvo desconhecido")?);
                let quiet = if guard::is_chat(&seen.elements[index].name) { self.desktop.write_behind(seen, index, text) } else { self.desktop.quietly(seen, index, Some(text)) };
                match quiet {
                    Ok(()) => {}
                    Err(Hand::Failed(why)) => return Err(why),
                    Err(Hand::Needed(quiet)) => {
                        self.may_take(&seen.window)?;
                        let place = self.desktop.locate(seen, index).map_err(|why| if quiet.is_empty() { why } else { format!("{why}; por trás: {quiet}") })?;
                        self.desktop.click(&seen.window, &place, false)?;
                        // The whole draft is replaced: a second try does not write it twice.
                        let field = &seen.elements[index];
                        let before = self.desktop.written(seen, index).unwrap_or_default();
                        let whole = field.role != "Document" && guard::replaces(&field.role, &field.name, &before);
                        if whole && (matches!(action, Action::Type { .. }) || guard::is_search(&field.name)) {
                            self.desktop.key(&seen.window, "ctrl+a")?;
                        }
                        self.desktop.type_text(&seen.window, text)?;
                    }
                }
                self.typed_in = Some(seen.elements[index].name.clone());
                if guard::is_chat(&seen.elements[index].name) {
                    let window = self.target.clone().or_else(|| self.desktop.windows().into_iter().find(|w| w.title == seen.window.title && w.process.eq_ignore_ascii_case(&seen.window.process)));
                    self.draft = window.map(|window| (window, seen.elements[index].name.clone()));
                }
                if guard::is_search(&seen.elements[index].name) {
                    self.desktop.results();
                }
            }
        }
        Ok(false)
    }
}
