//! Free services with the same way of talking: Groq, Mistral and OpenRouter. The key of the
//! person stays sealed by Windows. Only models without a price are asked.
use crate::brain::{self, Kind};
use crate::grants::seal;
use crate::{plan, usage};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

struct Service {
    kind: Kind,
    name: &'static str,
    file: &'static str,
    prefix: &'static str,
    address: &'static str,
    /// An address that only says whether the key is good.
    check: &'static str,
    model: &'static str,
    /// Each one has a free limit of its own in the same account.
    others: &'static [&'static str],
    /// The largest question that fits the free minute, in letters.
    most: usize,
}

const SERVICES: [Service; 3] = [
    Service {
        kind: Kind::Groq,
        name: "Groq",
        file: "groq.dat",
        prefix: "gsk_",
        address: "https://api.groq.com/openai/v1/chat/completions",
        check: "https://api.groq.com/openai/v1/models",
        model: "openai/gpt-oss-120b",
        others: &["openai/gpt-oss-20b", "qwen/qwen3.8-27b"],
        most: 24_000,
    },
    Service {
        kind: Kind::Mistral,
        name: "Mistral",
        file: "mistral.dat",
        prefix: "",
        address: "https://api.mistral.ai/v1/chat/completions",
        check: "https://api.mistral.ai/v1/models",
        model: "mistral-small-latest",
        others: &[],
        most: 200_000,
    },
    Service {
        kind: Kind::Router,
        name: "OpenRouter",
        file: "openrouter.dat",
        prefix: "sk-or-",
        address: "https://openrouter.ai/api/v1/chat/completions",
        check: "https://openrouter.ai/api/v1/key",
        model: "openrouter/free",
        others: &[],
        most: 200_000,
    },
];

fn service(kind: Kind) -> Option<&'static Service> {
    SERVICES.iter().find(|service| service.kind == kind)
}

pub fn has_key(folder: &Path, kind: Kind) -> bool {
    service(kind).is_some_and(|service| folder.join(service.file).is_file())
}

/// The beginning of a key of a paid service, that is never kept.
const PAID: [(&str, &str); 4] = [("xai-", "Grok (xAI)"), ("sk-ant-", "Claude (Anthropic)"), ("sk-proj-", "OpenAI"), ("csk-", "Cerebras")];

/// Whether a text can be the key of this service, or why it cannot.
pub fn fits(kind: Kind, text: &str) -> Result<(), String> {
    let key = text.trim();
    if key.is_empty() {
        return Err("cole a chave no campo primeiro".into());
    }
    if let Some((_, name)) = PAID.iter().find(|(start, _)| key.starts_with(start)) {
        return Err(format!("essa chave é do {name}, que cobra pela API. Só guardo chaves de serviços grátis"));
    }
    let owner =
        if crate::gemini::looks_like_key(key) { Some(Kind::Gemini) } else { SERVICES.iter().find(|service| !service.prefix.is_empty() && key.starts_with(service.prefix)).map(|service| service.kind) };
    if let Some(owner) = owner.filter(|owner| *owner != kind) {
        return Err(format!("essa chave é do {}, e não do {}", owner.name(), kind.name()));
    }
    let plain = key.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    let size = if kind == Kind::Mistral { 24..=80 } else { 30..=200 };
    if (kind != Kind::Mistral && owner.is_none()) || !plain || !size.contains(&key.len()) {
        return Err(format!("isso não parece uma chave do {}. Copie de novo no site, inteira", kind.name()));
    }
    Ok(())
}

/// Keeps the key sealed, in the place of the one that was there.
pub fn keep(folder: &Path, kind: Kind, text: &str) -> Result<(), String> {
    fits(kind, text)?;
    let kept = match service(kind) {
        Some(service) => seal::close(text.trim()).is_some_and(|data| std::fs::write(folder.join(service.file), data).is_ok()),
        None => crate::gemini::keep_key(folder, text),
    };
    if kept { Ok(()) } else { Err("não consegui guardar a chave neste PC".into()) }
}

pub fn forget(folder: &Path, kind: Kind) -> bool {
    std::fs::remove_file(folder.join(service(kind).map_or("gemini.dat", |service| service.file))).is_ok()
}

/// Asks the service whether the key is good, without spending the limit.
pub fn check(folder: &Path, kind: Kind, text: &str) -> Result<(), String> {
    let key = text.trim();
    let (address, header) = match service(kind) {
        Some(service) => (service.check, format!("Authorization: Bearer {key}")),
        None => ("https://generativelanguage.googleapis.com/v1beta/models?pageSize=1", format!("x-goog-api-key: {key}")),
    };
    let mut command = brain::command(&curl(), folder);
    command.args(["-K", "-"]);
    let config = format!("url = \"{address}\"\nheader = \"{header}\"\nsilent\nmax-time = 12\nwrite-out = \"\\n%{{http_code}}\"\n");
    let mut last = String::new();
    brain::run(command, Some(&config), Duration::from_secs(15), &|| false, |line| {
        last = line.trim().into();
        Ok(())
    })?;
    match last.as_str() {
        // The limit of the moment does not make the key a bad one.
        "200" | "429" => Ok(()),
        "400" | "401" | "403" => Err(format!("o {} recusou essa chave. Crie outra no site", kind.name())),
        _ => Err(format!("não consegui falar com o {}; confira a internet", kind.name())),
    }
}

fn piece(line: &str) -> Option<Value> {
    serde_json::from_str(line.strip_prefix("data:")?.trim()).ok()
}

pub fn ask(kind: Kind, curl: &Path, folder: &Path, picture: bool, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
    let service = service(kind).ok_or("serviço desconhecido")?;
    let models: Vec<&'static str> = std::iter::once(service.model).chain(service.others.iter().copied()).collect();
    let all = models.iter().all(|model| resting(model));
    let mut last = String::new();
    for model in models.into_iter().filter(|model| all || !resting(model)) {
        match with_model(kind, model, curl, folder, picture, prompt, stopped, partial) {
            Err(error) if error.contains("limite") => {
                rest(model, 30);
                last = error;
            }
            other => return other,
        }
    }
    Err(last)
}

/// Models whose free minute ended, and until when: asking them again only takes time.
static RESTING: std::sync::Mutex<Vec<(&str, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn resting(model: &str) -> bool {
    RESTING.lock().is_ok_and(|list| list.iter().any(|(name, until)| *name == model && std::time::Instant::now() < *until))
}

pub(crate) fn rest(model: &'static str, seconds: u64) {
    if let Ok(mut list) = RESTING.lock() {
        list.retain(|(name, _)| *name != model);
        list.push((model, std::time::Instant::now() + Duration::from_secs(seconds)));
    }
}

#[allow(clippy::too_many_arguments)]
fn with_model(kind: Kind, model: &str, curl: &Path, folder: &Path, picture: bool, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
    let service = service(kind).ok_or("serviço desconhecido")?;
    let name = service.name;
    if picture {
        return Err(format!("o {name} grátis não vê imagens"));
    }
    if plan::system(prompt).len() + prompt.len() > service.most {
        return Err(format!("essa tela é grande demais para o {name} grátis"));
    }
    let key = std::fs::read(folder.join(service.file)).ok().and_then(|data| seal::open(&data)).ok_or(format!("não achei a chave do {name}"))?;
    let address = std::env::var("OSSK_GRATIS_TESTE").ok().filter(|address| cfg!(debug_assertions) && address.starts_with("http://127.0.0.1:")).unwrap_or(service.address.into());
    let mut body = json!({
        "model": model,
        "stream": true,
        "temperature": 0.2,
        "response_format": {"type": "json_object"},
        "messages": [{"role": "system", "content": plan::system(prompt)}, {"role": "user", "content": prompt}],
    });
    if model.contains("gpt-oss") {
        // Thinks little before the first word, and spends less of the minute.
        body["reasoning_effort"] = "low".into();
    } else if model.starts_with("qwen/") {
        body["reasoning_effort"] = "none".into();
        body["reasoning_format"] = "hidden".into();
    }
    let mut command = brain::command(curl, folder);
    command.args(["-K", "-"]);
    let config = crate::gemini::config(&address, &format!("Authorization: Bearer {key}"), &body);
    let config = format!("{config}include\n");
    let (mut said, mut raw) = (String::new(), String::new());
    let mut limits = (None, None);
    brain::run(command, Some(&config), Duration::from_secs(45), stopped, |line| {
        // Before the answer come the lines that tell how much of the day is left.
        if let Some((name, value)) = line.split_once(':').filter(|(name, _)| name.to_ascii_lowercase().starts_with("x-ratelimit-")) {
            match name.to_ascii_lowercase().as_str() {
                "x-ratelimit-remaining-requests" => limits.0 = value.trim().parse().ok(),
                "x-ratelimit-limit-requests" => limits.1 = value.trim().parse().ok(),
                _ => {}
            }
            return Ok(());
        }
        match piece(line) {
            Some(event) => {
                if let Some(text) = event["choices"][0]["delta"]["content"].as_str() {
                    said.push_str(text);
                    partial(&said);
                }
            }
            None => raw.push_str(line),
        }
        Ok(())
    })?;
    if let (Some(left), Some(most)) = limits {
        usage::left(kind, left, most);
    }
    if !said.trim().is_empty() {
        return Ok(said);
    }
    let error = serde_json::from_str::<Value>(raw.find('{').map_or("", |at| &raw[at..])).ok().map(|value| value["error"].clone()).unwrap_or_default();
    let text = error["message"].as_str().unwrap_or_default().to_lowercase();
    Err(if text.contains("rate") || text.contains("limit") || text.contains("quota") {
        format!("o limite grátis do {name} acabou por enquanto")
    } else if text.contains("key") || text.contains("auth") {
        format!("o {name} recusou a chave")
    } else {
        format!("o {name} não respondeu")
    })
}

pub fn curl() -> PathBuf {
    std::env::var_os("SYSTEMROOT").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("System32").join("curl.exe")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_known_by_its_start_and_a_paid_one_is_refused() {
        let folder = std::env::temp_dir().join(format!("ossk-gratis-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let rest = "abcdefghijklmnopqrstuvwxyz0123456789";
        assert_eq!(keep(&folder, Kind::Groq, &format!(" gsk_{rest}\n")), Ok(()));
        assert_eq!(keep(&folder, Kind::Router, &format!("sk-or-v1-{rest}")), Ok(()));
        assert_eq!(keep(&folder, Kind::Mistral, "abcdefghijklmnopqrstuvwxyz012345"), Ok(()));
        for (paid, why) in [
            (format!("xai-{rest}"), "Grok (xAI)"),
            (format!("sk-proj-{rest}"), "OpenAI"),
            (format!("sk-ant-{rest}"), "Anthropic"),
            ("gsk_curta".into(), "não parece"),
            (format!("gsk_{rest} com texto"), "não parece"),
            (format!("sk-or-{rest}"), "é do OpenRouter"),
            (String::new(), "cole a chave"),
        ] {
            assert!(keep(&folder, Kind::Groq, &paid).unwrap_err().contains(why), "{paid}");
        }
        assert!(keep(&folder, Kind::Mistral, &format!("gsk_{rest}")).unwrap_err().contains("é do Groq"));
        // One does not take the place of the other, and each one can be erased.
        assert!(has_key(&folder, Kind::Groq) && has_key(&folder, Kind::Router) && has_key(&folder, Kind::Mistral) && !has_key(&folder, Kind::ChatGpt));
        assert!(forget(&folder, Kind::Router) && !has_key(&folder, Kind::Router) && has_key(&folder, Kind::Groq));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_answer_arrives_in_pieces_and_a_limit_is_explained() {
        use std::io::{BufRead, BufReader, Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for turn in 0..4 {
                let (stream, _) = server.accept().unwrap();
                let mut input = BufReader::new(stream);
                let mut size = 0;
                loop {
                    let mut line = String::new();
                    input.read_line(&mut line).unwrap();
                    if let Some(length) = line.to_lowercase().strip_prefix("content-length:") {
                        size = length.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                input.read_exact(&mut vec![0; size]).unwrap();
                let said = if turn == 0 {
                    "data: {\"choices\":[{\"delta\":{\"content\":\"{\\\"fim\\\"\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\":true}\"}}]}\n\ndata: [DONE]\n\n".to_string()
                } else {
                    r#"{"error":{"message":"Rate limit reached"}}"#.into()
                };
                write!(
                    input.get_mut(),
                    "HTTP/1.1 200 OK\r\nX-RateLimit-Limit-Requests: 1000\r\nX-RateLimit-Remaining-Requests: 987\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}",
                    said.len()
                )
                .unwrap();
            }
        });
        let folder = std::env::temp_dir().join(format!("ossk-gratis2-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        keep(&folder, Kind::Groq, "gsk_abcdefghijklmnopqrstuvwxyz0123456789").unwrap();
        // SAFETY: no other test reads this name.
        unsafe { std::env::set_var("OSSK_GRATIS_TESTE", format!("http://127.0.0.1:{port}")) };
        let mut seen = Vec::new();
        let mut ask = || {
            ask(Kind::Groq, Path::new("curl"), &folder, false, "oi", &|| false, &mut |text| {
                seen.push(text.to_string());
                false
            })
        };
        assert_eq!(ask().as_deref(), Ok("{\"fim\":true}"));
        assert!(ask().unwrap_err().contains("limite"));
        assert_eq!(seen, ["{\"fim\"", "{\"fim\":true}"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
