//! How the assistant looks: the bar at the top, its pointer, the card beside the
//! target, the answer and the drawing that explains. Nothing here acts.
use crate::draw::{Area, Canvas, area, style};

/// Room around each drawing for its shadow.
pub const EDGE: f32 = 26.0;
/// Height of the island, and where what belongs to it begins below.
pub const TALL: f32 = 36.0;
pub const BELOW: f32 = TALL + 10.0;
const ORANGE: u32 = 0xFFFF_8A1F;
const DEEP: u32 = 0xFFF5_7A00;
const INK: u32 = 0xFF1A_1205;
const NIGHT: u32 = 0xFF1B_1F24;
const WHITE: u32 = 0xFFFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Idle,
    Working,
    Waiting,
    Showing,
    Ended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Talk,
    Words,
    Close,
    Stop,
    More,
    DoIt,
    No,
    Once,
    Always,
}

pub struct Look {
    pub canvas: Canvas,
    pub parts: Vec<(Part, Area)>,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub ground: u32,
    pub field: u32,
    pub text: u32,
    pub soft: u32,
    pub line: u32,
    bar: u32,
    key: u32,
}
pub const LIGHT: Theme = Theme { ground: 0xFFF6_F8FA, field: WHITE, text: 0xFF17_1B21, soft: 0xFF56_606C, line: 0xFFDC_E2E8, bar: 0xF7FF_FFFF, key: 0xFFE9_EDF0 };
pub const DARK: Theme = Theme { ground: 0xFF17_1B21, field: 0xFF24_2A32, text: 0xFFF4_F5F7, soft: 0xFFB4_BCC7, line: 0xFF36_3D46, bar: 0xF712_161B, key: 0xFF2B_323C };

/// The microphone, as the bar shows it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Voice {
    pub on: bool,
    pub level: f32,
    /// The words are being said now: the end of them matters.
    pub words: bool,
}

fn wave(c: &Canvas, x: f32, y: f32, working: bool, level: f32, phase: f32) {
    for (i, tall) in [6.0, 10.0, 15.0, 10.0, 6.0].into_iter().enumerate() {
        let rest = if working { 0.55 + 0.22 * (phase * 5.0 - i as f32 * 0.9).sin() } else { 0.45 };
        let h = (tall * (rest + level * 0.8)).clamp(3.0, 18.0);
        c.round(area(x - 8.0 + i as f32 * 3.5, y - h / 2.0, 2.2, h), 1.1, INK);
    }
}

fn microphone(c: &Canvas, x: f32, y: f32, color: u32) {
    c.round(area(x - 3.0, y - 8.0, 6.0, 10.0), 3.0, color);
    c.curve(&[[x - 5.5, y - 1.0, x - 5.5, y + 6.2, x + 5.5, y + 6.2, x + 5.5, y - 1.0]], 1.5, color);
    c.lines(&[(x, y + 4.4), (x, y + 8.0)], 1.5, color);
}

/// What the hand of the person is doing on the island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Touch {
    pub over: bool,
    pub typing: bool,
}

const SMALL: f32 = 26.0;

pub fn bar(mode: Mode, words: &str, voice: Voice, touch: Touch, phase: f32, theme: Theme, scale: f32) -> Option<Look> {
    let kind = style(13.5, false);
    let ruler = Canvas::new(1.0, 1.0, scale)?;
    let mut words = words.to_string();
    if voice.words {
        while ruler.measure(&words, 4_000.0, kind).0 > 420.0 {
            let Some((_, rest)) = words.trim_start_matches("… ").split_once(' ') else { break };
            words = format!("… {rest}");
        }
    }
    let words = words.as_str();
    let least = if touch.typing { 330.0 } else { 170.0 };
    let text = (ruler.measure(words, 900.0, kind).0 + 4.0).clamp(least, 424.0);
    let act = "Faz para mim";
    let extra = match mode {
        Mode::Working | Mode::Waiting => SMALL + 6.0,
        Mode::Showing => ruler.measure(act, 300.0, kind).0 + 24.0 + 6.0,
        Mode::Idle | Mode::Ended => 0.0,
    };
    let inside = area(EDGE, EDGE, 16.0 + text + 8.0 + extra + SMALL + 5.0, TALL);
    let (width, height) = (inside.w + 2.0 * EDGE, TALL + 2.0 * EDGE);
    let c = Canvas::new(width, height, scale)?;
    let round = TALL / 2.0;
    if touch.over || touch.typing {
        c.round(inside.grow(2.0), round + 2.0, ORANGE);
    } else {
        c.round(inside.grow(1.0), round + 1.0, theme.line);
    }
    c.round(inside, round, if touch.typing { theme.field } else { theme.bar });
    let label = area(inside.x + 16.0, inside.y, text, TALL);
    if !touch.typing {
        c.text(words, label, kind, theme.text);
    }
    let top = inside.y + (TALL - SMALL) / 2.0;
    let mut parts = Vec::new();
    let x = label.x + text + 8.0;
    match mode {
        Mode::Working | Mode::Waiting => {
            let button = area(x, top, SMALL, SMALL);
            c.disc(x + 13.0, top + 13.0, 13.0, if theme == DARK { theme.key } else { NIGHT });
            c.round(area(x + 8.5, top + 8.5, 9.0, 9.0), 2.5, WHITE);
            parts.push((Part::Stop, button));
        }
        Mode::Showing => {
            let button = area(x, top, extra - 6.0, SMALL);
            c.round(button, 13.0, theme.key);
            c.text(act, button, kind.center(), theme.text);
            parts.push((Part::DoIt, button));
        }
        Mode::Idle | Mode::Ended => {}
    }
    let talk = area(x + extra, top, SMALL, SMALL);
    let (x, y) = (talk.x + 13.0, talk.y + 13.0);
    // Orange only while the microphone is open.
    if voice.on {
        c.disc(x, y, 13.0, ORANGE);
        wave(&c, x, y, mode == Mode::Working, voice.level, phase);
    } else {
        microphone(&c, x, y, theme.text);
    }
    if touch.over || touch.typing {
        let (right, left, y) = (inside.x + inside.w - 5.0, inside.x + 5.0, inside.y + 1.0);
        for x in [right, left] {
            c.disc(x, y, 10.0, theme.soft);
            c.disc(x, y, 9.0, theme.ground);
        }
        c.lines(&[(right - 3.5, y - 3.5), (right + 3.5, y + 3.5)], 1.6, theme.text);
        c.lines(&[(right + 3.5, y - 3.5), (right - 3.5, y + 3.5)], 1.6, theme.text);
        for i in 0..3 {
            c.disc(left - 4.0 + i as f32 * 4.0, y, 1.3, theme.text);
        }
        parts.push((Part::Close, area(right - 11.0, y - 11.0, 22.0, 22.0)));
        parts.push((Part::More, area(left - 11.0, y - 11.0, 22.0, 22.0)));
    }
    parts.push((Part::Talk, talk));
    parts.push((Part::Words, label));
    Some(Look { canvas: c, parts, width, height })
}

/// The shadow of the bar has its own window: around the bar the clicks of the
/// person have to reach the program below.
pub fn shade(bar: &Look, scale: f32) -> Option<Canvas> {
    let c = Canvas::new(bar.width, bar.height, scale)?;
    c.shadow(area(EDGE, EDGE, bar.width - 2.0 * EDGE, bar.height - 2.0 * EDGE), TALL / 2.0, 14.0);
    Some(c)
}

/// The pointer. Its middle is `POINTER` from the corner of the drawing.
pub const POINTER: f32 = 22.0;
pub fn pointer(scale: f32, big: f32) -> Option<Look> {
    let c = Canvas::new(66.0, 66.0, scale)?;
    c.disc(POINTER, POINTER, 12.0 + 6.0 * big, 0x30FF_8A1F);
    // The tip is in the middle of the halo; two short waves say whose hand it is.
    let hand = |by: f32| [(0.0, 0.0), (7.2, 22.5), (9.6, 11.6), (20.0, 8.2)].map(|(x, y)| (POINTER + x + by, POINTER + y + by));
    c.shape(&hand(1.2), 5.0, 0x3000_0000);
    c.shape(&hand(0.0), 5.0, WHITE);
    c.shape(&hand(0.0), 1.4, DEEP);
    for (reach, width) in [(24.0, 2.6), (30.0, 2.2)] {
        let r = reach + 1.5 * big;
        let arc = [[POINTER + r, POINTER + r * 0.62, POINTER + r * 0.97, POINTER + r * 0.8, POINTER + r * 0.8, POINTER + r * 0.97, POINTER + r * 0.62, POINTER + r]];
        c.curve(&arc, width + 2.2, WHITE);
        c.curve(&arc, width, DEEP);
    }
    Some(Look { canvas: c, parts: Vec::new(), width: 66.0, height: 66.0 })
}

/// A small arrow at the start of the line being read. Its tip is in the middle.
pub fn arrow(scale: f32) -> Option<Look> {
    let c = Canvas::new(44.0, 44.0, scale)?;
    let points = [(POINTER - 7.0, POINTER - 6.0), (POINTER, POINTER), (POINTER - 7.0, POINTER + 6.0)];
    c.lines(&points, 6.5, WHITE);
    c.lines(&points, 3.6, DEEP);
    Some(Look { canvas: c, parts: Vec::new(), width: 44.0, height: 44.0 })
}

pub fn answer(words: &str, scale: f32) -> Option<Look> {
    let kind = style(17.0, false).wrap();
    let (w, h) = Canvas::new(1.0, 1.0, scale)?.measure(words, 480.0, kind);
    let inside = area(EDGE, EDGE, w + 40.0, h.min(260.0) + 26.0);
    let (width, height) = (inside.w + 2.0 * EDGE, inside.h + 2.0 * EDGE);
    let c = Canvas::new(width, height, scale)?;
    c.shadow(inside, 20.0, 14.0);
    c.round(inside, 20.0, NIGHT);
    c.text(words, area(inside.x + 20.0, inside.y + 13.0, w + 2.0, h.min(260.0) + 2.0), kind, WHITE);
    Some(Look { canvas: c, parts: Vec::new(), width, height })
}

pub struct CardText<'a> {
    pub what: &'a str,
    pub why: &'a str,
    pub always: Option<&'a str>,
    pub seconds: u64,
    pub focus: Option<Part>,
}

pub fn card(text: &CardText, scale: f32) -> Option<Look> {
    let wide = 440.0;
    let (title, small) = (style(17.0, true).wrap(), style(13.0, false).wrap());
    let ruler = Canvas::new(1.0, 1.0, scale)?;
    let what = format!("Posso fazer isto? {}", text.what);
    let why = format!("Motivo do aviso: {}. Sem resposta em {} s, não faço.", text.why, text.seconds);
    let reach = match text.always {
        Some(label) => format!("“Permitir sempre” vale só para: {label}."),
        None => "Este tipo de ação pede permissão todas as vezes.".into(),
    };
    let heights = [ruler.measure(&what, wide - 40.0, title).1.min(150.0), ruler.measure(&why, wide - 40.0, small).1, ruler.measure(&reach, wide - 40.0, small).1.min(90.0)];
    let inside = area(EDGE, EDGE, wide, 20.0 + heights[0] + 8.0 + heights[1] + 14.0 + 46.0 + 12.0 + heights[2] + 16.0);
    let (width, height) = (inside.w + 2.0 * EDGE, inside.h + 2.0 * EDGE);
    let c = Canvas::new(width, height, scale)?;
    c.shadow(inside, 22.0, 18.0);
    c.round(inside, 22.0, NIGHT);
    let x = inside.x + 20.0;
    let mut y = inside.y + 20.0;
    c.text(&what, area(x, y, wide - 38.0, heights[0] + 2.0), title, WHITE);
    y += heights[0] + 8.0;
    c.text(&why, area(x, y, wide - 38.0, heights[1] + 2.0), small, 0xFFB4_BCC7);
    y += heights[1] + 14.0;
    let mut parts = Vec::new();
    let mut button = |part: Part, name: &str, place: Area, ground: u32, ink: u32| {
        if text.focus == Some(part) {
            c.round(place.grow(3.0), 26.0, WHITE);
        }
        c.round(place, 23.0, ground);
        c.text(name, place, style(15.0, true).center(), ink);
        parts.push((part, place));
    };
    if text.always.is_some() {
        button(Part::No, "Não", area(x, y, 76.0, 46.0), 0xFF36_3D46, WHITE);
        button(Part::Once, "Permitir uma vez", area(x + 86.0, y, 154.0, 46.0), ORANGE, INK);
        button(Part::Always, "Permitir sempre", area(x + 250.0, y, 150.0, 46.0), 0xFF36_3D46, WHITE);
    } else {
        button(Part::No, "Não", area(x, y, 120.0, 46.0), 0xFF36_3D46, WHITE);
        button(Part::Once, "Permitir uma vez", area(x + 130.0, y, 270.0, 46.0), ORANGE, INK);
    }
    y += 46.0 + 12.0;
    c.text(&reach, area(x, y, wide - 38.0, heights[2] + 2.0), small, 0xFFB4_BCC7);
    Some(Look { canvas: c, parts, width, height })
}

/// The circle, the arrow and the explanation. `target` and `screen` are in the
/// same units; the result says where its corner goes.
pub fn lesson(target: Area, screen: Area, words: &str, scale: f32) -> Option<(Look, f32, f32)> {
    let kind = style(17.0, true).wrap();
    let (w, h) = Canvas::new(1.0, 1.0, scale)?.measure(words, 290.0, kind);
    let ring = area(target.x - 14.0, target.y - 10.0, target.w + 28.0, target.h + 20.0);
    let (bw, bh) = (w + 42.0, h + 30.0);
    let right = ring.x + ring.w / 2.0 + 60.0 + bw < screen.x + screen.w - 10.0;
    let below = ring.y + ring.h + 66.0 + bh < screen.y + screen.h - 10.0;
    let bx = if right { ring.x + ring.w + 34.0 } else { ring.x - 34.0 - bw }.clamp(screen.x + 10.0, (screen.x + screen.w - 10.0 - bw).max(screen.x + 10.0));
    let by = if below { ring.y + ring.h + 46.0 } else { ring.y - 46.0 - bh }.max(screen.y + 10.0);
    let left = ring.x.min(bx) - EDGE;
    let top = ring.y.min(by) - EDGE;
    let (width, height) = ((ring.x + ring.w).max(bx + bw) + EDGE - left, (ring.y + ring.h).max(by + bh) + EDGE - top);
    let c = Canvas::new(width, height, scale)?;
    let r = area(ring.x - left, ring.y - top, ring.w, ring.h);
    let (mx, my, kx, ky) = (r.x + r.w / 2.0, r.y + r.h / 2.0, r.w * 0.28, r.h * 0.28);
    let (x1, y1) = (r.x + r.w, r.y + r.h);
    // Four curves that do not close exactly, as a hand does.
    c.curve(
        &[
            [mx + 5.0, r.y - 2.0, mx - kx, r.y - 4.0, r.x - 1.0, my - ky, r.x, my + 2.0],
            [r.x, my + 2.0, r.x + 1.0, my + ky + 2.0, mx - kx, y1 + 2.0, mx, y1],
            [mx, y1, mx + kx, y1 - 1.0, x1 + 1.0, my + ky, x1, my],
            [x1, my, x1 - 1.0, my - ky, mx + kx, r.y - 1.0, mx - 9.0, r.y + 2.0],
        ],
        4.5,
        ORANGE,
    );
    let bubble = area(bx - left, by - top, bw, bh);
    let side = if right { 1.0 } else { -1.0 };
    let down = if below { 1.0 } else { -1.0 };
    let from = (if right { bubble.x - 4.0 } else { bubble.x + bw + 4.0 }, if below { bubble.y + 18.0 } else { bubble.y + bh - 18.0 });
    let to = (mx + side * r.w * 0.40, if below { y1 + 9.0 } else { r.y - 9.0 });
    c.curve(&[[from.0, from.1, from.0 - side * 12.0, from.1 - down * 2.0, to.0 + side * 4.0, to.1 + down * 22.0, to.0, to.1]], 4.5, ORANGE);
    c.lines(&[(to.0 - side * 5.0, to.1 + down * 15.0), to, (to.0 + side * 14.0, to.1 + down * 9.0)], 4.5, ORANGE);
    c.shadow(bubble, 20.0, 12.0);
    c.round(bubble, 20.0, ORANGE);
    c.text(words, area(bubble.x + 21.0, bubble.y + 15.0, w + 2.0, h + 2.0), kind, INK);
    Some((Look { canvas: c, parts: Vec::new(), width, height }, left, top))
}

pub struct ButtonText<'a> {
    pub name: &'a str,
    pub note: &'a str,
    pub focus: bool,
    pub on: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Plain,
    Strong,
    Pill,
    Switch,
    Tab,
}

/// A button of the panel.
pub fn button(c: &Canvas, a: Area, face: Face, text: &ButtonText, theme: Theme) {
    let on = text.on == Some(true);
    c.round(a, 0.1, theme.ground);
    let radius = if matches!(face, Face::Switch) { 14.0 } else { a.h / 2.0 };
    if text.focus {
        c.round(a, radius, theme.text);
        c.round(a.grow(-2.0), radius, theme.ground);
    }
    let inner = a.grow(-3.0);
    match face {
        Face::Strong => c.round(inner, radius, ORANGE),
        Face::Plain => c.round(inner, radius, theme.key),
        Face::Tab if on => c.round(inner, radius, theme.text),
        Face::Pill => c.round(inner, radius, if on { theme.text } else { theme.key }),
        Face::Tab | Face::Switch => {}
    }
    match face {
        Face::Switch => {
            let (left, room) = (0.0, a.w - 64.0);
            c.text(text.name, area(a.x + left, a.y + 4.0, room, 22.0), style(15.0, true), theme.text);
            c.text(text.note, area(a.x + left, a.y + 25.0, room, 20.0), style(13.0, false), theme.soft);
            if face == Face::Switch {
                let rail = area(a.x + a.w - 52.0, a.y + a.h / 2.0 - 14.0, 48.0, 28.0);
                c.round(rail, 14.0, if on { 0xFFC2_5E00 } else { 0xFF7A_8592 });
                c.disc(rail.x + if on { 34.0 } else { 14.0 }, rail.y + 14.0, 10.0, WHITE);
            }
        }
        _ => {
            let ink = match face {
                Face::Strong => INK,
                Face::Tab | Face::Pill if on => theme.ground,
                _ => theme.text,
            };
            c.text(text.name, a, style(15.0, true).center(), ink);
        }
    }
}
