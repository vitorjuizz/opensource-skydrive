//! The loop: look, plan, judge, ask, act, look again.
use crate::grants::{self, Scope, Store, scope};
use crate::guard::{self, Verdict};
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
    /// Anything but `No` only after a physical click on the card.
    fn allows(&mut self, question: &Question) -> Answer;
    /// What the person said since the last time, while the task runs.
    fn news(&mut self) -> Vec<String> {
        Vec::new()
    }
    /// The person is in the middle of a sentence.
    fn speaking(&self) -> bool {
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
    fn ask(&mut self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String>;
}
impl Mind for crate::brain::Relay {
    fn aid(&mut self, hard: bool, picture: Option<&std::path::Path>) {
        Self::aid(self, hard, picture);
    }
    fn ask(&mut self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String> {
        Self::ask(self, prompt, stopped)
    }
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
    behind: bool,
    /// "Use o perfil X": the next tasks begin there too.
    pub stay: bool,
    /// The person allowed the mouse and the keyboard in this task, or did not.
    hands: Option<bool>,
    sent: Vec<(String, bool)>,
    /// Cards answered with a yes.
    cards: u32,
    chosen: Option<Window>,
    /// "não, no outro": where one window was meant, another is used.
    swap: Option<(isize, Window)>,
    typed_in: Option<String>,
    /// Steps released in this task that may run without another card: the ones that
    /// failed before acting, and plain menus, which close when a card is clicked.
    spare: Vec<String>,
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
            chosen: None,
            swap: None,
            typed_in: None,
            spare: Vec::new(),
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
        if guard::private_window(&window) {
            return (None, "essa janela é de banco, pagamento ou senhas: não leio nem mexo nela".into());
        }
        match self.desktop.observe(&window) {
            Ok(observation) => (Some(observation), String::new()),
            Err(error) => (None, format!("não consegui ler a janela: {error}")),
        }
    }

    pub fn run(&mut self, text: &str, mind: Option<&mut dyn Mind>) {
        if let Some(request) = self.choose(text) {
            return self.finish_local(&request);
        }
        let routine = self.book.and_then(|book| book.lock().ok()?.find(text).cloned());
        if let Some(routine) = routine {
            return self.run_routine(&routine);
        }
        if let Some(request) = local::request(text) {
            if request.command == Command::Stop {
                return self.person.say("Parado.");
            }
            match self.run_local(&request, false) {
                Local::Done(answer) | Local::Refused(answer) => return self.person.say(&answer),
                Local::Quiet => return,
                Local::Model => {}
            }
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
                let known = matches!(places::find_profile(name.rsplit("perfil ").next().unwrap_or(name), &profiles), Found::One(_));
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
        let front = self.desktop.front().ok_or(Local::Refused("Não há janela na frente.".into()))?;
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
                if let Verdict::Go = guard::judge(&Action::OpenSite(address.clone()), None, None, None) {
                    return self.open_profile(profile, request, Some(address)).map(Local::Done);
                }
            }
            self.target = Some(self.window(name, request)?);
        }
        let done = |text: &str| Ok(Local::Done(text.into()));
        match &request.command {
            Command::Stop => Ok(Local::Refused("Parado.".into())),
            Command::Open(name) => {
                if !self.desktop.knows_app(name) {
                    let profiles = self.desktop.profiles();
                    if places::find_profile(name, &profiles) != Found::None {
                        return self.open_profile(name, request, None).map(Local::Done);
                    }
                    let windows = self.desktop.windows();
                    if places::find_window(name, &windows, &profiles) == Found::None {
                        return Ok(Local::Model);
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
            Command::Files(job) => {
                let what = match job {
                    crate::files::Job::Open(name) => format!("Abrir a pasta \"{name}\""),
                    crate::files::Job::Move { what, to } => format!("Mover {what} para a pasta \"{to}\""),
                    crate::files::Job::Create(name) => format!("Criar a pasta \"{name}\""),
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
            Command::Sound(sound) => {
                self.arrange("Mexer no som".into(), |desktop| desktop.sound(*sound))?;
                Ok(Local::Quiet)
            }
            Command::Size(name, size) => {
                let window = self.window_or_front(name, request)?;
                self.arrange(format!("Mudar o tamanho de \"{}\"", guard::clean(&window.title)), |desktop| desktop.resize(&window, *size))?;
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
                Outcome::Failed(_) if !self.stopped() => Ok(Local::Model),
                Outcome::Done | Outcome::Changed => done("Pronto."),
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
            Command::Site(address) => {
                let result = self.step(&Action::OpenSite(address.clone()), None);
                if matches!(result, Outcome::Changed) {
                    if let Some(window) = self.desktop.opened() {
                        self.target = Some(window);
                    }
                }
                Ok(self.local(result))
            }
            Command::Key(keys) => {
                let observation = self.look().0;
                let result = self.step(&Action::Key((*keys).into()), observation.as_ref());
                Ok(self.local(result))
            }
            Command::Scroll { down, amount } => {
                let observation = self.look().0;
                let result = self.step(&Action::Scroll { down: *down, amount: *amount }, observation.as_ref());
                Ok(self.local(result))
            }
            Command::Click(name) => self.on_control(patient, |o| local::find(o, name), |target| Action::Click { target, double: false }),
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
                Outcome::Failed(why) if !self.stopped() => Ok(Local::Refused(format!("Não fechei: {why}."))),
                Outcome::Done | Outcome::Changed => done("Fechei a aba."),
                other => Ok(self.local(other)),
            },
            Command::Write { text, field } => self.on_control(patient, |o| local::find_field(o, field), |target| Action::Type { target, text: text.clone() }),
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
        let mut history: Vec<String> = Vec::new();
        let mut text = text.to_string();
        let mut errors = 0;
        let mut repeated = (String::new(), 0);
        // The picture comes when words are not enough, and with it the model that thinks more.
        let (mut eyes, mut again) = (local::visual(&text), false);
        let mut hard = eyes;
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
            for window in windows.iter().take(20) {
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
                let known =
                    self.released(Some(&grants::sending(&window.process))) && !guard::private_window(&WindowRef { id: String::new(), title: window.title.clone(), process: window.process.clone() });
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
            self.around.fields = Vec::new();
            if let Some(o) = &observation {
                let fields = o.elements.iter().take(plan::MAX_CONTROLS).enumerate().filter(|(_, e)| matches!(e.role.as_str(), "Edit" | "ComboBox") && e.name != crate::guard::PROTECTED);
                for index in fields.map(|(index, _)| index).take(10).collect::<Vec<_>>() {
                    if let Some(text) = self.desktop.written(o, index).filter(|text| !text.is_empty()) {
                        self.around.fields.push((index, text));
                    }
                }
            }
            self.around.picture = match observation.as_ref().filter(|_| eyes && self.desktop.sees()).map(|o| o.window.clone()) {
                Some(window) if self.may_see(&window) => self.desktop.picture(&window),
                _ => None,
            };
            if self.stopped() {
                return self.person.say("Parado.");
            }
            self.spent.0 += reading.elapsed();
            mind.aid(hard, self.around.picture.as_ref().map(|picture| picture.file.as_path()));
            self.person.status(if self.around.picture.is_some() { "Olhando a tela…" } else { "Pensando…" });
            self.calls += 1;
            let (stop, started, waiting) = (self.stop, self.started, Instant::now());
            let answer = mind.ask(&plan::prompt(&text, &self.around, &history, observation.as_ref(), &note), &|| stop.now() != started);
            self.spent.1 += waiting.elapsed();
            if let Some(picture) = &self.around.picture {
                let _ = std::fs::remove_file(&picture.file);
            }
            if self.stopped() {
                return self.person.say("Parado.");
            }
            // The person went on speaking: the rest of the sentence may change everything.
            let until = Instant::now() + Duration::from_secs(6);
            while self.person.speaking() && !self.stopped() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(30));
            }
            // Something new was said while the model was thinking: this plan is old.
            if self.hear(&mut text) {
                history.push("a pessoa falou de novo antes deste passo".into());
                continue;
            }
            let plan = match answer.and_then(|answer| plan::parse(&answer).map_err(|error| format!("formato: {error}"))) {
                Ok(plan) => plan,
                Err(error) if error.starts_with("formato: ") && errors < 2 => {
                    errors += 1;
                    history.push(format!("sua resposta foi recusada ({error})"));
                    continue;
                }
                Err(error) => return self.person.say(&format!("Não consegui continuar: {error}.")),
            };
            let empty = plan.done && plan.actions.is_empty();
            if empty && !again && self.desktop.sees() && observation.is_some() && (local::gave_up(&plan.say) || (plan.say.is_empty() && local::orders(&text))) {
                (again, eyes, hard) = (true, true, true);
                history.push(format!("você desistiu ({}). Agora veja a imagem da janela, tente outro caminho e faça você mesmo", plan.say));
                continue;
            }
            if empty && plan.say.is_empty() && local::orders(&text) && self.did.is_empty() {
                return self.person.say("Não entendi o que fazer nessa tela. Diga de outro jeito, ou o nome do que devo clicar.");
            }
            if !plan.say.is_empty() {
                self.person.say(&plan.say);
            }
            // The same plan on the same screen is a loop.
            let state = format!("{:?}{:?}", plan.actions, observation.as_ref().map(|o| &o.elements));
            repeated = if repeated.0 == state { (state, repeated.1 + 1) } else { (state, 1) };
            if repeated.1 >= 3 {
                return self.person.say("Parei: estou repetindo o mesmo passo e a tela não muda.");
            }
            let mut changed = false;
            // Whether everything of this plan was done, in order.
            let mut whole = true;
            for (index, action) in plan.actions.iter().enumerate() {
                self.rest();
                if self.stopped() {
                    return self.person.say("Parado.");
                }
                if self.hear(&mut text) {
                    changed = true;
                    break;
                }
                if matches!(action, Action::Look) {
                    (eyes, whole) = (true, false);
                    hard = true;
                    history.push(if self.desktop.sees() { "pediu para olhar a janela: a imagem vem agora".into() } else { "não há imagem neste computador".into() });
                    break;
                }
                // A place of the picture: the control that is there, or only the place.
                let spot = match action {
                    Action::Click { target, .. } | Action::Type { target, .. } => self.around.picture.as_ref().and_then(|picture| picture.screen(target)),
                    _ => None,
                };
                let spot = spot.and_then(|(x, y)| {
                    let o = observation.as_mut()?;
                    let index = under(o, (x, y)).unwrap_or_else(|| {
                        let bounds = Rect { x: x - 4, y: y - 4, width: 9, height: 9 };
                        o.elements.push(ossk_core_types::AccessibleElement { id: POINT_ID.into(), role: "Custom".into(), name: String::new(), bounds });
                        o.elements.len() - 1
                    });
                    Some(format!("#{index}"))
                });
                let aimed = match action {
                    Action::CloseWindow { name, .. } => {
                        let ask = Request { command: Command::CloseWindow(name.clone()), target: None, behind: true };
                        match self.window(name, &ask) {
                            Ok(window) => {
                                let action = Action::CloseWindow { name: window.title.clone(), process: window.process.clone() };
                                self.closing = Some(window);
                                Some(action)
                            }
                            Err(_) => {
                                history.push(format!("falhou: fechar a janela ({})", self.which()));
                                whole = false;
                                break;
                            }
                        }
                    }
                    Action::Click { double, .. } if spot.is_some() => spot.map(|target| Action::Click { target, double: *double }),
                    Action::Type { text, .. } if spot.is_some() => spot.map(|target| Action::Type { target, text: text.clone() }),
                    Action::Paste { target, text } if target.is_empty() => {
                        let field = observation.as_ref().and_then(local::paste_field);
                        let Some(field) = field else {
                            history.push("falhou: colar sem alvo (não há um só campo de mensagem; diga o alvo)".into());
                            whole = false;
                            break;
                        };
                        Some(Action::Paste { target: format!("e{}", field + 1), text: text.clone() })
                    }
                    _ => None,
                };
                let action = aimed.as_ref().unwrap_or(action);
                let element = self.element(action, observation.as_ref());
                let what = guard::describe(action, element.and_then(|i| observation.as_ref().map(|o| &o.elements[i])), None);
                match self.step(action, observation.as_ref()) {
                    Outcome::Done => history.push(format!("feito: {what}")),
                    Outcome::Changed => {
                        history.push(format!("feito: {what}"));
                        let Some(next) = plan.actions.get(index + 1) else { break };
                        // What does not point at the old list can go on without the model.
                        let free = match next {
                            Action::Paste { target, .. } => target.is_empty(),
                            Action::CopyLink(target) => target.is_none(),
                            Action::SwitchWindow(_) | Action::Bring(_) | Action::MoveTo { .. } | Action::OpenSite(_) | Action::Minimize(_) | Action::CloseWindow { .. } | Action::Tab(_) => true,
                            _ => false,
                        };
                        if !free {
                            whole = false;
                            break;
                        }
                        observation = self.look().0;
                    }
                    Outcome::Failed(why) => {
                        whole = false;
                        (eyes, hard) = (true, true);
                        match self.desktop.yielded() {
                            None => history.push(format!("falhou: {what} ({why})")),
                            Some(true) => {
                                changed = true;
                                history.push(format!("interrompido no meio: {what} (a pessoa usou o mouse ou o teclado; confira o que já ficou pronto antes de continuar)"));
                            }
                            Some(false) => return self.person.say("Parei: você está usando o computador. É só falar para eu continuar."),
                        }
                        break;
                    }
                    Outcome::Refused(why) => return self.person.say(&why),
                }
            }
            if plan.done && whole && !changed && !self.hear(&mut text) {
                if plan.say.is_empty() {
                    if let Some(last) = self.did.last().map(|last| last.trim_start_matches("feito: ").to_string()) {
                        self.person.say(&format!("Pronto: {last}."));
                    }
                }
                return self.person.status("Pronto.");
            }
        }
        self.person.say("Parei: esse pedido passou do limite de passos.");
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
            Action::Click { target, .. } | Action::Type { target, .. } => target.strip_prefix('#'),
            _ => None,
        };
        if let Some(index) = target {
            return index.parse().ok().filter(|index| observation.is_some_and(|o| *index < o.elements.len()));
        }
        match action {
            Action::Click { target, .. } | Action::Type { target, .. } | Action::Paste { target, .. } | Action::CopyLink(Some(target)) | Action::Show { target, .. } => {
                plan::index_of(target, observation?.elements.len())
            }
            _ => None,
        }
    }

    /// The rules and, when they say so, the card. `Ok(true)` when a card was answered.
    fn allowed(&mut self, action: &Action, element: Option<&ossk_core_types::AccessibleElement>, window: Option<&WindowRef>, what: &str) -> Result<bool, Option<String>> {
        let verdict = guard::judge(action, element, window, self.typed_in.as_deref());
        let why = match &verdict {
            Verdict::Never(why) => return Err(Some(format!("Não faço isso: {why}. O passo era: {}.", what.chars().take(120).collect::<String>()))),
            Verdict::Ask(why) => *why,
            Verdict::Go if self.careful && !matches!(action, Action::Wait | Action::Show { .. }) => "modo cuidadoso ligado",
            Verdict::Go => return Ok(false),
        };
        let scope = self.grants.and_then(|_| scope(action, element, window, self.typed_in.as_deref()));
        let menu = element.is_some_and(|e| e.role == "MenuItem") && verdict == Verdict::Go;
        let spare = self.spare.iter().position(|step| step == what);
        if let Some(spare) = spare.filter(|_| !menu) {
            self.spare.remove(spare);
        }
        if spare.is_none() && !self.released(scope.as_ref()) {
            let question = Question { what, why, always: scope.as_ref().map(|scope| scope.label.as_str()), place: element.map(|e| e.bounds.clone()) };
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
        let question = Question { what: &what, why: "esta ação não funciona por trás. Pare de digitar antes de permitir", always: self.grants.map(|_| scope.label.as_str()), place: None };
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
        let question = Question { what: &what, why: "este pedido precisa da IA para entender a tela", always: self.grants.map(|_| scope.label.as_str()), place: None };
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
        let question = Question { what: &what, why: "a lista de botões não bastou para entender a tela", always: self.grants.map(|_| scope.label.as_str()), place: None };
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
        let action = filled.as_ref().unwrap_or(action);
        let mut what = guard::describe(action, element, window);
        // One card for both: the link and the keyboard.
        let keyboard = matches!(action, Action::Paste { .. }) && self.desktop.shares() && self.hands.is_none() && element.is_some_and(|e| guard::is_chat(&e.name));
        if keyboard {
            what.push_str(", usando seu mouse e teclado por um instante");
        }
        let cards = self.cards;
        let verdict = guard::judge(action, element, window, self.typed_in.as_deref());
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
            let done = format!("{end}: {}", guard::describe(action, element, window));
            self.did.push(done);
            if let Some(window) = window.filter(|_| result.is_ok()) {
                self.worked = self.target.clone().or_else(|| self.desktop.windows().into_iter().find(|w| w.title == window.title && w.process.eq_ignore_ascii_case(&window.process)));
            }
        }
        match result {
            Ok(changed) => {
                self.desktop.settle(matches!(action, Action::OpenApp(_) | Action::OpenSite(_)));
                if changed { Outcome::Changed } else { Outcome::Done }
            }
            Err(error) => Outcome::Failed(error),
        }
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
            Action::Look | Action::Wait => {}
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
                let seen = seen()?;
                let quiet = match keys.as_str() {
                    "home" | "end" => self.desktop.quiet_scroll(&seen.window, keys == "end", u32::MAX),
                    // The button of the browser does the same without the keyboard.
                    "alt+esquerda" => match seen.elements.iter().position(|e| e.role == "Button" && matches!(e.name.as_str(), "Voltar" | "Back")) {
                        Some(back) => self.desktop.quietly(seen, back, None),
                        None => Err(Hand::Needed(String::new())),
                    },
                    _ => Err(Hand::Needed(String::new())),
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
                let quiet = if guard::is_chat(&seen.elements[index].name) { Err(Hand::Needed(String::new())) } else { self.desktop.quietly(seen, index, Some(text)) };
                match quiet {
                    Ok(()) => {}
                    Err(Hand::Failed(why)) => return Err(why),
                    Err(Hand::Needed(_)) => {
                        self.may_take(&seen.window)?;
                        let place = self.desktop.locate(seen, index)?;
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
                if guard::is_search(&seen.elements[index].name) {
                    self.desktop.results();
                }
            }
        }
        Ok(false)
    }
}
