//! Which window the person means, by name. Plain code, with no model.
use ossk_core_types::Rect;
use ossk_policy::dictionary::normalize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor {
    pub handle: isize,
    pub number: usize,
    pub primary: bool,
    pub whole: Rect,
    /// Without the task bar.
    pub work: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub handle: isize,
    pub title: String,
    pub process: String,
    pub monitor: usize,
    pub minimized: bool,
    pub maximized: bool,
    /// Entirely behind other windows.
    pub covered: bool,
    pub bounds: Rect,
    /// Folder of the profile of Chrome.
    pub profile: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub folder: String,
    pub name: String,
}

pub fn profiles(state: &str) -> Vec<Profile> {
    let Ok(state) = serde_json::from_str::<Value>(state) else { return Vec::new() };
    let Some(list) = state["profile"]["info_cache"].as_object() else { return Vec::new() };
    list.iter().map(|(folder, data)| Profile { folder: folder.clone(), name: data["name"].as_str().filter(|name| !name.is_empty()).unwrap_or(folder).into() }).collect()
}

/// Folder of the profile, from the command that opens the window again or from its
/// name in the task bar.
pub fn profile_folder(id: Option<&str>, command: Option<&str>) -> Option<String> {
    let folder = command.and_then(|command| command.split("--profile-directory=").nth(1)).map(|rest| match rest.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or_default(),
        None => rest.split(' ').next().unwrap_or_default(),
    });
    if let Some(folder) = folder.map(|folder| folder.trim_end_matches('"')).filter(|folder| !folder.is_empty()) {
        return Some(folder.into());
    }
    match id?.split('.').collect::<Vec<_>>()[..] {
        ["Chrome"] => Some("Default".into()),
        [.., last] => Some(last.strip_prefix("Profile").filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map_or(last.into(), |n| format!("Profile {n}"))),
        [] => None,
    }
}

fn covers(outer: &Rect, inner: &Rect) -> bool {
    let end = |r: &Rect| (r.x + r.width as i32, r.y + r.height as i32);
    outer.x <= inner.x && outer.y <= inner.y && end(outer).0 >= end(inner).0 && end(outer).1 >= end(inner).1
}

/// No point of a grid over the window is seen.
pub fn covered<'a>(window: &Rect, above: impl Iterator<Item = &'a Rect> + Clone) -> bool {
    const PARTS: i32 = 12;
    window.width > 0
        && window.height > 0
        && (0..PARTS * PARTS).all(|index| {
            let place = |start: i32, size: u32, part: i32| start + (size as i32 * (2 * part + 1)) / (2 * PARTS);
            let point = Rect { x: place(window.x, window.width, index % PARTS), y: place(window.y, window.height, index / PARTS), width: 0, height: 0 };
            above.clone().any(|other| covers(other, &point))
        })
}

/// The same relative place on another monitor, never larger than it.
pub fn moved(window: &Rect, from: &Rect, to: &Rect) -> Rect {
    let (width, height) = (window.width.min(to.width), window.height.min(to.height));
    let along = |start: i32, size: u32, from: (i32, u32), to: (i32, u32)| {
        let free = |whole: u32| whole.saturating_sub(size) as i32;
        let before = (start - from.0).clamp(0, free(from.1).max(0));
        to.0 + if free(from.1) > 0 { (i64::from(before) * i64::from(free(to.1)) / i64::from(free(from.1))) as i32 } else { free(to.1) / 2 }
    };
    Rect { x: along(window.x, width, (from.x, from.width), (to.x, to.width)), y: along(window.y, height, (from.y, from.height), (to.y, to.height)), width, height }
}

/// How a name sounds in Portuguese, so "João Victor" is "Joao Vitor".
pub fn sound(text: &str) -> String {
    let mut out = String::new();
    for word in normalize(text).split(' ').filter(|word| !word.is_empty()) {
        let word = word.replace("ct", "t").replace("ph", "f").replace("th", "t").replace("qu", "k").replace('y', "i").replace('w', "v").replace('z', "s").replace("ch", "x").replace('h', "");
        let word = word.replace(['c', 'q'], "k");
        let mut last = ' ';
        out.extend(word.chars().filter(|c| std::mem::replace(&mut last, *c) != *c));
        out.push(' ');
    }
    out.trim_end().into()
}

/// Pieces of text in the same height become one line of the main column.
pub fn join_lines(mut pieces: Vec<Rect>, area: &Rect) -> Vec<Rect> {
    let bottom = |r: &Rect| r.y + r.height as i32;
    pieces.retain(|r| r.width > 2 && (7..=120).contains(&r.height) && r.y >= area.y && bottom(r) <= bottom(area) && r.x >= area.x - 2 && r.x < area.x + area.width as i32);
    pieces.sort_by_key(|r| (r.y + r.height as i32 / 2, r.x));
    let mut lines: Vec<Rect> = Vec::new();
    for piece in pieces {
        let middle = piece.y + piece.height as i32 / 2;
        match lines.last_mut().filter(|line| middle >= line.y && middle < bottom(line)) {
            Some(line) => {
                let right = (line.x + line.width as i32).max(piece.x + piece.width as i32);
                let (top, low) = (line.y.min(piece.y), bottom(line).max(bottom(&piece)));
                line.x = line.x.min(piece.x);
                (line.width, line.y, line.height) = ((right - line.x) as u32, top, (low - top) as u32);
            }
            None => lines.push(piece),
        }
    }
    lines
}
