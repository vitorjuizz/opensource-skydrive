//! How much of each service was used, as this computer sees it: requests of the day, how
//! long the answers take, and what the service itself tells of the limit of the account.
//! No words of the person are kept.
use crate::brain::Kind;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const KINDS: [Kind; 7] = [Kind::ChatGpt, Kind::Claude, Kind::Grok, Kind::Gemini, Kind::Groq, Kind::Mistral, Kind::Router];

/// A part of the limit: how much is gone, of how many minutes, and when it starts again.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub used: f64,
    pub minutes: u64,
    pub again: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Use {
    day: u64,
    count: u64,
    pub ms: Option<u64>,
    pub windows: Vec<Window>,
    /// Requests left today, and of how many.
    pub left: Option<(u64, u64)>,
    /// The last failure, and when.
    pub failure: Option<(String, u64)>,
}

struct Book {
    file: PathBuf,
    /// Seconds from the clock of the world to the one of this computer.
    zone: i64,
    list: Vec<Use>,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

fn place(kind: Kind) -> usize {
    KINDS.iter().position(|other| *other == kind).unwrap_or(0)
}

fn day(zone: i64) -> u64 {
    now().saturating_add_signed(zone) / 86_400
}

pub fn begin(folder: &Path, zone: i64) {
    let file = folder.join("uso.json");
    let value: Value = std::fs::read(&file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default();
    let read = |kind: Kind| {
        let one = &value[kind.name()];
        Use { day: one["dia"].as_u64().unwrap_or(0), count: one["pedidos"].as_u64().unwrap_or(0), ms: one["ms"].as_u64(), ..Use::default() }
    };
    if let Ok(mut book) = BOOK.lock() {
        *book = Some(Book { file, zone, list: KINDS.map(read).to_vec() });
    }
}

fn change(kind: Kind, save: bool, work: impl FnOnce(&mut Use, i64)) {
    let Ok(mut book) = BOOK.lock() else { return };
    let Some(book) = book.as_mut() else { return };
    work(&mut book.list[place(kind)], book.zone);
    if save {
        let value: serde_json::Map<String, Value> =
            KINDS.iter().zip(&book.list).filter(|(_, one)| one.day > 0).map(|(kind, one)| (kind.name().into(), json!({"dia": one.day, "pedidos": one.count, "ms": one.ms}))).collect();
        let _ = std::fs::write(&book.file, Value::from(value).to_string());
    }
}

pub fn of(kind: Kind) -> Use {
    BOOK.lock().ok().and_then(|book| book.as_ref().map(|book| (book.list[place(kind)].clone(), book.zone))).map_or_else(Use::default, |(mut one, zone)| {
        if one.day != day(zone) {
            one.count = 0;
        }
        one
    })
}

pub fn answered(kind: Kind, time: Duration) {
    change(kind, true, |one, zone| {
        let today = day(zone);
        (one.count, one.day) = (if one.day == today { one.count + 1 } else { 1 }, today);
        let ms = time.as_millis() as u64;
        // The last ones weigh more.
        one.ms = Some(one.ms.map_or(ms, |old| (old * 2 + ms) / 3));
        one.failure = None;
    });
}

pub fn failed(kind: Kind, why: &str) {
    change(kind, false, |one, _| one.failure = Some((why.into(), now())));
}

pub fn left(kind: Kind, left: u64, most: u64) {
    change(kind, false, |one, _| one.left = Some((left, most)));
}

pub fn windows(kind: Kind, list: Vec<Window>) {
    change(kind, false, |one, _| one.windows = list);
}

/// What to expect before the first answer was measured, in milliseconds.
pub fn pace(kind: Kind) -> u64 {
    of(kind).ms.unwrap_or(match kind {
        Kind::Groq => 900,
        Kind::Gemini => 1_600,
        Kind::Mistral => 1_800,
        Kind::ChatGpt => 2_200,
        Kind::Claude => 2_600,
        Kind::Router => 4_000,
        Kind::Grok => 5_000,
    })
}

/// "5 h", "7 dias".
fn span(minutes: u64) -> String {
    match minutes {
        0 => "período".into(),
        1..=59 => format!("{minutes} min"),
        60..=2_879 => format!("{} h", (minutes + 30) / 60),
        _ => format!("{} dias", (minutes + 720) / 1_440),
    }
}

fn wait(again: u64) -> String {
    let left = again.saturating_sub(now()).div_ceil(60);
    match left {
        0 => "volta já".into(),
        1..=90 => format!("volta em {left} min"),
        91..=2_880 => format!("volta em {} h", (left + 30) / 60),
        _ => format!("volta em {} dias", (left + 720) / 1_440),
    }
}

impl Use {
    /// The part of the limit that is closest to the end, from 0 to 1.
    pub fn bar(&self) -> Option<f32> {
        let window = self.windows.iter().map(|window| window.used).fold(None, |most: Option<f64>, used| Some(most.map_or(used, |most| most.max(used))));
        window.map(|used| (used / 100.0) as f32).or(self.left.filter(|(_, most)| *most > 0).map(|(left, most)| 1.0 - left as f32 / most as f32)).map(|part| part.clamp(0.0, 1.0))
    }

    pub fn told(&self) -> String {
        if !self.windows.is_empty() {
            return self.windows.iter().map(|w| format!("{:.0}% de {} · {}", w.used, span(w.minutes), wait(w.again))).collect::<Vec<_>>().join("\n");
        }
        let mut said = match self.count {
            0 => "Nenhum pedido hoje".to_string(),
            1 => "1 pedido hoje".into(),
            many => format!("{many} pedidos hoje"),
        };
        if let Some((left, most)) = self.left {
            said = format!("{said} · restam {left} de {most}");
        } else if let Some(ms) = self.ms {
            said = format!("{said} · cerca de {},{} s", ms / 1_000, ms % 1_000 / 100);
        }
        said
    }
}

/// The answer of Codex about the limits of the ChatGPT plan.
pub fn codex(answer: &Value) -> Vec<Window> {
    let limits = &answer["rateLimits"];
    ["primary", "secondary"]
        .iter()
        .filter_map(|name| {
            let one = &limits[*name];
            Some(Window { used: one["usedPercent"].as_f64()?, minutes: one["windowDurationMins"].as_u64().unwrap_or(0), again: one["resetsAt"].as_u64().unwrap_or(0) })
        })
        .collect()
}

/// A line of Claude Code about the limits of the plan. `Err` when it would be charged
/// apart from the plan.
pub fn claude(event: &Value) -> Result<Option<Window>, String> {
    let info = &event["rate_limit_info"];
    if event["type"] != "rate_limit_event" || !info.is_object() {
        return Ok(None);
    }
    if info["isUsingOverage"] == true {
        return Err("o limite do seu plano acabou e o Claude passaria a cobrar à parte. Parei".into());
    }
    let minutes = match info["rateLimitType"].as_str() {
        Some("five_hour") => 300,
        Some(kind) if kind.starts_with("seven_day") => 10_080,
        _ => 0,
    };
    // Some versions tell from 0 to 1, others from 0 to 100.
    let Some(used) = info["utilization"].as_f64() else { return Ok(None) };
    Ok(Some(Window { used: if used <= 1.0 { used * 100.0 } else { used }, minutes, again: info["resetsAt"].as_u64().unwrap_or(0) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_limits_of_the_plans() {
        let soon = now() + 7_150;
        let list = codex(
            &json!({"rateLimits": {"primary": {"usedPercent": 23, "windowDurationMins": 300, "resetsAt": soon}, "secondary": {"usedPercent": 61, "windowDurationMins": 10080, "resetsAt": soon + 500_000}}}),
        );
        let one = Use { windows: list, ..Use::default() };
        assert_eq!(one.told(), "23% de 5 h · volta em 2 h\n61% de 7 dias · volta em 6 dias");
        assert_eq!(one.bar(), Some(0.61));
        assert!(codex(&json!({"rateLimits": {"primary": null}})).is_empty());
        let event = |info: Value| claude(&json!({"type": "rate_limit_event", "rate_limit_info": info}));
        assert_eq!(event(json!({"status": "allowed", "rateLimitType": "five_hour", "utilization": 0.4, "resetsAt": 9})).unwrap().unwrap(), Window { used: 40.0, minutes: 300, again: 9 });
        assert!(event(json!({"status": "allowed"})).unwrap().is_none() && event(json!({"isUsingOverage": true})).is_err());
        assert_eq!(claude(&json!({"type": "result"})), Ok(None));
    }

    #[test]
    fn counts_the_day_and_learns_who_is_fast() {
        let folder = std::env::temp_dir().join(format!("ossk-uso-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        begin(&folder, -10_800);
        assert!(pace(Kind::Groq) < pace(Kind::Claude));
        answered(Kind::Mistral, Duration::from_millis(900));
        answered(Kind::Mistral, Duration::from_millis(600));
        left(Kind::Mistral, 990, 1_000);
        assert_eq!((of(Kind::Mistral).told().as_str(), pace(Kind::Mistral)), ("2 pedidos hoje · restam 990 de 1000", 800));
        begin(&folder, -10_800);
        assert_eq!(of(Kind::Mistral).told(), "2 pedidos hoje · cerca de 0,8 s");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
