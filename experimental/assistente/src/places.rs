//! Which window the person means, by name. Plain code, with no model.
use crate::local::Screen;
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
    /// Other names that the person sees: of the account, or "Trabalho" in the button.
    pub also: Vec<String>,
    pub name: String,
}

pub fn profiles(state: &str) -> Vec<Profile> {
    let Ok(state) = serde_json::from_str::<Value>(state) else { return Vec::new() };
    let Some(list) = state["profile"]["info_cache"].as_object() else { return Vec::new() };
    list.iter()
        .map(|(folder, data)| {
            let text = |key: &str| data[key].as_str().filter(|text| !text.is_empty());
            let mut also: Vec<String> = ["gaia_name", "gaia_given_name", "enterprise_label"].iter().filter_map(|key| text(key)).map(Into::into).collect();
            // Chrome writes "Trabalho" in the button of an account of a company.
            if text("hosted_domain").is_some_and(|domain| domain != "NO_HOSTED_DOMAIN") {
                also.push("Trabalho".into());
            }
            Profile { folder: folder.clone(), name: text("name").unwrap_or(folder).into(), also }
        })
        .collect()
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

/// One letter of difference, for names that the voice got almost right.
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().min(b.len()) < 5 || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[start..].iter().rev().zip(b[start..].iter().rev()).take_while(|(x, y)| x == y).count();
    a.len() - start - end <= 1 && b.len() - start - end <= 1
}

/// The installed program with this name, and not a page that has it in the title.
pub fn find_program(name: &str, windows: &[Window]) -> Option<Window> {
    let of = |window: &&Window| {
        let known = PROGRAMS.iter().any(|(file, called)| *file == window.process.to_lowercase() && sound(name) == sound(called));
        !crate::guard::BROWSERS.contains(&window.process.to_lowercase().as_str()) && (known || fits(name, window.process.trim_end_matches(".exe").trim_end_matches(".EXE")) > 1)
    };
    windows.iter().filter(of).min_by_key(|window| (window.minimized, window.covered)).cloned()
}

/// Two words that the voice, or the person, may have changed: "caminho" and "caminhão",
/// "tirado" and "tirar".
pub fn akin(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let size = a.len().min(b.len());
    if size < 5 || a.len().abs_diff(b.len()) > 2 || a[0] != b[0] {
        return false;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (corner + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()] <= if size >= 7 { 2 } else { 1 }
}

/// Whether every word that was said is in the title, or begins one of its words.
pub fn resembles(wanted: &str, title: &str) -> bool {
    let (wanted, title) = (sound(wanted), sound(title));
    !wanted.is_empty() && wanted.split(' ').all(|word| title.split(' ').any(|other| other == word || (word.len() >= 3 && other.starts_with(word)) || near(word, other)))
}

/// How well a spoken name fits: 0 is not at all.
fn fits(wanted: &str, name: &str) -> u32 {
    let (wanted, name) = (sound(wanted), sound(name));
    if wanted.len() < 2 || name.is_empty() {
        0
    } else if wanted == name {
        5
    } else if wanted.replace(' ', "") == name.replace(' ', "") {
        4
    } else if name.starts_with(&format!("{wanted} ")) {
        3
    } else if near(&wanted, &name) || format!(" {name} ").contains(&format!(" {wanted} ")) {
        2
    } else {
        0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found<T> {
    None,
    One(T),
    /// More than one is plausible: the person has to say which.
    Many(Vec<T>),
}

impl<T> Found<T> {
    /// The first one, when any would do.
    pub fn first(self) -> Self {
        match self {
            Self::Many(mut list) if !list.is_empty() => Self::One(list.remove(0)),
            other => other,
        }
    }
}

fn best<T>(list: impl Iterator<Item = (u32, T)>) -> Found<T> {
    let mut found: Vec<(u32, T)> = list.filter(|(score, _)| *score > 0).collect();
    let top = found.iter().map(|(score, _)| *score).max().unwrap_or(0);
    found.retain(|(score, _)| *score == top);
    match found.len() {
        0 => Found::None,
        1 => Found::One(found.remove(0).1),
        _ => Found::Many(found.into_iter().map(|(_, item)| item).collect()),
    }
}

pub fn find_profile(name: &str, profiles: &[Profile]) -> Found<Profile> {
    let name = name.strip_prefix("perfil ").unwrap_or(name);
    // "João Vitor" is the profile called VITOR, before another one of an account of João.
    let words = sound(name);
    let mut own = profiles.iter().filter(|p| fits(name, &p.name) > 0 || (p.name.len() >= 4 && words.split(' ').any(|word| word == sound(&p.name))));
    if let (Some(profile), None) = (own.next(), own.next()) {
        return Found::One(profile.clone());
    }
    best(profiles.iter().map(|profile| (likeness(name, profile), profile.clone())))
}

/// Whether a spoken name is of the program of this window, and not of what it shows.
pub fn is_program(name: &str, window: &Window) -> bool {
    let known = PROGRAMS.iter().any(|(file, known)| *file == window.process && sound(known) == sound(name));
    let last = parts(&window.title).pop().unwrap_or_default();
    known
        || normalize(name).contains("perfil")
        || resembles(name, &last)
        || resembles(name, window.process.trim_end_matches(".exe"))
        || sound(&window.title) == sound(name)
        || (window.process == "explorer.exe" && fits(name, &window.title) > 0)
}

/// The name of the profile is worth a little more than the others.
fn likeness(name: &str, profile: &Profile) -> u32 {
    let other = profile.also.iter().map(|also| fits(name, also)).max().unwrap_or(0);
    (fits(name, &profile.name) * 2).max((other * 2).saturating_sub(1))
}

/// Names that people use for the programs, by file.
const PROGRAMS: [(&str, &str); 22] = [
    ("claude.exe", "claude"),
    ("claude.exe", "inteligencia artificial"),
    ("chatgpt.exe", "chatgpt"),
    ("foxitpdfreader.exe", "foxit"),
    ("chrome.exe", "chrome"),
    ("chrome.exe", "google chrome"),
    ("chrome.exe", "navegador"),
    ("msedge.exe", "edge"),
    ("firefox.exe", "firefox"),
    ("winword.exe", "word"),
    ("excel.exe", "excel"),
    ("powerpnt.exe", "powerpoint"),
    ("outlook.exe", "outlook"),
    ("olk.exe", "outlook"),
    ("notepad.exe", "bloco de notas"),
    ("explorer.exe", "explorador de arquivos"),
    ("explorer.exe", "explorador"),
    ("explorer.exe", "pasta"),
    ("whatsapp.exe", "whatsapp"),
    ("whatsapp.root.exe", "whatsapp"),
    ("calculatorapp.exe", "calculadora"),
    ("spotify.exe", "spotify"),
];

/// The window that the person names, by profile, program or title.
pub fn find_window(name: &str, windows: &[Window], profiles: &[Profile]) -> Found<Window> {
    let words = normalize(name);
    let browser = words.split(' ').any(|word| word == "chrome");
    let asked = match words.split_once("perfil ") {
        Some((_, rest)) => Some(rest.to_string()),
        None if browser => {
            let rest: Vec<&str> = words.split(' ').filter(|word| !matches!(*word, "chrome" | "google" | "do" | "da" | "de" | "o" | "no")).collect();
            (!rest.is_empty()).then(|| rest.join(" "))
        }
        None => None,
    };
    let of = |profile: &Profile| -> Vec<Window> { windows.iter().filter(|w| w.profile.as_deref().is_some_and(|folder| folder.replace(' ', "") == profile.folder.replace(' ', ""))).cloned().collect() };
    let one = |mut list: Vec<Window>| match list.len() {
        0 => Found::None,
        1 => Found::One(list.remove(0)),
        _ => Found::Many(list),
    };
    if let Some(asked) = asked {
        // Between two that fit about the same, the one that is open.
        let open: Vec<Profile> = profiles.iter().filter(|profile| !of(profile).is_empty()).cloned().collect();
        let top = |list: &[Profile]| list.iter().map(|profile| likeness(&asked, profile)).max().unwrap_or(0);
        let among = if top(&open) > 0 && top(&open) + 1 >= top(profiles) { &open[..] } else { profiles };
        return match find_profile(&asked, among) {
            Found::One(profile) => one(of(&profile)),
            Found::Many(profiles) => one(profiles.iter().flat_map(of).collect()),
            Found::None => Found::None,
        };
    }
    let program = |window: &Window| {
        let named = PROGRAMS.iter().any(|(file, name)| *file == window.process && sound(name) == sound(&words));
        if named { 5 } else { fits(&words, window.process.trim_end_matches(".exe")).min(4) }
    };
    // The last part of a title is the program: "Relatório - Word".
    let title = |window: &Window| fits(&words, &window.title).max(window.title.rsplit(['-', '–', '—']).next().map_or(0, |last| fits(&words, last).min(4)));
    let by_window = best(windows.iter().map(|window| (program(window).max(title(window)), window.clone())));
    if by_window != Found::None {
        return by_window;
    }
    match find_profile(&words, profiles) {
        Found::One(profile) => one(of(&profile)),
        Found::Many(profiles) => one(profiles.iter().flat_map(of).collect()),
        Found::None => Found::None,
    }
}

/// When the whole name is nowhere: "gestão whatsapp" is the program "Gestao Repassa".
/// The first words say more than the last ones.
pub fn find_loose(name: &str, windows: &[Window]) -> Found<Window> {
    let clean = normalize(name);
    let words: Vec<String> = clean.split(' ').filter(|word| word.len() >= 4 && !matches!(*word, "janela" | "programa" | "aplicativo" | "grupo" | "perfil" | "tela")).map(sound).collect();
    best(windows.iter().map(|window| {
        let names = format!(" {} {} ", sound(&window.title), sound(window.process.trim_end_matches(".exe")));
        let score = words.iter().enumerate().filter(|(_, word)| names.contains(&format!(" {word} "))).map(|(index, _)| 1 << (10_usize.saturating_sub(index))).sum::<u32>();
        (score, window.clone())
    }))
}

/// How close two names sound, from 0 to 100, whatever the spaces: "fox it" is the
/// beginning of "Foxit PDF Reader", and "cloud" is one letter away from "Claude".
fn closeness(said: &str, name: &str) -> u32 {
    let letters = |text: &str| sound(text).chars().filter(|c| *c != ' ').collect::<Vec<char>>();
    let (said, name) = (letters(said), letters(name));
    if said.len() < 3 || name.len() < 3 || said[0] != name[0] {
        return 0;
    }
    if name.starts_with(&said) {
        return 90;
    }
    if said.len() < 4 {
        return 0;
    }
    let mut row: Vec<usize> = (0..=name.len()).collect();
    for (i, x) in said.iter().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in name.iter().enumerate() {
            let next = (corner + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], next);
        }
    }
    // Any beginning of the name counts.
    let least = row[1..].iter().min().copied().unwrap_or(said.len());
    100 - (100 * least / said.len()).min(100) as u32
}

/// The open window whose name sounds like what was heard. Only for what can be undone.
pub fn find_near(name: &str, windows: &[Window], profiles: &[Profile]) -> Found<Window> {
    let clean = normalize(name);
    let words: Vec<&str> = clean.split(' ').filter(|word| !matches!(*word, "a" | "o" | "da" | "de" | "do" | "perfil" | "janela" | "programa" | "tela" | "aplicativo")).collect();
    let mut said = vec![words.join(" ")];
    said.extend(words.iter().filter(|word| words.len() > 1 && word.len() >= 3).map(|word| (*word).to_string()));
    best(windows.iter().map(|window| {
        let titles = parts(&window.title);
        let last = titles.len().saturating_sub(1);
        let titles = titles.iter().enumerate().filter(|(index, part)| *index == last || part.split_whitespace().count() <= 2).map(|(_, part)| part.as_str());
        let known = PROGRAMS.iter().filter(|(file, _)| *file == window.process.to_lowercase()).map(|(_, name)| *name);
        let program = window.process.trim_end_matches(".exe").trim_end_matches(".EXE");
        let folder = window.profile.as_ref().map(|folder| folder.replace(' ', ""));
        let profile = profiles.iter().find(|p| Some(p.folder.replace(' ', "")) == folder);
        let people = profile.into_iter().flat_map(|p| std::iter::once(p.name.as_str()).chain(p.also.iter().map(String::as_str)));
        let score = titles.chain(known).chain([program]).chain(people).flat_map(|name| said.iter().map(move |said| closeness(said, name))).max().unwrap_or(0);
        (if score >= 70 { score } else { 0 }, window.clone())
    }))
}

/// "Notícia | g1 - Google Chrome" has three.
pub fn parts(title: &str) -> Vec<String> {
    [" – ", " — ", " | ", " · "].iter().fold(title.to_string(), |title, mark| title.replace(mark, " - ")).split(" - ").map(Into::into).collect()
}

/// The window that the request names, by its program or a short part of its title. The
/// first name of the sentence is where the work begins.
/// "UOL" and https://noticias.uol.com.br/...
pub fn same_site(name: &str, address: &str) -> bool {
    let host = address.split("://").nth(1).unwrap_or(address).split(['/', '?', '#']).next().unwrap_or_default().to_lowercase();
    let name = normalize(name);
    let names: Vec<&str> = name.split(' ').filter(|word| word.len() > 1 && !matches!(*word, "site" | "do" | "da" | "de" | "das" | "dos" | "noticias" | "noticia" | "pagina" | "portal")).collect();
    !names.is_empty() && names.iter().all(|word| host.split('.').any(|part| part == *word))
}

pub fn mentioned(text: &str, windows: &[Window], profiles: &[Profile]) -> Option<Window> {
    let text = format!(" {} ", sound(text));
    let at = |name: &str| {
        let name = sound(name);
        (name.len() >= 4).then(|| text.find(&format!(" {name} "))).flatten()
    };
    let first = |window: &Window| {
        let titles = parts(&window.title);
        let titles = titles.iter().map(String::as_str).filter(|part| part.split_whitespace().count() <= 2);
        let known = PROGRAMS.iter().filter(|(file, _)| *file == window.process).map(|(_, name)| *name);
        let words = window.process.trim_end_matches(".exe").split([' ', '_', '-', '.']);
        let profile = profiles.iter().find(|p| Some(p.folder.replace(' ', "")) == window.profile.as_ref().map(|folder| folder.replace(' ', "")));
        let names = profile.into_iter().flat_map(|p| std::iter::once(p.name.as_str()).chain(p.also.iter().map(String::as_str)));
        titles.chain(known).chain(words).chain(names).filter_map(at).min()
    };
    let found: Vec<(usize, &Window)> = windows.iter().filter_map(|window| Some((first(window)?, window))).collect();
    let begin = found.iter().map(|(at, _)| *at).min()?;
    let list: Vec<Window> = found.into_iter().filter(|(at, _)| *at == begin).map(|(_, window)| window.clone()).collect();
    if let [one] = &list[..] { Some(one.clone()) } else { seen(&list).cloned() }
}

/// The only one that the person can see now.
pub fn seen(list: &[Window]) -> Option<&Window> {
    let mut seen = list.iter().filter(|window| !window.covered && !window.minimized);
    seen.next().filter(|_| seen.next().is_none())
}

/// What tells one window from another, in a short question.
pub fn label(window: &Window, profiles: &[Profile]) -> String {
    let profile = window.profile.as_ref().and_then(|folder| profiles.iter().find(|p| p.folder.replace(' ', "") == folder.replace(' ', "")));
    let title: String = window.title.trim_end_matches(" - Google Chrome").chars().take(40).collect();
    match profile {
        Some(profile) => format!("{} ({title})", profile.name),
        None => title,
    }
}

pub fn find_screen<'a>(screen: &Screen, from: usize, monitors: &'a [Monitor]) -> Result<&'a Monitor, String> {
    if monitors.len() < 2 {
        return Err("só encontrei uma tela ligada".into());
    }
    let current = monitors.iter().find(|m| m.number == from);
    let side = |left: bool| {
        let x = current.map_or(0, |m| m.whole.x);
        monitors.iter().filter(|m| if left { m.whole.x < x } else { m.whole.x > x }).min_by_key(|m| (m.whole.x - x).abs())
    };
    match screen {
        Screen::Number(n) => monitors.iter().find(|m| m.number == *n).ok_or(format!("não existe a tela {n}; tenho {}", monitors.len())),
        Screen::Other if monitors.len() > 2 => Err("tenho mais de duas telas; diga o número".into()),
        Screen::Other => monitors.iter().find(|m| m.number != from).ok_or("não achei outra tela".into()),
        Screen::Main => monitors.iter().find(|m| m.primary).ok_or("não achei a tela principal".into()),
        Screen::Left => side(true).ok_or("não há tela à esquerda dessa".into()),
        Screen::Right => side(false).ok_or("não há tela à direita dessa".into()),
    }
}

/// Pieces of text in the same height become one line of the main column.
pub fn join_lines(mut pieces: Vec<Rect>, area: &Rect) -> Vec<Rect> {
    let bottom = |r: &Rect| r.y + r.height as i32;
    pieces.retain(|r| r.width > 2 && (7..=120).contains(&r.height) && r.y >= area.y && bottom(r) <= bottom(area) && r.x >= area.x - 2 && r.x < area.x + area.width as i32);
    pieces.sort_by_key(|r| (r.y + r.height as i32 / 2, r.x));
    let mut rows: Vec<(Rect, Vec<Rect>)> = Vec::new();
    for piece in pieces {
        let middle = piece.y + piece.height as i32 / 2;
        match rows.last_mut().filter(|(line, _)| middle >= line.y && middle < bottom(line)) {
            Some((line, parts)) => {
                let right = (line.x + line.width as i32).max(piece.x + piece.width as i32);
                let (top, low) = (line.y.min(piece.y), bottom(line).max(bottom(&piece)));
                line.x = line.x.min(piece.x);
                (line.width, line.y, line.height) = ((right - line.x) as u32, top, (low - top) as u32);
                parts.push(piece);
            }
            None => rows.push((piece.clone(), vec![piece])),
        }
    }
    rows.retain_mut(|(line, parts)| !menu(line, parts, area));
    rows.into_iter().map(|(line, _)| line).collect()
}

/// Short words far from each other: the bar at the top of a site, not a text.
fn menu(line: &Rect, parts: &mut [Rect], area: &Rect) -> bool {
    parts.sort_by_key(|part| part.x);
    let (mut gaps, mut widest) = (0, 0);
    let (mut from, mut to) = (line.x, line.x);
    for part in parts {
        if part.x - to > line.height as i32 * 3 {
            gaps += 1;
            from = part.x;
        }
        to = to.max(part.x + part.width as i32);
        widest = widest.max(to - from);
    }
    gaps >= 2 && widest < area.width as i32 * 3 / 10
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_is_known_by_its_address() {
        let address = "https://noticias.uol.com.br/politica/x.ghtm";
        assert!(same_site("UOL", address) && same_site("das notícias do UOL", address));
        assert!(!same_site("Google", address) && !same_site("notícias", address) && !same_site("", address));
    }

    fn place(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect { x, y, width, height }
    }
    fn window(handle: isize, process: &str, title: &str, profile: Option<&str>) -> Window {
        Window { handle, title: title.into(), process: process.into(), monitor: 1, minimized: false, maximized: false, covered: false, bounds: place(0, 0, 9, 9), profile: profile.map(Into::into) }
    }
    fn people() -> Vec<Profile> {
        profiles(r#"{"profile":{"info_cache":{"Default":{"name":"Trabalho"},"Profile 1":{"name":"João Vitor"},"Profile 2":{"name":"João Pedro"}}}}"#)
    }

    #[test]
    fn a_name_that_was_misheard_finds_its_window() {
        let windows = [
            window(1, "claude.exe", "Projeto novo — Claude", None),
            window(2, "chrome.exe", "Agenda - Google Chrome", Some("Default")),
            window(3, "FoxitPDFReader.exe", "Diploma.pdf - Foxit PDF Reader", None),
            window(4, "Sistema Vendas.exe", "WhatsApp | Vendas", None),
        ];
        let found = |name: &str| match find_near(name, &windows, &people()) {
            Found::One(window) => window.handle,
            _ => 0,
        };
        for name in ["cloud", "claudio", "clau", "claudude cloud"] {
            assert_eq!(found(name), 1, "{name}");
        }
        for name in ["fox", "fox it", "fox it pdf", "fox 6 pdf", "foxy de pdf"] {
            assert_eq!(found(name), 3, "{name}");
        }
        assert_eq!((found("perfil trabalha"), found("vemdas")), (2, 4));
        for name in ["ya", "fa", "of the french", "especialidade", "acao", "relatorios", "calculadora"] {
            assert_eq!(found(name), 0, "{name}");
        }
    }

    #[test]
    fn reads_the_profile_that_chrome_tells_windows() {
        let command = |folder: &str| format!("\"C:\\chrome.exe\" --profile-directory={folder}");
        assert_eq!(profile_folder(Some("Chrome.UserData.Profile1"), Some(&command("\"Profile 1\""))), Some("Profile 1".into()));
        assert_eq!(profile_folder(Some("Chrome"), Some(&command("Default"))), Some("Default".into()));
        assert_eq!(profile_folder(Some("Chrome.UserData.Profile1"), None), Some("Profile 1".into()));
        assert_eq!(profile_folder(Some("Chrome"), None), Some("Default".into()));
        assert_eq!(profile_folder(None, None), None);
        assert!(profiles("nada").is_empty());
    }

    #[test]
    fn a_profile_has_the_names_that_the_person_sees() {
        let list = profiles(
            r#"{"profile":{"info_cache":{"Default":{"name":"Vértice","gaia_name":"Vértice Guincho","hosted_domain":"vertice.com"},"Profile 1":{"name":"VITOR","gaia_name":"João Vitor Ferreira","hosted_domain":"NO_HOSTED_DOMAIN"},"Profile 2":{"name":"Trabalho"}}}}"#,
        );
        let windows = [window(1, "chrome.exe", "G1 - Google Chrome", Some("Default")), window(2, "chrome.exe", "OpenAI - Google Chrome", Some("Profile 1"))];
        for (name, handle) in [("perfil Trabalho", 1), ("perfil Vértice", 1), ("perfil João Vitor", 2), ("perfil Vitor", 2)] {
            assert!(matches!(find_window(name, &windows, &list), Found::One(w) if w.handle == handle), "{name}");
        }
        assert!(matches!(find_profile("trabalho", &list), Found::One(p) if p.folder == "Profile 2"), "to open, the real name");
    }

    #[test]
    fn the_bar_of_a_site_is_not_a_line_to_read() {
        let area = place(0, 0, 1_440, 700);
        let bar = [place(170, 10, 44, 18), place(720, 8, 120, 24), place(1_080, 10, 60, 18), place(1_270, 10, 160, 18)];
        let text = [place(420, 100, 310, 20), place(420, 130, 300, 20)];
        assert_eq!(join_lines(bar.iter().chain(&text).cloned().collect(), &area), text);
    }

    #[test]
    fn a_tab_is_found_by_part_of_its_title() {
        assert!(resembles("Google Agenda", "Vértice - Agenda - Google Agenda"));
        assert!(resembles("sky", "Conheça o Skydive | OpenAI"));
        assert!(!resembles("agenda", "WhatsApp") && !resembles("", "WhatsApp"));
    }

    #[test]
    fn the_own_name_of_a_profile_comes_before_the_account() {
        let list = profiles(
            r#"{"profile":{"info_cache":{"Default":{"name":"Vértice"},"Profile 1":{"name":"VITOR","gaia_name":"Vitor Juiz"},"Profile 2":{"name":"SENAI","gaia_name":"João Vitor Ferreira"}}}}"#,
        );
        for (name, folder) in [("joão vitor", "Profile 1"), ("vitor", "Profile 1"), ("senai", "Profile 2"), ("vértice", "Default")] {
            assert!(matches!(find_profile(name, &list), Found::One(p) if p.folder == folder), "{name}");
        }
    }

    #[test]
    fn the_request_says_where_to_begin() {
        let list = profiles(r#"{"profile":{"info_cache":{"Default":{"name":"Vértice"},"Profile 1":{"name":"VITOR"}}}}"#);
        let windows = [
            window(1, "chrome.exe", "Lula anuncia Camilo Santana | G1 - Google Chrome", Some("Default")),
            window(2, "gestao repassa.exe", "WhatsApp | Gestão", None),
            window(3, "notepad.exe", "LEIA-ME - Bloco de Notas", None),
        ];
        let begin = |text: &str| mentioned(text, &windows, &list).map(|w| w.handle);
        assert_eq!(begin("apague as duas últimas mensagens do WhatsApp"), Some(2));
        assert_eq!(begin("copie o link do Chrome e cole no WhatsApp"), Some(1));
        assert_eq!(begin("no programa Gestão, abra o grupo Rascunho"), Some(2));
        assert_eq!(begin("resuma o bloco de notas"), Some(3));
        assert_eq!(begin("resuma o que está escrito para mim"), None);
    }

    #[test]
    fn a_name_that_sounds_the_same_is_the_same_profile() {
        let folder = |name: &str| match find_profile(name, &people()) {
            Found::One(profile) => profile.folder,
            other => format!("{other:?}"),
        };
        for name in ["joao vitor", "João Victor", "perfil joão vítor", "joao vito"] {
            assert_eq!(folder(name), "Profile 1", "{name}");
        }
        assert!(matches!(find_profile("joão", &people()), Found::Many(list) if list.len() == 2));
        assert_eq!(find_profile("maria", &people()), Found::None);
    }

    #[test]
    fn finds_the_window_by_profile_program_or_title() {
        let windows = [
            window(1, "whatsapp.root.exe", "WhatsApp", None),
            window(2, "chrome.exe", "Notícias - Google Chrome", Some("Default")),
            window(3, "chrome.exe", "Planilha do João Vitor - Google Chrome", Some("Default")),
            window(4, "chrome.exe", "E-mail - Google Chrome", Some("Profile 1")),
            window(5, "winword.exe", "Relatório - Word", None),
        ];
        let find = |name: &str| match find_window(name, &windows, &people()) {
            Found::One(window) => vec![window.handle],
            Found::Many(list) => list.iter().map(|w| w.handle).collect(),
            Found::None => vec![],
        };
        assert_eq!(find("chrome perfil joao vitor"), [4]);
        assert_eq!(find("perfil João Victor"), [4]);
        assert_eq!(find("chrome do joão vitor"), [4]);
        assert_eq!(find("whatsapp"), [1]);
        assert_eq!(find("word"), [5]);
        assert_eq!(find("relatorio"), [5]);
        assert_eq!(find("chrome"), [2, 3, 4], "asks which");
        let more = [window(7, "gestao repassa.exe", "Gestao Repassa", None), window(8, "chrome.exe", "WhatsApp - Google Chrome", Some("Default"))];
        assert!(matches!(find_loose("gestão whatsapp", &more), Found::One(w) if w.handle == 7));
        assert_eq!(find_loose("planilha de vendas", &more), Found::None);
        let mut behind = more[1].clone();
        behind.covered = true;
        assert_eq!(seen(&[more[0].clone(), behind]).map(|w| w.handle), Some(7));
        assert_eq!(seen(&more), None);
        assert_eq!(find("perfil trabalho"), [2, 3]);
        assert!(find("perfil joao pedro").is_empty(), "closed");
        assert!(find("photoshop").is_empty());
    }

    #[test]
    fn moves_between_monitors_and_knows_what_is_covered() {
        let (one, two) = (place(0, 0, 1920, 1040), place(1920, 0, 1366, 728));
        assert_eq!(moved(&place(0, 0, 800, 600), &one, &two), place(1920, 0, 800, 600));
        assert_eq!(moved(&place(1120, 440, 800, 600), &one, &two), place(1920 + 566, 128, 800, 600));
        assert_eq!(moved(&place(100, 100, 1800, 900), &one, &two), place(1920, 0, 1366, 728));
        assert!(covered(&place(10, 10, 100, 100), [place(0, 0, 60, 200), place(60, 0, 100, 200)].iter()));
        assert!(!covered(&place(10, 10, 100, 100), [place(0, 0, 90, 200)].iter()));
        let monitor = |number, x| Monitor { handle: number as isize, number, primary: x == 0, whole: place(x, 0, 1920, 1080), work: place(x, 0, 1920, 1040) };
        let screens = [monitor(1, 1920), monitor(2, 0)];
        let find = |screen, from| find_screen(&screen, from, &screens).map(|m| m.number);
        assert_eq!(find(Screen::Number(2), 1), Ok(2));
        assert_eq!(find(Screen::Other, 2), Ok(1));
        assert_eq!(find(Screen::Left, 1), Ok(2));
        assert_eq!(find(Screen::Main, 1), Ok(2));
        assert!(find(Screen::Right, 1).is_err() && find(Screen::Number(3), 1).is_err());
        assert!(find_screen(&Screen::Other, 1, &screens[..1]).is_err());
    }

    #[test]
    fn joins_the_words_of_a_line() {
        let area = place(0, 100, 600, 400);
        let lines = join_lines(vec![place(40, 130, 100, 20), place(145, 131, 200, 19), place(40, 160, 300, 20), place(40, 90, 300, 20), place(700, 130, 50, 20)], &area);
        assert_eq!(lines, [place(40, 130, 305, 20), place(40, 160, 300, 20)]);
    }

    #[test]
    fn closes_a_folder_by_its_name() {
        let window = |process: &str, title: &str| Window {
            handle: 1,
            title: title.into(),
            process: process.into(),
            profile: None,
            minimized: false,
            monitor: 0,
            maximized: false,
            covered: false,
            bounds: place(0, 0, 800, 600),
        };
        assert!(is_program("cofre ossk", &window("explorer.exe", "Cofre OSSK - File Explorer")));
        assert!(!is_program("cofre ossk", &window("chrome.exe", "Cofre OSSK - Drive - Google Chrome")));
    }
}
