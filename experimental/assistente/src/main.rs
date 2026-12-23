#![windows_subsystem = "windows"]
//! The window of the assistant. This thread only draws and listens to the person;
//! reading, thinking and acting happen on another one, so Stop always answers.

#[cfg(not(windows))]
fn main() {
    eprintln!("Este programa funciona só no Windows.");
}

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(windows)]
mod app {
    use assistente::agent::{Mind, Person, Task};
    use assistente::brain::{self, Brain, Kind};
    use assistente::eyes::{self, Apps, Computer, FRONT, Stage};
    use assistente::hands::{self, STOP};
    use assistente::voice::{self, Ears};
    use ossk_core_types::Rect;
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::Ordering;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::Controls::{BST_CHECKED, EM_SETCUEBANNER, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx};
    use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext};
    use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{HSTRING, PCWSTR, w};

    const NAME: &str = "Assistente OSSK (experimental)";
    // The default button of a dialog answers to Enter.
    const SEND: i32 = 1;
    const TALK: i32 = 101;
    const STOP_BUTTON: i32 = 102;
    const INPUT: i32 = 103;
    const LOG: i32 = 104;
    const STATUS: i32 = 105;
    const BRAIN: i32 = 106;
    const CAREFUL: i32 = 107;
    const SPEAK: i32 = 108;
    const ALLOW: i32 = 201;
    const DENY: i32 = 202;
    const CARD_TIME: Duration = Duration::from_secs(30);

    enum ToWindow {
        Status(String),
        Say(String),
        Heard(String),
        Busy(bool),
        Card { what: String, why: String, answer: Sender<bool> },
        Mark(Rect),
        Aside(Rect),
    }

    enum Order {
        Text(String),
        Listen,
    }

    struct Request {
        order: Order,
        started: u64,
        kind: Kind,
        careful: bool,
    }

    struct Card {
        window: HWND,
        allow: HWND,
        shown: Instant,
        answer: Sender<bool>,
    }

    struct State {
        window: HWND,
        mark: HWND,
        mark_until: Option<Instant>,
        font: HFONT,
        bold: HFONT,
        white: HBRUSH,
        scale: f32,
        events: Receiver<ToWindow>,
        requests: Sender<Request>,
        voice: Sender<String>,
        card: Option<Card>,
        busy: bool,
        folder: PathBuf,
    }

    thread_local!(static STATE: RefCell<Option<State>> = const { RefCell::new(None) });

    /// The state is never held while Windows can call this window again.
    fn with<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
        STATE.with(|state| state.try_borrow_mut().ok()?.as_mut().map(work))
    }

    struct Screen(Sender<ToWindow>);
    impl Stage for Screen {
        fn mark(&self, place: &Rect) {
            let _ = self.0.send(ToWindow::Mark(place.clone()));
        }
        fn step_aside(&self, place: &Rect) {
            let _ = self.0.send(ToWindow::Aside(place.clone()));
            std::thread::sleep(Duration::from_millis(120));
        }
    }

    struct Someone(Sender<ToWindow>, u64);
    impl Person for Someone {
        fn status(&mut self, text: &str) {
            let _ = self.0.send(ToWindow::Status(text.into()));
        }
        fn say(&mut self, text: &str) {
            let _ = self.0.send(ToWindow::Say(text.into()));
        }
        fn allows(&mut self, what: &str, why: &str) -> bool {
            let (answer, wait) = channel();
            let _ = self.0.send(ToWindow::Card { what: what.into(), why: why.into(), answer });
            // The window closes the card by itself; this limit is a second one.
            wait.recv_timeout(CARD_TIME + Duration::from_secs(3)).unwrap_or(false) && STOP.now() == self.1
        }
    }

    fn data_folder() -> PathBuf {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("OSSK Assistente")
    }

    fn ears(folder: &Path) -> Ears {
        let beside = std::env::current_exe().ok().and_then(|path| path.parent().map(Path::to_path_buf)).unwrap_or_default();
        Ears { program: beside.join("voz").join("whisper-cli.exe"), model: folder.join("modelo").join(voice::MODEL_NAME) }
    }

    fn setting(folder: &Path, name: &str) -> Option<String> {
        std::fs::read_to_string(folder.join("preferencias.txt")).ok()?.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('=').map(Into::into))
    }

    fn worker(requests: Receiver<Request>, window: Sender<ToWindow>, apps: Apps, folder: PathBuf) {
        let tell = |event| {
            let _ = window.send(event);
        };
        let mut computer = match Computer::new(apps, Box::new(Screen(window.clone()))) {
            Ok(computer) => computer,
            Err(error) => return tell(ToWindow::Say(format!("Não consegui iniciar: {error}."))),
        };
        let ears = ears(&folder);
        let mut mind: Option<Brain> = None;
        for request in requests {
            let stopped = || STOP.now() != request.started;
            let mut person = Someone(window.clone(), request.started);
            let text = match request.order {
                Order::Text(text) => Some(text),
                Order::Listen => {
                    person.status("Ouvindo… pode falar");
                    let sound = voice::listen(&stopped, || tell(ToWindow::Status("Ouvindo você…".into())));
                    match sound {
                        Ok(Some(sound)) => {
                            person.status("Entendendo a fala…");
                            match ears.transcribe(&sound) {
                                _ if stopped() => None,
                                Ok(text) if text.is_empty() => {
                                    person.say("Não entendi. Tente falar mais perto do microfone.");
                                    None
                                }
                                Ok(text) => {
                                    tell(ToWindow::Heard(text.clone()));
                                    Some(text)
                                }
                                Err(error) => {
                                    person.say(&format!("Não deu certo: {error}."));
                                    None
                                }
                            }
                        }
                        Ok(None) if stopped() => None,
                        Ok(None) => {
                            person.say("Não ouvi nada.");
                            None
                        }
                        Err(error) => {
                            person.say(&format!("Não deu certo: {error}."));
                            None
                        }
                    }
                }
            };
            if let Some(text) = text {
                if mind.as_ref().is_none_or(|mind| mind.kind() != request.kind) {
                    mind = brain::find(request.kind).map(|program| Brain::new(request.kind, program, folder.clone()));
                }
                computer.begin(request.started);
                Task::new(&mut computer, &mut person, &STOP, request.started, request.careful).run(&text, mind.as_mut().map(|mind| mind as &mut dyn Mind));
                if let Some(mind) = &mut mind {
                    // A new conversation for the next request, already open.
                    mind.reset();
                    mind.warm();
                }
            }
            tell(ToWindow::Busy(false));
        }
    }

    pub fn run() {
        // SAFETY: the window thread. Every handle belongs to this process, and the
        // functions given to Windows live as long as the program.
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let _once = CreateMutexW(None, true, w!("Local\\OSSK-Assistente"));
            if GetLastError() == ERROR_ALREADY_EXISTS {
                message(None, "O assistente já está aberto.", MB_ICONINFORMATION);
                return;
            }
            let folder = data_folder();
            let _ = std::fs::create_dir_all(&folder);
            if setting(&folder, "aceito").as_deref() != Some("1") && !welcome() {
                return;
            }
            let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_STANDARD_CLASSES });
            let Ok(module) = GetModuleHandleW(None) else { return };
            let white = HBRUSH(GetStockObject(WHITE_BRUSH).0);
            let orange = CreateSolidBrush(COLORREF(0x0000_7AF5));
            for (name, function, brush) in [(w!("OsskJanela"), procedure as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT, white), (w!("OsskMarca"), plain, orange)] {
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(function),
                    hInstance: module.into(),
                    lpszClassName: name,
                    hbrBackground: brush,
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    hIcon: icon(),
                    ..Default::default()
                });
            }
            let scale = GetDpiForSystem() as f32 / 96.0;
            let (font, bold) = (make_font(scale, 400), make_font(scale, 600));
            let (send_event, events) = channel();
            let (requests, receive) = channel();
            let (width, height) = ((480.0 * scale) as i32, (440.0 * scale) as i32);
            let work = work_area();
            let Ok(window) = CreateWindowExW(
                WS_EX_TOPMOST,
                w!("OsskJanela"),
                &HSTRING::from(NAME),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
                work.right - width - 16,
                work.bottom - height - 16,
                width,
                height,
                None,
                None,
                Some(module.into()),
                None,
            ) else {
                return;
            };
            let Ok(mark) = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("OsskMarca"),
                None,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(module.into()),
                None,
            ) else {
                return;
            };
            let _ = SetLayeredWindowAttributes(mark, COLORREF(0), 230, LWA_ALPHA);
            let state = State { window, mark, mark_until: None, font, bold, white, scale, events, requests, voice: voice::speaker(), card: None, busy: false, folder: folder.clone() };
            build(&state, module.into());
            STATE.with(|cell| *cell.borrow_mut() = Some(state));

            if !hands::install_hooks() {
                message(Some(window), "Não consegui ligar a parada imediata (Esc duas vezes). Por segurança, o assistente não vai abrir.", MB_ICONERROR);
                return;
            }
            let hotkey = RegisterHotKey(Some(window), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, u32::from(b'V')).is_ok();
            SetTimer(Some(window), 1, 40, None);
            let apps = Apps::default();
            let loader = apps.clone();
            std::thread::spawn(move || eyes::load_apps(&loader));
            std::thread::spawn(move || worker(receive, send_event, apps, folder));
            log("Olá! Diga ou escreva o que você quer fazer.");
            log("Exemplos: \"abrir o Bloco de Notas\", \"pesquise receitas de bolo\", \"clique em Arquivo\".");
            if !hotkey {
                log("O atalho Ctrl+Alt+V já está em uso por outro programa. Use o botão Falar.");
            }
            set_status("Pronto. Esc duas vezes para tudo.");
            let _ = ShowWindow(window, SW_SHOW);

            let mut event = MSG::default();
            while GetMessageW(&raw mut event, None, 0, 0).as_bool() {
                let card = with(|state| state.card.as_ref().map(|card| card.window)).flatten();
                let mut handled = false;
                for dialog in [Some(window), card].into_iter().flatten() {
                    handled = handled || IsDialogMessageW(dialog, &raw const event).as_bool();
                }
                if !handled {
                    let _ = TranslateMessage(&raw const event);
                    DispatchMessageW(&raw const event);
                }
            }
            STOP.raise();
        }
    }

    fn welcome() -> bool {
        let text = "Este assistente é EXPERIMENTAL e mexe de verdade no mouse e no teclado.\n\n\
            • Ele pode errar o lugar do clique. Comece com programas sem nada importante aberto.\n\
            • Esc duas vezes, em qualquer lugar, para tudo. Mexer no mouse enquanto ele age também para.\n\
            • Os textos da janela da frente são enviados ao Claude ou ao ChatGPT, com o login do seu plano. Feche o que for particular.\n\
            • Sua voz é transformada em texto neste computador.\n\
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

    unsafe fn make_font(scale: f32, weight: i32) -> HFONT {
        // SAFETY: a plain call with a constant name.
        unsafe { CreateFontW(-(14.0 * scale) as i32, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI")) }
    }

    fn work_area() -> RECT {
        let mut area = RECT::default();
        // SAFETY: writes one RECT.
        let _ = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut area).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
        area
    }

    /// Child control at a place given in units of 96 dpi.
    #[allow(clippy::too_many_arguments)]
    unsafe fn control(parent: HWND, class: PCWSTR, text: &str, style: u32, id: i32, place: [f32; 4], scale: f32, font: HFONT) -> HWND {
        let [x, y, w, h] = place.map(|value| (value * scale) as i32);
        // SAFETY: the parent is ours, and the texts live during the call.
        unsafe {
            let edge = if style & ES_MULTILINE as u32 != 0 || id == INPUT { WS_EX_CLIENTEDGE } else { WINDOW_EX_STYLE(0) };
            let handle = CreateWindowExW(edge, class, &HSTRING::from(text), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style), x, y, w, h, Some(parent), Some(HMENU(id as usize as *mut c_void)), None, None)
                .unwrap_or_default();
            SendMessageW(handle, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            handle
        }
    }

    unsafe fn build(state: &State, _: HINSTANCE) {
        let (window, scale, font) = (state.window, state.scale, state.font);
        let tab = WS_TABSTOP.0;
        // SAFETY: see `control`.
        unsafe {
            control(window, w!("STATIC"), "", 0x4000, STATUS, [14.0, 10.0, 440.0, 22.0], scale, state.bold);
            control(window, w!("EDIT"), "", tab | WS_VSCROLL.0 | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32, LOG, [14.0, 38.0, 436.0, 186.0], scale, font);
            let input = control(window, w!("EDIT"), "", tab | ES_AUTOHSCROLL as u32, INPUT, [14.0, 234.0, 340.0, 28.0], scale, font);
            SendMessageW(input, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(w!("Escreva o que você quer fazer").as_ptr() as isize)));
            control(window, w!("BUTTON"), "Enviar", tab | BS_DEFPUSHBUTTON as u32, SEND, [362.0, 233.0, 88.0, 30.0], scale, font);
            control(window, w!("BUTTON"), "&Falar  (Ctrl+Alt+V)", tab, TALK, [14.0, 272.0, 214.0, 42.0], scale, state.bold);
            control(window, w!("BUTTON"), "&Parar  (Esc Esc)", tab, STOP_BUTTON, [236.0, 272.0, 214.0, 42.0], scale, state.bold);
            control(window, w!("STATIC"), "Usar o plano:", 0, 0, [14.0, 330.0, 90.0, 22.0], scale, font);
            let combo = control(window, w!("COMBOBOX"), "Usar o plano", tab | CBS_DROPDOWNLIST as u32, BRAIN, [108.0, 326.0, 342.0, 200.0], scale, font);
            for name in ["Claude, mais rápido", "Claude, mais caprichado", "ChatGPT, pelo Codex"] {
                SendMessageW(combo, CB_ADDSTRING, None, Some(LPARAM(HSTRING::from(name).as_ptr() as isize)));
            }
            let saved = setting(&state.folder, "cerebro").and_then(|value| value.parse().ok());
            let first = saved.unwrap_or(if brain::find(Kind::ClaudeFast).is_none() && brain::find(Kind::ChatGpt).is_some() { 2 } else { 0 });
            SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(first)), None);
            let careful = control(window, w!("BUTTON"), "Modo &cuidadoso: pedir permissão antes de cada passo", tab | BS_AUTOCHECKBOX as u32, CAREFUL, [14.0, 358.0, 436.0, 22.0], scale, font);
            let speak = control(window, w!("BUTTON"), "&Responder também com voz", tab | BS_AUTOCHECKBOX as u32, SPEAK, [14.0, 380.0, 436.0, 22.0], scale, font);
            for (button, name) in [(careful, "cuidadoso"), (speak, "fala")] {
                if setting(&state.folder, name).as_deref() != Some("0") {
                    SendMessageW(button, BM_SETCHECK, Some(WPARAM(BST_CHECKED.0 as usize)), None);
                }
            }
        }
    }

    fn item(id: i32) -> Option<HWND> {
        let window = with(|state| state.window)?;
        // SAFETY: finds a child of our window.
        unsafe { GetDlgItem(Some(window), id).ok() }
    }

    fn checked(id: i32) -> bool {
        // SAFETY: asks our own control.
        item(id).is_some_and(|button| unsafe { SendMessageW(button, BM_GETCHECK, None, None) }.0 == 1)
    }

    fn chosen() -> usize {
        // SAFETY: as above.
        item(BRAIN).map_or(0, |combo| unsafe { SendMessageW(combo, CB_GETCURSEL, None, None) }.0.max(0) as usize)
    }

    fn kind() -> Kind {
        [Kind::ClaudeFast, Kind::ClaudeBest, Kind::ChatGpt][chosen().min(2)]
    }

    fn save() {
        let Some(folder) = with(|state| state.folder.clone()) else { return };
        let text = format!("aceito=1\ncerebro={}\ncuidadoso={}\nfala={}\n", chosen(), u8::from(checked(CAREFUL)), u8::from(checked(SPEAK)));
        let _ = std::fs::write(folder.join("preferencias.txt"), text);
    }

    fn set_status(text: &str) {
        if let Some(status) = item(STATUS) {
            // SAFETY: changes the text of our own control.
            let _ = unsafe { SetWindowTextW(status, &HSTRING::from(text)) };
        }
    }

    fn log(text: &str) {
        if let Some(edit) = item(LOG) {
            // SAFETY: writes at the end of our own control.
            unsafe {
                let end = GetWindowTextLengthW(edit);
                if end > 24_000 {
                    let _ = SetWindowTextW(edit, w!(""));
                }
                let end = GetWindowTextLengthW(edit);
                SendMessageW(edit, windows::Win32::UI::Controls::EM_SETSEL, Some(WPARAM(end as usize)), Some(LPARAM(end as isize)));
                let text = HSTRING::from(format!("{}{}", if end > 0 { "\r\n" } else { "" }, text.replace('\n', " ")));
                SendMessageW(edit, windows::Win32::UI::Controls::EM_REPLACESEL, None, Some(LPARAM(text.as_ptr() as isize)));
            }
        }
    }

    fn stop() {
        STOP.raise();
        close_card(false);
        let _ = with(|state| state.voice.send(String::new()));
        set_status("Parado.");
    }

    fn submit(order: Order) {
        if with(|state| state.busy) == Some(true) {
            set_status("Ainda estou no pedido anterior. Use Parar para trocar.");
            return;
        }
        save();
        let request = Request { order, started: STOP.now(), kind: kind(), careful: checked(CAREFUL) };
        with(|state| {
            state.busy = state.requests.send(request).is_ok();
            // Our own voice should not enter the microphone.
            let _ = state.voice.send(String::new());
        });
    }

    fn send_text() {
        let Some(input) = item(INPUT) else { return };
        let mut buffer = [0_u16; 2_000];
        // SAFETY: reads and clears our own control.
        let length = unsafe { GetWindowTextW(input, &mut buffer) } as usize;
        let text = String::from_utf16_lossy(&buffer[..length]).trim().to_string();
        if text.is_empty() || with(|state| state.busy) == Some(true) {
            return submit_if_busy();
        }
        // SAFETY: as above.
        let _ = unsafe { SetWindowTextW(input, w!("")) };
        log(&format!("Você: {text}"));
        submit(Order::Text(text));
    }

    fn submit_if_busy() {
        if with(|state| state.busy) == Some(true) {
            set_status("Ainda estou no pedido anterior. Use Parar para trocar.");
        }
    }

    fn talk() {
        if with(|state| state.busy) == Some(true) {
            return submit_if_busy();
        }
        let Some((window, folder)) = with(|state| (state.window, state.folder.clone())) else { return };
        let ears = ears(&folder);
        if !ears.program.is_file() {
            return log("O reconhecimento de voz não foi instalado. Instale o programa de novo.");
        }
        if ears.ready() {
            return submit(Order::Listen);
        }
        if message(Some(window), "Para entender sua voz neste computador, preciso baixar uma vez o modelo de voz (190 MB), do site huggingface.co.\n\nBaixar agora?", MB_YESNO | MB_ICONQUESTION)
            != IDYES
        {
            return;
        }
        let Some((sender, receiver)) = Some(channel()) else { return };
        let started = STOP.now();
        with(|state| state.busy = true);
        // The download reports here through a short queue of its own.
        std::thread::spawn(move || {
            let progress = |percent| {
                let _ = sender.send(ToWindow::Status(format!("Baixando o modelo de voz… {percent}%")));
            };
            let result = voice::download(&ears.model, progress, &|| STOP.now() != started);
            let _ = sender.send(ToWindow::Say(match result {
                Ok(()) => "Modelo de voz pronto. Clique em Falar.".into(),
                Err(error) => format!("Não deu certo: {error}."),
            }));
            let _ = sender.send(ToWindow::Busy(false));
        });
        DOWNLOAD.with(|cell| *cell.borrow_mut() = Some(receiver));
    }

    thread_local!(static DOWNLOAD: RefCell<Option<Receiver<ToWindow>>> = const { RefCell::new(None) });

    fn open_card(what: &str, why: &str, answer: Sender<bool>) {
        let Some((scale, font, bold)) = with(|state| (state.scale, state.font, state.bold)) else { return };
        let size = |value: f32| (value * scale) as i32;
        let work = work_area();
        // SAFETY: windows of this process, created on this thread.
        unsafe {
            let (width, height) = (size(520.0), size(250.0));
            let Ok(window) = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_DLGMODALFRAME,
                w!("OsskJanela"),
                w!("O assistente pede permissão"),
                WS_POPUP | WS_CAPTION,
                (work.left + work.right - width) / 2,
                work.top + (work.bottom - work.top - height) / 3,
                width,
                height,
                None,
                None,
                None,
                None,
            ) else {
                let _ = answer.send(false);
                return;
            };
            control(window, w!("STATIC"), "Posso fazer isto?", 0, 0, [18.0, 14.0, 470.0, 22.0], scale, bold);
            control(window, w!("STATIC"), &what.replace('&', "&&"), 0, 0, [18.0, 40.0, 470.0, 86.0], scale, font);
            control(window, w!("STATIC"), &format!("Motivo do aviso: {why}."), 0, 0, [18.0, 130.0, 470.0, 22.0], scale, font);
            // No default button: Enter alone does not allow anything.
            control(window, w!("BUTTON"), "&Não", WS_TABSTOP.0, DENY, [18.0, 162.0, 230.0, 40.0], scale, bold);
            let allow = control(window, w!("BUTTON"), "&Permitir uma vez", WS_TABSTOP.0, ALLOW, [258.0, 162.0, 230.0, 40.0], scale, bold);
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            with(|state| state.card = Some(Card { window, allow, shown: Instant::now(), answer }));
        }
    }

    fn close_card(allowed: bool) {
        if let Some(card) = with(|state| state.card.take()).flatten() {
            let _ = card.answer.send(allowed);
            // SAFETY: our own window.
            let _ = unsafe { DestroyWindow(card.window) };
        }
    }

    /// Only a hand on the mouse or on the keyboard allows. A click made by a
    /// program, this one included, does not.
    fn physical() -> bool {
        let Some((allow, shown)) = with(|state| state.card.as_ref().map(|card| (card.allow, card.shown))).flatten() else { return false };
        if shown.elapsed() < Duration::from_millis(700) {
            return false;
        }
        let recent = Duration::from_millis(800);
        let mut area = RECT::default();
        // SAFETY: reads the place of our own button.
        let _ = unsafe { GetWindowRect(allow, &raw mut area) };
        let clicked = hands::last_click().is_some_and(|(age, x, y)| age < recent && age < shown.elapsed() && x >= area.left && x < area.right && y >= area.top && y < area.bottom);
        clicked || hands::press_age().is_some_and(|age| age < recent && age < shown.elapsed())
    }

    fn show_mark(place: &Rect) {
        let Some((mark, scale)) = with(|state| {
            state.mark_until = Some(Instant::now() + Duration::from_millis(1_100));
            (state.mark, state.scale)
        }) else {
            return;
        };
        let edge = (4.0 * scale) as i32;
        let (width, height) = (place.width as i32 + 2 * edge, place.height as i32 + 2 * edge);
        // SAFETY: a frame made of our own window. Windows owns the region after
        // SetWindowRgn.
        unsafe {
            let (outer, inner) = (CreateRectRgn(0, 0, width, height), CreateRectRgn(edge, edge, width - edge, height - edge));
            CombineRgn(Some(outer), Some(outer), Some(inner), RGN_DIFF);
            let _ = DeleteObject(inner.into());
            SetWindowRgn(mark, Some(outer), true);
            let _ = SetWindowPos(mark, Some(HWND_TOPMOST), place.x - edge, place.y - edge, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    /// Goes to the corner farthest from the target.
    fn step_aside(place: &Rect) {
        let Some(window) = with(|state| state.window) else { return };
        let (work, mut area) = (work_area(), RECT::default());
        let (x, y) = hands::center(place);
        // SAFETY: moves our own window.
        unsafe {
            let _ = GetWindowRect(window, &raw mut area);
            if x < area.left - 8 || x > area.right + 8 || y < area.top - 8 || y > area.bottom + 8 {
                return;
            }
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            let left = if x > (work.left + work.right) / 2 { work.left + 16 } else { work.right - width - 16 };
            let top = if y > (work.top + work.bottom) / 2 { work.top + 16 } else { work.bottom - height - 16 };
            let _ = SetWindowPos(window, None, left, top, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER);
        }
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
        if with(|state| state.mark_until.is_some_and(|until| Instant::now() > until)) == Some(true) {
            if let Some(mark) = with(|state| {
                state.mark_until = None;
                state.mark
            }) {
                // SAFETY: our own window.
                let _ = unsafe { ShowWindow(mark, SW_HIDE) };
            }
        }
        if with(|state| state.card.as_ref().is_some_and(|card| card.shown.elapsed() > CARD_TIME)) == Some(true) {
            log("O pedido de permissão venceu sem resposta. Não fiz.");
            close_card(false);
        }
        static SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let now = STOP.now();
        if SEEN.swap(now, Ordering::Relaxed) != now {
            // A stop that came from Esc or from the mouse.
            close_card(false);
            let _ = with(|state| state.voice.send(String::new()));
            set_status("Parado.");
        }
        let mut events: Vec<ToWindow> = with(|state| state.events.try_iter().collect()).unwrap_or_default();
        events.extend(DOWNLOAD.with(|cell| cell.borrow().as_ref().map(|receiver| receiver.try_iter().collect::<Vec<_>>()).unwrap_or_default()));
        for event in events {
            match event {
                ToWindow::Status(text) => set_status(&text),
                ToWindow::Heard(text) => log(&format!("Você (voz): {text}")),
                ToWindow::Say(text) => {
                    log(&format!("Assistente: {text}"));
                    if checked(SPEAK) {
                        let _ = with(|state| state.voice.send(text));
                    }
                }
                ToWindow::Busy(busy) => {
                    with(|state| state.busy = busy);
                    if !busy {
                        set_status("Pronto. Esc duas vezes para tudo.");
                    }
                }
                ToWindow::Card { what, why, answer } => {
                    close_card(false);
                    open_card(&what, &why, answer);
                }
                ToWindow::Mark(place) => show_mark(&place),
                ToWindow::Aside(place) => step_aside(&place),
            }
        }
    }

    unsafe extern "system" fn plain(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        // SAFETY: the default answer of Windows.
        unsafe { DefWindowProcW(window, message, w, l) }
    }

    unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        let main = with(|state| state.window == window) == Some(true);
        match message {
            WM_TIMER if main => tick(),
            WM_HOTKEY if main => talk(),
            WM_COMMAND => {
                let (id, clicked) = ((w.0 & 0xFFFF) as i32, (w.0 >> 16) as u32 == BN_CLICKED);
                match id {
                    SEND if main && clicked => send_text(),
                    TALK if main && clicked => talk(),
                    STOP_BUTTON if main && clicked => stop(),
                    CAREFUL | SPEAK if main && clicked => save(),
                    BRAIN if main && (w.0 >> 16) as u32 == CBN_SELCHANGE => save(),
                    DENY if !main && clicked => close_card(false),
                    ALLOW if !main && clicked && physical() => close_card(true),
                    _ => {}
                }
            }
            WM_CTLCOLORSTATIC => return LRESULT(with(|state| state.white.0 as isize).unwrap_or(0)),
            WM_CLOSE if main => {
                stop();
                save();
                // SAFETY: our own window.
                let _ = unsafe { DestroyWindow(window) };
            }
            WM_DESTROY if main => {
                // SAFETY: ends the loop of this thread.
                unsafe { PostQuitMessage(0) };
            }
            // SAFETY: the default answer of Windows.
            _ => return unsafe { DefWindowProcW(window, message, w, l) },
        }
        LRESULT(0)
    }
}
