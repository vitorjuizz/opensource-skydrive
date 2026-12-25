//! Mouse and keyboard, and the hooks that let the person take over at once.
use crate::agent::StopSignal;
use ossk_core_types::Rect;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static STOP: StopSignal = StopSignal::new();
/// True only while input is being sent.
static ACTING: AtomicBool = AtomicBool::new(false);
/// The person touched something during a step: the step ends, the task does not.
static TAKEN: AtomicBool = AtomicBool::new(false);
/// Moment of the last touch, in the clock of Windows.
static TOUCH: AtomicU64 = AtomicU64::new(0);
/// Moment of the last key of the person, in the same clock.
static TYPED: AtomicU64 = AtomicU64::new(0);
/// 0 slow, 1 normal, 2 fast.
pub static SPEED: AtomicI32 = AtomicI32::new(1);
static MOVED: AtomicI32 = AtomicI32::new(0);
static LAST_X: AtomicI32 = AtomicI32::new(0);
static LAST_Y: AtomicI32 = AtomicI32::new(0);
/// A card is waiting: Tab answers it, and does not reach the program below.
pub static CARD: AtomicBool = AtomicBool::new(false);
static CARD_TAB: AtomicBool = AtomicBool::new(false);
static LAST_ESC: AtomicU64 = AtomicU64::new(0);
/// Last physical release of the left button and last physical Enter or Space.
static CLICK: Mutex<Option<(Instant, i32, i32)>> = Mutex::new(None);
static PRESS: Mutex<Option<Instant>> = Mutex::new(None);

const MARK: usize = 0x4F53_534B;
/// Pixels of a hand on the mouse, more than a bump on the desk.
const TAKEOVER: i32 = 30;

pub fn press_age() -> Option<Duration> {
    PRESS.lock().ok()?.map(|at| at.elapsed())
}
pub fn last_click() -> Option<(Duration, i32, i32)> {
    CLICK.lock().ok()?.map(|(at, x, y)| (at.elapsed(), x, y))
}

unsafe extern "system" fn keyboard(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: Windows gives a valid structure for this hook while code >= 0.
        let key = unsafe { &*(data.0 as *const KBDLLHOOKSTRUCT) };
        let down = matches!(message.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if !key.flags.contains(LLKHF_INJECTED) && !key.flags.contains(LLKHF_LOWER_IL_INJECTED) && key.dwExtraInfo != MARK && down {
            let vk = key.vkCode as u16;
            if vk == VK_ESCAPE.0 {
                let now = u64::from(key.time) + 1;
                let before = LAST_ESC.swap(now, Ordering::Relaxed);
                if before != 0 && now.wrapping_sub(before) < 700 {
                    LAST_ESC.store(0, Ordering::Relaxed);
                    STOP.raise();
                }
            }
            if vk == VK_RETURN.0 || vk == VK_SPACE.0 {
                if let Ok(mut press) = PRESS.try_lock() {
                    *press = Some(Instant::now());
                }
            }
            if vk == VK_TAB.0 && CARD.load(Ordering::Relaxed) && !typing_within(1_500) {
                CARD_TAB.store(true, Ordering::Relaxed);
                return LRESULT(1);
            }
            TOUCH.store(key.time.into(), Ordering::Relaxed);
            TYPED.store(u64::from(key.time) + 1, Ordering::Relaxed);
            if ACTING.load(Ordering::Relaxed) {
                TAKEN.store(true, Ordering::Relaxed);
            }
        }
    }
    // SAFETY: passes the event on, as every hook has to.
    unsafe { CallNextHookEx(None, code, message, data) }
}

unsafe extern "system" fn mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: as above.
        let event = unsafe { &*(data.0 as *const MSLLHOOKSTRUCT) };
        if event.flags & (LLMHF_INJECTED | LLMHF_LOWER_IL_INJECTED) == 0 && event.dwExtraInfo != MARK {
            let (x, y) = (event.pt.x, event.pt.y);
            let moved = (x - LAST_X.swap(x, Ordering::Relaxed)).abs() + (y - LAST_Y.swap(y, Ordering::Relaxed)).abs();
            let kind = message.0 as u32;
            if kind == WM_LBUTTONUP {
                if let Ok(mut click) = CLICK.try_lock() {
                    *click = Some((Instant::now(), x, y));
                }
            }
            TOUCH.store(event.time.into(), Ordering::Relaxed);
            if ACTING.load(Ordering::Relaxed) && (kind != WM_MOUSEMOVE || MOVED.fetch_add(moved.min(200), Ordering::Relaxed) + moved.min(200) > TAKEOVER) {
                TAKEN.store(true, Ordering::Relaxed);
            }
        } else {
            LAST_X.store(event.pt.x, Ordering::Relaxed);
            LAST_Y.store(event.pt.y, Ordering::Relaxed);
        }
    }
    // SAFETY: as above.
    unsafe { CallNextHookEx(None, code, message, data) }
}

/// On the thread of the window, which has a message loop. Without both hooks the
/// person could not take over, so nothing may be sent.
pub fn install_hooks() -> bool {
    // SAFETY: both functions live as long as the program.
    unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), None, 0).is_ok() && SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0).is_ok() }
}

/// Marks the time in which the person can take over by touching anything.
struct Acting(u64);
impl Acting {
    fn begin(started: u64) -> Result<Self, String> {
        // A key still held by the person would mix with ours.
        let held = || [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_LBUTTON].iter().any(|key| unsafe { GetAsyncKeyState(key.0.into()) } < 0);
        let deadline = Instant::now() + Duration::from_secs(3);
        while held() {
            if Instant::now() > deadline {
                return Err("há uma tecla ou botão apertado".into());
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        MOVED.store(0, Ordering::Relaxed);
        TAKEN.store(false, Ordering::Relaxed);
        ACTING.store(true, Ordering::SeqCst);
        let acting = Self(started);
        acting.check()?;
        Ok(acting)
    }
    fn check(&self) -> Result<(), String> {
        if STOP.now() != self.0 {
            return Err("parado".into());
        }
        if TAKEN.load(Ordering::Relaxed) { Err("a pessoa assumiu".into()) } else { Ok(()) }
    }
    fn wait(&self, ms: u64) -> Result<(), String> {
        std::thread::sleep(Duration::from_millis(pace(ms)));
        self.check()
    }
}
impl Drop for Acting {
    fn drop(&mut self) {
        ACTING.store(false, Ordering::SeqCst);
    }
}

/// A pause in the speed that the person chose.
pub fn pace(ms: u64) -> u64 {
    match SPEED.load(Ordering::Relaxed) {
        0 => ms * 5 / 2,
        2 => ms / 10,
        _ => ms / 2,
    }
}

/// The hand of the person pressed Tab for the card.
pub fn card_tab() -> bool {
    CARD_TAB.swap(false, Ordering::Relaxed)
}

/// A key or a click also makes a short sound.
pub fn noisy() -> bool {
    typing_within(400) || last_click().is_some_and(|(age, _, _)| age < Duration::from_millis(400))
}

/// The person wrote something a moment ago.
pub fn typing() -> bool {
    typing_within(4_000)
}

fn typing_within(ms: u32) -> bool {
    let last = TYPED.load(Ordering::Relaxed);
    // SAFETY: only reads the clock that the hooks use.
    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
    last != 0 && now.wrapping_sub((last - 1) as u32) < ms
}

/// Lets the next window come to the front: Windows allows it only to who gave the
/// last input. This one does nothing.
pub fn nudge() {
    let _ = send(&[mouse_input(0, 0, 0, MOUSE_EVENT_FLAGS(0))]);
}

/// The keys of sound go to Windows, and not to the window in use.
pub fn sound(sound: crate::local::Sound) -> Result<(), String> {
    use crate::local::Sound;
    let (key, times) = match sound {
        Sound::Up => (VK_VOLUME_UP, 5),
        Sound::Down => (VK_VOLUME_DOWN, 5),
        Sound::Mute => (VK_VOLUME_MUTE, 1),
        Sound::Pause => (VK_MEDIA_PLAY_PAUSE, 1),
        Sound::Next => (VK_MEDIA_NEXT_TRACK, 1),
        Sound::Back => (VK_MEDIA_PREV_TRACK, 1),
    };
    for _ in 0..times {
        send(&[key_input(key, 0, false), key_input(key, 0, true)])?;
    }
    Ok(())
}

/// After a click in a card the hand still moves. Taking the mouse then would look
/// like the person taking it back.
pub fn rest() {
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        // SAFETY: only reads the clock that the hooks use.
        let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
        if now.wrapping_sub(TOUCH.load(Ordering::Relaxed) as u32) > 450 {
            return;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

pub fn taken() -> bool {
    TAKEN.load(Ordering::Relaxed)
}

/// See `agent::Desktop::yielded`.
pub fn yielded(started: u64) -> Option<bool> {
    if !TAKEN.swap(false, Ordering::Relaxed) {
        return None;
    }
    let deadline = Instant::now() + Duration::from_secs(45);
    while Instant::now() < deadline && STOP.now() == started {
        // SAFETY: only reads the clock that the hooks use.
        let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
        if now.wrapping_sub(TOUCH.load(Ordering::Relaxed) as u32) > 1_500 {
            return Some(true);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Some(false)
}

fn send(inputs: &[INPUT]) -> Result<(), String> {
    // SAFETY: the slice is valid and the size is the one of its items.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() { Ok(()) } else { Err("o Windows recusou o comando. O programa pode estar como administrador".into()) }
}

fn mouse_input(x: i32, y: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: x, dy: y, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: MARK } } }
}

fn key_input(key: VIRTUAL_KEY, unit: u16, up: bool) -> INPUT {
    let mut flags = if unit != 0 { KEYEVENTF_UNICODE } else { KEYBD_EVENT_FLAGS(0) };
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if matches!(key, VK_LWIN | VK_INSERT | VK_SNAPSHOT | VK_APPS | VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_DELETE) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: MARK } } }
}

fn move_to(x: i32, y: i32) -> Result<(), String> {
    // SAFETY: only reads the size of the desktop.
    let (left, top, width, height) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
    let scale = |value: i32, size: i32| ((i64::from(value) * 65_536 + 32_768) / i64::from(size.max(1))) as i32;
    send(&[mouse_input(scale(x - left, width), scale(y - top, height), 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK)])
}

pub fn click(started: u64, place: &Rect, double: bool, still_there: impl Fn() -> bool) -> Result<(), String> {
    let acting = Acting::begin(started)?;
    let target = center(place);
    let mut from = POINT::default();
    // SAFETY: writes to a local value.
    let _ = unsafe { GetCursorPos(&raw mut from) };
    // The pointer of the assistant already showed the way.
    let steps = if SPEED.load(Ordering::Relaxed) == 2 { 1 } else { 10 };
    for step in 1..=steps {
        move_to(from.x + (target.0 - from.x) * step / steps, from.y + (target.1 - from.y) * step / steps)?;
        acting.wait(12)?;
    }
    acting.wait(60)?;
    if !still_there() {
        return Err("outra janela entrou na frente".into());
    }
    for _ in 0..if double { 2 } else { 1 } {
        acting.check()?;
        // Together, so the button can never stay down.
        send(&[mouse_input(0, 0, 0, MOUSEEVENTF_LEFTDOWN), mouse_input(0, 0, 0, MOUSEEVENTF_LEFTUP)])?;
    }
    acting.wait(120)
}

pub fn center(place: &Rect) -> (i32, i32) {
    (place.x + place.width as i32 / 2, place.y + place.height as i32 / 2)
}

pub fn scroll(started: u64, target: (i32, i32), down: bool, amount: u32) -> Result<(), String> {
    let acting = Acting::begin(started)?;
    move_to(target.0, target.1)?;
    for _ in 0..amount {
        acting.wait(45)?;
        send(&[mouse_input(0, 0, if down { -120 } else { 120 }, MOUSEEVENTF_WHEEL)])?;
    }
    Ok(())
}

/// `soft` breaks the line with shift+enter: in a page, enter alone may send what was
/// written until there.
pub fn type_text(started: u64, text: &str, soft: bool, mut focused: impl FnMut() -> bool) -> Result<(), String> {
    let acting = Acting::begin(started)?;
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    for (index, character) in text.chars().enumerate() {
        acting.check()?;
        if index % 8 == 0 && !focused() {
            return Err("o foco mudou enquanto eu escrevia".into());
        }
        if character == '\n' {
            if soft {
                send(&[key_input(VK_SHIFT, 0, false), key_input(VK_RETURN, 0, false), key_input(VK_RETURN, 0, true), key_input(VK_SHIFT, 0, true)])?;
            } else {
                send(&[key_input(VK_RETURN, 0, false), key_input(VK_RETURN, 0, true)])?;
            }
        } else if !character.is_control() {
            let mut units = [0; 2];
            let mut inputs = Vec::with_capacity(4);
            for unit in character.encode_utf16(&mut units) {
                inputs.extend([key_input(VIRTUAL_KEY(0), *unit, false), key_input(VIRTUAL_KEY(0), *unit, true)]);
            }
            send(&inputs)?;
        }
        if index % 4 == 3 || character == '\n' {
            std::thread::sleep(Duration::from_millis(pace(12)));
        }
    }
    acting.wait(60)
}

/// Modifiers first, as `guard::known_keys` accepts them. Anything else is refused.
pub fn chord(keys: &str) -> Option<Vec<VIRTUAL_KEY>> {
    if !crate::guard::known_keys(keys) {
        return None;
    }
    keys.split('+')
        .map(|key| {
            Some(match key {
                "ctrl" => VK_CONTROL,
                "alt" => VK_MENU,
                "shift" => VK_SHIFT,
                "win" => VK_LWIN,
                "enter" => VK_RETURN,
                "tab" => VK_TAB,
                "esc" => VK_ESCAPE,
                "cima" => VK_UP,
                "baixo" => VK_DOWN,
                "esquerda" => VK_LEFT,
                "direita" => VK_RIGHT,
                "pageup" => VK_PRIOR,
                "pagedown" => VK_NEXT,
                "home" => VK_HOME,
                "end" => VK_END,
                "backspace" => VK_BACK,
                "delete" => VK_DELETE,
                "insert" => VK_INSERT,
                "espaco" => VK_SPACE,
                "printscreen" => VK_SNAPSHOT,
                "menu" => VK_APPS,
                "mais" => VK_OEM_PLUS,
                "menos" | "-" => VK_OEM_MINUS,
                "," => VK_OEM_COMMA,
                "." => VK_OEM_PERIOD,
                ";" | "/" => VK_OEM_2,
                _ if key.len() > 1 => VIRTUAL_KEY(VK_F1.0 - 1 + key.strip_prefix('f')?.parse::<u16>().ok()?),
                letter => VIRTUAL_KEY(letter.bytes().next()?.to_ascii_uppercase().into()),
            })
        })
        .collect()
}

pub fn key(started: u64, keys: &str) -> Result<(), String> {
    let chord = chord(keys).ok_or("essa tecla não é permitida")?;
    let acting = Acting::begin(started)?;
    // One call: a stop in the middle cannot leave a key down.
    let inputs: Vec<INPUT> = chord.iter().map(|key| key_input(*key, 0, false)).chain(chord.iter().rev().map(|key| key_input(*key, 0, true))).collect();
    send(&inputs)?;
    acting.wait(120)
}

/// Back to where the mouse of the person was, without a drag on the way.
pub fn put(x: i32, y: i32) {
    let _ = move_to(x, y);
}

/// Window at the top of the tree for a point of the screen.
pub fn window_at(x: i32, y: i32) -> HWND {
    // SAFETY: only reads which window is there.
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) }
}
