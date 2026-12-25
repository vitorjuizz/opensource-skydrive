//! The panel: a column with the pages, and each page made of boxes. The buttons and the
//! fields are controls of Windows, so the keyboard and the screen readers know them; the
//! rest is drawn here.
use super::*;
use assistente::draw::{Area, Canvas, area, style};
use assistente::look::{DEEP, INK, ORANGE, WHITE};
use connect::State as Account;
use windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE;
use windows::Win32::UI::Controls::EM_SETPASSWORDCHAR;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

pub const WIDE: f32 = 960.0;
pub const HIGH: f32 = 640.0;
const SIDE: f32 = 212.0;
/// Where the content of a page begins, and how wide it is.
const LEFT: f32 = SIDE + 24.0;
const ROOM: f32 = WIDE - LEFT - 24.0;
const HALF: f32 = (ROOM - 16.0) / 2.0;
const RIGHT: f32 = LEFT + HALF + 16.0;
const TOP: f32 = 78.0;
const GREEN: u32 = 0xFF2F_D08A;
const RED: u32 = 0xFFFF_6B6B;
const BLUE: u32 = 0xFF3F_C1FF;

const TALKS: usize = 0;
const SETTINGS: usize = 1;
const TASKS: usize = 2;
const ALLOWED: usize = 3;
const MINDS: usize = 4;
const WITHOUT: usize = 5;
/// The key of one service is being written.
const KEY: usize = 6;
/// The pages in the order of the column, with their names.
const PAGES: [(usize, &str); 6] = [(TALKS, "Conversa"), (MINDS, "IAs e limites"), (WITHOUT, "Comandos"), (TASKS, "Rotinas"), (ALLOWED, "Permissões"), (SETTINGS, "Ajustes")];

const COPY: i32 = 190;
const IDEAS: [(i32, &str, &str); 3] = [(191, "O que você faz sem IA?", "o que você faz sem IA"), (192, "Ver as notícias", "ver as notícias"), (193, "Organizar downloads", "organize os downloads")];
const SHUT: i32 = 194;
const SHRINK: i32 = 195;
/// One of each for every service, in the order of `usage::KINDS`.
const MAIN: i32 = 200;
const DROP: i32 = 210;
const USES: i32 = 220;
const KEY_SITE: i32 = 230;
const KEY_FIELD: i32 = 231;
const KEY_PASTE: i32 = 232;
const KEY_SAVE: i32 = 233;
const KEY_BACK: i32 = 234;
const NAME_FIELD: i32 = 240;
const NAME_SAVE: i32 = 241;
const HEARS: [i32; 3] = [242, 243, 244];
pub const ALONE: i32 = 245;
const TONES: [i32; 3] = [246, 247, 248];
pub const ENGLISH: i32 = 252;
const REPORT: i32 = 249;
const UPDATE: i32 = 250;
const EXTENSION: i32 = 251;

const INPUT_BOX: Area = area(LEFT, HIGH - 74.0, ROOM - 176.0, 50.0);
const KEY_BOX: Area = area(LEFT + 24.0, 372.0, ROOM - 172.0, 46.0);
const NAME_BOX: Area = area(LEFT + 18.0, TOP + 42.0, HALF - 130.0, 38.0);
const RULES_BOX: Area = area(RIGHT + 18.0, TOP + 306.0, HALF - 36.0, 128.0);
const TASK_LEFT: f32 = LEFT + 246.0;
const TASK_ROOM: f32 = ROOM - 246.0;

/// Child control at a place given in units of 96 dpi.
unsafe fn control(parent: HWND, class: PCWSTR, text: &str, style: u32, id: i32, place: Area, font: HFONT) -> HWND {
    let scale = with(|state| state.scale).unwrap_or(1.0);
    let [x, y, w, h] = [place.x, place.y, place.w, place.h].map(|value| (value * scale).round() as i32);
    // SAFETY: the parent is ours, and the texts live during the call.
    unsafe {
        let handle = CreateWindowExW(WINDOW_EX_STYLE(0), class, &HSTRING::from(text), WS_CHILD | WINDOW_STYLE(style), x, y, w, h, Some(parent), Some(HMENU(id as usize as *mut c_void)), None, None)
            .unwrap_or_default();
        SendMessageW(handle, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        handle
    }
}

/// A box with a field inside: the field, without its own border.
const fn inner(a: Area) -> Area {
    area(a.x + 16.0, a.y + (a.h - 21.0) / 2.0, a.w - 32.0, 21.0)
}

/// Where the box of each service is.
fn cell(index: usize) -> Area {
    area(if index.is_multiple_of(2) { LEFT } else { RIGHT }, 136.0 + 118.0 * (index / 2) as f32, HALF, 108.0)
}

pub unsafe fn build(panel: HWND, entry: HWND, scale: f32) {
    let tab = WS_TABSTOP.0;
    let press = tab | BS_OWNERDRAW as u32;
    // SAFETY: see `control`.
    unsafe {
        let font =
            |size: f32, weight| CreateFontW(-(size * scale).round() as i32, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let (normal, small) = (font(15.0, 400), font(13.0, 400));
        let button = |name: &str, id, place| control(panel, w!("BUTTON"), name, press, id, place, normal);
        let field = |id, place: Area, more: u32, hint: PCWSTR| {
            let edit = control(panel, w!("EDIT"), "", tab | ES_AUTOHSCROLL as u32 | more, id, place, normal);
            SendMessageW(edit, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(hint.as_ptr() as isize)));
            edit
        };
        for (row, (page, name)) in PAGES.into_iter().enumerate() {
            button(name, TABS[page], area(12.0, 96.0 + 46.0 * row as f32, SIDE - 24.0, 42.0));
        }
        button("Fechar o painel", SHUT, area(WIDE - 46.0, 10.0, 36.0, 32.0));
        button("Minimizar o painel", SHRINK, area(WIDE - 84.0, 10.0, 36.0, 32.0));
        control(panel, w!("STATIC"), "", SS_ENDELLIPSIS, STATUS, area(LEFT, 48.0, ROOM - 170.0, 20.0), small);

        // The conversation is kept as text here, and drawn by `chat_window`.
        control(panel, w!("EDIT"), "", (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32, LOG, area(0.0, 0.0, 10.0, 10.0), normal);
        control(panel, w!("OsskConversa"), "Conversa", 0, CHAT, area(LEFT, TOP, ROOM, HIGH - TOP - 134.0), normal);
        button("Copiar conversa", COPY, area(WIDE - 24.0 - 140.0, 44.0, 140.0, 30.0));
        for (index, (id, name, _)) in IDEAS.into_iter().enumerate() {
            button(name, id, area(LEFT + 178.0 * index as f32, HIGH - 124.0, 170.0, 34.0));
        }
        field(INPUT, area(INPUT_BOX.x + 18.0, INPUT_BOX.y + 14.0, INPUT_BOX.w - 124.0, 21.0), 0, w!("Escreva o que você quer fazer"));
        button("Enviar", SEND, area(INPUT_BOX.x + INPUT_BOX.w - 6.0 - 88.0, INPUT_BOX.y + 6.0, 88.0, 38.0));
        button("Microfone (Ctrl+Alt+V)", TALK, area(WIDE - 24.0 - 166.0, INPUT_BOX.y, 78.0, 50.0));
        button("Parar (Esc Esc)", STOP_BUTTON, area(WIDE - 24.0 - 80.0, INPUT_BOX.y, 80.0, 50.0));

        for (i, name) in ["ChatGPT", "Claude", "Grátis", "Mais rápida"].into_iter().enumerate() {
            // The fastest comes first in the row.
            let slot = (i + 1) % 4;
            button(name, PLANS[i], area(LEFT + 210.0 + (ROOM - 210.0) / 4.0 * slot as f32, TOP, (ROOM - 210.0) / 4.0, 42.0));
        }
        for index in 0..usage::KINDS.len() {
            let a = cell(index);
            button("", MAIN + index as i32, area(a.x + 14.0, a.y + 70.0, 132.0, 30.0));
            button("", DROP + index as i32, area(a.x + 152.0, a.y + 70.0, 104.0, 30.0));
            button("", USES + index as i32, area(a.x + a.w - 60.0, a.y + 70.0, 48.0, 30.0));
        }

        button("Voltar", KEY_BACK, area(LEFT, TOP, 110.0, 36.0));
        button("Abrir o site", KEY_SITE, area(LEFT + 24.0, 214.0, 170.0, 40.0));
        let key = field(KEY_FIELD, inner(KEY_BOX), ES_PASSWORD as u32, w!("Cole a chave aqui"));
        SendMessageW(key, EM_SETPASSWORDCHAR, Some(WPARAM(0x2022)), None);
        button("Colar", KEY_PASTE, area(KEY_BOX.x + KEY_BOX.w + 10.0, KEY_BOX.y, 114.0, 46.0));
        button("Testar e salvar", KEY_SAVE, area(LEFT + 24.0, 434.0, 200.0, 46.0));

        field(NAME_FIELD, inner(NAME_BOX), 0, w!("Ex.: Max"));
        button("Salvar nome", NAME_SAVE, area(NAME_BOX.x + NAME_BOX.w + 8.0, NAME_BOX.y, 86.0, 38.0));
        for (i, name) in ["Sempre", "Pelo nome", "Desligado"].into_iter().enumerate() {
            button(name, HEARS[i], area(LEFT + 18.0 + (HALF - 36.0) / 3.0 * i as f32, TOP + 116.0, (HALF - 36.0) / 3.0, 40.0));
        }
        let (w, row) = (HALF - 36.0, 46.0);
        button("Voz pelo ChatGPT", CALL, area(LEFT + 18.0, TOP + 164.0, w, row));
        button("Responder com voz", SPEAK, area(LEFT + 18.0, TOP + 210.0, w, row));
        button("Entender inglês", ENGLISH, area(LEFT + 18.0, TOP + 256.0, w, row));
        button("Permitir tudo", ALL, area(RIGHT + 18.0, TOP + 12.0, w, row));
        button("Modo cuidadoso", CAREFUL, area(RIGHT + 18.0, TOP + 60.0, w, row));
        button("Trabalhar sem IA", ALONE, area(RIGHT + 18.0, TOP + 108.0, w, row));
        for (i, name) in ["Devagar", "Normal", "Rápido"].into_iter().enumerate() {
            button(name, SPEEDS[i], area(RIGHT + 18.0 + w / 3.0 * i as f32, TOP + 196.0, w / 3.0, 40.0));
        }
        for (i, name) in ["Escuro", "Claro", "Do Windows"].into_iter().enumerate() {
            button(name, TONES[i], area(LEFT + 18.0 + w / 3.0 * i as f32, TOP + 356.0, w / 3.0, 40.0));
        }
        let rules = control(
            panel,
            w!("EDIT"),
            &std::fs::read_to_string(data_folder().join("minhas-instrucoes.txt")).unwrap_or_default(),
            tab | WS_VSCROLL.0 | (ES_MULTILINE | ES_AUTOVSCROLL) as u32,
            RULES,
            area(RULES_BOX.x + 12.0, RULES_BOX.y + 8.0, RULES_BOX.w - 18.0, RULES_BOX.h - 16.0),
            small,
        );
        SendMessageW(rules, windows::Win32::UI::Controls::EM_LIMITTEXT, Some(WPARAM(1_500)), None);
        button("Relatório de falha", REPORT, area(LEFT, HIGH - 62.0, 170.0, 40.0));
        button("Procurar atualização", UPDATE, area(LEFT + 180.0, HIGH - 62.0, 180.0, 40.0));
        button("Fechar o assistente", QUIT, area(WIDE - 24.0 - 180.0, HIGH - 62.0, 180.0, 40.0));

        let list = tab | WS_VSCROLL.0 | (LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32;
        control(panel, w!("LISTBOX"), "", list, ROUTINES, area(LEFT + 8.0, TOP + 8.0, 214.0, HIGH - TOP - 40.0), normal);
        field(ROUTINE_NAME, inner(area(TASK_LEFT + 18.0, TOP + 36.0, TASK_ROOM - 36.0, 40.0)), 0, w!("Ex.: Bom dia"));
        field(ROUTINE_ALIASES, inner(area(TASK_LEFT + 18.0, TOP + 108.0, TASK_ROOM - 36.0, 40.0)), 0, w!("Ex.: começar o dia, iniciar"));
        let steps = tab | WS_VSCROLL.0 | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32;
        control(panel, w!("EDIT"), "", steps, ROUTINE_STEPS, area(TASK_LEFT + 32.0, TOP + 190.0, TASK_ROOM - 58.0, 176.0), normal);
        let (y, third) = (TOP + 390.0, (TASK_ROOM - 36.0 - 20.0) / 3.0);
        button("Salvar", ROUTINE_SAVE, area(TASK_LEFT + 18.0, y, third, 44.0));
        button("Executar", ROUTINE_RUN, area(TASK_LEFT + 28.0 + third, y, third, 44.0));
        button("Ensinar falando", ROUTINE_TEACH, area(TASK_LEFT + 38.0 + 2.0 * third, y, third, 44.0));
        button("Nova rotina", ROUTINE_NEW, area(TASK_LEFT + 18.0, y + 54.0, third, 40.0));
        button("Remover rotina", ROUTINE_REMOVE, area(TASK_LEFT + 28.0 + third, y + 54.0, third, 40.0));

        control(panel, w!("LISTBOX"), "", list, GRANTS, area(LEFT + 8.0, TOP + 8.0, ROOM - 16.0, 456.0), normal);
        button("Remover esta", REMOVE, area(LEFT, HIGH - 62.0, 170.0, 40.0));
        button("Remover todas", CLEAR, area(LEFT + 180.0, HIGH - 62.0, 170.0, 40.0));

        button("Ligar em um perfil do Chrome", EXTENSION, area(WIDE - 24.0 - 18.0 - 236.0, 518.0, 236.0, 42.0));

        let text = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            None,
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0,
            scale.round() as i32,
            (330.0 * scale) as i32,
            (20.0 * scale) as i32,
            Some(entry),
            Some(HMENU(ENTRY as usize as *mut c_void)),
            None,
            None,
        )
        .unwrap_or_default();
        SendMessageW(text, WM_SETFONT, Some(WPARAM(small.0 as usize)), Some(LPARAM(1)));
        SendMessageW(text, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(w!("Escreva e aperte Enter").as_ptr() as isize)));
        // Windows 11 makes the corners round; an older one ignores it.
        let round = 2_i32;
        let _ = DwmSetWindowAttribute(panel, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
    }
    renamed();
}
const SS_ENDELLIPSIS: u32 = 0x4000;

pub fn paint_theme() {
    let Some((panel, entry, theme)) = with(|state| (state.panel, state.entry, state.theme)) else { return };
    let is_dark = BOOL::from(theme == look::DARK);
    // SAFETY: attributes of our own windows; an older Windows ignores them.
    unsafe {
        for window in [panel, entry] {
            let _ = DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const is_dark).cast(), 4);
        }
        for id in [GRANTS, ROUTINES, ROUTINE_STEPS, RULES] {
            if let Some(control) = item(id) {
                let _ = SetWindowTheme(control, if is_dark.as_bool() { w!("DarkMode_Explorer") } else { w!("Explorer") }, None);
            }
        }
        let _ = RedrawWindow(Some(panel), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
        let _ = InvalidateRect(Some(entry), None, true);
    }
}

fn group(tab: usize) -> Vec<i32> {
    let services = 0..usage::KINDS.len() as i32;
    match tab {
        TALKS => [CHAT, COPY, INPUT, SEND, TALK, STOP_BUTTON].into_iter().chain(IDEAS.map(|(id, ..)| id)).collect(),
        SETTINGS => [NAME_FIELD, NAME_SAVE, CALL, SPEAK, ENGLISH, ALL, CAREFUL, ALONE, RULES, REPORT, UPDATE, QUIT].into_iter().chain(HEARS).chain(SPEEDS).chain(TONES).collect(),
        TASKS => vec![ROUTINES, ROUTINE_NAME, ROUTINE_ALIASES, ROUTINE_STEPS, ROUTINE_NEW, ROUTINE_SAVE, ROUTINE_REMOVE, ROUTINE_TEACH, ROUTINE_RUN],
        ALLOWED => vec![GRANTS, REMOVE, CLEAR],
        MINDS => PLANS.into_iter().chain(services.flat_map(|index| [MAIN + index, DROP + index, USES + index])).collect(),
        WITHOUT => vec![EXTENSION],
        _ => vec![KEY_BACK, KEY_SITE, KEY_FIELD, KEY_PASTE, KEY_SAVE],
    }
}

fn show(id: i32, yes: bool) {
    if let Some(control) = item(id) {
        // SAFETY: our own control.
        let _ = unsafe { ShowWindow(control, if yes { SW_SHOWNA } else { SW_HIDE }) };
    }
}

pub fn show_tab(tab: usize) {
    with(|state| state.tab = tab);
    for page in 0..=KEY {
        group(page).into_iter().for_each(|id| show(id, page == tab));
    }
    TABS.into_iter().chain([SHUT, SHRINK, STATUS]).for_each(|id| show(id, true));
    match tab {
        TASKS => fill_routines(),
        ALLOWED => fill_grants(),
        MINDS => {
            dress_accounts();
            look_at_accounts();
        }
        _ => {}
    }
    refresh();
}

/// Draws the page again, with its buttons.
fn refresh() {
    if let Some(panel) = with(|state| state.panel) {
        // SAFETY: our own window.
        let _ = unsafe { RedrawWindow(Some(panel), None, None, RDW_INVALIDATE | RDW_ALLCHILDREN) };
    }
}

pub fn fill_grants() {
    let Some(rows) = with(|state| {
        state.grants.lock().map(|grants| grants.list().iter().map(|grant| format!("{}\n{}", grant.scope.label, history(grant.since, grant.uses))).collect::<Vec<_>>()).unwrap_or_default()
    }) else {
        return;
    };
    if let Some(list) = item(GRANTS) {
        // SAFETY: our own control; the texts live during the calls.
        unsafe {
            SendMessageW(list, LB_RESETCONTENT, None, None);
            for row in &rows {
                SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(HSTRING::from(row).as_ptr() as isize)));
            }
        }
        // Empty, it leaves the place for what explains it.
        show(GRANTS, !rows.is_empty() && with(|state| state.tab) == Some(ALLOWED));
    }
}

// ---- Accounts ----------------------------------------------------------------

/// Sees each account in its own thread: some take a second to answer.
fn look_at_accounts() {
    let Some((tell, folder)) = with(|state| {
        state.seen_accounts = Instant::now();
        (state.tell.clone(), state.folder.clone())
    }) else {
        return;
    };
    for kind in usage::KINDS {
        let (tell, folder) = (tell.clone(), folder.clone());
        std::thread::spawn(move || {
            let _ = tell.send(ToWindow::Account(kind, connect::state(kind, &folder)));
        });
    }
}

/// While the page is open or a sign-in runs in the browser, the accounts are seen again.
pub fn see_accounts() {
    let again = with(|state| {
        if state.signing.is_some_and(|until| Instant::now() > until) {
            state.signing = None;
        }
        let every = if state.signing.is_some() {
            4
        } else if state.tab == MINDS {
            60
        } else {
            return false;
        };
        // SAFETY: asks our own window.
        (state.signing.is_some() || unsafe { IsWindowVisible(state.panel) }.as_bool()) && state.seen_accounts.elapsed() > Duration::from_secs(every)
    });
    if again == Some(true) {
        look_at_accounts();
    }
}

fn plan(kind: Kind) -> bool {
    matches!(kind, Kind::ChatGpt | Kind::Claude | Kind::Grok)
}

/// The buttons of each service say what can be done with it now.
pub fn dress_accounts() {
    let Some((accounts, off, tab)) = with(|state| (state.accounts.clone(), state.off.clone(), state.tab)) else { return };
    for (index, kind) in usage::KINDS.into_iter().enumerate() {
        let (main, second) = match (&accounts[index], plan(kind)) {
            (Account::Looking, _) => ("", ""),
            (Account::Missing, _) => ("Instalar e entrar", ""),
            (Account::Out(_), _) => ("Entrar", ""),
            (Account::NoKey, _) => ("Cadastrar chave", ""),
            (Account::Ready, false) => ("Trocar chave", "Excluir"),
            (Account::Ready, true) if kind == Kind::Grok => ("Trocar conta", "Sair"),
            (Account::Ready, true) => ("Trocar conta", "Ver no site"),
        };
        let index = index as i32;
        put(MAIN + index, main);
        put(DROP + index, second);
        put(USES + index, &format!("Usar o {}: {}", kind.name(), if off.contains(&kind) { "não" } else { "sim" }));
        if tab == MINDS {
            show(MAIN + index, !main.is_empty());
            show(DROP + index, !second.is_empty());
            show(USES + index, !second.is_empty());
        }
    }
    if tab == MINDS {
        refresh();
    }
}

fn sign(kind: Kind, missing: bool) {
    let Some((panel, folder)) = with(|state| (state.panel, state.folder.clone())) else { return };
    if missing {
        let company = match kind {
            Kind::ChatGpt => "o Codex, programa oficial da OpenAI",
            Kind::Claude => "o Claude Code, programa oficial da Anthropic",
            _ => "o Grok Build, programa oficial da xAI",
        };
        let text =
            format!("Baixar e instalar {company}?\n\nEle é a ponte com o seu plano. Depois, o navegador abre para você entrar na sua conta. A senha é digitada no site da empresa: eu não vejo.");
        if message(Some(panel), &text, MB_YESNO | MB_ICONQUESTION) != IDYES {
            return;
        }
    }
    if connect::sign_in(kind, &folder, missing) {
        with(|state| state.signing = Some(Instant::now() + Duration::from_secs(600)));
        set_status(&format!("Entre na conta do {} na janela que abriu. Eu percebo sozinho quando terminar.", kind.name()));
    } else {
        set_status("Não consegui abrir a janela de login.");
    }
}

fn open_key(kind: Kind) {
    with(|state| {
        state.keying = Some(kind);
        state.key_note = String::new();
    });
    put(KEY_FIELD, "");
    show_tab(KEY);
}

fn note(text: &str) {
    with(|state| state.key_note = text.into());
    refresh();
}

/// The key is seen by the service before it is kept.
fn begin_key() {
    let Some((kind, tell, folder)) = with(|state| Some((state.keying?, state.tell.clone(), state.folder.clone()))).flatten() else { return };
    let key = text_of(KEY_FIELD);
    if let Err(why) = free::fits(kind, &key) {
        return note(&format!("Não salvei: {why}."));
    }
    note("Testando a chave…");
    std::thread::spawn(move || {
        let result = free::check(&folder, kind, &key);
        let _ = tell.send(ToWindow::Checked(kind, key, result));
    });
}

pub fn end_key(kind: Kind, key: &str, result: Result<(), String>) {
    let folder = data_folder();
    match result.and_then(|()| free::keep(&folder, kind, key)) {
        Ok(()) => {
            // It is not left where other programs could read it.
            if matches!(assistente::clip::read(), Ok(Some(text)) if text.trim() == key.trim()) {
                let _ = assistente::clip::write("");
            }
            put(KEY_FIELD, "");
            NEW_KEY.store(true, Ordering::Relaxed);
            with(|state| {
                state.keying = None;
                state.off.retain(|other| *other != kind);
            });
            save();
            hear_again();
            show_tab(MINDS);
            set_status(&format!("Chave do {} testada e guardada, cifrada, só neste PC.", kind.name()));
        }
        Err(why) => note(&format!("Não salvei: {why}.")),
    }
}

/// The name changed, by voice or here.
pub fn renamed() {
    let name = with(|state| {
        state.words = if state.mode == Mode::Idle { idle_words(state) } else { std::mem::take(&mut state.words) };
        state.kept.name.clone()
    });
    put(NAME_FIELD, &name.unwrap_or_default());
    refresh();
}

fn called() -> String {
    with(|state| state.kept.name.clone()).filter(|name| !name.is_empty()).unwrap_or("Assistente".into())
}

/// How it hears now: always, by the name, or not at all.
fn hears() -> usize {
    with(|state| if state.mic.is_none() && !state.want_mic { 2 } else { usize::from(!state.kept.wake.is_empty()) }).unwrap_or(2)
}

/// `true` when the button is of this file.
pub fn press(id: i32) -> bool {
    let index = |first: i32| usize::try_from(id - first).ok().filter(|index| *index < usage::KINDS.len());
    if let Some(kind) = index(MAIN).map(|index| usage::KINDS[index]) {
        let account = with(|state| state.accounts[(id - MAIN) as usize].clone());
        match account {
            _ if !plan(kind) => open_key(kind),
            Some(Account::Missing) => sign(kind, true),
            _ => sign(kind, false),
        }
        return true;
    }
    if let Some(kind) = index(DROP).map(|index| usage::KINDS[index]) {
        drop_account(kind);
        return true;
    }
    if let Some(kind) = index(USES).map(|index| usage::KINDS[index]) {
        with(|state| if state.off.contains(&kind) { state.off.retain(|other| *other != kind) } else { state.off.push(kind) });
        hear_again();
        save();
        dress_accounts();
        return true;
    }
    if let Some((_, _, text)) = IDEAS.into_iter().find(|(other, ..)| *other == id) {
        put(INPUT, text);
        send_from(INPUT);
        return true;
    }
    if let Some(way) = HEARS.iter().position(|other| *other == id) {
        if way == 1 && with(|state| state.kept.name.is_empty()) == Some(true) {
            set_status("Primeiro escreva um nome e clique em Salvar nome.");
            return true;
        }
        if way < 2 {
            apply(Extra::ByName(way == 1));
        }
        if (way == 2) == with(|state| state.mic.is_some()).unwrap_or(false) {
            set_mic(way < 2);
        }
        HEARS.into_iter().for_each(repaint);
        return true;
    }
    if let Some(tone) = TONES.iter().position(|other| *other == id) {
        with(|state| state.tone = tone);
        save();
        change_theme();
        refresh();
        return true;
    }
    match id {
        SHUT => super::command(CANCEL, 0),
        SHRINK => {
            if let Some(panel) = with(|state| state.panel) {
                // SAFETY: our own window.
                let _ = unsafe { ShowWindow(panel, SW_MINIMIZE) };
            }
        }
        COPY => {
            let done = assistente::clip::write(&text_of(LOG)).is_ok();
            set_status(if done { "Conversa copiada." } else { "Não consegui copiar." });
        }
        KEY_BACK => show_tab(MINDS),
        KEY_SITE => {
            if let Some(kind) = with(|state| state.keying).flatten() {
                open_site(connect::page(kind).0);
            }
        }
        KEY_PASTE => match assistente::clip::read() {
            Ok(Some(text)) => {
                put(KEY_FIELD, text.trim());
                note("");
            }
            _ => note("Não há nada copiado."),
        },
        KEY_SAVE => begin_key(),
        NAME_SAVE => {
            let name = text_of(NAME_FIELD);
            if name.is_empty() {
                with(|state| {
                    (state.kept.name, state.kept.wake) = (String::new(), String::new());
                    state.kept.save();
                });
                renamed();
                set_status("Voltei a me chamar Assistente.");
            } else if let Some(extra) = extras::parse(&format!("seu nome agora é {name}"), clock()) {
                apply(extra);
            }
        }
        ALONE => apply(Extra::Alone(with(|state| !state.alone) == Some(true))),
        REPORT => apply(Extra::Report),
        UPDATE => apply(Extra::Update),
        EXTENSION => apply(Extra::Extension),
        _ => return false,
    }
    true
}

fn drop_account(kind: Kind) {
    let Some((panel, folder)) = with(|state| (state.panel, state.folder.clone())) else { return };
    match kind {
        Kind::ChatGpt | Kind::Claude => return open_site(connect::page(kind).0),
        Kind::Grok => {
            assistente::grok::sign_out(&folder);
            set_status("Saí da sua conta do Grok neste programa.");
        }
        _ => {
            let text = format!("Excluir a chave do {} deste PC?\n\nPara cancelar a chave de vez, apague também no site do serviço.", kind.name());
            if message(Some(panel), &text, MB_YESNO | MB_ICONQUESTION) != IDYES {
                return;
            }
            let gone = free::forget(&folder, kind);
            set_status(&if gone { format!("Chave do {} excluída.", kind.name()) } else { "Não consegui excluir a chave.".into() });
        }
    }
    NEW_KEY.store(true, Ordering::Relaxed);
    hear_again();
    look_at_accounts();
}

fn open_site(address: &str) {
    let system = std::env::var_os("SYSTEMROOT").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
    if std::process::Command::new(system.join(r"System32\rundll32.exe")).args(["url.dll,FileProtocolHandler", address]).spawn().is_err() {
        set_status("Não consegui abrir o navegador.");
    }
}

// ---- Drawing -----------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    Page(usize),
    Strong,
    Plain,
    /// Something that is taken away.
    Away,
    Piece,
    Switch,
    Small,
    Talk,
    Shut,
    Shrink,
}

/// Drawings of one line, in a square of 20.
fn sign_of(c: &Canvas, page: usize, x: f32, y: f32, color: u32) {
    let line = |points: &[(f32, f32)]| c.lines(&points.iter().map(|(a, b)| (x + a, y + b)).collect::<Vec<_>>(), 1.7, color);
    match page {
        TALKS => line(&[(3.0, 4.0), (17.0, 4.0), (17.0, 14.0), (9.0, 14.0), (5.0, 17.5), (5.0, 14.0), (3.0, 14.0), (3.0, 4.0)]),
        MINDS => {
            c.ring(x + 10.0, y + 10.0, 3.0, 1.7, color);
            for (a, b) in [(3.5, 3.5), (16.5, 3.5), (3.5, 16.5), (16.5, 16.5)] {
                c.disc(x + a, y + b, 1.9, color);
                line(&[(10.0 + (a - 10.0) * 0.45, 10.0 + (b - 10.0) * 0.45), (10.0 + (a - 10.0) * 0.72, 10.0 + (b - 10.0) * 0.72)]);
            }
        }
        WITHOUT => line(&[(11.5, 2.0), (4.5, 11.0), (9.5, 11.0), (8.5, 18.0), (15.5, 8.5), (10.5, 8.5), (11.5, 2.0)]),
        TASKS => {
            line(&[(4.0, 6.5), (16.0, 6.5)]);
            line(&[(13.0, 3.5), (16.0, 6.5), (13.0, 9.5)]);
            line(&[(16.0, 13.5), (4.0, 13.5)]);
            line(&[(7.0, 10.5), (4.0, 13.5), (7.0, 16.5)]);
        }
        ALLOWED => {
            line(&[(10.0, 2.0), (16.5, 4.5), (16.5, 10.0), (10.0, 18.0), (3.5, 10.0), (3.5, 4.5), (10.0, 2.0)]);
            line(&[(7.0, 9.0), (9.2, 11.2), (13.2, 6.8)]);
        }
        _ => {
            for (row, dot) in [(5.0, 13.0), (10.0, 6.5), (15.0, 12.0)] {
                line(&[(3.0, row), (17.0, row)]);
                c.disc(x + dot, y + row, 2.5, color);
            }
        }
    }
}

fn logo(c: &Canvas, x: f32, y: f32, size: f32) {
    let a = area(x, y, size, size);
    c.blend(a, size * 0.3, ORANGE, 0xFFFF_5B3A);
    let k = size / 38.0;
    let (px, py) = (x + 10.5 * k, y + 9.0 * k);
    c.shape(&[(px, py), (px + 6.0 * k, py + 18.0 * k), (px + 9.2 * k, py + 10.4 * k), (px + 17.0 * k, py + 7.8 * k)], 1.8 * k, WHITE);
}

/// What is behind a control.
fn under(id: i32, theme: Theme) -> u32 {
    let services = MAIN..USES + 10;
    if TABS.contains(&id) {
        theme.side
    } else if id == SEND {
        theme.field
    } else if services.contains(&id)
        || HEARS.contains(&id)
        || TONES.contains(&id)
        || SPEEDS.contains(&id)
        || matches!(
            id,
            KEY_SITE
                | KEY_PASTE
                | KEY_SAVE
                | NAME_SAVE
                | CALL
                | SPEAK
                | ENGLISH
                | ALL
                | CAREFUL
                | ALONE
                | ROUTINES
                | GRANTS
                | ROUTINE_NEW
                | ROUTINE_SAVE
                | ROUTINE_REMOVE
                | ROUTINE_TEACH
                | ROUTINE_RUN
                | EXTENSION
        )
    {
        theme.card
    } else {
        theme.ground
    }
}

fn draw_button(info: &DRAWITEMSTRUCT) {
    let id = info.CtlID as i32;
    let hearing = hears();
    let Some((theme, scale, tab, plan, careful, speak, speed, call)) = with(|s| (s.theme, s.scale, s.tab, s.plan, s.careful, s.speak, s.speed, s.by_call)) else { return };
    let Some((alone, tone, off, mic, busy)) = with(|s| (s.alone, s.tone, s.off.clone(), s.mic.is_some(), s.busy || !s.reading.is_empty())) else { return };
    let mut buffer = [0_u16; 100];
    // SAFETY: reads the text of our own control.
    let length = unsafe { GetWindowTextW(info.hwndItem, &mut buffer) } as usize;
    let name = String::from_utf16_lossy(&buffer[..length]);
    let a = area(0.0, 0.0, info.rcItem.right as f32 / scale, info.rcItem.bottom as f32 / scale);
    let Some(c) = Canvas::new(a.w, a.h, scale) else { return };
    let index = |list: &[i32]| list.iter().position(|other| *other == id);
    let service = usize::try_from(id - USES).ok().filter(|index| *index < usage::KINDS.len());
    let tab = if tab == KEY { MINDS } else { tab };
    let (face, words, on) = if let Some(page) = index(&TABS) {
        (Face::Page(page), "", page == tab)
    } else if let Some(i) = index(&PLANS) {
        (Face::Piece, "", i == plan)
    } else if let Some(i) = index(&SPEEDS) {
        (Face::Piece, "", i == speed)
    } else if let Some(i) = index(&HEARS) {
        (Face::Piece, "", i == hearing)
    } else if let Some(i) = index(&TONES) {
        (Face::Piece, "", i == tone)
    } else if let Some(i) = service {
        (Face::Small, "", !off.contains(&usage::KINDS[i]))
    } else {
        match id {
            CALL => (Face::Switch, "Entende melhor e usa o limite de voz", call),
            ALL => (Face::Switch, "Só pagamento continua perguntando", ALLOW_ALL.load(Ordering::Relaxed)),
            CAREFUL => (Face::Switch, "Pede permissão antes de cada passo", careful),
            ALONE => (Face::Switch, "Só os comandos. Não gasta seus planos", alone),
            ENGLISH => (Face::Switch, "Aceita pedidos em inglês e em português", assistente::hearing::ENGLISH.load(Ordering::Relaxed)),
            SPEAK => (Face::Switch, "Lê a resposta em voz alta", speak),
            TALK => (Face::Talk, "", mic),
            SHUT => (Face::Shut, "", false),
            SHRINK => (Face::Shrink, "", false),
            SEND | ROUTINE_SAVE | KEY_SAVE | EXTENSION | NAME_SAVE => (Face::Strong, "", false),
            _ if (MAIN..MAIN + 10).contains(&id) => (if name.starts_with("Trocar") { Face::Plain } else { Face::Strong }, "", false),
            REMOVE | CLEAR | ROUTINE_REMOVE | QUIT => (Face::Away, "", false),
            _ if (DROP..DROP + 10).contains(&id) && matches!(name.as_str(), "Excluir" | "Sair") => (Face::Away, "", false),
            STOP_BUTTON if busy => (Face::Away, "", true),
            _ => (Face::Plain, "", false),
        }
    };
    let (focus, down) = (info.itemState.0 & ODS_FOCUS.0 != 0, info.itemState.0 & ODS_SELECTED.0 != 0);
    c.round(a.grow(1.0), 0.1, under(id, theme));
    let box_of = if matches!(face, Face::Piece) { a.grow(-2.0) } else { a.grow(-1.0) };
    let round = if a.h > 36.0 { 11.0 } else { 9.0 };
    let label = |text: &str, size: f32, color: u32| c.text(text, a, style(size, true).center(), color);
    match face {
        Face::Page(page) => {
            if on {
                c.blend(box_of, 11.0, 0x4DFF_8A1F, 0x14FF_8A1F);
                c.round(area(0.0, a.h / 2.0 - 11.0, 3.5, 22.0), 1.7, ORANGE);
            } else if down {
                c.round(box_of, 11.0, theme.key);
            }
            sign_of(&c, page, 14.0, a.h / 2.0 - 10.0, if on { ORANGE } else { theme.soft });
            c.text(&name, area(44.0, 0.0, a.w - 46.0, a.h), style(14.5, on), if on { theme.text } else { theme.soft });
        }
        Face::Strong => {
            c.blend(box_of, round, if down { DEEP } else { ORANGE }, if down { DEEP } else { 0xFFFF_6A2B });
            label(if id == NAME_SAVE { "Salvar" } else { &name }, if a.h > 36.0 { 14.5 } else { 13.0 }, INK);
        }
        Face::Plain => {
            c.round(box_of, round, theme.line);
            c.round(box_of.grow(-1.0), round - 1.0, if down { theme.line } else { theme.key });
            label(if id == STOP_BUTTON { "Parar" } else { &name }, if a.h > 36.0 { 14.5 } else { 13.0 }, theme.text);
        }
        Face::Away => {
            c.round(box_of, round, if on { RED } else { 0x66FF_6B6B });
            c.round(box_of.grow(-1.0), round - 1.0, under(id, theme));
            c.round(box_of.grow(-1.0), round - 1.0, if down || on { 0x33FF_6B6B } else { 0x14FF_6B6B });
            label(if id == STOP_BUTTON { "Parar" } else { &name }, if a.h > 36.0 { 14.5 } else { 13.0 }, if theme == look::DARK { 0xFFFF_9C9C } else { 0xFFB4_2525 });
        }
        Face::Piece => {
            c.round(a.grow(-1.0), 11.0, theme.line);
            c.round(box_of, 10.0, theme.field);
            if on {
                c.blend(box_of, 10.0, ORANGE, 0xFFFF_6A2B);
            }
            label(&name, 13.5, if on { INK } else { theme.text });
        }
        Face::Switch => {
            c.text(name.split(':').next().unwrap_or(&name), area(0.0, 2.0, a.w - 62.0, 22.0), style(14.5, true), theme.text);
            c.text(words, area(0.0, 22.0, a.w - 58.0, 20.0), style(12.5, false), theme.soft);
            rail(&c, a.w - 50.0, a.h / 2.0 - 13.0, 26.0, on, theme);
        }
        Face::Small => rail(&c, 2.0, 4.0, 22.0, on, theme),
        Face::Talk => {
            if on {
                c.blend(box_of, 14.0, ORANGE, 0xFFFF_5B3A);
            } else {
                c.round(box_of, 14.0, theme.line);
                c.round(box_of.grow(-1.0), 13.0, theme.key);
            }
            let (x, y) = (a.w / 2.0, a.h / 2.0);
            look::microphone(&c, x, y, if on { INK } else { theme.text });
            if !on {
                c.lines(&[(x - 8.0, y + 8.0), (x + 8.0, y - 8.0)], 1.8, theme.text);
            }
        }
        Face::Shut | Face::Shrink => {
            if down {
                c.round(box_of, 8.0, theme.key);
            }
            let (x, y) = (a.w / 2.0, a.h / 2.0);
            if face == Face::Shut {
                c.lines(&[(x - 5.0, y - 5.0), (x + 5.0, y + 5.0)], 1.6, theme.soft);
                c.lines(&[(x + 5.0, y - 5.0), (x - 5.0, y + 5.0)], 1.6, theme.soft);
            } else {
                c.lines(&[(x - 5.0, y + 1.0), (x + 5.0, y + 1.0)], 1.6, theme.soft);
            }
        }
    }
    if focus && !matches!(face, Face::Page(_)) {
        c.frame(a.grow(-1.5), round, 1.6, BLUE);
    }
    c.copy(info.hDC);
}

fn rail(c: &Canvas, x: f32, y: f32, h: f32, on: bool, theme: Theme) {
    let w = h * 1.75;
    let place = area(x, y, w, h);
    if on {
        c.blend(place, h / 2.0, ORANGE, 0xFFFF_6A2B);
    } else {
        c.round(place, h / 2.0, if theme == look::DARK { 0xFF3A_4860 } else { 0xFFA9_B4C6 });
    }
    c.disc(if on { x + w - h / 2.0 } else { x + h / 2.0 }, y + h / 2.0, h / 2.0 - 3.5, WHITE);
}

fn draw_row(info: &DRAWITEMSTRUCT) {
    let Some((theme, scale)) = with(|s| (s.theme, s.scale)) else { return };
    let r = info.rcItem;
    let a = area(0.0, 0.0, (r.right - r.left) as f32 / scale, (r.bottom - r.top) as f32 / scale);
    let Some(c) = Canvas::on(info.hDC, scale) else { return };
    let (x, y) = (r.left as f32 / scale, r.top as f32 / scale);
    c.round(area(x - 1.0, y - 1.0, a.w + 2.0, a.h + 2.0), 0.1, theme.card);
    if info.itemID == u32::MAX {
        return;
    }
    let mut buffer = [0_u16; 1_200];
    // SAFETY: the size is asked before, and the buffer is larger.
    let length = unsafe {
        let size = SendMessageW(info.hwndItem, LB_GETTEXTLEN, Some(WPARAM(info.itemID as usize)), None).0;
        if !(0..1_190).contains(&size) {
            return;
        }
        SendMessageW(info.hwndItem, LB_GETTEXT, Some(WPARAM(info.itemID as usize)), Some(LPARAM(buffer.as_mut_ptr() as isize))).0.max(0) as usize
    };
    let text = String::from_utf16_lossy(&buffer[..length]);
    let chosen = info.itemState.0 & ODS_SELECTED.0 != 0;
    let place = area(x + 4.0, y + 3.0, a.w - 8.0, a.h - 6.0);
    if chosen {
        c.round(place, 10.0, ORANGE);
        c.round(place.grow(-1.5), 9.0, theme.field);
    } else {
        c.round(place, 10.0, theme.field);
    }
    if info.CtlID as i32 == ROUTINES {
        sign_of(&c, TASKS, place.x + 10.0, place.y + place.h / 2.0 - 10.0, if chosen { ORANGE } else { theme.soft });
        c.text(&text, area(place.x + 38.0, place.y, place.w - 44.0, place.h), style(14.0, chosen), theme.text);
        return;
    }
    let (label, used) = text.split_once('\n').unwrap_or((&text, ""));
    sign_of(&c, ALLOWED, place.x + 14.0, place.y + place.h / 2.0 - 10.0, if chosen { ORANGE } else { GREEN });
    c.text(label, area(place.x + 46.0, place.y + 6.0, place.w - 60.0, 22.0), style(14.0, true), theme.text);
    c.text(used, area(place.x + 46.0, place.y + 27.0, place.w - 60.0, 20.0), style(12.5, false), theme.soft);
}

fn card(c: &Canvas, a: Area, theme: Theme) {
    c.round(a, 16.0, theme.line);
    c.round(a.grow(-1.0), 15.0, theme.card);
}

fn hole(c: &Canvas, a: Area, theme: Theme) {
    c.round(a, 12.0, theme.line);
    c.round(a.grow(-1.0), 11.0, theme.field);
}

fn title(c: &Canvas, text: &str, x: f32, y: f32, theme: Theme) {
    c.text(text, area(x, y, HALF - 36.0, 20.0), style(13.0, true), theme.soft);
}

fn paint(c: &Canvas) {
    let name = called();
    let Some((theme, tab, accounts, off, keying, key_note)) = with(|s| (s.theme, s.tab, s.accounts.clone(), s.off.clone(), s.keying, s.key_note.clone())) else { return };
    let Some((mic, wake, rules)) = with(|s| (s.mic.is_some(), s.kept.wake.clone(), s.grants.lock().map(|grants| grants.list().len()).unwrap_or(0))) else { return };
    c.round(area(-2.0, -2.0, WIDE + 4.0, HIGH + 4.0), 0.1, theme.ground);
    c.round(area(-2.0, -2.0, SIDE + 2.0, HIGH + 4.0), 0.1, theme.side);
    c.round(area(SIDE - 1.0, 0.0, 1.0, HIGH), 0.1, theme.line);
    // A glow behind the name, that fades to nothing.
    if theme == look::DARK {
        for step in 0..12 {
            c.disc(40.0, 44.0, 50.0 - step as f32 * 2.0, 0x05FF_8A1F);
        }
    }
    logo(c, 20.0, 24.0, 40.0);
    c.text(&name, area(72.0, 22.0, SIDE - 80.0, 24.0), style(17.0, true), theme.text);
    c.text("OSSK experimental", area(72.0, 45.0, SIDE - 80.0, 18.0), style(12.0, false), theme.soft);

    // How it hears, always in sight.
    let state = area(12.0, HIGH - 84.0, SIDE - 24.0, 68.0);
    card(c, state, theme);
    c.disc(state.x + 20.0, state.y + 24.0, 5.0, if mic { GREEN } else { theme.soft });
    let (first, second) = match (mic, wake.is_empty()) {
        (false, _) => ("Microfone desligado".to_string(), "Ctrl+Alt+V liga"),
        (true, true) => ("Ouvindo sempre".into(), "Ctrl+Alt+V desliga"),
        (true, false) => (format!("Diga \"{wake}\""), "Só ouço pelo nome"),
    };
    c.text(&first, area(state.x + 34.0, state.y + 13.0, state.w - 40.0, 22.0), style(13.5, true), theme.text);
    c.text(second, area(state.x + 34.0, state.y + 35.0, state.w - 40.0, 20.0), style(12.0, false), theme.soft);

    let page = if tab == KEY {
        format!("Chave do {}", keying.map_or("", Kind::name))
    } else {
        if tab == WITHOUT { "Comandos sem IA e extensão".into() } else { PAGES.iter().find(|(page, _)| *page == tab).map_or(String::new(), |(_, name)| (*name).into()) }
    };
    c.text(&page, area(LEFT, 14.0, ROOM - 100.0, 32.0), style(22.0, true), theme.text);
    match tab {
        TALKS => hole(c, INPUT_BOX, theme),
        MINDS => paint_minds(c, &accounts, &off, theme),
        KEY => paint_key(c, keying, &key_note, theme),
        SETTINGS => {
            card(c, area(LEFT, TOP, HALF, 314.0), theme);
            card(c, area(RIGHT, TOP, HALF, 250.0), theme);
            card(c, area(LEFT, TOP + 326.0, HALF, 84.0), theme);
            card(c, area(LEFT, TOP + 422.0, HALF, 54.0), theme);
            card(c, area(RIGHT, TOP + 262.0, HALF, 214.0), theme);
            title(c, "Nome do assistente", LEFT + 18.0, TOP + 14.0, theme);
            hole(c, NAME_BOX, theme);
            title(c, "Quando ouvir", LEFT + 18.0, TOP + 90.0, theme);
            title(c, "Velocidade das ações", RIGHT + 18.0, TOP + 170.0, theme);
            title(c, "Aparência", LEFT + 18.0, TOP + 334.0, theme);
            c.text(
                "Os textos da janela só vão para a IA quando o comando precisa dela. Não use com banco aberto.",
                area(LEFT + 18.0, TOP + 431.0, HALF - 36.0, 40.0),
                style(12.5, false).wrap(),
                theme.text,
            );
            title(c, "Suas regras, separadas por ponto e vírgula", RIGHT + 18.0, TOP + 274.0, theme);
            hole(c, RULES_BOX, theme);
        }
        TASKS => {
            card(c, area(LEFT, TOP, 230.0, HIGH - TOP - 24.0), theme);
            card(c, area(TASK_LEFT, TOP, TASK_ROOM, HIGH - TOP - 24.0), theme);
            for (text, y, h) in [("Nome", 14.0, 40.0), ("Outros nomes, separados por vírgula", 86.0, 40.0), ("Passos, um em cada linha", 158.0, 196.0)] {
                title(c, text, TASK_LEFT + 18.0, TOP + y - 2.0, theme);
                hole(c, area(TASK_LEFT + 18.0, TOP + y + 22.0, TASK_ROOM - 36.0, h), theme);
            }
            c.text(
                "Para usar, diga o nome da rotina. Cada passo é um comando sem IA, como \"abra o site UOL\".",
                area(TASK_LEFT + 18.0, HIGH - 72.0, TASK_ROOM - 36.0, 40.0),
                style(12.5, false).wrap(),
                theme.soft,
            );
        }
        ALLOWED => {
            card(c, area(LEFT, TOP, ROOM, 472.0), theme);
            if rules == 0 {
                c.text(
                    "Nada registrado. Quando você clicar em \"Permitir sempre\" em um cartão, a autorização aparece aqui.",
                    area(LEFT + 40.0, TOP + 200.0, ROOM - 80.0, 50.0),
                    style(14.0, false).wrap(),
                    theme.soft,
                );
            }
        }
        _ => paint_commands(c, theme),
    }
    c.frame(area(0.5, 0.5, WIDE - 1.0, HIGH - 1.0), 0.6, 1.0, theme.line);
}

fn paint_minds(c: &Canvas, accounts: &[Account; 7], off: &[Kind], theme: Theme) {
    c.text("Quem responde primeiro", area(LEFT, TOP, 206.0, 24.0), style(14.5, true), theme.text);
    c.text("Se falhar, a próxima assume", area(LEFT, TOP + 21.0, 206.0, 20.0), style(12.5, false), theme.soft);
    for (index, kind) in usage::KINDS.into_iter().enumerate() {
        let a = cell(index);
        card(c, a, theme);
        let (used, account) = (usage::of(kind), &accounts[index]);
        let ready = *account == Account::Ready;
        let failed = used.failure.as_ref().filter(|(_, when)| ready && usage::now().saturating_sub(*when) < 1_800);
        let (color, words) = match account {
            Account::Looking => (theme.soft, "Conferindo…".to_string()),
            Account::Missing => (theme.soft, "Falta o programa oficial neste PC. Instalo com 1 clique".into()),
            Account::Out(why) => (0xFFFF_C24B, capital(why)),
            Account::NoKey => (theme.soft, "Sem chave. É grátis e não pede cartão".into()),
            Account::Ready if off.contains(&kind) => (theme.soft, "Pausado: não uso até você ligar".into()),
            Account::Ready => match failed {
                Some((why, _)) => (0xFFFF_C24B, capital(why)),
                None => (GREEN, used.told()),
            },
        };
        c.disc(a.x + 20.0, a.y + 21.0, 5.0, color);
        c.text(kind.name(), area(a.x + 34.0, a.y + 9.0, 130.0, 24.0), style(15.0, true), theme.text);
        let tag = match kind {
            Kind::ChatGpt | Kind::Claude => "SEU PLANO",
            Kind::Grok => "SUA CONTA",
            _ => "GRÁTIS",
        };
        let w = c.measure(tag, 200.0, style(10.5, true)).0 + 14.0;
        let place = area(a.x + a.w - w - 14.0, a.y + 11.0, w, 19.0);
        let ink = if plan(kind) { BLUE } else { GREEN };
        c.round(place, 9.5, 0x2600_0000 | (ink & 0x00FF_FFFF));
        c.text(tag, place, style(10.5, true).center(), if theme == look::DARK { ink } else { theme.text });
        c.text(&words, area(a.x + 34.0, a.y + 32.0, a.w - 48.0, 34.0), style(12.0, false).wrap(), theme.soft);
        if let Some(bar) = used.bar().filter(|_| ready) {
            let rail = area(a.x + 14.0, a.y + a.h - 5.0, a.w - 28.0, 3.0);
            c.round(rail, 1.5, theme.key);
            c.blend(area(rail.x, rail.y, (rail.w * bar).max(3.0), rail.h), 1.5, if bar > 0.85 { RED } else { ORANGE }, if bar > 0.85 { RED } else { 0xFFFF_6A2B });
        }
    }
    let a = cell(7);
    c.round(a, 16.0, if theme == look::DARK { 0x662F_D08A } else { 0xFF9A_DDBF });
    c.round(a.grow(-1.0), 15.0, theme.card);
    c.text("Nenhuma API paga", area(a.x + 18.0, a.y + 9.0, a.w - 30.0, 24.0), style(15.0, true), theme.text);
    c.text(
        "Uso o limite normal dos seus planos e as chaves grátis, que se revezam. Se um limite acaba, passo para a próxima. Não cadastre cartão nos sites das chaves.",
        area(a.x + 18.0, a.y + 33.0, a.w - 32.0, 70.0),
        style(12.5, false).wrap(),
        theme.soft,
    );
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn paint_key(c: &Canvas, kind: Option<Kind>, note: &str, theme: Theme) {
    let Some(kind) = kind else { return };
    card(c, area(LEFT, 130.0, ROOM, 140.0), theme);
    card(c, area(LEFT, 284.0, ROOM, 250.0), theme);
    let step = |n: &str, text: &str, y: f32| {
        c.blend(area(LEFT + 24.0, y, 26.0, 26.0), 13.0, ORANGE, 0xFFFF_6A2B);
        c.text(n, area(LEFT + 24.0, y, 26.0, 26.0), style(13.5, true).center(), INK);
        c.text(text, area(LEFT + 62.0, y, ROOM - 86.0, 26.0), style(15.0, true), theme.text);
    };
    step("1", "Crie a chave no site", 146.0);
    c.text(connect::page(kind).1, area(LEFT + 62.0, 176.0, ROOM - 86.0, 24.0), style(13.5, false), theme.soft);
    step("2", "Cole a chave e salve", 300.0);
    c.text("Eu testo na hora. Ela fica cifrada, só neste PC, e nunca aparece na tela.", area(LEFT + 62.0, 330.0, ROOM - 86.0, 24.0), style(13.5, false), theme.soft);
    hole(c, KEY_BOX, theme);
    if !note.is_empty() {
        c.text(
            note,
            area(LEFT + 240.0, 434.0, ROOM - 264.0, 60.0),
            style(13.5, true).wrap(),
            if note.starts_with("Não") { if theme == look::DARK { 0xFFFF_9C9C } else { 0xFFB4_2525 } } else { theme.text },
        );
    }
    c.text("O serviço grátis pode guardar ou usar os textos da tela. Banco e governo nunca vão para ele.", area(LEFT + 24.0, 496.0, ROOM - 48.0, 24.0), style(12.5, false), theme.soft);
    c.text("Chaves pagas (Grok da xAI, OpenAI e Anthropic) são recusadas aqui. O Grok entra pela sua conta, na página anterior.", area(LEFT, 548.0, ROOM, 24.0), style(12.5, false), theme.soft);
}

fn paint_commands(c: &Canvas, theme: Theme) {
    const LIST: [(&str, &str); 6] = [
        ("Sites e pesquisa", "\"abra o UOL\" · \"pesquise tênis no Mercado Livre\" · \"como chegar em Salvador\" · \"previsão do tempo\""),
        ("Dentro da página", "\"clique em Entrar\" · \"escreva Ana no campo Nome\" · \"role para baixo\" · \"abra o primeiro vídeo\" · \"recuse os cookies\""),
        ("Abas e janelas", "\"feche a aba do Gmail\" · \"vá para a aba 3\" · \"Chrome na esquerda\" · \"minimize tudo\" · \"mova para a tela 2\""),
        ("Arquivos", "\"abra a pasta Downloads\" · \"organize os downloads\" · \"arraste o recibo para Clientes\" · \"desfaça\""),
        ("Computador", "\"aumente o volume\" · \"tire um print\" · \"bloqueie o computador\" · \"abra as configurações de som\""),
        ("Respostas e WhatsApp", "\"quanto é 15% de 300\" · \"que horas são\" · \"abra a conversa com a Marina\" · \"me lembre às 15h de ligar\""),
    ];
    for (index, (name, text)) in LIST.into_iter().enumerate() {
        let a = area(if index % 2 == 0 { LEFT } else { RIGHT }, TOP + 114.0 * (index / 2) as f32, HALF, 104.0);
        card(c, a, theme);
        c.round(area(a.x + 18.0, a.y + 17.0, 4.0, 14.0), 2.0, ORANGE);
        c.text(name, area(a.x + 30.0, a.y + 12.0, a.w - 40.0, 24.0), style(14.5, true), theme.text);
        c.text(text, area(a.x + 18.0, a.y + 38.0, a.w - 32.0, 62.0), style(12.5, false).wrap(), theme.soft);
    }
    let a = area(LEFT, TOP + 344.0, ROOM, HIGH - TOP - 368.0);
    let count = bridge::count();
    c.blend(a, 16.0, 0x80FF_8A1F, 0x803F_C1FF);
    c.round(a.grow(-1.0), 15.0, theme.card);
    c.disc(a.x + 24.0, a.y + 28.0, 5.0, if count > 0 { GREEN } else { theme.soft });
    let state = match count {
        0 => "Extensão do Chrome: desligada".to_string(),
        1 => "Extensão do Chrome: ligada em 1 perfil".into(),
        many => format!("Extensão do Chrome: ligada em {many} perfis"),
    };
    c.text(&state, area(a.x + 38.0, a.y + 15.0, a.w - 60.0, 26.0), style(15.5, true), theme.text);
    c.text(
        "Ela é a ponte direta com as páginas. Em vez de procurar os botões pela tela e mover o mouse, o assistente pede à extensão, que lê, clica e escreve dentro da página, em milésimos de segundo e mesmo com o Chrome atrás de outra janela.",
        area(a.x + 18.0, a.y + 46.0, a.w - 36.0, 54.0),
        style(12.5, false).wrap(),
        theme.soft,
    );
    c.text("Conversa só com este programa, dentro do seu PC. Não envia nada pela internet e não lê senhas.", area(a.x + 18.0, a.y + 100.0, a.w - 300.0, 40.0), style(12.5, false).wrap(), theme.soft);
}

// ---- Conversation ------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Who {
    Person,
    Assistant,
    Note,
}

/// The text of the conversation, cut in what each one said.
fn speeches(text: &str) -> Vec<(Who, String)> {
    text.split("\r\n\r\n")
        .filter(|part| !part.trim().is_empty())
        .map(|part| {
            let part = part.trim();
            if let Some(words) = part.strip_prefix("Você: ") {
                (Who::Person, words.into())
            } else if let Some(words) = part.strip_prefix("Assistente: ") {
                (Who::Assistant, words.into())
            } else {
                (Who::Note, part.into())
            }
        })
        .collect()
}

/// Draws the conversation from its end, and gives how tall it is.
fn paint_talk(c: &Canvas, list: &[(Who, String)], width: f32, height: f32, scrolled: f32, name: &str, theme: Theme) -> f32 {
    let kind = style(14.5, false).wrap();
    let most = width * 0.74;
    let sizes: Vec<(f32, f32)> = list.iter().map(|(who, text)| if *who == Who::Note { c.measure(text, width - 60.0, style(13.0, false).wrap()) } else { c.measure(text, most - 32.0, kind) }).collect();
    let label = |index: usize| list[index].0 == Who::Assistant && (index == 0 || list[index - 1].0 != Who::Assistant);
    let tall = |index: usize| match list[index].0 {
        Who::Note => sizes[index].1 + 12.0,
        _ => sizes[index].1 + 22.0 + if label(index) { 20.0 } else { 0.0 },
    };
    let total: f32 = (0..list.len()).map(|index| tall(index) + 10.0).sum::<f32>() + 8.0;
    let mut y = if total > height { height - total + scrolled } else { 0.0 };
    for (index, (who, text)) in list.iter().enumerate() {
        let h = tall(index);
        if y + h > 0.0 && y < height {
            let (w, th) = sizes[index];
            match who {
                Who::Note => c.text(text, area(4.0, y + 4.0, width - 60.0, th + 2.0), style(13.0, false).wrap(), theme.soft),
                Who::Person => {
                    let a = area(width - 14.0 - w - 32.0, y, w + 32.0, th + 22.0);
                    c.blend(a, 16.0, ORANGE, 0xFFFF_6A2B);
                    c.text(text, area(a.x + 16.0, a.y + 11.0, w + 2.0, th + 2.0), kind, INK);
                }
                Who::Assistant => {
                    let mut top = y;
                    if label(index) {
                        c.disc(8.0, y + 9.0, 4.0, ORANGE);
                        c.text(name, area(18.0, y, 200.0, 18.0), style(12.5, true), theme.soft);
                        top += 20.0;
                    }
                    let a = area(1.0, top, w + 32.0, th + 22.0);
                    c.round(a, 16.0, theme.line);
                    c.round(a.grow(-1.0), 15.0, theme.card);
                    c.text(text, area(a.x + 16.0, a.y + 11.0, w + 2.0, th + 2.0), kind, theme.text);
                }
            }
        }
        y += h + 10.0;
    }
    if total > height {
        let long = (height * height / total).max(34.0);
        let free = total - height;
        let at = (height - long) * (1.0 - scrolled / free);
        c.round(area(width - 6.0, at, 5.0, long), 2.5, theme.line);
    }
    total
}

fn size_of_window(window: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    // SAFETY: writes to a local value.
    let _ = unsafe { GetClientRect(window, &raw mut r) };
    (r.right, r.bottom)
}

fn scroll_talk(window: HWND, change: impl FnOnce(f32) -> f32) {
    let (w, h) = size_of_window(window);
    let list = speeches(&text_of(LOG));
    let Some((scale, theme, old)) = with(|s| (s.scale, s.theme, s.scrolled)) else { return };
    let (width, height) = (w as f32 / scale, h as f32 / scale);
    let Some(ruler) = Canvas::new(1.0, 1.0, scale) else { return };
    let total = paint_talk(&ruler, &list, width, height, 0.0, "", theme);
    let new = change(old).clamp(0.0, (total - height).max(0.0));
    with(|state| state.scrolled = new);
    repaint(CHAT);
}

pub unsafe extern "system" fn chat_window(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_PAINT => {
            let (width, height) = size_of_window(window);
            let list = speeches(&text_of(LOG));
            let name = called();
            let Some((scale, theme, scrolled)) = with(|s| (s.scale, s.theme, s.scrolled)) else { return LRESULT(0) };
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: paints our own window.
            unsafe {
                let dc = BeginPaint(window, &raw mut paint);
                let (wide, high) = (width as f32 / scale, height as f32 / scale);
                if let Some(c) = Canvas::new(wide, high, scale) {
                    c.round(area(-2.0, -2.0, wide + 4.0, high + 4.0), 0.1, theme.ground);
                    paint_talk(&c, &list, wide, high, scrolled, &name, theme);
                    c.copy(dc);
                }
                let _ = EndPaint(window, &raw const paint);
            }
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEWHEEL => scroll_talk(window, |old| old + f32::from((w.0 >> 16) as i16) * 0.6),
        WM_LBUTTONDOWN => {
            with(|state| state.hold = Some(((l.0 >> 16) as i16 as i32, state.scrolled)));
            // SAFETY: our own window.
            unsafe { SetCapture(window) };
        }
        WM_MOUSEMOVE => {
            if let Some(((from, old), scale)) = with(|state| state.hold.map(|hold| (hold, state.scale))).flatten() {
                let moved = ((l.0 >> 16) as i16 as i32 - from) as f32 / scale;
                scroll_talk(window, |_| old + moved);
            }
        }
        WM_LBUTTONUP => {
            with(|state| state.hold = None);
            // SAFETY: it was taken above.
            let _ = unsafe { ReleaseCapture() };
        }
        // SAFETY: the default answer of Windows.
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

// ---- Window ------------------------------------------------------------------

pub fn dye(dc: WPARAM, control: LPARAM) -> LRESULT {
    let Some((theme, ground, field)) = with(|state| (state.theme, state.ground, state.field)) else { return LRESULT(0) };
    // SAFETY: the context and the control come from Windows for this message.
    unsafe {
        let dc = HDC(dc.0 as *mut c_void);
        let id = GetDlgCtrlID(HWND(control.0 as *mut c_void));
        SetTextColor(dc, color(if id == STATUS { theme.soft } else { theme.text }));
        if matches!(id, GRANTS | ROUTINES) {
            SetBkColor(dc, color(theme.card));
            SetDCBrushColor(dc, color(theme.card));
            return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
        }
        let inside = id != STATUS && id != LOG;
        SetBkColor(dc, color(if inside { theme.field } else { theme.ground }));
        LRESULT(if inside { field.0 } else { ground.0 } as isize)
    }
}

pub unsafe extern "system" fn panel_window(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_TIMER => tick(),
        WM_HOTKEY => {
            if !show_bar(true) {
                talk()
            }
        }
        WM_COMMAND => command((w.0 & 0xFFFF) as i32, (w.0 >> 16) as u32),
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => return dye(w, l),
        WM_MEASUREITEM => {
            let scale = with(|state| state.scale).unwrap_or(1.0);
            // SAFETY: Windows gives a valid structure for this message.
            unsafe {
                let info = &mut *(l.0 as *mut MEASUREITEMSTRUCT);
                info.itemHeight = (if info.CtlID as i32 == ROUTINES { 48.0 } else { 60.0 } * scale) as u32;
            }
            return LRESULT(1);
        }
        WM_DRAWITEM => {
            // SAFETY: as above.
            let info = unsafe { &*(l.0 as *const DRAWITEMSTRUCT) };
            if matches!(info.CtlID as i32, GRANTS | ROUTINES) {
                draw_row(info)
            } else {
                draw_button(info)
            }
            return LRESULT(1);
        }
        WM_PAINT => {
            let Some(scale) = with(|state| state.scale) else {
                // SAFETY: the default answer of Windows.
                return unsafe { DefWindowProcW(window, message, w, l) };
            };
            let mut info = PAINTSTRUCT::default();
            // SAFETY: paints our own window.
            unsafe {
                let dc = BeginPaint(window, &raw mut info);
                if let Some(c) = Canvas::new(WIDE, HIGH, scale) {
                    paint(&c);
                    c.copy(dc);
                }
                let _ = EndPaint(window, &raw const info);
            }
        }
        WM_ERASEBKGND => return LRESULT(1),
        // The window has no bar of its own: its top moves it.
        WM_NCHITTEST => {
            // SAFETY: the default answer of Windows, and where our window is.
            unsafe {
                let place = DefWindowProcW(window, message, w, l);
                let mut r = RECT::default();
                let _ = GetWindowRect(window, &raw mut r);
                let scale = with(|state| state.scale).unwrap_or(1.0);
                let inside = i32::from((l.0 >> 16) as i16) - r.top < (72.0 * scale) as i32;
                return if place == LRESULT(HTCLIENT as isize) && inside { LRESULT(HTCAPTION as isize) } else { place };
            }
        }
        // A double click there would try to make it larger.
        WM_NCLBUTTONDBLCLK => {}
        WM_MOUSEWHEEL if with(|state| state.tab == TALKS) == Some(true) => {
            if let Some(chat) = item(CHAT) {
                // SAFETY: our own control.
                return unsafe { SendMessageW(chat, message, Some(w), Some(l)) };
            }
        }
        WM_SETTINGCHANGE => change_theme(),
        WM_CLOSE => {
            // SAFETY: our own window. The bar stays.
            let _ = unsafe { ShowWindow(window, SW_HIDE) };
        }
        WM_DESTROY => {
            // SAFETY: ends the loop of this thread.
            unsafe { PostQuitMessage(0) };
        }
        // SAFETY: the default answer of Windows.
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}
