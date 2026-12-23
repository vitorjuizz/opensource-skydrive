//! Reading of a page: a smooth scroll without end, or an arrow that follows the
//! lines. It has its own thread, so any task and the typing of the person go on.
use crate::agent::StopSignal;
use crate::local::{Pace, Reading};
use crate::places::Window;
use crate::quiet::{Quiet, Scroller};
use ossk_core_types::Rect;
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// Pixels in a second.
const SPEEDS: [f64; 9] = [12.0, 20.0, 32.0, 48.0, 70.0, 100.0, 145.0, 210.0, 300.0];
const SLOW: usize = 1;
const NORMAL: usize = 3;
const FAST: usize = 5;
/// Seconds that a full line takes, in each of the speeds.
const LINES: [f64; 9] = [9.0, 7.0, 5.5, 4.5, 3.6, 2.9, 2.3, 1.8, 1.4];

pub enum Tell {
    /// Something the person has to know.
    Say(String),
    /// A short state for the bar.
    State(String),
    /// Where the arrow goes. `None` hides it.
    Line(Option<Rect>),
}

pub struct Order {
    pub reading: Reading,
    pub window: Option<Window>,
}

/// Starts the thread. It stops at each raise of the signal.
pub fn start(stop: &'static StopSignal, tell: impl Fn(Tell) + Send + 'static) -> Sender<Order> {
    let (send, orders) = channel();
    std::thread::spawn(move || {
        // SAFETY: COM of this thread, which ends with the program.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        match Quiet::new() {
            Ok(quiet) => Reader { quiet, stop, tell: Box::new(tell), page: None, speed: SLOW }.run(&orders),
            Err(error) => tell(Tell::Say(error)),
        }
    });
    send
}

struct Page {
    window: Window,
    address: Option<String>,
    scroller: Scroller,
    /// Exact position, in percent. Windows gives it back rounded.
    at: f64,
    last: Instant,
    /// Places asked in the last moments: the page answers a little late.
    trail: VecDeque<(Instant, f64)>,
    paused: bool,
    seen: u64,
    /// The line being read, and since when.
    line: Option<(Rect, Instant)>,
    /// The page does not tell its lines.
    blind: u32,
    arrow: bool,
}

impl Page {
    /// The wheel of the person wins: a place that was not asked here is theirs.
    fn follow(&mut self, now: f64, tolerance: f64) {
        while self.trail.len() > 1 && self.trail.front().is_some_and(|(time, _)| time.elapsed() > Duration::from_millis(1_500)) {
            self.trail.pop_front();
        }
        let from = self.trail.front().map_or(self.at, |(_, at)| *at);
        if now < from.min(self.at) - tolerance || now > from.max(self.at) + tolerance {
            self.at = now;
            self.trail.clear();
        }
    }
}

struct Reader {
    quiet: Quiet,
    stop: &'static StopSignal,
    tell: Box<dyn Fn(Tell) + Send>,
    page: Option<Page>,
    speed: usize,
}

fn without_mark(address: &str) -> &str {
    address.split('#').next().unwrap_or(address)
}

impl Reader {
    fn run(mut self, orders: &Receiver<Order>) {
        loop {
            let moving = self.page.as_ref().is_some_and(|page| !page.paused);
            match orders.recv_timeout(Duration::from_millis(if moving { 14 } else { 200 })) {
                Ok(order) => {
                    if let Err(error) = self.obey(&order) {
                        (self.tell)(Tell::Say(error));
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let stopped = self.page.as_ref().is_some_and(|page| page.seen != self.stop.now());
            if stopped {
                self.end();
            } else if let Err(why) = self.advance() {
                // It stays, paused, to be taken up again.
                self.pause();
                (self.tell)(Tell::Say(why));
            }
        }
    }

    fn end(&mut self) {
        self.page = None;
        (self.tell)(Tell::Line(None));
        (self.tell)(Tell::State(String::new()));
    }

    fn pause(&mut self) {
        if let Some(page) = &mut self.page {
            page.paused = true;
        }
        (self.tell)(Tell::State("Leitura em pausa".into()));
    }

    fn moving(&self) {
        let arrow = self.page.as_ref().is_some_and(|page| page.arrow);
        (self.tell)(Tell::State(format!("{} {} de {}", if arrow { "Lendo por linha" } else { "Rolando" }, self.speed + 1, SPEEDS.len())));
    }

    fn obey(&mut self, order: &Order) -> Result<(), String> {
        let missing = "Não há leitura em andamento. Diga \"role devagar\"";
        match order.reading {
            Reading::Start(pace) => {
                match pace {
                    Some(Pace::Slow) => self.speed = SLOW,
                    Some(Pace::Normal) => self.speed = NORMAL,
                    Some(Pace::Fast) => self.speed = FAST,
                    None => {}
                }
                self.open(order.window.as_ref(), false)?;
                self.moving();
            }
            Reading::Arrow => {
                self.open(order.window.as_ref(), true)?;
                self.moving();
                if self.next_line(1).is_err() {
                    return self.give_up();
                }
            }
            Reading::Pause => {
                if self.page.is_none() {
                    return Err(missing.into());
                }
                self.pause();
            }
            Reading::Resume => {
                self.same_page()?;
                let page = self.page.as_mut().ok_or(missing)?;
                // From where it is now: the person may have moved a little.
                if let Some((now, view)) = page.scroller.position() {
                    page.follow(now, 100.0 * 4.0 / hidden(page, view));
                }
                page.paused = false;
                page.last = Instant::now();
                if let Some((_, since)) = &mut page.line {
                    *since = Instant::now();
                }
                self.moving();
            }
            Reading::Slower | Reading::Faster => {
                if self.page.is_none() {
                    return Err(missing.into());
                }
                self.speed = if order.reading == Reading::Slower { self.speed.saturating_sub(1) } else { (self.speed + 1).min(SPEEDS.len() - 1) };
                self.moving();
            }
            Reading::NextLine | Reading::LineBefore => {
                let page = self.page.as_mut().ok_or(missing)?;
                page.arrow = true;
                if self.next_line(if order.reading == Reading::NextLine { 1 } else { -1 }).is_err() {
                    return self.give_up();
                }
            }
            Reading::End => self.end(),
        }
        Ok(())
    }

    /// The page in front, or the one that was named.
    fn open(&mut self, window: Option<&Window>, arrow: bool) -> Result<(), String> {
        // Another way of reading the same page keeps the place.
        let same = self.page.is_some() && window.is_none_or(|w| self.page.as_ref().is_some_and(|page| page.window.handle == w.handle));
        if same && self.same_page().is_ok() {
            if let Some(page) = &mut self.page {
                (page.arrow, page.paused, page.last) = (arrow, false, Instant::now());
                if !arrow {
                    page.line = None;
                    (self.tell)(Tell::Line(None));
                }
                return Ok(());
            }
        }
        let window = match window {
            Some(window) => window.clone(),
            None => {
                let front = crate::eyes::FRONT.load(std::sync::atomic::Ordering::Relaxed);
                let windows = crate::desk::windows();
                // The person may be writing in another program: then, the browser that is seen.
                let browser = |w: &&Window| ["chrome.exe", "msedge.exe"].contains(&w.process.as_str()) && !w.minimized && !w.covered;
                let front = windows.iter().find(|w| w.handle == front);
                front.filter(browser).or_else(|| windows.iter().find(browser)).or(front).cloned().ok_or("Não achei nenhuma página aberta")?
            }
        };
        if window.minimized {
            return Err("Essa janela está minimizada. Peça para mostrar antes de ler".into());
        }
        let root = HWND(window.handle as *mut _);
        // The tree of a page takes a moment to appear the first time.
        let until = Instant::now() + Duration::from_secs(4);
        let scroller = loop {
            let found = self.quiet.scrollers(root).unwrap_or_default().into_iter().find(|s| s.hidden().is_some() && s.bounds.height > 80);
            if let Some(found) = found {
                break found;
            }
            if Instant::now() > until {
                return Err("Não achei nada que role nessa página".into());
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        let address = (0..5).find_map(|turn| {
            std::thread::sleep(Duration::from_millis(turn * 60));
            self.quiet.page(root)?.1
        });
        let at = scroller.position().map_or(0.0, |(at, _)| at);
        self.page = Some(Page { window, address, scroller, at, last: Instant::now(), trail: VecDeque::new(), paused: false, seen: self.stop.now(), line: None, blind: 0, arrow });
        Ok(())
    }

    /// The tab, the page and what scrolls are still the ones where the reading was.
    fn same_page(&self) -> Result<(), String> {
        let page = self.page.as_ref().ok_or("Não há leitura em andamento. Diga \"role devagar\"")?;
        let root = HWND(page.window.handle as *mut _);
        let mut why = "";
        // One late or empty answer of the browser is not another page.
        for _ in 0..4 {
            let now = self.quiet.page(root);
            why = match (&now, &page.address) {
                (None, _) => "A aba da leitura fechou. Diga \"role devagar\" para começar em outra página",
                (Some((_, Some(now))), Some(before)) if without_mark(now) != without_mark(before) => {
                    "A página mudou, então não continuei. Volte à aba da leitura e diga \"continue\", ou diga \"role devagar\" para começar aqui"
                }
                _ if page.scroller.position().is_none() => "A página da leitura mudou. Diga \"role devagar\" para começar de novo",
                _ => return Ok(()),
            };
            std::thread::sleep(Duration::from_millis(120));
        }
        Err(why.into())
    }

    fn advance(&mut self) -> Result<(), String> {
        let speed = SPEEDS[self.speed];
        let Some(page) = self.page.as_mut().filter(|page| !page.paused) else { return Ok(()) };
        if page.arrow {
            let wait = page.line.as_ref().map_or(0.0, |(line, _)| LINES[self.speed] * (f64::from(line.width) / f64::from(page.scroller.bounds.width.max(1)) * 1.3).clamp(0.35, 1.0));
            if page.line.as_ref().is_some_and(|(_, since)| since.elapsed().as_secs_f64() < wait) {
                return Ok(());
            }
            if self.next_line(1).is_err() {
                self.give_up()?;
            }
            return Ok(());
        }
        let passed = page.last.elapsed().as_secs_f64().min(0.25);
        page.last = Instant::now();
        let gone = "A página da leitura mudou ou fechou. Quando voltar a ela, diga \"continue\"";
        let (now, view) = page.scroller.position().ok_or(gone)?;
        page.follow(now, 100.0 * 4.0 / hidden(page, view));
        if now >= 99.99 && page.at >= 99.99 {
            self.end();
            (self.tell)(Tell::Say("Cheguei ao fim da página.".into()));
            return Ok(());
        }
        page.at = (page.at + speed * passed / hidden(page, view) * 100.0).min(100.0);
        page.trail.push_back((Instant::now(), page.at));
        page.scroller.go(page.at).map_err(|_| gone.to_string())
    }

    /// Moves the arrow, and the page when the line is low.
    fn next_line(&mut self, way: i32) -> Result<(), String> {
        self.same_page()?;
        let root = self.page.as_ref().map(|page| HWND(page.window.handle as *mut _)).ok_or("sem página")?;
        for _ in 0..4 {
            let Some(page) = &mut self.page else { return Ok(()) };
            // The window may have moved to another place or monitor.
            page.scroller.refresh();
            let area = page.scroller.bounds.clone();
            // A line cut by the edge is not a line to read.
            let mut lines = self.quiet.lines(root, &area)?;
            lines.retain(|r| r.y > area.y + 1 && r.y + (r.height as i32) < area.y + area.height as i32 - 1);
            let middle = |r: &Rect| r.y + r.height as i32 / 2;
            let next = match &page.line {
                None => lines.first(),
                Some((now, _)) if way > 0 => lines.iter().find(|r| middle(r) > now.y + now.height as i32),
                Some((now, _)) => lines.iter().rev().find(|r| middle(r) < now.y),
            };
            let low = area.y + area.height as i32 * 65 / 100;
            let (at, view) = page.scroller.position().ok_or("sem página")?;
            let more = if way > 0 { at < 99.9 } else { at > 0.1 };
            if let Some(next) = next.filter(|r| way < 0 || r.y < low || !more) {
                page.line = Some((next.clone(), Instant::now()));
                page.blind = 0;
                (self.tell)(Tell::Line(Some(next.clone())));
                return Ok(());
            }
            if !more {
                self.end();
                (self.tell)(Tell::Say(if way > 0 { "Cheguei ao fim do texto." } else { "Já é a primeira linha." }.into()));
                return Ok(());
            }
            // Brings the text, and the line with it.
            let pixels = f64::from(area.height) * 0.45 * f64::from(way);
            let total = pixels / hidden(page, view) * 100.0;
            for step in 1..=20 {
                let part = 1.0 - (1.0 - f64::from(step) / 20.0).powi(3);
                page.scroller.go(at + total * part)?;
                std::thread::sleep(Duration::from_millis(14));
            }
            // The page tells its new place a little late.
            let goal = (at + total).clamp(0.0, 100.0);
            let mut after = at;
            for _ in 0..25 {
                std::thread::sleep(Duration::from_millis(30));
                after = page.scroller.position().ok_or("sem página")?.0;
                if (after - goal).abs() < 100.0 * 2.0 / hidden(page, view) {
                    break;
                }
            }
            page.at = after;
            let moved = ((after - at) / 100.0 * hidden(page, view)).round() as i32;
            if moved == 0 {
                return Err("não rolou".into());
            }
            if let Some((line, _)) = &mut page.line {
                line.y -= moved;
            }
        }
        Err("sem linhas".into())
    }

    /// Without safe lines, the smooth scroll goes on.
    fn give_up(&mut self) -> Result<(), String> {
        let Some(page) = &mut self.page else { return Ok(()) };
        page.blind += 1;
        if page.blind < 2 {
            page.line = page.line.take().map(|(line, _)| (line, Instant::now()));
            return Ok(());
        }
        (page.arrow, page.line, page.last) = (false, None, Instant::now());
        (self.tell)(Tell::Line(None));
        (self.tell)(Tell::Say("Não consigo ver as linhas desta página com segurança, então continuo só rolando.".into()));
        self.moving();
        Ok(())
    }
}

/// Pixels of content out of sight.
fn hidden(page: &Page, view: f64) -> f64 {
    (f64::from(page.scroller.bounds.height) * (100.0 - view) / view.max(0.01)).max(1.0)
}
