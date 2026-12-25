use assistente::agent::{self, Answer, Mind, Person, Question, Task};
use assistente::brain::{self, Kind, Relay};
use assistente::bridge;
use assistente::desk;
use assistente::diary;
use assistente::draw::{self, area};
use assistente::easy;
use assistente::extras::{self, Clock, Extra, Kept, When};
use assistente::eyes::{self, Apps, Computer, FRONT, Stage};
use assistente::free;
use assistente::grants::Store;
use assistente::hands::{self, STOP};
use assistente::learn::{self, Habits};
use assistente::local::{self, Command, Reading};
use assistente::look::{self, CardText, EDGE, Look, Mode, POINTER, Part, Theme};
use assistente::memory::{self, Memory};
use assistente::phone::{self, Call, Line};
use assistente::places::{self, Found, Window};
use assistente::plan::Around;
use assistente::reader::{self, Order};
use assistente::routines::{self, Book, Routine};
use assistente::voice::{self, Hear};
use assistente::{connect, usage};
use ossk_core_types::Rect;
use ossk_policy::dictionary::normalize;
use std::cell::RefCell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::{
    DRAWITEMSTRUCT, EM_REPLACESEL, EM_SETCUEBANNER, EM_SETSEL, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, MEASUREITEMSTRUCT, ODS_FOCUS, ODS_SELECTED, SetWindowTheme,
};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, SetFocus, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, w};

mod panel;
use panel::{chat_window, dye, end_key, fill_grants, paint_theme, panel_window, see_accounts, show_tab};

const NAME: &str = "Assistente OSSK (experimental)";
/// Enter in the panel arrives with this number.
const SEND: i32 = 1;
const CANCEL: i32 = 2;
const TALK: i32 = 101;
const STOP_BUTTON: i32 = 102;
const INPUT: i32 = 103;
const LOG: i32 = 104;
const STATUS: i32 = 105;
const CAREFUL: i32 = 107;
const SPEAK: i32 = 108;
/// Hears by ChatGPT, not by this computer.
const CALL: i32 = 109;
/// Shows the panel. A second start of the program sends it.
const OPEN: i32 = 110;
/// Ends the program. The installer sends it.
const QUIT: i32 = 111;
const TABS: [i32; 6] = [120, 121, 123, 122, 124, 125];
const CHAT: i32 = 106;
const ROUTINES: i32 = 170;
const ROUTINE_NAME: i32 = 171;
const ROUTINE_ALIASES: i32 = 172;
const ROUTINE_STEPS: i32 = 173;
const ROUTINE_NEW: i32 = 177;
const ROUTINE_SAVE: i32 = 178;
const ROUTINE_RUN: i32 = 179;
const ROUTINE_REMOVE: i32 = 180;
const ROUTINE_TEACH: i32 = 181;
const PLANS: [i32; 4] = [130, 131, 132, 137];
const ALL: i32 = 136;
/// No cards, by the choice of the person. What has no card is still refused.
static ALLOW_ALL: AtomicBool = AtomicBool::new(false);
/// A key was kept: the list of services changed.
static NEW_KEY: AtomicBool = AtomicBool::new(false);
/// Who answers first. `None` is the fastest.
const KINDS: [Option<Kind>; 4] = [Some(Kind::ChatGpt), Some(Kind::Claude), Some(Kind::Gemini), None];
const SPEEDS: [i32; 3] = [160, 161, 162];
const RULES: i32 = 164;
const GRANTS: i32 = 140;
const REMOVE: i32 = 142;
const CLEAR: i32 = 143;
const ENTRY: i32 = 150;
const CARD_TIME: Duration = Duration::from_secs(30);
const IDLE: &str = "Pronto. Esc duas vezes para tudo.";

struct Request {
    what: String,
    why: String,
    always: Option<String>,
    place: Option<Rect>,
    /// Only the hand of the person answers it.
    money: bool,
    answer: Sender<Answer>,
}

enum ToWindow {
    Status(String),
    Say(String),
    Hear(Hear),
    Reading(reader::Tell),
    /// The model of the voice is here.
    VoiceReady,
    /// The person is using the mouse.
    Hand,
    Busy(bool),
    Measured(String),
    Card(Request),
    Mark(Rect),
    Show(Rect, String),
    Aside(Rect),
    Note(Option<Rect>, String),
    Check(String),
    Wipe,
    Title(String),
    Rule(String),
    Phone(Call),
    Account(Kind, connect::State),
    /// Whether the key that was written is good.
    Checked(Kind, String, Result<(), String>),
    /// The name of what the person clicked, for the routine that is being recorded.
    Watched(String),
    /// A message is ready and was not sent.
    Drafted(bool),
}

struct Errand {
    text: String,
    /// It came from the open microphone.
    heard: bool,
    started: u64,
    kind: Option<Kind>,
    /// The services that the person put aside.
    off: Vec<Kind>,
    careful: bool,
    /// Without the model.
    alone: bool,
    instructions: String,
    /// Data of the person, that only fills fields here.
    data: Vec<(String, String)>,
    /// When the person ended the request.
    asked: Instant,
}

type News = Arc<Mutex<Vec<String>>>;

struct Card {
    window: HWND,
    parts: Vec<(Part, draw::Area)>,
    shown: Instant,
    seconds: u64,
    focus: Option<Part>,
    corner: (i32, i32),
    request: Request,
}

struct State {
    panel: HWND,
    bar: HWND,
    shade: HWND,
    shaded: Option<(i32, i32, i32)>,
    pointer: HWND,
    answer: HWND,
    lesson: HWND,
    entry: HWND,
    theme: Theme,
    ground: HBRUSH,
    field: HBRUSH,
    scale: f32,
    calm: bool,
    events: Receiver<ToWindow>,
    tell: Sender<ToWindow>,
    errands: Sender<Errand>,
    /// What was said while a task runs.
    news: News,
    /// Turned off, it closes the microphone that uses it.
    mic: Option<Arc<AtomicBool>>,
    want_mic: bool,
    /// Hears by ChatGPT, and whether that works in this session.
    by_call: bool,
    call_works: bool,
    /// Words being said, and until when they stay in the bar.
    caption: Option<(String, Instant)>,
    speed: usize,
    /// The pause already gave the order; the end of the same sentence is not another.
    obeyed: bool,
    voice: Sender<String>,
    reader: Sender<Order>,
    /// State of the reading, empty when there is none.
    reading: String,
    on_line: bool,
    /// Already done before the sentence ended.
    early: Option<String>,
    /// Parts of the sentence that began while the rest was still being said.
    begun: local::Speech,
    /// The microphone stopped by itself: when it opens again, and how many times.
    mic_back: Option<Instant>,
    mic_tries: (u32, Instant),
    book: Arc<Mutex<Book>>,
    /// Name of the routine in the fields, when it exists.
    editing: Option<String>,
    measured: Option<String>,
    /// Each sentence becomes a step.
    teaching: bool,
    /// The last answer was "Qual deles?".
    asking: bool,
    grants: Arc<Mutex<Store>>,
    folder: PathBuf,
    card: Option<Card>,
    busy: bool,
    tab: usize,
    plan: usize,
    careful: bool,
    /// "Trabalhe sem IA".
    alone: bool,
    /// Dark, light, or as Windows is.
    tone: usize,
    off: Vec<Kind>,
    accounts: [connect::State; 7],
    /// A sign-in was begun: the accounts are seen again and again until then.
    signing: Option<Instant>,
    seen_accounts: Instant,
    /// The service whose key is being written.
    keying: Option<Kind>,
    key_note: String,
    /// How far the conversation was scrolled, from its end.
    scrolled: f32,
    hold: Option<(i32, f32)>,
    speak: bool,
    mode: Mode,
    words: String,
    back_to_idle: Option<Instant>,
    /// Middle of the bar and its top, in pixels.
    home: (i32, i32),
    away: bool,
    /// Closed with the X: `true` when the microphone was on.
    hidden: Option<bool>,
    touch: look::Touch,
    parts: Vec<(Part, draw::Area)>,
    drawn: Option<(Mode, String, u32, bool, look::Touch)>,
    born: Instant,
    level: f32,
    /// Last drawing of the pointer.
    painted: Option<((f32, f32), bool)>,
    /// Where the pointer is, where it goes and until when it stays.
    at: Option<(f32, f32)>,
    goal: (f32, f32),
    leaves: Option<Instant>,
    answer_until: Option<Instant>,
    /// The answer that is being written, where, since when and how much is there.
    writing: Option<(String, (i32, i32), Instant, usize)>,
    title: Option<String>,
    /// Height of the island now.
    tall: f32,
    board: HWND,
    notes: Vec<(Option<Rect>, String, bool)>,
    notes_until: Option<Instant>,
    /// A snap of the fingers sends the message that is ready.
    snap: bool,
    /// The sentence stopped in the middle: it waits for the rest until then.
    half: Option<(String, Instant)>,
    /// "Desça", and when it was said: "para" may be the rest of it.
    moved: Option<(String, Instant)>,
    drafted: bool,
    /// Words, names, data and hours of the person.
    kept: Kept,
    /// Called by the name: it goes on hearing until then.
    called: Option<Instant>,
    /// What waits for the task that runs now.
    queue: Vec<String>,
    /// When the clock was last seen, and the last file that was downloaded.
    minute: Instant,
    latest: Option<PathBuf>,
    /// The phone that is paired, and what turns it off.
    phone: Option<(Line, Arc<AtomicBool>)>,
    /// The last request came from there: the answer goes there too.
    by_phone: bool,
    /// The last click that is already in the routine.
    watching: Option<Instant>,
    tour: Option<(usize, Instant)>,
    lesson_until: Option<Instant>,
    last: String,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// The state is never held while Windows can call these windows again.
fn with<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|state| state.try_borrow_mut().ok()?.as_mut().map(work))
}

struct Screen(Sender<ToWindow>);
impl Stage for Screen {
    fn mark(&self, place: &Rect) {
        let _ = self.0.send(ToWindow::Mark(place.clone()));
        // The pointer arrives before the click, so the person sees where it goes.
        std::thread::sleep(Duration::from_millis(hands::pace(170)));
    }
    fn person_took(&self) {
        let _ = self.0.send(ToWindow::Hand);
    }
    fn show(&self, place: &Rect, text: &str) {
        let _ = self.0.send(ToWindow::Show(place.clone(), text.into()));
    }
    fn step_aside(&self, place: &Rect) {
        let _ = self.0.send(ToWindow::Aside(place.clone()));
        std::thread::sleep(Duration::from_millis(120));
    }
    fn note(&self, place: Option<&Rect>, text: &str) {
        let _ = self.0.send(ToWindow::Note(place.cloned(), text.into()));
    }
    fn check(&self, text: &str) {
        let _ = self.0.send(ToWindow::Check(text.into()));
    }
    fn wipe(&self) {
        let _ = self.0.send(ToWindow::Wipe);
    }
}

struct Someone {
    window: Sender<ToWindow>,
    started: u64,
    news: News,
    said: String,
    reader: Sender<Order>,
}
impl Person for Someone {
    fn status(&mut self, text: &str) {
        let _ = self.window.send(ToWindow::Status(text.into()));
    }
    fn say(&mut self, text: &str) {
        self.said = text.into();
        let _ = self.window.send(ToWindow::Say(text.into()));
    }
    fn title(&mut self, text: &str) {
        let _ = self.window.send(ToWindow::Title(text.into()));
    }
    fn rule(&mut self, text: &str) {
        let _ = self.window.send(ToWindow::Rule(text.into()));
    }
    fn allows(&mut self, question: &Question) -> Answer {
        if ALLOW_ALL.load(Ordering::Relaxed) && !question.money {
            return if STOP.now() == self.started { Answer::Once } else { Answer::No };
        }
        let (answer, wait) = channel();
        let _ = self.window.send(ToWindow::Card(Request {
            what: question.what.into(),
            why: question.why.into(),
            always: question.always.map(Into::into),
            place: question.place.clone(),
            money: question.money,
            answer,
        }));
        // The window closes the card by itself; this limit is a second one.
        let answer = wait.recv_timeout(CARD_TIME + Duration::from_secs(3)).unwrap_or(Answer::No);
        if answer != Answer::No {
            hands::rest();
        }
        if STOP.now() == self.started { answer } else { Answer::No }
    }
    fn free(&self) -> bool {
        ALLOW_ALL.load(Ordering::Relaxed)
    }
    fn news(&mut self) -> Vec<String> {
        self.news.lock().map(|mut news| std::mem::take(&mut *news)).unwrap_or_default()
    }
    fn speaking(&self) -> bool {
        voice::speaking()
    }
    fn waiting(&self) -> bool {
        self.news.lock().is_ok_and(|news| !news.is_empty())
    }
    fn read(&mut self, reading: Reading, window: Option<&Window>) -> Result<(), String> {
        self.reader.send(Order { reading, window: window.cloned() }).map_err(|_| "A leitura não abriu".into())
    }
}

fn data_folder() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("OSSK Assistente")
}

/// The program that listens and the folder of its models.
fn voice_files(folder: &Path) -> (PathBuf, PathBuf) {
    let beside = std::env::current_exe().ok().and_then(|path| path.parent().map(Path::to_path_buf)).unwrap_or_default();
    (beside.join("voz").join("ouvido.exe"), folder.join("modelo"))
}

fn setting(folder: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(folder.join("preferencias.txt")).ok()?.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('=').map(Into::into))
}

/// Once, the routines and the rules that come with the program. What the person already
/// has stays as it is, and what is erased later does not come back.
fn bring_ready(folder: &Path, book: &mut Book) {
    if setting(folder, "prontas").as_deref() == Some("1") {
        return;
    }
    for routine in easy::routines() {
        let _ = book.keep(None, routine);
    }
    let file = folder.join("minhas-instrucoes.txt");
    let mut rules = std::fs::read_to_string(&file).unwrap_or_default().trim().trim_end_matches(';').to_string();
    for (about, rule) in easy::RULES {
        if !normalize(&rules).contains(about) && rules.chars().count() + rule.chars().count() < 1_400 {
            rules = if rules.is_empty() { rule.into() } else { format!("{rules}; {rule}") };
        }
    }
    let settings = std::fs::read_to_string(folder.join("preferencias.txt")).unwrap_or_default();
    let _ = std::fs::write(file, rules).and_then(|()| std::fs::write(folder.join("preferencias.txt"), format!("{}\nprontas=1\n", settings.trim_end())));
}

/// What the thread that works shares with the window.
struct Shared {
    window: Sender<ToWindow>,
    grants: Arc<Mutex<Store>>,
    news: News,
    book: Arc<Mutex<Book>>,
    reader: Sender<Order>,
}

fn worker(errands: Receiver<Errand>, apps: Apps, folder: PathBuf, first: (Option<Kind>, Vec<Kind>), shared: Shared) {
    let Shared { window, grants, news, book, reader } = shared;
    let tell = |event| {
        let _ = window.send(event);
    };
    let mut computer = match Computer::new(apps, Box::new(Screen(window.clone()))) {
        Ok(computer) => computer,
        Err(error) => return tell(ToWindow::Say(format!("Não consegui iniciar: {error}."))),
    };
    let mut mind: Option<Relay> = None;
    let mut chosen = None;
    let mut memory = Memory::open(&folder.join("memoria.dat"));
    let mut habits = Habits::open(&folder.join("habitos.dat"));
    let mut reverse = Vec::new();
    let mut sent = Vec::new();
    let mut names = Vec::new();
    diary::clean(&folder);
    let mut earlier: Option<(Window, Instant)> = None;
    let mut front_then = None;
    let mut doubt = None;
    let mut place: Option<(Window, Instant)> = None;
    let mut draft: Option<((Window, String), Instant)> = None;
    if let Some(mut ready) = Relay::new(first.0, &first.1, &folder) {
        ready.rest();
        (mind, chosen) = (Some(ready), Some(first));
    }
    for errand in errands {
        let mut next = Some((errand.text, errand.heard));
        let mut done = Vec::new();
        while let Some((text, heard)) = next.take() {
            if memory::forgets(&text) {
                memory.clear();
                habits.clear();
                earlier = None;
                tell(ToWindow::Say("Esqueci a conversa.".into()));
                continue;
            }
            let wanted = (errand.kind, errand.off.clone());
            if chosen.as_ref() != Some(&wanted) || mind.is_none() || NEW_KEY.swap(false, Ordering::Relaxed) {
                mind = Relay::new(wanted.0, &wanted.1, &folder);
                chosen = Some(wanted);
            }
            let mut person = Someone { window: window.clone(), started: errand.started, news: news.clone(), said: String::new(), reader: reader.clone() };
            computer.begin(errand.started);
            let mut task = Task::new(&mut computer, &mut person, &STOP, errand.started, errand.careful);
            (task.grants, task.book, task.consent, task.doubt) = (Some(&*grants), Some(&*book), true, doubt.take());
            // "Use o perfil X" holds for a while.
            task.target = place.as_ref().filter(|(_, since)| since.elapsed() < Duration::from_secs(600)).map(|(window, _)| window.clone());
            task.around = Around { open_microphone: heard, recent: memory.lines(), instructions: errand.instructions.clone(), ..Around::default() };
            task.earlier = earlier.as_ref().filter(|(_, since)| since.elapsed() < Duration::from_secs(900)).map(|(window, _)| window.clone());
            task.same_front = front_then == Some(FRONT.load(Ordering::Relaxed));
            task.draft = draft.take().filter(|(_, since)| since.elapsed() < Duration::from_secs(600)).map(|(draft, _)| draft);
            task.alone = errand.alone;
            (task.data, task.reverse, task.messages) = (errand.data.clone(), std::mem::take(&mut reverse), std::mem::take(&mut sent));
            task.names = std::mem::take(&mut names);
            habits.next(&text);
            task.known = learn::steady(&text).then(|| habits.steps(&text)).flatten();
            task.run(&text, mind.as_mut().map(|mind| mind as &mut dyn Mind));
            if task.stay {
                place = task.target.take().map(|window| (window, Instant::now()));
            }
            let seen = task.worked.clone();
            if let Some(window) = task.worked.take() {
                earlier = Some((window, Instant::now()));
            }
            reverse = std::mem::take(&mut task.reverse);
            sent = std::mem::take(&mut task.messages);
            names = std::mem::take(&mut task.names);
            let old = sent.len().saturating_sub(30);
            sent.drain(..old);
            let extra = reverse.len().saturating_sub(20);
            reverse.drain(..extra);
            let (unlearned, learned) = (task.unlearned, task.learned.take());
            front_then = Some(FRONT.load(Ordering::Relaxed));
            let did = std::mem::take(&mut task.did);
            let (calls, acted, stopped, spent) = (task.calls, task.acted, STOP.now() != errand.started, task.spent);
            doubt = task.doubt.take();
            draft = task.draft.take().map(|draft| (draft, Instant::now()));
            tell(ToWindow::Drafted(draft.is_some()));
            measure(&folder, errand.asked, acted, calls, spent, stopped, &tell);
            if let Some(mind) = mind.as_mut().filter(|_| calls > 0) {
                // A new conversation for the next request, already open.
                if let Some(note) = mind.note.take() {
                    tell(ToWindow::Say(note));
                }
                mind.rest();
            }
            memory.add(&text, &did, &person.said);
            if unlearned {
                habits.drop_used();
            }
            if let Some(steps) = learned.filter(|_| !stopped) {
                habits.learned(&text, steps);
            }
            done.push((text.clone(), did, person.said.clone(), seen));
            // Said when the task was already ending.
            let more = person.news();
            if STOP.now() == errand.started && !more.is_empty() {
                next = Some((more.join(". "), true));
            }
        }
        tell(ToWindow::Busy(false));
        for (text, did, said, seen) in done {
            diary::keep(&folder, &text, &did, &said, seen.as_ref());
        }
    }
}

/// How long until the first action and how many calls to the model. No words of the
/// request are kept.
fn measure(folder: &Path, asked: Instant, acted: Option<Instant>, calls: u32, spent: (Duration, Duration), stopped: bool, tell: &impl Fn(ToWindow)) {
    let time = acted.map(|acted| acted.saturating_duration_since(asked).as_millis());
    let file = folder.join("medidas.csv");
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    let mut lines: Vec<&str> = old.lines().skip(1).collect();
    let total = asked.elapsed().as_millis();
    let line = format!("{};{calls};{};{total};{};{}", time.map_or(String::new(), |ms| ms.to_string()), if stopped { "parado" } else { "terminou" }, spent.0.as_millis(), spent.1.as_millis());
    lines.push(&line);
    let kept = &lines[lines.len().saturating_sub(500)..];
    let _ = std::fs::write(file, format!("ms_ate_agir;chamadas_ia;fim;ms_total;ms_lendo;ms_ia\n{}\n", kept.join("\n")));
    if let Some(ms) = time {
        let model = match calls {
            0 => "sem IA".into(),
            1 => "1 chamada à IA".to_string(),
            n => format!("{n} chamadas à IA"),
        };
        tell(ToWindow::Measured(format!("Começou em {:.1} s, {model}. {IDLE}", ms as f32 / 1000.0).replacen('.', ",", 1)));
    }
}

fn dark() -> bool {
    let (mut value, mut size) = (1_u32, 4_u32);
    // SAFETY: writes at most four bytes to a local value.
    let _ = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut size),
        )
    };
    value == 0
}

/// Windows writes colors with blue first.
fn theme_of(tone: usize) -> Theme {
    if tone == 0 || (tone == 2 && dark()) { look::DARK } else { look::LIGHT }
}

fn color(argb: u32) -> COLORREF {
    COLORREF(((argb & 0xFF) << 16) | (argb & 0xFF00) | ((argb >> 16) & 0xFF))
}

pub fn run() {
    // SAFETY: the window thread. Every handle belongs to this process, and the
    // functions given to Windows live as long as the program.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _once = CreateMutexW(None, true, w!("Local\\OSSK-Assistente"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(panel) = FindWindowW(w!("OsskJanela"), &HSTRING::from(NAME)) {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = PostMessageW(Some(panel), WM_COMMAND, WPARAM(OPEN as usize), LPARAM(0));
            }
            return;
        }
        let folder = data_folder();
        let _ = std::fs::create_dir_all(&folder);
        if setting(&folder, "aceito").as_deref() != Some("1") && !welcome() {
            return;
        }
        if !draw::start() {
            message(None, "O Windows não iniciou o desenho das janelas.", MB_ICONERROR);
            return;
        }
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_STANDARD_CLASSES });
        let Ok(module) = GetModuleHandleW(None) else { return };
        type Handler = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;
        for (name, handler) in [
            (w!("OsskJanela"), panel_window as Handler),
            (w!("OsskConversa"), chat_window),
            (w!("OsskBarra"), bar_window),
            (w!("OsskCartao"), card_window),
            (w!("OsskEntrada"), entry_window),
            (w!("OsskMarca"), plain),
        ] {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(handler),
                hInstance: module.into(),
                lpszClassName: name,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                hIcon: icon(),
                ..Default::default()
            });
        }
        let scale = GetDpiForSystem() as f32 / 96.0;
        let px = |value: f32| (value * scale).round() as i32;
        let work = work_area(None);
        let make = |ex, class, title: &str, style, size: (i32, i32)| {
            CreateWindowExW(WS_EX_TOPMOST | ex, class, &HSTRING::from(title), style, work.right - size.0 - 16, work.bottom - size.1 - 16, size.0, size.1, None, None, Some(module.into()), None)
        };
        let through = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let (Ok(panel), Ok(board), Ok(shade), Ok(bar), Ok(lesson), Ok(answer), Ok(pointer), Ok(entry)) = (
            make(WS_EX_APPWINDOW, w!("OsskJanela"), NAME, WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN, (px(panel::WIDE), px(panel::HIGH))),
            make(through, w!("OsskMarca"), "", WS_POPUP, (1, 1)),
            make(through, w!("OsskMarca"), "", WS_POPUP, (1, 1)),
            // Clicks on the bar leave the program of the person in front.
            make(WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("OsskBarra"), "Assistente OSSK", WS_POPUP, (1, 1)),
            make(through, w!("OsskMarca"), "", WS_POPUP, (1, 1)),
            make(through, w!("OsskMarca"), "", WS_POPUP, (1, 1)),
            make(through, w!("OsskMarca"), "", WS_POPUP, (1, 1)),
            make(WS_EX_TOOLWINDOW, w!("OsskEntrada"), "Escrever um pedido", WS_POPUP | WS_CLIPCHILDREN, (px(330.0), px(22.0))),
        ) else {
            return;
        };
        let (send_event, events) = channel();
        let (errands, receive) = channel();
        let told = send_event.clone();
        let reader = reader::start(&STOP, move |tell| drop(told.send(ToWindow::Reading(tell))));
        let mut book = Book::open(&folder.join("rotinas.dat"));
        bring_ready(&folder, &mut book);
        let book = Arc::new(Mutex::new(book));
        let news = News::default();
        let grants = Arc::new(Mutex::new(Store::open(&folder.join("permissoes.dat"))));
        let tone = setting(&folder, "tema").and_then(|text| text.parse().ok()).unwrap_or(0).min(2);
        let theme = theme_of(tone);
        // SAFETY: writes to a local value.
        let mut zone = windows::Win32::System::Time::TIME_ZONE_INFORMATION::default();
        windows::Win32::System::Time::GetTimeZoneInformation(&raw mut zone);
        usage::begin(&folder, -i64::from(zone.Bias) * 60);
        let mut animations = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut animations).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let on = |name: &str| setting(&folder, name).as_deref() != Some("0");
        let chatgpt = brain::find(Kind::ChatGpt).is_some();
        let first = if chatgpt { 0 } else { 2 };
        let home = setting(&folder, "ilha").and_then(|text| text.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))).filter(|(x, y)| {
            let near = work_area(Some((*x, *y)));
            *x > near.left && *x < near.right && *y >= near.top && *y < near.bottom - 40
        });
        let off: Vec<Kind> = setting(&folder, "fora").map(|text| usage::KINDS.into_iter().filter(|kind| text.split(',').any(|name| name == kind.name())).collect()).unwrap_or_default();
        let off = offer_free(&folder, off);
        let state = State {
            panel,
            bar,
            shade,
            shaded: None,
            pointer,
            answer,
            lesson,
            entry,
            theme,
            ground: CreateSolidBrush(color(theme.ground)),
            field: CreateSolidBrush(color(theme.field)),
            scale,
            calm: !animations.as_bool(),
            events,
            tell: send_event.clone(),
            errands,
            news: news.clone(),
            mic: None,
            want_mic: on("microfone"),
            // The voice by the plan spends its limit: only for who asked for it, or has no other.
            by_call: chatgpt && on("voz_chatgpt") && (setting(&folder, "economia").is_some() || !cloud_voice(&folder, &off)),
            call_works: true,
            caption: None,
            obeyed: false,
            speed: setting(&folder, "ritmo").and_then(|value| value.parse().ok()).unwrap_or(2).min(2),
            voice: voice::speaker(),
            reader: reader.clone(),
            reading: String::new(),
            on_line: false,
            early: None,
            begun: local::Speech::default(),
            mic_back: None,
            mic_tries: (0, Instant::now()),
            book: book.clone(),
            editing: None,
            measured: None,
            teaching: false,
            asking: false,
            grants: grants.clone(),
            card: None,
            busy: false,
            tab: 0,
            plan: setting(&folder, "modelo")
                .and_then(|value| value.parse().ok())
                .or_else(|| setting(&folder, "plano").and_then(|value| value.parse::<usize>().ok()).map(|old| old / 2))
                .unwrap_or(first)
                .min(KINDS.len() - 1),
            careful: on("cuidadoso"),
            alone: setting(&folder, "sem_ia").as_deref() == Some("1"),
            tone,
            off,
            accounts: std::array::from_fn(|_| connect::State::Looking),
            signing: None,
            seen_accounts: Instant::now(),
            keying: None,
            key_note: String::new(),
            scrolled: 0.0,
            hold: None,
            speak: setting(&folder, "voz").as_deref() == Some("1"),
            mode: Mode::Idle,
            words: "Fale ou escreva".into(),
            back_to_idle: None,
            home: home.unwrap_or(((work.left + work.right) / 2, work.top + px(16.0))),
            away: false,
            hidden: None,
            touch: look::Touch::default(),
            parts: Vec::new(),
            drawn: None,
            born: Instant::now(),
            level: 0.0,
            painted: None,
            at: None,
            goal: (0.0, 0.0),
            leaves: None,
            answer_until: None,
            writing: None,
            title: None,
            tall: look::TALL,
            board,
            notes: Vec::new(),
            notes_until: None,
            snap: false,
            half: None,
            moved: None,
            drafted: false,
            kept: Kept::open(&folder.join("meus.dat")),
            called: None,
            queue: Vec::new(),
            minute: Instant::now(),
            latest: None,
            phone: None,
            by_phone: false,
            watching: None,
            tour: None,
            lesson_until: None,
            last: String::new(),
            folder: folder.clone(),
        };
        assistente::hearing::ENGLISH.store(setting(&folder, "ingles").as_deref() == Some("1"), Ordering::Relaxed);
        ALLOW_ALL.store(setting(&folder, "tudo").as_deref() == Some("1"), Ordering::Relaxed);
        STATE.with(|cell| *cell.borrow_mut() = Some(state));
        panel::build(panel, entry, scale);
        // The panel is a window like the others: what the person opens may cover it.
        let _ = SetWindowPos(
            panel,
            Some(HWND_NOTOPMOST),
            work.left + ((work.right - work.left - px(panel::WIDE)) / 2).max(0),
            work.top + ((work.bottom - work.top - px(panel::HIGH)) / 2).max(0),
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
        hands::SPEED.store(with(|state| state.speed as i32).unwrap_or(1), Ordering::Relaxed);
        name_switches();
        paint_theme();
        show_tab(0);

        if !hands::install_hooks() {
            message(None, "Não consegui ligar a parada imediata (Esc duas vezes). Por segurança, o assistente não vai abrir.", MB_ICONERROR);
            return;
        }
        let hotkey = RegisterHotKey(Some(panel), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, u32::from(b'V')).is_ok();
        // The one people know from other assistants. Without it, the first one is enough.
        let _ = RegisterHotKey(Some(panel), 2, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, VK_SPACE.0.into());
        SetTimer(Some(panel), 1, 15, None);
        let apps = Apps::default();
        let loader = apps.clone();
        let plan = with(|state| (KINDS[state.plan], state.off.clone())).unwrap_or_default();
        std::thread::spawn(move || eyes::load_apps(&loader));
        bridge::register(&data_folder());
        bridge::listen();
        std::thread::spawn(|| {
            // Chrome takes a moment to change to the new one.
            for wait in [5, 60, 600] {
                std::thread::sleep(Duration::from_secs(wait));
                bridge::sweep();
            }
        });
        std::thread::spawn(move || worker(receive, apps, folder, plan, Shared { window: send_event, grants, news, book, reader }));
        log("Assistente: Olá! Diga ou escreva o que você quer fazer. Por exemplo: \"abra o YouTube\", \"pesquise receitas de bolo\" ou \"onde fica o filtro da planilha?\".");
        if !hotkey {
            log("O atalho Ctrl+Alt+V já está em uso por outro programa. Ligue o microfone pela barra.");
        }
        set_status(IDLE);
        draw_bar();
        let _ = ShowWindow(shade, SW_SHOWNOACTIVATE);
        // Owned by its shadow, the bar is always above it.
        SetWindowLongPtrW(bar, GWLP_HWNDPARENT, shade.0 as isize);
        raise(bar);
        save();
        if with(|state| state.want_mic) == Some(true) {
            set_mic(true);
        }
        offer_voice();
        if let Some(line) = Line::open(&data_folder()) {
            pick_up(line, String::new());
        }

        let mut event = MSG::default();
        while GetMessageW(&raw mut event, None, 0, 0).as_bool() {
            if event.message == WM_KEYDOWN && GetParent(event.hwnd) == Ok(entry) {
                let key = event.wParam.0 as u16;
                if key == VK_RETURN.0 {
                    send_from(ENTRY);
                    continue;
                }
                if key == VK_ESCAPE.0 {
                    close_entry();
                    continue;
                }
            }
            if !IsDialogMessageW(panel, &raw const event).as_bool() {
                let _ = TranslateMessage(&raw const event);
                DispatchMessageW(&raw const event);
            }
        }
        STOP.raise();
        assistente::codex::close();
    }
}

fn cloud_voice(folder: &Path, off: &[Kind]) -> bool {
    !assistente::cloud::ready(folder, off).is_empty()
}

/// Once: the free ones that are paused, but have a key, may take the place of the plans.
fn offer_free(folder: &Path, mut off: Vec<Kind>) -> Vec<Kind> {
    let paused: Vec<Kind> = off.iter().copied().filter(|kind| kind.costs_nothing() && assistente::brain::find(*kind).is_some()).collect();
    if setting(folder, "economia").is_some() || paused.is_empty() {
        return off;
    }
    let names = paused.iter().map(|kind| kind.name()).collect::<Vec<_>>().join(", ");
    let text = format!(
        "Suas IAs grátis estão pausadas: {names}.\n\n\
        Nesta versão elas podem responder primeiro e entender a sua voz. O ChatGPT e o Claude ficam para quando elas não derem conta, e gastam bem menos.\n\n\
        • O som do microfone vai para o Groq e, se o limite dele acabar, para o Gemini (Google).\n\
        • Os textos da tela e os seus pedidos vão para a IA que responder. Serviço grátis pode guardar o que recebe. Página de banco ou do governo não vai.\n\
        • Com chave grátis, sem cartão cadastrado no site, nada é cobrado.\n\n\
        Ligar as IAs grátis?"
    );
    if message(None, &text, MB_YESNO | MB_ICONQUESTION) == IDYES {
        off.retain(|kind| !paused.contains(kind));
        let file = folder.join("preferencias.txt");
        let before = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = std::fs::write(file, format!("{before}\naviso_voz_gratis=1\n"));
    }
    off
}

fn welcome() -> bool {
    let text = "Este assistente é EXPERIMENTAL e mexe de verdade no mouse e no teclado.\n\n\
        • Ele pode errar o lugar do clique. Comece com programas sem nada importante aberto.\n\
        • Esc duas vezes, em qualquer lugar, para tudo. Se você usar o mouse ou o teclado, ele espera você terminar.\n\
        • Os textos da janela da frente são enviados ao Claude ou ao ChatGPT, com o login do seu plano. Feche o que for particular.\n\
        • Sua voz é transformada em texto neste computador. Com o microfone ligado, tudo o que ele entender vai em texto para o Claude ou o ChatGPT.\n\
        • Ele não paga, não compra e não digita senhas. Reconheço vários bancos pelo título da janela, mas não todos: não use com banco aberto.\n\n\
        Quer continuar?";
    message(None, text, MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES
}

fn message(owner: Option<HWND>, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    // SAFETY: both texts live during the call.
    unsafe { MessageBoxW(owner, &HSTRING::from(text), &HSTRING::from(NAME), style | MB_TOPMOST | MB_SETFOREGROUND) }
}

fn icon() -> HICON {
    // SAFETY: the icon with number 1 is inside this program.
    unsafe { LoadIconW(GetModuleHandleW(None).ok().map(Into::into), PCWSTR(std::ptr::without_provenance(1))).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default() }
}

/// Free part of the monitor of a point, or of the main one.
fn work_area(at: Option<(i32, i32)>) -> RECT {
    let (x, y) = at.unwrap_or_default();
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: writes one structure of the right size.
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, if at.is_some() { MONITOR_DEFAULTTONEAREST } else { MONITOR_DEFAULTTOPRIMARY }), &raw mut info);
    }
    info.rcWork
}

// ---- Panel -------------------------------------------------------------------

fn item(id: i32) -> Option<HWND> {
    let (panel, entry) = with(|state| (state.panel, state.entry))?;
    // SAFETY: finds a child of our window.
    unsafe { GetDlgItem(Some(if id == ENTRY { entry } else { panel }), id).ok() }
}

fn repaint(id: i32) {
    if let Some(control) = item(id) {
        // SAFETY: our own control.
        let _ = unsafe { InvalidateRect(Some(control), None, true) };
    }
}

fn history(since: u64, uses: u64) -> String {
    // Days to a date, by the civil calendar, in the time of this computer.
    let mut zone = windows::Win32::System::Time::TIME_ZONE_INFORMATION::default();
    // SAFETY: writes to a local value.
    unsafe { windows::Win32::System::Time::GetTimeZoneInformation(&raw mut zone) };
    let days = (since as i64 - i64::from(zone.Bias) * 60).div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    let used = match uses {
        0 => "ainda não usada".to_string(),
        1 => "usada 1 vez".into(),
        n => format!("usada {n} vezes"),
    };
    format!("Desde {day:02}/{month:02}/{year}, {used}")
}

fn remove_grants(all: bool) {
    let Some((panel, grants)) = with(|state| (state.panel, state.grants.clone())) else { return };
    let index = item(GRANTS).map_or(-1, |list| {
        // SAFETY: asks our own control.
        unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0
    });
    if !all && index < 0 {
        return set_status("Escolha uma linha primeiro.");
    }
    let result = grants.lock().map_or(Err("registro indisponível".to_string()), |mut grants| if all { grants.clear() } else { grants.remove(index as usize) });
    if let Err(error) = result {
        message(Some(panel), &format!("Removi enquanto o assistente está aberto, mas {error}."), MB_ICONWARNING);
    }
    fill_grants();
    set_status(if all { "Todas as autorizações foram removidas." } else { "Autorização removida. Volto a perguntar." });
}

fn save() {
    let Some((folder, text)) = with(|s| {
        let flag = u8::from;
        let mut text = format!(
            "aceito=1\neconomia=1\nmodelo={}\ntudo={}\ncuidadoso={}\nvoz={}\nmicrofone={}\nvoz_chatgpt={}\nritmo={}\nilha={},{}\n",
            s.plan,
            flag(ALLOW_ALL.load(Ordering::Relaxed)),
            flag(s.careful),
            flag(s.speak),
            flag(s.want_mic),
            flag(s.by_call),
            s.speed,
            s.home.0,
            s.home.1
        );
        if s.alone {
            text.push_str("sem_ia=1\n");
        }
        text.push_str(&format!("tema={}\nfora={}\n", s.tone, s.off.iter().map(|kind| kind.name()).collect::<Vec<_>>().join(",")));
        text.push_str(&format!("ingles={}\n", flag(assistente::hearing::ENGLISH.load(Ordering::Relaxed))));
        for notice in ["voz_nova", "prontas", "aviso_microfone", "aviso_voz_chatgpt", "aviso_voz_gratis"] {
            if setting(&s.folder, notice).as_deref() == Some("1") {
                text.push_str(&format!("{notice}=1\n"));
            }
        }
        (s.folder.clone(), text)
    }) else {
        return;
    };
    let _ = std::fs::write(folder.join("preferencias.txt"), text);
    let _ = std::fs::write(folder.join("minhas-instrucoes.txt"), text_of(RULES));
}

fn text_of(id: i32) -> String {
    let Some(control) = item(id) else { return String::new() };
    // SAFETY: reads our own control, in a buffer of its size.
    let text = unsafe {
        let mut buffer = vec![0_u16; GetWindowTextLengthW(control) as usize + 1];
        let length = GetWindowTextW(control, &mut buffer) as usize;
        String::from_utf16_lossy(&buffer[..length])
    };
    text.trim().to_string()
}

fn set_status(text: &str) {
    if let Some(status) = item(STATUS) {
        // SAFETY: changes the text of our own control.
        let _ = unsafe { SetWindowTextW(status, &HSTRING::from(text)) };
    }
}

fn log(text: &str) {
    let hidden = local::masked(text);
    let text = if text.starts_with("Você") { hidden.as_str() } else { text };
    if let Some(edit) = item(LOG) {
        // SAFETY: writes at the end of our own control.
        unsafe {
            if GetWindowTextLengthW(edit) > 24_000 {
                let _ = SetWindowTextW(edit, w!(""));
            }
            let end = GetWindowTextLengthW(edit);
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(end as usize)), Some(LPARAM(end as isize)));
            let text = HSTRING::from(format!("{}{}", if end > 0 { "\r\n\r\n" } else { "" }, text.replace('\n', " ")));
            SendMessageW(edit, EM_REPLACESEL, None, Some(LPARAM(text.as_ptr() as isize)));
        }
        with(|state| state.scrolled = 0.0);
        repaint(CHAT);
    }
}

fn open_panel(tab: usize) {
    show_tab(tab);
    let Some(panel) = with(|state| state.panel) else { return };
    // SAFETY: our own window.
    unsafe {
        let _ = ShowWindow(panel, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(panel);
        if let Some(input) = item(INPUT).filter(|_| tab == 0) {
            let _ = SetFocus(Some(input));
        }
    }
}

// ---- Requests ----------------------------------------------------------------

fn set_mode(mode: Mode, words: &str) {
    with(|state| {
        state.mode = mode;
        state.words = words.replace('\n', " ");
        state.back_to_idle = (mode == Mode::Ended).then(|| Instant::now() + Duration::from_millis(2_600));
    });
}

fn stop() {
    STOP.raise();
    after_stop();
}

fn after_stop() {
    close_card(Answer::No);
    hide_lesson();
    with(|state| {
        let _ = state.voice.send(String::new());
        if let Ok(mut news) = state.news.lock() {
            news.clear();
        }
    });
    agent::HOLD.store(false, Ordering::Relaxed);
    with(|state| (state.title, state.tour) = (None, None));
    set_status("Parado.");
    set_mode(Mode::Ended, "Parei");
}

fn is_working() -> bool {
    with(|state| state.busy) == Some(true)
}

fn is_busy() -> bool {
    let busy = with(|state| state.busy) == Some(true);
    if busy {
        set_status("Ainda estou no pedido anterior. Use Parar para trocar.");
    }
    busy
}

/// Everything that is asked passes here. `true` when it is already solved.
/// What was heard, with the names of the person. `None` when it was not for the assistant.
fn understood(event: Hear, answering: bool) -> Option<Hear> {
    let (text, paused) = match &event {
        Hear::Words(text, paused) => (text.clone(), Some(*paused)),
        Hear::Sentence(text) => (text.clone(), None),
        _ => return Some(event),
    };
    let make = |text: String| paused.map_or_else(|| Hear::Sentence(text.clone()), |paused| Hear::Words(text.clone(), paused));
    let text = assistente::hearing::mend(&text);
    with(|state| {
        let text = state.kept.heard(&text);
        let open = answering || state.asking || state.called.is_some_and(|until| Instant::now() < until) || local::parse(&text) == Some(Command::Stop);
        if open || state.kept.wake.is_empty() {
            if state.called.is_some() && paused.is_none() {
                // The conversation goes on without the name.
                state.called = Some(Instant::now() + Duration::from_secs(12));
                return Some(make(state.kept.called(&text).filter(|rest| !rest.is_empty()).unwrap_or(text)));
            }
            return Some(make(text));
        }
        let rest = state.kept.called(&text)?;
        if paused.is_none() {
            // "Jarvis" alone: the request comes next.
            state.called = Some(Instant::now() + Duration::from_secs(12));
            if state.mode == Mode::Idle {
                state.words = "Pode falar".into();
            }
        }
        (!rest.is_empty()).then(|| make(rest))
    })
    .flatten()
}

fn clock() -> Clock {
    // SAFETY: only reads the clock.
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs());
    Clock { now: seconds, day: now.wDayOfWeek.into(), minute: u32::from(now.wHour) * 60 + u32::from(now.wMinute) }
}

fn downloads() -> Option<PathBuf> {
    assistente::files::known().into_iter().find(|(name, _)| *name == "downloads").map(|(_, path)| path)
}

/// Once each few seconds: what was marked for now, and what was just downloaded.
fn look_at_clock() {
    if with(|state| state.minute.elapsed() < Duration::from_secs(3)) != Some(false) {
        return;
    }
    let waits = with(|state| {
        state.minute = Instant::now();
        state.kept.errands.iter().any(|errand| errand.when == When::Download)
    });
    let newest = if waits == Some(true) { downloads().and_then(|folder| assistente::papers::newest(&folder)) } else { None };
    let next = with(|state| {
        let new = newest.is_some() && state.latest.is_some() && newest != state.latest;
        if newest.is_some() {
            state.latest = newest;
        }
        let list = state.kept.due(clock(), new);
        state.queue.extend(list);
        if state.busy || state.teaching || state.card.is_some() || state.queue.is_empty() { None } else { Some(state.queue.remove(0)) }
    })
    .flatten();
    let Some(text) = next else { return };
    if let Some(what) = extras::reminder(&text) {
        return say(&format!("Lembrete: {what}."));
    }
    log(&format!("Na hora marcada: {text}"));
    begin(&text, false);
}

/// The clicks of the person become steps of the routine.
fn watch_clicks() {
    let Some((age, x, y)) = hands::last_click() else { return };
    let new = with(|state| {
        let last = state.watching.filter(|_| state.teaching)?;
        let at = Instant::now().checked_sub(age)?;
        if at <= last + Duration::from_millis(30) {
            return None;
        }
        state.watching = Some(at);
        Some(state.tell.clone())
    })
    .flatten();
    let Some(tell) = new else { return };
    let mut owner = 0;
    // SAFETY: only reads who owns the window.
    unsafe { GetWindowThreadProcessId(hands::window_at(x, y), Some(&raw mut owner)) };
    if owner == std::process::id() {
        return;
    }
    std::thread::spawn(move || {
        // SAFETY: prepares COM for this thread, which ends here.
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        if let Some(name) = assistente::quiet::Quiet::new().ok().and_then(|quiet| quiet.name_at(x, y)) {
            let _ = tell.send(ToWindow::Watched(name));
        }
    });
}

/// What the person set by voice or by writing.
fn apply(extra: Extra) {
    if let Some(said) = with(|state| state.kept.apply(&extra)).flatten() {
        if matches!(extra, Extra::Name(_) | Extra::ByName(_) | Extra::Wake(_)) {
            panel::renamed();
        }
        return say(&said);
    }
    let folder = data_folder();
    match extra {
        Extra::Watch(name) => {
            begin_lesson(&name);
            with(|state| state.watching = Some(Instant::now()));
            say("Pode clicar: cada clique vira um passo. O que você digitar não é gravado. \"Desfazer\" tira o último e \"pronto\" salva.");
        }
        Extra::Report => say(&match write_report() {
            Some(name) => format!("Salvei {name} em Downloads. Confira antes de enviar."),
            None => "Não consegui salvar o relatório.".into(),
        }),
        Extra::History => {
            let place = folder.join("historico");
            if !place.is_dir() {
                return say("O histórico ainda está vazio.");
            }
            open_with_explorer(&place);
            say("Abri o histórico dos últimos 7 dias. Para apagar, diga \"apague o histórico\".");
        }
        Extra::NoHistory => {
            let _ = std::fs::remove_dir_all(folder.join("historico"));
            say("Apaguei o histórico.");
        }
        Extra::Alone(on) => {
            with(|state| state.alone = on);
            name_switches();
            repaint(panel::ALONE);
            save();
            say(if on { "Combinado: só uso os comandos sem IA. Para voltar, diga \"volte a usar a IA\"." } else { "Voltei a usar a IA quando o pedido precisar." });
        }
        Extra::Update => update(),
        Extra::Phone => connect_phone(),
        Extra::Extension => offer_extension(),
        Extra::NoPhone => {
            if let Some((_, on)) = with(|state| state.phone.take()).flatten() {
                on.store(false, Ordering::Relaxed);
            }
            phone::forget(&folder);
            say("Desconectei o celular e apaguei a chave.");
        }
        _ => {}
    }
}

fn open_with_explorer(path: &Path) {
    let explorer = std::env::var_os("SYSTEMROOT").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("explorer.exe");
    let _ = std::process::Command::new(explorer).arg(path).spawn();
}

/// What helps to find a failure. No keys, and long numbers are hidden.
fn write_report() -> Option<String> {
    let folder = data_folder();
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
    let times = read("medidas.csv");
    let lines: Vec<&str> = times.lines().collect();
    let last = lines[lines.len().saturating_sub(80)..].join("\r\n");
    let time = clock();
    let text = format!(
        "Assistente OSSK {}, extensão em {} perfis\r\n\r\nPREFERÊNCIAS\r\n{}\r\nTEMPOS (ms_ate_agir;chamadas_ia;fim;ms_total;ms_lendo;ms_ia)\r\n{last}\r\n\r\nCONVERSA\r\n{}\r\n",
        env!("CARGO_PKG_VERSION"),
        bridge::count(),
        read("preferencias.txt"),
        local::masked(&text_of(LOG).replace("\r\n", " \r\n "))
    );
    let name = format!("Relatorio-OSSK-{:02}h{:02}-{}.txt", time.minute / 60, time.minute % 60, time.now % 10_000);
    std::fs::write(downloads()?.join(&name), format!("\u{feff}{text}")).ok()?;
    Some(name)
}

/// A newer installer that the person already downloaded.
fn update() {
    let version = |name: &str| {
        let numbers = name.strip_prefix("Assistente-OSSK-Instalador-")?.strip_suffix(".exe")?;
        let parts: Vec<u32> = numbers.split('.').map(|part| part.parse().ok()).collect::<Option<_>>()?;
        (parts.len() == 3).then_some(parts)
    };
    let mine = version(&format!("Assistente-OSSK-Instalador-{}.exe", env!("CARGO_PKG_VERSION")));
    let best = downloads()
        .and_then(|folder| std::fs::read_dir(folder).ok())
        .and_then(|list| list.flatten().filter_map(|entry| Some((version(entry.file_name().to_str()?)?, entry.path()))).max())
        .filter(|(new, _)| Some(new) > mine.as_ref());
    let Some((_, path)) = best else {
        return say(&format!("Você já usa a versão {}, a mais nova que achei em Downloads.", env!("CARGO_PKG_VERSION")));
    };
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_string();
    let panel = with(|state| state.panel);
    if message(
        panel,
        &format!("Instalar {name}, que está em Downloads?\n\nSó aceite se foi você quem baixou. O assistente fecha e abre de novo na versão nova."),
        MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
    ) == IDYES
        && std::process::Command::new(&path).spawn().is_err()
    {
        say("O instalador não abriu.");
    }
}

/// Chrome only takes an extension of this kind by the hand of the person.
fn offer_extension() {
    let Some(folder) = bridge::folder() else { return say("Não achei a pasta da extensão. Instale o assistente de novo.") };
    let count = bridge::count();
    if count > 0 {
        return say(&format!(
            "A extensão está ativa em {count} {}. Para outro perfil, abra nele chrome://extensions e carregue a pasta {}.",
            if count == 1 { "perfil" } else { "perfis" },
            folder.display()
        ));
    }
    let _ = assistente::clip::write(&folder.to_string_lossy());
    if let Some(chrome) = desk::chrome() {
        let _ = std::process::Command::new(chrome).arg("chrome://extensions/").spawn();
    }
    say(
        "No Chrome, em chrome://extensions: ligue \"Modo do desenvolvedor\" (no alto, à direita), clique em \"Carregar sem compactação\", cole o endereço que já copiei e clique em Selecionar pasta. Depois diga \"a extensão está ligada?\".",
    );
}

fn connect_phone() {
    if with(|state| state.phone.is_some()) == Some(true) {
        return say("O celular já está conectado. Para trocar, diga \"desconecte o celular\".");
    }
    let Some(line) = assistente::clip::read().ok().flatten().and_then(|text| Line::new(&text)) else {
        return say("No Telegram do celular, abra @BotFather, mande /newbot e siga os passos. Copie neste computador a chave que ele der e diga de novo \"conecte o celular\".");
    };
    let text =
        "Os pedidos e as respostas vão passar pelo Telegram, e quem tiver o seu celular desbloqueado poderá comandar este computador. Pagamento continua pedindo o seu clique aqui.\n\nConectar?";
    if message(with(|state| state.panel), text, MB_YESNO | MB_ICONQUESTION) != IDYES {
        return;
    }
    let _ = assistente::clip::write("");
    let code = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.subsec_nanos() / 100 % 900_000) + 100_000;
    say(&format!("Mande {code} para o seu bot no Telegram."));
    pick_up(line, code.to_string());
}

/// Begins to hear the phone.
fn pick_up(line: Line, code: String) {
    let on = Arc::new(AtomicBool::new(true));
    let Some(window) = with(|state| {
        state.phone = Some((line.clone(), on.clone()));
        state.tell.clone()
    }) else {
        return;
    };
    let (tell, calls) = channel();
    std::thread::spawn(move || phone::listen(line, &data_folder(), &code, &on, &tell));
    std::thread::spawn(move || calls.into_iter().for_each(|call| drop(window.send(ToWindow::Phone(call)))));
}

fn ring(call: Call) {
    match call {
        Call::Paired(name) => {
            // The chat is known now.
            let line = Line::open(&data_folder());
            with(|state| {
                if let (Some(phone), Some(line)) = (&mut state.phone, line) {
                    phone.0 = line;
                }
            });
            say(&format!("Celular de {name} conectado."));
        }
        Call::Failed(why) => {
            with(|state| state.phone = None);
            say(&format!("O celular não conectou: {why}."));
        }
        Call::Text(text) => {
            log(&format!("Você (celular): {text}"));
            let Some((line, folder)) = with(|state| Some((state.phone.as_ref()?.0.clone(), state.folder.clone()))).flatten() else { return };
            if matches!(normalize(&text).as_str(), "print" | "tela" | "mostre a tela" | "tire um print") {
                let front = FRONT.load(Ordering::Relaxed);
                std::thread::spawn(move || {
                    let window = HWND(front as *mut c_void);
                    let file = std::env::temp_dir().join("ossk-celular.jpg");
                    let private = diary::private(window);
                    let sent = if private {
                        Err("a janela da frente é de banco ou senha".into())
                    } else {
                        assistente::sight::take(window, &file).ok_or("não consegui ver a janela".to_string()).and_then(|_| phone::picture(&line, &folder, &file))
                    };
                    let _ = std::fs::remove_file(&file);
                    if let Err(why) = sent {
                        let _ = phone::send(&line, &folder, &format!("Não mandei a imagem: {why}."));
                    }
                });
                return;
            }
            let busy = is_working();
            let text = with(|state| state.kept.meant(&text)).unwrap_or(text);
            if local::parse(&text) == Some(Command::Stop) {
                stop();
            } else {
                with(|state| state.by_phone = true);
                if !route(&text) {
                    if busy { add_news(text) } else { submit(text, false, Instant::now()) }
                }
            }
        }
    }
}

/// `false` when there is no more room.
fn keep_rule(text: &str) -> bool {
    let text = text.replace([';', '\n', '\r'], ",");
    let old = text_of(RULES);
    if old.split(';').any(|rule| normalize(rule) == normalize(&text)) {
        return true;
    }
    let new = if old.trim().is_empty() { text } else { format!("{}; {text}", old.trim().trim_end_matches(';')) };
    if new.chars().count() > 1_500 {
        return false;
    }
    put_rules(&new);
    true
}

fn put_rules(text: &str) {
    if let Some(edit) = item(RULES) {
        // SAFETY: our own control.
        let _ = unsafe { SetWindowTextW(edit, &HSTRING::from(text)) };
    }
    save();
}

fn teach_rule(rule: local::Rule) {
    let rules: Vec<String> = text_of(RULES).split(';').map(|rule| rule.trim().to_string()).filter(|rule| !rule.is_empty()).collect();
    match rule {
        local::Rule::Keep(text) => {
            let short = local::title(&text);
            say(&if keep_rule(&text) { format!("Regra guardada: {short}") } else { "As regras estão cheias. Apague alguma em Ajustes, Instruções próprias.".into() });
        }
        local::Rule::List if rules.is_empty() => say("Não há regras guardadas."),
        local::Rule::List => say(&format!("Suas regras: {}.", rules.join("; "))),
        local::Rule::Forget(words) => {
            let left: Vec<String> = rules.iter().filter(|rule| !words.is_empty() && !places::resembles(&words, rule)).cloned().collect();
            let gone = rules.len() - left.len();
            if gone > 0 {
                put_rules(&left.join("; "));
            }
            say(&match gone {
                0 => "Não achei essa regra. Diga \"quais são as regras\".".to_string(),
                1 => "Esqueci a regra.".into(),
                many => format!("Esqueci {many} regras."),
            });
        }
    }
}

fn route(text: &str) -> bool {
    let Some((busy, teaching, reading)) = with(|s| (s.busy, s.teaching, !s.reading.is_empty())) else { return true };
    if teaching {
        teach_step(text);
        return true;
    }
    if local::tour(text) {
        with(|state| state.tour = Some((0, Instant::now())));
        return true;
    }
    if let Some(on) = local::snapping(text) {
        with(|state| state.snap = on);
        // With the message in the same sentence, the model goes on from here.
        if !on || normalize(text).split(' ').count() <= 18 {
            say(if on { "Combinado: escrevo e espero. Estale os dedos, ou diga \"envie\", e eu mando." } else { "Combinado: o estalo não envia mais." });
            return true;
        }
    }
    if let Some(extra) = extras::parse(text, clock()) {
        apply(extra);
        return true;
    }
    if let Some(rule) = local::rule(text) {
        teach_rule(rule);
        return true;
    }
    if let Some(name) = routines::lesson(text) {
        begin_lesson(&name);
        return true;
    }
    let Some(request) = local::request(text) else { return false };
    let Command::Read(order) = request.command else { return false };
    let starts = matches!(order, Reading::Start(_) | Reading::Arrow);
    if !reading && !starts {
        // Without a page being read, "pausa" and "continue" are for the task.
        match order {
            Reading::Pause if busy => agent::HOLD.store(true, Ordering::Relaxed),
            Reading::Resume if busy => agent::HOLD.store(false, Ordering::Relaxed),
            _ => return false,
        }
        return true;
    }
    let window = match &request.target {
        None => None,
        // The worker finds it, and asks if there is a doubt.
        Some(_) if !busy => return false,
        Some(name) => match places::find_window(name, &desk::windows(), &desk::profiles()).first() {
            Found::One(window) => Some(window),
            _ => {
                say(&format!("Não achei \"{name}\"."));
                return true;
            }
        },
    };
    if starts {
        hide_lesson();
    }
    with(|state| state.reader.send(Order { reading: order, window }));
    true
}

fn submit(text: String, heard: bool, asked: Instant) {
    if is_busy() {
        return;
    }
    hide_lesson();
    let instructions = text_of(RULES).chars().take(1_500).collect();
    with(|state| {
        state.last = text.clone();
        state.title = Some(local::title(&text));
        state.tour = None;
        let kind = KINDS[state.plan];
        state.leaves = state.leaves.map(|_| Instant::now() + Duration::from_secs(1));
        state.busy = state
            .errands
            .send(Errand { text, heard, started: STOP.now(), kind, off: state.off.clone(), careful: state.careful, alone: state.alone, instructions, data: state.kept.data.clone(), asked })
            .is_ok();
        let _ = state.voice.send(String::new());
        state.answer_until = Some(Instant::now());
    });
    let title = with(|state| state.title.clone()).flatten().unwrap_or_default();
    set_mode(Mode::Working, &title);
}

fn send_from(id: i32) {
    let (Some(input), text) = (item(id), text_of(id)) else { return };
    let Some((busy, downloading)) = with(|state| (state.busy, state.words.starts_with("Baixando"))) else { return };
    if text.is_empty() || (busy && downloading) {
        return;
    }
    // SAFETY: our own control.
    let _ = unsafe { SetWindowTextW(input, w!("")) };
    if id == ENTRY {
        close_entry();
    }
    log(&format!("Você: {text}"));
    let text = with(|state| {
        state.by_phone = false;
        state.kept.meant(&text)
    })
    .unwrap_or(text);
    if local::parse(&text) == Some(Command::Stop) && with(|state| state.teaching) == Some(false) {
        return stop();
    }
    if route(&text) {
        return;
    }
    // While a task runs, a new request changes it.
    if busy { add_news(text) } else { submit(text, false, Instant::now()) }
}

fn add_news(text: String) {
    if local::parse(&text) == Some(Command::Stop) {
        return stop();
    }
    with(|state| {
        if let Ok(mut news) = state.news.lock() {
            news.push(text);
        }
    });
}

fn talk() {
    // While a card waits, the shortcut takes the keyboard to it.
    if let Some(card) = with(|state| state.card.as_ref().map(|card| card.window)).flatten() {
        // SAFETY: our own window.
        unsafe {
            let _ = SetForegroundWindow(card);
            let _ = SetFocus(Some(card));
        }
        return card_key(VK_TAB.0);
    }
    let on = with(|state| state.mic.is_some()) == Some(true);
    set_mic(!on);
}

/// Opens or closes the microphone, and remembers the choice.
fn set_mic(on: bool) {
    let Some((panel, folder)) = with(|state| {
        if let Some(mic) = state.mic.take() {
            mic.store(false, Ordering::Relaxed);
        }
        state.want_mic = on;
        state.caption = None;
        (state.panel, state.folder.clone())
    }) else {
        return;
    };
    // SAFETY: asks our own window.
    let owner = Some(panel).filter(|panel| unsafe { IsWindowVisible(*panel) }.as_bool());
    if on && !start_mic(owner, &folder) {
        with(|state| state.want_mic = false);
    }
    save();
    with(|state| {
        if state.mode == Mode::Idle {
            state.words = if state.mic.is_some() { "Ligando o microfone" } else { "Fale ou escreva" }.into();
        }
    });
    redraw_bar();
}

/// `false` when it will not open.
/// Once: the voice that needs no service and has no limit.
fn offer_voice() {
    let Some((folder, by_call)) = with(|state| (state.folder.clone(), state.by_call)) else { return };
    let (program, models) = voice_files(&folder);
    if by_call || !program.is_file() || voice::has(&models, &voice::FRESH) || setting(&folder, "voz_nova").is_some() {
        return;
    }
    let text = format!(
        "Há uma voz nova, que reconhece os comandos na hora e não tem limite por dia.\n\n\
        • Ela roda neste computador. Só a frase que ela não reconhecer como comando vai para o Groq ou o Gemini, se estiverem ligados.\n\
        • Entende português e inglês.\n\
        • Baixa uma vez {} MB, do site huggingface.co, e usa cerca de 1 GB de memória com o microfone ligado.\n\n\
        Baixar agora? Você pode continuar usando enquanto baixa.",
        voice::FRESH.size / 1_000_000
    );
    let yes = message(None, &text, MB_YESNO | MB_ICONQUESTION) == IDYES;
    if !yes {
        let file = folder.join("preferencias.txt");
        let before = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = std::fs::write(
            file,
            format!(
                "{before}
voz_nova=1
"
            ),
        );
    }
    let Some(tell) = with(|state| state.tell.clone()).filter(|_| yes) else { return };
    std::thread::spawn(move || {
        let mut last = 0;
        let progress = |percent: u32| {
            if percent >= last + 5 {
                last = percent;
                let _ = tell.send(ToWindow::Status(format!("Baixando a voz nova, {percent}%")));
            }
        };
        let result = voice::download(&models, progress, &|| false);
        let _ = tell.send(match result {
            Ok(()) => ToWindow::VoiceReady,
            Err(error) => ToWindow::Say(format!("A voz nova não baixou: {error}. Na próxima vez que abrir, pergunto de novo e continuo de onde parou.")),
        });
    });
}

/// The keys changed, and with them who understands the voice.
fn hear_again() {
    if with(|state| state.mic.is_some() && !state.by_call) == Some(true) {
        set_mic(true);
    }
}

fn start_mic(owner: Option<HWND>, folder: &Path) -> bool {
    let by_call = with(|state| state.by_call && state.call_works) == Some(true);
    let (program, models) = voice_files(folder);
    let cloud = with(|state| {
        let names =
            [state.kept.wake.clone(), state.kept.name.clone()].into_iter().chain(state.kept.words.iter().cloned()).chain(state.kept.aliases.iter().map(|(name, _)| name.clone())).collect::<Vec<_>>();
        if let Ok(mut preferred) = voice::PREFERRED.lock() {
            *preferred = names.clone();
        }
        assistente::cloud::Cloud::new(folder, &state.off, &names)
    })
    .flatten()
    .filter(|_| !by_call);
    let here = !by_call && cloud.is_none();
    if here && !program.is_file() {
        say("O reconhecimento de voz não foi instalado. Instale o programa de novo.");
        return false;
    }
    let notice = if by_call {
        "aviso_voz_chatgpt"
    } else if here {
        "aviso_microfone"
    } else {
        "aviso_voz_gratis"
    };
    if setting(folder, notice).as_deref() != Some("1") {
        let sound = if by_call {
            "• Para entender melhor, o som do microfone vai para a OpenAI, pelo Codex, com o login do seu plano do ChatGPT, e gasta o limite de voz dele. Para o som ficar neste computador, desligue \"Voz pelo ChatGPT\" nos Ajustes."
        } else if !here {
            "• Para entender melhor sem gastar o seu plano, o som de cada frase vai para o Groq grátis e, se o limite dele acabar, para o Gemini grátis (Google), que pode guardar o que recebe. Para o som ficar neste computador, pause os dois em IAs e chaves."
        } else {
            "• O som é entendido neste computador e não é gravado."
        };
        let text = format!(
            "O microfone vai ficar ligado enquanto o botão da barra estiver laranja.\n\n\
            {sound}\n\
            • O texto do que ele entender vai para o Claude ou o ChatGPT, inclusive conversa de quem estiver por perto e som de vídeo. Isso também gasta o limite do seu plano.\n\
            • Para desligar, clique no botão laranja da barra ou use Ctrl+Alt+V.\n\n\
            Quer deixar o microfone ligado?"
        );
        if message(owner, &text, MB_YESNO | MB_ICONQUESTION) != IDYES {
            return false;
        }
        let file = folder.join("preferencias.txt");
        let before = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = std::fs::write(file, format!("{before}\n{notice}=1\n"));
    }
    if here && !voice::has(&models, &voice::FRESH) && !voice::older(&models) {
        return download(owner, models);
    }
    let on = Arc::new(AtomicBool::new(true));
    let Some(tell) = with(|state| {
        state.mic = Some(on.clone());
        state.tell.clone()
    }) else {
        return false;
    };
    let mine = on.clone();
    let tell = move |event| {
        // What a closed microphone still had to say does not count.
        if mine.load(Ordering::Relaxed) {
            let _ = tell.send(ToWindow::Hear(event));
        }
    };
    if by_call {
        voice::open_call(folder.to_path_buf(), on, tell);
    } else {
        voice::open_microphone(program, models, cloud, on, tell);
    }
    true
}

fn download(owner: Option<HWND>, models: PathBuf) -> bool {
    if is_busy() {
        return false;
    }
    let size = voice::missing(&models).iter().map(|model| model.size).sum::<u64>() / 1_000_000;
    let text = format!("Para entender sua voz neste computador, preciso baixar uma vez o modelo de voz ({size} MB), do site huggingface.co.\n\nBaixar agora?");
    if message(owner, &text, MB_YESNO | MB_ICONQUESTION) != IDYES {
        return false;
    }
    let started = STOP.now();
    let Some(tell) = with(|state| {
        state.busy = true;
        state.tell.clone()
    }) else {
        return false;
    };
    set_mode(Mode::Working, "Baixando o modelo de voz");
    std::thread::spawn(move || {
        let progress = |percent| {
            let _ = tell.send(ToWindow::Status(format!("Baixando o modelo de voz, {percent}%")));
        };
        let result = voice::download(&models, progress, &|| STOP.now() != started);
        let _ = tell.send(ToWindow::Busy(false));
        let _ = tell.send(match result {
            Ok(()) => ToWindow::VoiceReady,
            Err(error) => ToWindow::Say(format!("Não deu certo: {error}.")),
        });
    });
    true
}

/// "Não" closes the card. Nothing said allows: that takes a hand.
fn refuses(text: &str) -> bool {
    matches!(normalize(text).as_str(), "nao" | "nao pode" | "nao quero" | "nao faca" | "nao faz" | "nao permito" | "nega" | "negar") || local::parse(text) == Some(Command::Stop)
}

fn hear(event: Hear) {
    let Some((busy, card, reading, teaching)) = with(|state| (state.busy, state.card.is_some(), !state.reading.is_empty(), state.teaching)) else { return };
    let active = busy || reading;
    let Some(event) = understood(event, card || teaching) else { return };
    // The rest of a sentence that stopped in the middle.
    let event = match event {
        Hear::Words(text, paused) => {
            let text = continued(&text, false, reading);
            Hear::Words(text, paused)
        }
        Hear::Sentence(text) => Hear::Sentence(continued(&text, true, reading)),
        other => other,
    };
    let stops = |text: &str| local::parse(text) == Some(Command::Stop);
    let caption = |text: &str, time: u64| {
        with(|state| state.caption = Some((text.into(), Instant::now() + Duration::from_millis(time))));
    };
    if matches!(&event, Hear::Words(text, _) if local::worth(text)) {
        voice::pending(true);
    }
    // Only after the sentence was given to the task, so that it does not act before.
    let _over = (!matches!(event, Hear::Words(..) | Hear::Open | Hear::Snap)).then_some(Over);
    match event {
        Hear::Open => {
            with(|state| {
                if state.mode == Mode::Idle {
                    state.words = idle_words(state);
                }
            });
        }
        Hear::Words(text, true) if card && refuses(&text) => {
            with(|state| state.obeyed = true);
            close_card(Answer::No);
        }
        // "Permitir" may still become "permitir sempre".
        Hear::Words(text, true) if card && local::permits(&text) == Some(true) => {
            with(|state| state.early = Some(normalize(&text)));
            permit(true);
        }
        Hear::Words(text, true) if active && !teaching && stops(&text) => {
            with(|state| state.obeyed = true);
            log(&format!("Você (voz): {text}"));
            stop();
        }
        Hear::Words(text, paused) => {
            caption(&text, 4_000);
            if card || teaching {
                return;
            }
            // "Abra o Chrome e pesquise...": the first part begins when the second one does.
            for part in with(|state| state.begun.begin(&text)).unwrap_or_default() {
                log(&format!("Você (voz): {part}"));
                begin(&part, is_working());
            }
            let Some(text) = with(|state| state.begun.rest(&text)).flatten() else { return };
            let busy = is_working();
            // What can be undone begins before the end of the sentence.
            let request = local::request(&text).filter(local::early).filter(|_| local::waits(&text).is_none());
            let hold = matches!(request.as_ref().map(|r| &r.command), Some(Command::Read(Reading::Pause))) && active;
            let new = with(|state| state.early.as_deref() != Some(normalize(&text).as_str())) == Some(true);
            // A whole sentence goes to the model at once; it does not act before the person
            // is silent, and what is said later joins it.
            let whole = !busy
                && paused
                && text.ends_with(['.', '!', '?'])
                && local::request(&text).is_none()
                && local::orders(&text)
                && !local::unfinished(&text)
                && !local::for_another(&text)
                && normalize(&text).split(' ').count() >= 4;
            if new && (request.is_some() || whole) && (paused || hold) && !stops(&text) {
                with(|state| state.early = Some(normalize(&text)));
                log(&format!("Você (voz): {text}"));
                begin(&text, busy);
            }
        }
        Hear::Sentence(text) => {
            caption(&text, 1_500);
            let early = with(|state| state.early.take()).flatten();
            if local::moving(&text) {
                with(|state| state.moved = Some((text.clone(), Instant::now())));
            }
            let Some(text) = with(|state| std::mem::take(&mut state.begun).rest(&text)).flatten() else { return };
            let busy = is_working();
            if early.as_deref() == Some(normalize(&text).as_str()) {
                return;
            }
            // Unless the person went on: "para" may become "para a Marina".
            if with(|state| std::mem::take(&mut state.obeyed)) == Some(true) && (refuses(&text) || stops(&text)) {
                return;
            }
            if card && refuses(&text) {
                return close_card(Answer::No);
            }
            if let Some(always) = local::permits(&text).filter(|_| card) {
                return permit(always);
            }
            if local::revokes(&text) {
                return allow_all(false);
            }
            let known = teaching
                || with(|state| state.book.lock().is_ok_and(|book| book.find(&text).is_some())) == Some(true)
                || with(|state| state.asking) == Some(true)
                || with(|state| state.kept.meant(&text) != text) == Some(true);
            if local::for_another(&text) {
                return;
            }
            if let Some(time) = local::waits(&text).filter(|_| !known && !card) {
                with(|state| state.half = Some((text, Instant::now() + Duration::from_millis(time))));
                return;
            }
            if (!known && !local::worth(&text)) || (stops(&text) && !active) {
                return;
            }
            log(&if busy { format!("Você (voz), junto: {text}") } else { format!("Você (voz): {text}") });
            begin(&text, busy);
        }
        Hear::Snap => {
            let ready = with(|state| state.snap && state.drafted && !state.busy && state.card.is_none()) == Some(true);
            if ready && !hands::noisy() {
                log("Você: (estalo)");
                submit("envie".into(), true, Instant::now());
            }
        }
        Hear::Nothing => {
            with(|state| {
                state.caption = None;
                state.begun = local::Speech::default();
            });
        }
        Hear::NoCall(error) => {
            with(|state| state.call_works = false);
            let other = with(|state| cloud_voice(&state.folder, &state.off)) == Some(true);
            let other = if other { "Passei para a voz grátis" } else { "Por enquanto uso a voz deste computador, que entende pior" };
            say(&format!("A voz do ChatGPT não abriu: {error}. {other}. Para tentar de novo, desligue e ligue \"Voz pelo ChatGPT\" nos Ajustes."));
            set_mic(true);
        }
        Hear::Failed(error) => {
            with(|state| {
                if let Some(mic) = state.mic.take() {
                    mic.store(false, Ordering::Relaxed);
                }
                if state.mode == Mode::Idle {
                    state.words = "Fale ou escreva".into();
                }
            });
            // The computer slept, or the device changed: it opens again by itself.
            let again = error.contains("parou")
                && with(|state| {
                    let tries = if state.mic_tries.1.elapsed() > Duration::from_secs(120) { 0 } else { state.mic_tries.0 };
                    state.mic_tries = (tries + 1, Instant::now());
                    state.mic_back = (tries < 4).then(|| Instant::now() + Duration::from_secs(2 + 3 * u64::from(tries)));
                    state.mic_back.is_some()
                }) == Some(true);
            if again {
                return set_status("O microfone parou. Ligando de novo…");
            }
            say(&format!("Desliguei o microfone: {error}."));
        }
    }
}

struct Over;
impl Drop for Over {
    fn drop(&mut self) {
        voice::pending(with(|state| state.half.is_some()) == Some(true));
    }
}

/// What was said, with the half that was waiting for it.
fn continued(text: &str, ended: bool, reading: bool) -> String {
    with(|state| {
        let stop = local::parse(text) == Some(Command::Stop);
        let moved = state.moved.as_ref().filter(|(_, since)| since.elapsed() < Duration::from_millis(3_000) && !reading).map(|(verb, _)| verb.clone());
        let half = match &state.half {
            Some((half, _)) if stop && !local::moving(half) => {
                state.half = None;
                return text.to_string();
            }
            Some((half, _)) => half.clone(),
            // "Desça... para a parte de texto": not an order to stop.
            None if normalize(text) == "para" && moved.is_some() => moved.unwrap_or_default(),
            None => return text.to_string(),
        };
        if ended {
            state.half = None;
        } else if let Some((_, until)) = &mut state.half {
            *until = Instant::now() + Duration::from_millis(2_600);
        }
        local::join(&half, text)
    })
    .unwrap_or_else(|| text.to_string())
}

/// The other half did not come: what there is goes as it is.
fn give_up_waiting() {
    let Some(text) = with(|state| state.half.take_if(|(_, until)| Instant::now() >= *until)).flatten().map(|(text, _)| text) else { return };
    voice::pending(false);
    let busy = is_working();
    let clean = normalize(&text);
    if clean.ends_with(" para") && local::moving(clean.trim_end_matches(" para")) {
        if busy {
            stop();
        }
        return;
    }
    if local::worth(&text) {
        log(&if busy { format!("Você (voz), junto: {text}") } else { format!("Você (voz): {text}") });
        begin(&text, busy);
    }
}

/// A request of the voice, from the moment the voice ended.
const GO_ON: &str = "Continue, de onde parou, este pedido: ";

fn begin(text: &str, busy: bool) {
    let long = with(|state| {
        state.by_phone = false;
        state.kept.meant(text)
    })
    .unwrap_or_else(|| text.into());
    let text = long.as_str();
    if local::parse(text) == Some(Command::Stop) && with(|state| state.teaching) == Some(false) {
        return stop();
    }
    if route(text) {
        return;
    }
    // Nothing is being read: it is the last request that goes on.
    let last = with(|state| state.last.clone()).unwrap_or_default();
    let again = !busy && !last.is_empty() && matches!(local::request(text).map(|request| request.command), Some(Command::Read(Reading::Resume)));
    let whole = format!("{GO_ON}{}", last.trim_start_matches(GO_ON));
    let text = if again { whole.as_str() } else { text };
    if busy { add_news(text.into()) } else { submit(text.into(), true, voice::ended()) }
}

fn say(text: &str) {
    log(&format!("Assistente: {text}"));
    if let Some((line, folder)) = with(|s| s.by_phone.then(|| Some((s.phone.as_ref()?.0.clone(), s.folder.clone()))).flatten()).flatten() {
        let text = text.to_string();
        std::thread::spawn(move || phone::send(&line, &folder, &text));
    }
    let Some((window, scale, bar, speak)) = with(|s| (s.answer, s.scale, bar_place(s), s.speak)) else { return };
    if speak {
        let _ = with(|state| state.voice.send(text.into()));
    }
    // What was done is seen on the screen already.
    if matches!(text, "Pronto." | "Parado." | "Fechei." | "Fechei a aba.") {
        return;
    }
    // The conversation is already in front of the person.
    // SAFETY: only reads which window is in front.
    if with(|s| s.tab == 0 && unsafe { GetForegroundWindow() } == s.panel) == Some(true) {
        return;
    }
    let short: String = text.chars().take(420).collect();
    let Some(drawing) = look::answer(&short, 0, scale) else { return };
    let (w, h) = ((drawing.width * scale) as i32, (drawing.height * scale) as i32);
    let edge = (EDGE * scale) as i32;
    // A question in the middle of the work is beside what it is about.
    let near = with(|s| s.at.filter(|_| s.busy && short.ends_with('?') && !s.on_line).map(|at| (at.0 as i32, at.1 as i32))).flatten();
    let work = work_area(Some(near.unwrap_or(bar)));
    let below = (with(|s| s.tall).unwrap_or(look::TALL) + 10.0) * scale;
    let under = bar.1 + below as i32 - edge;
    let corner = match near {
        Some((x, y)) => ((x + (34.0 * scale) as i32 - edge).min(work.right - w + edge), (y + (34.0 * scale) as i32 - edge).min(work.bottom - h + edge)),
        None => (bar.0 - w / 2, if under + h - edge > work.bottom { bar.1 - (8.0 * scale) as i32 - h + edge } else { under }),
    };
    drawing.canvas.present(window, corner.0, corner.1);
    raise(window);
    with(|state| {
        state.answer_until = Some(Instant::now() + Duration::from_millis(5_000 + 75 * short.chars().count() as u64));
        state.writing = Some((short, corner, Instant::now(), 0));
    });
}

/// The answer appears as someone writes it.
fn write_answer() {
    let Some((window, text, corner, shown, scale)) = with(|state| {
        let (text, corner, since, shown) = state.writing.as_mut()?;
        let all = text.chars().count();
        let now = if state.calm { all } else { (since.elapsed().as_millis() as usize * 95 / 1_000 + 1).min(all) };
        if now == *shown {
            return None;
        }
        *shown = now;
        let work = (state.answer, text.clone(), *corner, now, state.scale);
        if now == all {
            state.writing = None;
        }
        Some(work)
    })
    .flatten() else {
        return;
    };
    if let Some(drawing) = look::answer(&text, shown, scale) {
        drawing.canvas.present(window, corner.0, corner.1);
    }
}

// ---- Notes -------------------------------------------------------------------

fn change_notes(change: impl FnOnce(&mut Vec<(Option<Rect>, String, bool)>)) {
    let Some((window, notes, scale, home)) = with(|state| {
        change(&mut state.notes);
        let more = state.notes.len().saturating_sub(24);
        state.notes.drain(..more);
        state.notes_until = Some(Instant::now() + Duration::from_secs(600));
        (state.board, state.notes.clone(), state.scale, state.home)
    }) else {
        return;
    };
    if notes.is_empty() {
        // SAFETY: our own window.
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
        return;
    }
    let at = notes.iter().rev().find_map(|(place, ..)| place.as_ref()).map(hands::center).unwrap_or(home);
    let work = work_area(Some(at));
    let unit = |value: i32| value as f32 / scale;
    let screen = area(unit(work.left), unit(work.top), unit(work.right - work.left), unit(work.bottom - work.top));
    let notes: Vec<look::Note> =
        notes.into_iter().map(|(place, text, done)| look::Note { place: place.map(|r| area(unit(r.x), unit(r.y), r.width as f32 / scale, r.height as f32 / scale)), text, done }).collect();
    if let Some(drawing) = look::board(screen, &notes, scale) {
        drawing.canvas.present(window, work.left, work.top);
        raise(window);
        // The island stays above.
        if let Some((shade, bar)) = with(|state| (state.shade, state.bar)).filter(|_| with(|state| state.hidden.is_none()) == Some(true)) {
            raise(shade);
            raise(bar);
        }
    }
}

fn check_note(text: &str) {
    let wanted = normalize(text);
    change_notes(|notes| {
        if let Some(note) = notes.iter_mut().find(|(_, text, done)| !done && (normalize(text).contains(&wanted) || wanted.contains(&normalize(text)))) {
            note.2 = true;
        }
    });
}

// ---- Tour --------------------------------------------------------------------

const TOUR: [&str; 7] = [
    "Oi! Eu fico aqui em cima. Com o microfone ligado, é só falar normalmente.",
    "Começo antes de você terminar: \"abra o UOL e pesquise notícias do dia\".",
    "Mude de ideia no meio: \"não, são só 7 dias\". Eu corrijo na hora.",
    "Embaixo do meu ícone aparece o que estou fazendo. O quadradinho para tudo, e Esc duas vezes também.",
    "Pergunte \"onde clico para filtrar?\" e eu marco na tela. \"Limpe a tela\" apaga as marcas.",
    "Escreva uma mensagem comigo e diga \"envie\". Ou combine: \"toda vez que eu estalar os dedos, envie\".",
    "Pagamento sempre espera o seu clique. É isso: o que vamos fazer?",
];

fn move_tour() {
    let next = with(|state| {
        let (step, time) = state.tour?;
        if Instant::now() < time {
            return None;
        }
        let text = TOUR.get(step);
        state.tour = text.map(|text| (step + 1, Instant::now() + Duration::from_millis(3_200 + 45 * text.chars().count() as u64)));
        text
    })
    .flatten();
    if let Some(text) = next {
        say(text);
    }
}

// ---- Bar ---------------------------------------------------------------------

/// Middle and top of the bar. It leaves its place while it covers a target.
fn bar_place(state: &State) -> (i32, i32) {
    if !state.away {
        return state.home;
    }
    let work = work_area(Some(state.home));
    let high = state.home.1 < (work.top + work.bottom) / 2;
    (state.home.0, if high { work.bottom - (52.0 * state.scale) as i32 } else { work.top + (16.0 * state.scale) as i32 })
}

fn draw_bar() {
    let Some((bar, mode, words, live, phase, theme, scale, place, changed, touch)) = with(|s| {
        if s.caption.as_ref().is_some_and(|(_, until)| Instant::now() > *until) {
            s.caption = None;
        }
        let moves = s.mode == Mode::Working && !s.calm;
        let phase = if moves { s.born.elapsed().as_secs_f32() } else { 0.0 };
        // What is being said replaces the status for a moment.
        let live = look::Voice { on: s.mic.is_some(), level: if s.mic.is_some() && !s.calm { s.level } else { 0.0 }, words: s.caption.is_some() };
        let words = s.caption.as_ref().map_or(&s.words, |(text, _)| text).clone();
        let beat = if moves { (phase * 30.0) as u32 } else { (live.level * 24.0) as u32 * 2 + u32::from(s.away) };
        let now = (s.mode, words.clone(), beat, live.on, s.touch);
        let changed = s.drawn.as_ref() != Some(&now);
        let named = !live.words && s.drawn.as_ref().is_none_or(|before| before.1 != words);
        s.drawn = Some(now);
        (s.bar, s.mode, words, live, phase, s.theme, s.scale, bar_place(s), (changed, named), s.touch)
    }) else {
        return;
    };
    if !changed.0 {
        return;
    }
    let small = !touch.over && !touch.typing && !matches!(mode, Mode::Showing | Mode::Ended) && (live.on || mode != Mode::Idle);
    let drawing = if small { look::compact(mode, &words, live, phase, theme, scale) } else { look::bar(mode, &words, live, touch, phase, theme, scale) };
    let Some(drawing) = drawing else { return };
    with(|state| state.tall = if small { look::COMPACT } else { look::TALL });
    let edge = (EDGE * scale) as i32;
    drawing.canvas.present(bar, place.0 - (drawing.width * scale) as i32 / 2, place.1 - edge);
    let corner = (place.0 - (drawing.width * scale) as i32 / 2, place.1 - edge, (drawing.width * scale) as i32);
    if let Some(shade) = with(|state| (state.shaded.replace(corner) != Some(corner)).then_some(state.shade)).flatten() {
        if let Some(canvas) = look::shade(&drawing, scale) {
            canvas.present(shade, corner.0, corner.1);
        }
    }
    if touch.typing {
        lay_entry(corner.0, corner.1, &drawing.parts, scale);
    }
    with(|state| state.parts = drawing.parts);
    if changed.1 {
        // What a screen reader says about the bar.
        // SAFETY: our own window.
        let _ = unsafe { SetWindowTextW(bar, &HSTRING::from(format!("Assistente OSSK: {words}"))) };
    }
}

fn redraw_bar() {
    with(|state| state.drawn = None);
    draw_bar();
}

fn part_at(parts: &[(Part, draw::Area)], l: LPARAM, scale: f32) -> Option<Part> {
    let (x, y) = ((l.0 & 0xFFFF) as i16 as f32 / scale, ((l.0 >> 16) & 0xFFFF) as i16 as f32 / scale);
    parts.iter().find(|(_, place)| place.has(x, y)).map(|(part, _)| *part)
}

fn press_bar(window: HWND, l: LPARAM) {
    let Some(part) = with(|state| part_at(&state.parts, l, state.scale)) else { return };
    // SAFETY: moves our own window with the mouse of the person.
    unsafe {
        let mut at = POINT::default();
        let _ = GetCursorPos(&raw mut at);
        if windows::Win32::UI::Input::KeyboardAndMouse::DragDetect(window, at).as_bool() {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            SendMessageW(window, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0)));
            let mut r = RECT::default();
            let _ = GetWindowRect(window, &raw mut r);
            with(|state| {
                state.home = ((r.left + r.right) / 2, r.top + (EDGE * state.scale) as i32);
                state.away = false;
            });
            redraw_bar();
            return save();
        }
    }
    match part {
        Some(Part::Talk) => talk(),
        Some(Part::Close) => hide_bar(),
        Some(Part::Stop) => stop(),
        Some(Part::More) => open_panel(if with(|state| state.tab) == Some(2) { 2 } else { 0 }),
        Some(Part::DoIt) => {
            let last = with(|state| state.last.clone()).unwrap_or_default();
            log("Você: faz para mim");
            submit(format!("Agora faça você, sem só mostrar: {last}"), false, Instant::now());
        }
        Some(Part::Words) if with(|state| state.mode != Mode::Waiting) == Some(true) => open_entry(),
        _ => {}
    }
}

/// The person writes inside the island itself.
fn open_entry() {
    let Some(entry) = with(|state| {
        state.touch.typing = true;
        state.answer_until = Some(Instant::now());
        state.entry
    }) else {
        return;
    };
    redraw_bar();
    raise(entry);
    // SAFETY: our own window, after a click of the person on the island.
    unsafe {
        let _ = SetForegroundWindow(entry);
        if let Some(text) = item(ENTRY) {
            let _ = SetFocus(Some(text));
        }
    }
}

fn lay_entry(x: i32, y: i32, parts: &[(Part, draw::Area)], scale: f32) {
    let (Some(entry), Some((_, words))) = (with(|state| state.entry), parts.iter().find(|(part, _)| *part == Part::Words)) else { return };
    let px = |value: f32| (value * scale).round() as i32;
    // SAFETY: moves our own window.
    let _ = unsafe { SetWindowPos(entry, None, x + px(words.x), y + px(words.y + 7.0), px(words.w), px(22.0), SWP_NOACTIVATE | SWP_NOZORDER) };
}

/// The program where the person was gets the keyboard back.
fn close_entry() {
    let Some((entry, bar, shown)) = with(|state| {
        state.touch.typing = false;
        (state.entry, state.bar, state.hidden.is_none())
    }) else {
        return;
    };
    // SAFETY: our own window, and only the front goes back to the other one.
    unsafe {
        if !IsWindowVisible(entry).as_bool() {
            return;
        }
        let before = HWND(FRONT.load(Ordering::Relaxed) as *mut c_void);
        if GetForegroundWindow() == entry && IsWindow(Some(before)).as_bool() {
            let _ = SetForegroundWindow(before);
        }
        let _ = ShowWindow(entry, SW_HIDE);
    }
    if shown {
        raise(bar);
    }
}

/// The X: stops what is running, closes the microphone and leaves the screen.
fn hide_bar() {
    let Some((bar, shade, mic, busy)) = with(|state| {
        let mic = state.hidden.unwrap_or(state.mic.is_some());
        state.hidden = Some(mic);
        state.touch = look::Touch::default();
        (state.bar, state.shade, mic, state.mode != Mode::Idle || state.busy)
    }) else {
        return;
    };
    close_entry();
    change_notes(Vec::clear);
    if busy {
        stop();
    }
    if mic {
        set_mic(false);
    }
    // SAFETY: our own windows.
    unsafe {
        let _ = ShowWindow(bar, SW_HIDE);
        let _ = ShowWindow(shade, SW_HIDE);
    }
    say("Fechei, com o microfone desligado. Para voltar: Ctrl+Alt+V ou o ícone do assistente.");
}

/// `false` when the island was already on the screen.
fn show_bar(talk: bool) -> bool {
    let Some((mic, bar, shade)) = with(|state| state.hidden.take().map(|mic| (mic, state.bar, state.shade))).flatten() else { return false };
    redraw_bar();
    // SAFETY: our own window.
    let _ = unsafe { ShowWindow(shade, SW_SHOWNOACTIVATE) };
    raise(bar);
    if mic || talk {
        set_mic(true);
    }
    true
}

/// The X and the three dots only show with the mouse on the island.
fn feel_mouse() {
    with(|state| {
        let mut at = POINT::default();
        // SAFETY: only reads where the mouse is.
        let known = unsafe { GetCursorPos(&raw mut at) }.is_ok();
        let (near, tall) = (((EDGE - 12.0) * state.scale) as i32, ((if state.touch.over { look::COMPACT } else { state.tall } + 2.0 * EDGE) * state.scale) as i32);
        state.touch.over = known && state.hidden.is_none() && state.shaded.is_some_and(|(x, y, w)| at.x > x + near && at.x < x + w - near && at.y > y + near && at.y < y + tall - near);
    });
}

// ---- Pointer, card and lesson ------------------------------------------------

/// Beside the target, so its name stays readable.
fn point_at(place: &Rect, stays: Duration) {
    with(|state| {
        let (w, h) = (place.width as f32, place.height as f32);
        let limit = |half: f32, most: f32| half.min(most * state.scale);
        state.goal = (place.x as f32 + w / 2.0 + limit(w / 3.0, 60.0), place.y as f32 + h / 2.0 + limit(h / 5.0, 6.0));
        if state.at.is_none() {
            let bar = bar_place(state);
            state.at = Some((bar.0 as f32, bar.1 as f32 + (state.tall + 10.0) * state.scale));
        }
        state.leaves = Some(Instant::now() + stays);
        state.on_line = false;
    });
}

/// Beside the start of the line, without covering a letter.
fn point_line(line: Option<Rect>) {
    with(|state| match line {
        Some(line) => {
            let goal = (line.x as f32 - 6.0 * state.scale, line.y as f32 + line.height as f32 / 2.0);
            state.at.get_or_insert(goal);
            (state.goal, state.on_line) = (goal, true);
            state.leaves = Some(Instant::now() + Duration::from_secs(600));
        }
        None if state.on_line => state.leaves = Some(Instant::now()),
        None => {}
    });
}

fn move_pointer() {
    let Some((window, at, big, scale)) = with(|state| {
        let (mut x, mut y) = state.at?;
        let step = if state.calm { 1.0 } else { [0.16, 0.26, 0.42][state.speed.min(2)] };
        x += (state.goal.0 - x) * step;
        y += (state.goal.1 - y) * step;
        // The end of the way, so the drawing can rest.
        if (state.goal.0 - x).abs() + (state.goal.1 - y).abs() < 0.5 {
            (x, y) = state.goal;
        }
        state.at = Some((x, y));
        let big = if state.mode == Mode::Working && !state.calm { (state.born.elapsed().as_secs_f32() * 6.0).sin().abs() } else { 0.4 };
        Some((state.pointer, (x, y), big, state.scale))
    })
    .flatten() else {
        return;
    };
    // While it works, the pointer stays where it is.
    let over = with(|state| state.leaves.is_some_and(|time| Instant::now() > time) && state.card.is_none() && (!state.busy || state.on_line)) == Some(true);
    // SAFETY: our own window.
    unsafe {
        if over {
            let _ = ShowWindow(window, SW_HIDE);
            with(|state| (state.at, state.on_line, state.painted) = (None, false, None));
            return;
        }
        let (on_line, same) = with(|state| (state.on_line, state.painted.replace((at, state.on_line)) == Some((at, state.on_line)))).unwrap_or_default();
        let still = same && (on_line || big == 0.4);
        let drawing = if on_line { look::arrow(scale) } else { look::pointer(scale, big) };
        if let Some(drawing) = drawing.filter(|_| !still) {
            drawing.canvas.present(window, (at.0 - POINTER * scale) as i32, (at.1 - POINTER * scale) as i32);
        }
        if !IsWindowVisible(window).as_bool() {
            raise(window);
        }
    }
}

fn open_card(request: Request) {
    let Some(scale) = with(|state| state.scale) else { return };
    if let Some(place) = &request.place {
        step_aside(place);
        point_at(place, CARD_TIME);
    }
    if with(|state| state.by_phone) == Some(true) {
        say(&format!("Preciso da sua permissão no computador: {}.", request.what));
    }
    let text = CardText { what: &request.what, why: &request.why, always: request.always.as_deref(), seconds: CARD_TIME.as_secs(), tab: !request.money, focus: None };
    let Some(drawing) = look::card(&text, scale) else {
        let _ = request.answer.send(Answer::No);
        return;
    };
    let corner = card_corner(&drawing, request.place.as_ref(), scale);
    // SAFETY: a window of this process, created on this thread.
    let window = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
            w!("OsskCartao"),
            &HSTRING::from(format!("O assistente pede permissão: {}", request.what)),
            WS_POPUP,
            corner.0,
            corner.1,
            1,
            1,
            None,
            None,
            None,
            None,
        )
    };
    let Ok(window) = window else {
        let _ = request.answer.send(Answer::No);
        return;
    };
    drawing.canvas.present(window, corner.0, corner.1);
    raise(window);
    hands::CARD.store(!request.money, Ordering::Relaxed);
    with(|state| state.card = Some(Card { window, parts: drawing.parts, shown: Instant::now(), seconds: CARD_TIME.as_secs(), focus: None, corner, request }));
    set_mode(Mode::Waiting, "Esperando você");
}

/// Beside the pointer, inside the monitor and never over the target.
fn card_corner(drawing: &Look, place: Option<&Rect>, scale: f32) -> (i32, i32) {
    let (w, h, edge) = ((drawing.width * scale) as i32, (drawing.height * scale) as i32, (EDGE * scale) as i32);
    let Some(place) = place else {
        let bar = with(|state| bar_place(state)).unwrap_or_default();
        return (bar.0 - w / 2, bar.1 + ((with(|state| state.tall).unwrap_or(look::TALL) + 10.0) * scale) as i32 - edge);
    };
    let goal = with(|state| state.goal).unwrap_or_default();
    let (gx, gy) = (goal.0 as i32, goal.1 as i32);
    let work = work_area(Some((gx, gy)));
    let gap = (28.0 * scale) as i32;
    let fit = |x: i32, y: i32| (x.clamp(work.left - edge + 8, (work.right + edge - 8 - w).max(work.left)), y.clamp(work.top - edge + 8, (work.bottom + edge - 8 - h).max(work.top)));
    let (left, top, right, bottom) = (place.x, place.y, place.x + place.width as i32, place.y + place.height as i32);
    let covers = |(x, y): (i32, i32)| x + edge < right + 4 && x + w - edge > left - 4 && y + edge < bottom + 4 && y + h - edge > top - 4;
    [
        fit(gx + gap - edge, gy + gap - h + edge),
        fit(gx + gap - edge, gy - gap - edge),
        fit(left - gap - w + edge, gy + gap - h + edge),
        fit(left - edge, bottom + gap - edge),
        fit(left - edge, top - gap - h + edge),
    ]
    .into_iter()
    .find(|corner| !covers(*corner))
    .unwrap_or((work.right - w, work.bottom - h))
}

fn redraw_card() {
    let Some((window, drawing, corner)) = with(|state| {
        let card = state.card.as_ref()?;
        let text = CardText { what: &card.request.what, why: &card.request.why, always: card.request.always.as_deref(), seconds: card.seconds, tab: !card.request.money, focus: card.focus };
        Some((card.window, look::card(&text, state.scale)?, card.corner))
    })
    .flatten() else {
        return;
    };
    drawing.canvas.present(window, corner.0, corner.1);
}

/// By voice. The card has to have been seen for a moment, as for a click.
fn permit(always: bool) {
    let Some((shown, kept, money)) = with(|state| state.card.as_ref().map(|card| (card.shown, card.request.always.is_some(), card.request.money))).flatten() else { return };
    if money {
        return say("Pagamento precisa do seu clique no cartão.");
    }
    if shown.elapsed() > Duration::from_millis(700) {
        log(if always { "Você (voz): permitir sempre" } else { "Você (voz): permitir" });
        close_card(if always && kept { Answer::Always } else { Answer::Once });
    }
}

fn close_card(answer: Answer) {
    if let Some(card) = with(|state| state.card.take()).flatten() {
        hands::CARD.store(false, Ordering::Relaxed);
        let _ = card.request.answer.send(answer);
        // SAFETY: our own window.
        let _ = unsafe { DestroyWindow(card.window) };
        with(|state| state.leaves = Some(Instant::now() + Duration::from_millis(1_400)));
        let title = with(|state| state.title.clone()).flatten();
        set_mode(Mode::Working, title.as_deref().unwrap_or("Trabalhando"));
    }
}

/// Only a hand on the mouse or on the keyboard releases. A click made by a
/// program, this one included, does not.
fn physical(part: Part, by_key: bool) -> bool {
    let Some((window, place, shown, scale)) = with(|state| {
        let card = state.card.as_ref()?;
        let place = card.parts.iter().find(|(other, _)| *other == part)?.1;
        Some((card.window, place, card.shown, state.scale))
    })
    .flatten() else {
        return false;
    };
    if shown.elapsed() < Duration::from_millis(700) {
        return false;
    }
    let recent = |age: Duration| age < Duration::from_millis(800) && age < shown.elapsed();
    if by_key {
        return hands::press_age().is_some_and(recent);
    }
    let mut corner = RECT::default();
    // SAFETY: reads the place of our own window.
    let _ = unsafe { GetWindowRect(window, &raw mut corner) };
    hands::last_click().is_some_and(|(age, x, y)| recent(age) && place.has((x - corner.left) as f32 / scale, (y - corner.top) as f32 / scale))
}

fn decide(part: Part, by_key: bool) {
    match part {
        Part::No => close_card(Answer::No),
        Part::Once if physical(part, by_key) => close_card(Answer::Once),
        Part::Always if physical(part, by_key) => close_card(Answer::Always),
        _ => {}
    }
}

fn card_key(key: u16) {
    if key == VK_ESCAPE.0 {
        return decide(Part::No, true);
    }
    if key == VK_RETURN.0 || key == VK_SPACE.0 {
        if let Some(part) = with(|state| state.card.as_ref()?.focus).flatten() {
            decide(part, true);
        }
        return;
    }
    let forward = key == VK_TAB.0 || key == VK_RIGHT.0;
    if forward || key == VK_LEFT.0 {
        with(|state| {
            let card = state.card.as_mut()?;
            let count = card.parts.len();
            let now = card.focus.and_then(|focus| card.parts.iter().position(|(part, _)| *part == focus));
            let next = match now {
                None => 0,
                Some(i) if forward => (i + 1) % count,
                Some(i) => (i + count - 1) % count,
            };
            card.focus = card.parts.get(next).map(|(part, _)| *part);
            Some(())
        });
        redraw_card();
    }
}

fn show_lesson(place: &Rect, words: &str) {
    let Some((window, scale)) = with(|state| (state.lesson, state.scale)) else { return };
    step_aside(place);
    let unit = |value: i32| value as f32 / scale;
    let (x, y) = hands::center(place);
    let work = work_area(Some((x, y)));
    let target = area(unit(place.x), unit(place.y), place.width as f32 / scale, place.height as f32 / scale);
    let screen = area(unit(work.left), unit(work.top), unit(work.right - work.left), unit(work.bottom - work.top));
    let Some((drawing, left, top)) = look::lesson(target, screen, words, scale) else { return };
    drawing.canvas.present(window, (left * scale) as i32, (top * scale) as i32);
    raise(window);
    log(&format!("Assistente: {words}"));
    with(|state| {
        state.lesson_until = Some(Instant::now() + Duration::from_secs(25));
        state.answer_until = Some(Instant::now());
        if state.speak {
            let _ = state.voice.send(words.into());
        }
    });
    set_mode(Mode::Showing, "Mostrando o caminho");
}

fn hide_lesson() {
    if let Some(window) = with(|state| state.lesson_until.take().map(|_| state.lesson)).flatten() {
        // SAFETY: our own window.
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
    }
}

/// Shows one of our windows above the others, without taking the keyboard.
fn raise(window: HWND) {
    // SAFETY: our own window.
    let _ = unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
}

/// What covers the target goes to another place.
fn step_aside(place: &Rect) {
    let Some((panel, bar)) = with(|state| (state.panel, state.bar)) else { return };
    let (x, y) = hands::center(place);
    let covers = |window: HWND, less: i32| {
        let mut r = RECT::default();
        // SAFETY: reads the place of our own window.
        unsafe { IsWindowVisible(window).as_bool() && GetWindowRect(window, &raw mut r).is_ok() && x > r.left + less - 8 && x < r.right - less + 8 && y > r.top + less - 8 && y < r.bottom - less + 8 }
            .then_some(r)
    };
    let edge = with(|state| (EDGE * state.scale) as i32).unwrap_or(0);
    if covers(bar, edge).is_some() {
        with(|state| state.away = !state.away);
        redraw_bar();
    }
    if let Some(r) = covers(panel, 0) {
        let work = work_area(Some((x, y)));
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        let left = if x > (work.left + work.right) / 2 { work.left + 16 } else { work.right - width - 16 };
        let top = if y > (work.top + work.bottom) / 2 { work.top + 16 } else { work.bottom - height - 16 };
        // SAFETY: moves our own window.
        let _ = unsafe { SetWindowPos(panel, None, left, top, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER) };
    }
}

// ---- Events ------------------------------------------------------------------

fn idle_words(state: &State) -> String {
    if !state.reading.is_empty() {
        return state.reading.clone();
    }
    if state.mic.is_some() && state.snap && state.drafted {
        return "Aguardando estalo para enviar".into();
    }
    let named = format!("Diga {}", state.kept.wake);
    let words = match (state.mic.is_some(), state.kept.wake.is_empty()) {
        (true, true) => "Ouvindo",
        (true, false) if state.called.is_some_and(|until| Instant::now() < until) => "Pode falar",
        (true, false) => &named,
        _ => "Fale ou escreva",
    };
    if ALLOW_ALL.load(Ordering::Relaxed) { format!("{words} · tudo liberado") } else { words.into() }
}

fn tick() {
    // SAFETY: only reads which window is in front and who owns it.
    unsafe {
        let front = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(front, Some(&raw mut pid));
        if pid != 0 && pid != std::process::id() && front != GetShellWindow() && GetWindowTextLengthW(front) > 0 {
            FRONT.store(front.0 as isize, Ordering::Relaxed);
        }
    }
    let left = with(|state| {
        let card = state.card.as_mut()?;
        let left = CARD_TIME.saturating_sub(card.shown.elapsed()).as_secs_f32().ceil() as u64;
        let changed = left != card.seconds;
        card.seconds = left;
        Some((left, changed))
    })
    .flatten();
    match left {
        Some((0, _)) => {
            log("O pedido de permissão venceu sem resposta. Não fiz.");
            close_card(Answer::No);
        }
        Some((_, true)) => redraw_card(),
        _ => {}
    }
    if with(|state| state.mic_back.is_some_and(|time| Instant::now() >= time) && state.want_mic && state.mic.is_none()) == Some(true) {
        with(|state| state.mic_back = None);
        set_mic(true);
    }
    static SEEN: AtomicU64 = AtomicU64::new(0);
    let now = STOP.now();
    if SEEN.swap(now, Ordering::Relaxed) != now {
        // A stop that came from Esc or from the mouse.
        after_stop();
    }
    if hands::card_tab() && with(|state| state.card.as_ref().is_some_and(|card| !card.request.money && card.shown.elapsed() > Duration::from_millis(700))) == Some(true) {
        log("Você: Tab, permitir uma vez");
        close_card(Answer::Once);
    }
    give_up_waiting();
    watch_clicks();
    look_at_clock();
    let events: Vec<ToWindow> = with(|state| state.events.try_iter().collect()).unwrap_or_default();
    events.into_iter().for_each(handle);

    let gone = with(|state| {
        let past = |time: &Option<Instant>| time.is_some_and(|time| Instant::now() >= time);
        if past(&state.back_to_idle) && !state.busy {
            let rest = if state.reading.is_empty() { Mode::Idle } else { Mode::Working };
            (state.mode, state.words, state.back_to_idle, state.away) = (rest, idle_words(state), None, false);
        }
        let lesson = past(&state.lesson_until);
        if lesson && state.mode == Mode::Showing {
            (state.mode, state.words, state.away) = (Mode::Idle, idle_words(state), false);
        }
        let target = voice::LEVEL.load(Ordering::Relaxed) as f32 / 100.0;
        state.level += (target - state.level) * 0.4;
        let answer = past(&state.answer_until).then_some(state.answer);
        if answer.is_some() {
            state.answer_until = None;
        }
        (answer, lesson)
    });
    if let Some((answer, lesson)) = gone {
        if let Some(window) = answer {
            // SAFETY: our own window.
            let _ = unsafe { ShowWindow(window, SW_HIDE) };
        }
        if lesson {
            hide_lesson();
        }
    }
    if with(|state| state.notes_until.is_some_and(|time| Instant::now() > time) && !state.busy) == Some(true) {
        change_notes(Vec::clear);
        with(|state| state.notes_until = None);
    }
    see_accounts();
    move_tour();
    write_answer();
    move_pointer();
    feel_mouse();
    draw_bar();
}

fn handle(event: ToWindow) {
    match event {
        ToWindow::Hear(event) => hear(event),
        ToWindow::Reading(reader::Tell::Say(text)) => say(&if text.ends_with(['.', '!', '?']) { text } else { format!("{text}.") }),
        ToWindow::Reading(reader::Tell::Line(line)) => point_line(line),
        ToWindow::Reading(reader::Tell::State(text)) => {
            let Some(busy) = with(|state| {
                state.reading = text.clone();
                state.busy
            }) else {
                return;
            };
            if !busy {
                let words = with(|state| idle_words(state)).unwrap_or_default();
                // Working shows the button that stops.
                set_mode(if text.is_empty() { Mode::Idle } else { Mode::Working }, &words);
            }
        }
        ToWindow::Measured(text) => with(|state| state.measured = Some(text)).unwrap_or_default(),
        ToWindow::VoiceReady => {
            say("Modelo de voz pronto. Pode falar.");
            set_mic(true);
        }
        ToWindow::Hand => {
            set_status("Você está no controle. Continuo quando você parar.");
            set_mode(Mode::Working, "Você está no controle");
        }
        ToWindow::Status(text) => {
            set_status(&text);
            let mode = with(|state| state.mode).unwrap_or(Mode::Working);
            // The drawing on the screen and the card say more than the status.
            if !matches!(mode, Mode::Showing | Mode::Waiting | Mode::Ended) {
                // The island says what it is about; each step is in the panel.
                let title = with(|state| state.title.clone().filter(|_| state.busy)).flatten();
                let step = text.starts_with("Baixando") || text.starts_with("Em pausa");
                set_mode(Mode::Working, title.as_deref().filter(|_| !step).unwrap_or(text.trim_end_matches('…')));
            }
        }
        ToWindow::Say(text) => {
            with(|state| state.asking = text.starts_with("Qual deles?"));
            say(&text);
        }
        ToWindow::Busy(busy) => {
            with(|state| state.busy = busy);
            if !busy {
                let done = with(|state| state.measured.take()).flatten();
                set_status(done.as_deref().unwrap_or(IDLE));
                fill_grants();
                match with(|state| state.mode) {
                    Some(Mode::Showing | Mode::Ended) => {}
                    _ if with(|state| !state.reading.is_empty()) == Some(true) => {
                        let words = with(|state| idle_words(state)).unwrap_or_default();
                        set_mode(Mode::Working, &words);
                    }
                    // The microphone is open: ready at once for the next request.
                    _ if with(|state| state.mic.is_some()) == Some(true) => {
                        let words = with(|state| idle_words(state)).unwrap_or_default();
                        set_mode(Mode::Idle, &words);
                        with(|state| state.away = false);
                    }
                    _ => set_mode(Mode::Ended, "Pronto"),
                }
            }
        }
        ToWindow::Card(request) => {
            close_card(Answer::No);
            open_card(request);
        }
        ToWindow::Mark(place) => point_at(&place, Duration::from_millis(1_600)),
        ToWindow::Show(place, text) => show_lesson(&place, &text),
        ToWindow::Aside(place) => step_aside(&place),
        ToWindow::Note(place, text) => {
            log(&format!("Anotação: {text}"));
            change_notes(|notes| notes.push((place, text, false)));
        }
        ToWindow::Check(text) => check_note(&text),
        ToWindow::Wipe => change_notes(Vec::clear),
        ToWindow::Account(kind, new) => {
            let ready = with(|state| {
                let place = usage::KINDS.iter().position(|other| *other == kind).unwrap_or(0);
                let was = std::mem::replace(&mut state.accounts[place], new.clone());
                new == connect::State::Ready && was != new && state.signing.is_some()
            });
            if ready == Some(true) {
                with(|state| state.signing = None);
                NEW_KEY.store(true, Ordering::Relaxed);
                hear_again();
                say(&format!("{} conectado. Já posso usar.", kind.name()));
            }
            panel::dress_accounts();
        }
        ToWindow::Checked(kind, key, result) => end_key(kind, &key, result),
        ToWindow::Phone(call) => ring(call),
        ToWindow::Watched(name) => {
            if with(|state| state.teaching && state.watching.is_some()) == Some(true) {
                teach_step(&format!("clique em {name}"));
            }
        }
        ToWindow::Rule(text) => {
            keep_rule(&text);
        }
        ToWindow::Title(text) => {
            with(|state| state.title = Some(text.clone()));
            if with(|state| state.mode) == Some(Mode::Working) {
                set_mode(Mode::Working, &text);
            }
        }
        ToWindow::Drafted(yes) => with(|state| state.drafted = yes).unwrap_or_default(),
    }
}

fn command(id: i32, note: u32) {
    match id {
        OPEN => {
            if !show_bar(false) {
                open_panel(0)
            }
        }
        QUIT => quit(),
        CANCEL => {
            if let Some(panel) = with(|state| state.panel) {
                // SAFETY: our own window.
                let _ = unsafe { ShowWindow(panel, SW_HIDE) };
            }
        }
        ROUTINES if note == LBN_SELCHANGE => pick_routine(),
        // Two quick clicks are two clicks.
        _ if note != BN_CLICKED && note != BN_DOUBLECLICKED => {}
        SEND => send_from(INPUT),
        TALK => talk(),
        CALL => {
            let open = with(|state| {
                state.by_call = !state.by_call;
                state.call_works = true;
                state.mic.is_some()
            });
            name_switches();
            repaint(id);
            save();
            if open == Some(true) {
                set_mic(true);
            }
        }
        panel::ENGLISH => {
            assistente::hearing::ENGLISH.fetch_xor(true, Ordering::Relaxed);
            name_switches();
            repaint(id);
            save();
        }
        STOP_BUTTON => stop(),
        ALL => {
            let on = !ALLOW_ALL.load(Ordering::Relaxed);
            // To turn on takes a hand on the mouse or on the keyboard, as a card does.
            let hand = hands::last_click().is_some_and(|(age, _, _)| age < Duration::from_millis(1_000)) || hands::press_age().is_some_and(|age| age < Duration::from_millis(1_000));
            if !on || hand {
                allow_all(on);
            }
        }
        CAREFUL | SPEAK => {
            with(|state| {
                let option = if id == CAREFUL { &mut state.careful } else { &mut state.speak };
                *option = !*option;
                if state.careful {
                    ALLOW_ALL.store(false, Ordering::Relaxed);
                }
            });
            repaint(ALL);
            name_switches();
            repaint(id);
            save();
        }
        ROUTINE_NEW => {
            with(|state| (state.editing, state.teaching) = (None, false));
            show_routine(&Routine::default());
            name_teaching();
        }
        ROUTINE_SAVE => {
            save_routine();
        }
        ROUTINE_REMOVE => remove_routine(),
        ROUTINE_RUN => {
            if save_routine() {
                let name = text_of(ROUTINE_NAME);
                log(&format!("Você: {name}"));
                submit(name, false, Instant::now());
            }
        }
        ROUTINE_TEACH => {
            if with(|state| state.teaching) == Some(true) {
                end_lesson();
            } else {
                begin_lesson("");
            }
        }
        REMOVE => remove_grants(false),
        CLEAR => remove_grants(true),
        _ => {
            if let Some(tab) = TABS.iter().position(|other| *other == id) {
                show_tab(tab);
            } else if panel::press(id) {
            } else if let Some(plan) = PLANS.iter().position(|other| *other == id) {
                with(|state| state.plan = plan);
                PLANS.into_iter().for_each(repaint);
                save();
            } else if let Some(speed) = SPEEDS.iter().position(|other| *other == id) {
                with(|state| state.speed = speed);
                hands::SPEED.store(speed as i32, Ordering::Relaxed);
                SPEEDS.into_iter().for_each(repaint);
                save();
            }
        }
    }
}

// ---- Routines ----------------------------------------------------------------

fn put(id: i32, text: &str) {
    if let Some(control) = item(id) {
        // SAFETY: changes the text of our own control.
        let _ = unsafe { SetWindowTextW(control, &HSTRING::from(text)) };
    }
}

fn fill_routines() {
    let Some((names, editing)) = with(|state| (state.book.lock().map(|book| book.list().iter().map(|r| r.name.clone()).collect::<Vec<_>>()).unwrap_or_default(), state.editing.clone())) else {
        return;
    };
    let Some(list) = item(ROUTINES) else { return };
    // SAFETY: our own control; the texts live during the calls.
    unsafe {
        SendMessageW(list, LB_RESETCONTENT, None, None);
        for name in &names {
            SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(HSTRING::from(name).as_ptr() as isize)));
        }
        if let Some(index) = names.iter().position(|name| Some(name) == editing.as_ref()) {
            SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index)), None);
        }
    }
    name_teaching();
}

fn name_teaching() {
    put(ROUTINE_TEACH, if with(|state| state.teaching) == Some(true) { "Terminar" } else { "Ensinar falando" });
}

fn show_routine(routine: &Routine) {
    put(ROUTINE_NAME, &routine.name);
    put(ROUTINE_ALIASES, &routine.aliases.join(", "));
    put(ROUTINE_STEPS, &routine.steps.join("\r\n"));
}

fn pick_routine() {
    let Some(list) = item(ROUTINES) else { return };
    // SAFETY: asks our own control.
    let index = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
    let routine = usize::try_from(index).ok().and_then(|index| with(|state| state.book.lock().ok()?.list().get(index).cloned()).flatten());
    if let Some(routine) = routine {
        with(|state| (state.editing, state.teaching) = (Some(routine.name.clone()), false));
        show_routine(&routine);
        name_teaching();
    }
}

fn written_routine() -> Routine {
    let lines = |text: String, by: char| text.split(by).map(str::trim).filter(|part| !part.is_empty()).map(String::from).collect::<Vec<_>>();
    Routine { name: text_of(ROUTINE_NAME), aliases: lines(text_of(ROUTINE_ALIASES), ','), steps: lines(text_of(ROUTINE_STEPS), '\n') }
}

fn save_routine() -> bool {
    let routine = written_routine();
    let name = routine.name.clone();
    let result = with(|state| {
        let mut book = state.book.lock().map_err(|_| "rotinas indisponíveis".to_string())?;
        book.keep(state.editing.as_deref(), routine)
    });
    match result {
        Some(Ok(())) => {
            with(|state| (state.editing, state.teaching) = (Some(name.clone()), false));
            fill_routines();
            set_status(&format!("Rotina \"{name}\" salva. Para usar, diga o nome dela."));
            true
        }
        Some(Err(why)) => {
            say(&format!("Não salvei: {why}."));
            false
        }
        None => false,
    }
}

fn remove_routine() {
    let Some(name) = with(|state| state.editing.clone()).flatten() else { return set_status("Escolha uma rotina na lista.") };
    let panel = with(|state| state.panel);
    if message(panel, &format!("Remover a rotina \"{name}\"?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return;
    }
    if let Some(Err(why)) = with(|state| state.book.lock().map_err(|_| "rotinas indisponíveis".to_string())?.remove(&name)) {
        return say(&format!("Não removi: {why}."));
    }
    with(|state| state.editing = None);
    show_routine(&Routine::default());
    fill_routines();
}

/// Each sentence, said or written, becomes a step until "pronto".
fn begin_lesson(name: &str) {
    with(|state| state.teaching = true);
    if !name.is_empty() || with(|state| state.editing.is_none()) == Some(true) {
        let kept = if name.is_empty() { written_routine() } else { Routine { name: name.into(), ..Routine::default() } };
        with(|state| state.editing = None);
        show_routine(&kept);
    }
    open_panel(2);
    let say_name = if text_of(ROUTINE_NAME).is_empty() { "Primeiro diga o nome da rotina. Depois, um passo de cada vez." } else { "Diga um passo de cada vez." };
    say(&format!("{say_name} \"Desfazer\" tira o último e \"pronto\" salva."));
}

fn teach_step(text: &str) {
    let text = text.trim().trim_end_matches('.').trim();
    let clean = normalize(text);
    let mut routine = written_routine();
    match clean.as_str() {
        "pronto" | "terminei" | "acabou" | "salvar" | "salva" | "salve" | "salvar rotina" | "salve a rotina" | "e so isso" | "so isso" => return end_lesson(),
        "cancelar" | "cancela" | "cancele" | "para" | "parar" => {
            with(|state| state.teaching = false);
            name_teaching();
            return say("Parei de ensinar. O que já está escrito ficou na aba Rotinas, sem salvar.");
        }
        "desfazer" | "desfaz" | "desfaca" | "apaga o ultimo" | "tira o ultimo" => {
            routine.steps.pop();
        }
        _ if routine.name.is_empty() => {
            routine.name = text.trim_start_matches("O nome é ").trim_start_matches("o nome é ").into();
            say("Agora diga o primeiro passo.");
        }
        _ => match routines::check_step(text) {
            Ok(()) => {
                routine.steps.push(text.into());
                say(&format!("Passo {}: {text}.", routine.steps.len()));
            }
            Err(why) => return say(&format!("Não gravei: {why}.")),
        },
    }
    show_routine(&routine);
}

fn end_lesson() {
    with(|state| (state.teaching, state.watching) = (false, None));
    name_teaching();
    if save_routine() {
        say(&format!("Rotina salva. Confira os passos e, quando quiser, diga \"{}\".", text_of(ROUTINE_NAME)));
    }
}

fn allow_all(on: bool) {
    ALLOW_ALL.store(on, Ordering::Relaxed);
    with(|state| {
        state.careful &= !on;
        state.words = idle_words(state);
    });
    name_switches();
    [ALL, CAREFUL].into_iter().for_each(repaint);
    save();
    if on {
        if with(|state| state.card.as_ref().is_some_and(|card| card.request.money)) != Some(true) {
            close_card(Answer::Once);
        }
    }
    say(if on {
        "Permitir tudo ligado: uso qualquer tecla, abro qualquer site e entro nas contas sem perguntar, inclusive apagar e enviar. Em página de banco, os textos da tela vão para o ChatGPT ou o Claude. Pagamento sempre pede o seu clique; senha e cartão só você digita, ou o Chrome, se estiver salva. Para voltar, diga \"pare de permitir tudo\"."
    } else {
        "Permitir tudo desligado. Volto a perguntar, menos o que está na aba Permissões."
    });
}

/// The names carry the state, for who listens to the screen.
fn name_switches() {
    let Some((careful, speak, call)) = with(|state| (state.careful, state.speak, state.by_call)) else { return };
    for (id, name, on) in [
        (panel::ALONE, "Trabalhar sem IA", with(|state| state.alone) == Some(true)),
        (CALL, "Voz pelo ChatGPT", call),
        (panel::ENGLISH, "Entender inglês", assistente::hearing::ENGLISH.load(Ordering::Relaxed)),
        (ALL, "Permitir tudo", ALLOW_ALL.load(Ordering::Relaxed)),
        (CAREFUL, "Modo cuidadoso", careful),
        (SPEAK, "Responder com voz", speak),
    ] {
        if let Some(control) = item(id) {
            // SAFETY: our own control.
            let _ = unsafe { SetWindowTextW(control, &HSTRING::from(format!("{name}: {}", if on { "ligado" } else { "desligado" }))) };
        }
    }
}

fn quit() {
    stop();
    save();
    if let Some(mic) = with(|state| state.mic.take()).flatten() {
        mic.store(false, Ordering::Relaxed);
        // Time to close the device and the program that listens.
        std::thread::sleep(Duration::from_millis(150));
    }
    if let Some((_, on)) = with(|state| state.phone.take()).flatten() {
        on.store(false, Ordering::Relaxed);
    }
    if let Some(panel) = with(|state| state.panel) {
        // SAFETY: our own window.
        let _ = unsafe { DestroyWindow(panel) };
    }
}

fn change_theme() {
    let theme = theme_of(with(|state| state.tone).unwrap_or(0));
    let changed = with(|state| {
        let changed = state.theme != theme;
        if changed {
            state.theme = theme;
            // SAFETY: the old brushes are ours, and no paint is running.
            unsafe {
                let _ = DeleteObject(state.ground.into());
                let _ = DeleteObject(state.field.into());
                state.ground = CreateSolidBrush(color(theme.ground));
                state.field = CreateSolidBrush(color(theme.field));
            }
        }
        changed
    });
    if changed == Some(true) {
        paint_theme();
        redraw_bar();
    }
}

unsafe extern "system" fn plain(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the default answer of Windows.
    unsafe { DefWindowProcW(window, message, w, l) }
}

unsafe extern "system" fn bar_window(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_LBUTTONDOWN => press_bar(window, l),
        WM_RBUTTONUP => open_panel(1),
        WM_CLOSE => hide_bar(),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // SAFETY: the default answer of Windows.
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

unsafe extern "system" fn card_window(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_LBUTTONUP => {
            if let Some(part) = with(|state| state.card.as_ref().and_then(|card| part_at(&card.parts, l, state.scale))).flatten() {
                decide(part, false);
            }
        }
        // The program of the person stays in front.
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_KEYDOWN => card_key(w.0 as u16),
        WM_CLOSE => close_card(Answer::No),
        // SAFETY: the default answer of Windows.
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

unsafe extern "system" fn entry_window(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_CTLCOLOREDIT => return dye(w, l),
        // SAFETY: paints and hides our own window.
        WM_ERASEBKGND => unsafe {
            let mut r = RECT::default();
            let _ = GetClientRect(window, &raw mut r);
            if let Some(field) = with(|state| state.field) {
                FillRect(HDC(w.0 as *mut c_void), &raw const r, field);
            }
            return LRESULT(1);
        },
        WM_ACTIVATE if w.0 & 0xFFFF == 0 => {
            close_entry();
        }
        // SAFETY: the default answer of Windows.
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}
