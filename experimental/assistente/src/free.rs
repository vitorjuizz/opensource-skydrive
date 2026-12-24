//! Free services with the same way of talking: Groq and OpenRouter. The key of the
//! person stays sealed by Windows. Only models without a price are asked.
use crate::brain::{self, Kind};
use crate::grants::seal;
use crate::plan;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

struct Service {
    kind: Kind,
    name: &'static str,
    file: &'static str,
    prefix: &'static str,
    address: &'static str,
    model: &'static str,
    /// The largest question that fits the free minute, in letters.
    most: usize,
}

const SERVICES: [Service; 2] = [
    Service { kind: Kind::Groq, name: "Groq", file: "groq.dat", prefix: "gsk_", address: "https://api.groq.com/openai/v1/chat/completions", model: "openai/gpt-oss-120b", most: 24_000 },
    Service { kind: Kind::Router, name: "OpenRouter", file: "openrouter.dat", prefix: "sk-or-", address: "https://openrouter.ai/api/v1/chat/completions", model: "openrouter/free", most: 200_000 },
];

fn service(kind: Kind) -> Option<&'static Service> {
    SERVICES.iter().find(|service| service.kind == kind)
}

pub fn has_key(folder: &Path, kind: Kind) -> bool {
    service(kind).is_some_and(|service| folder.join(service.file).is_file())
}

/// Keeps a key by what it looks like, and tells of which service it is.
pub fn keep_key(folder: &Path, text: &str) -> Option<&'static str> {
    let key = text.trim();
    let service = SERVICES.iter().find(|service| key.starts_with(service.prefix))?;
    let plain = (30..=200).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    let kept = plain && seal::close(key).is_some_and(|data| std::fs::write(folder.join(service.file), data).is_ok());
    kept.then_some(service.name)
}

fn piece(line: &str) -> Option<Value> {
    serde_json::from_str(line.strip_prefix("data:")?.trim()).ok()
}

pub fn ask(kind: Kind, curl: &Path, folder: &Path, picture: bool, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
    let service = service(kind).ok_or("serviço desconhecido")?;
    let name = service.name;
    if picture {
        return Err(format!("o {name} grátis não vê imagens"));
    }
    if plan::SYSTEM.len() + prompt.len() > service.most {
        return Err(format!("essa tela é grande demais para o {name} grátis"));
    }
    let key = std::fs::read(folder.join(service.file)).ok().and_then(|data| seal::open(&data)).ok_or(format!("não achei a chave do {name}"))?;
    let address = std::env::var("OSSK_GRATIS_TESTE").ok().filter(|address| cfg!(debug_assertions) && address.starts_with("http://127.0.0.1:")).unwrap_or(service.address.into());
    let body = json!({
        "model": service.model,
        "stream": true,
        "temperature": 0.2,
        "response_format": {"type": "json_object"},
        "messages": [{"role": "system", "content": plan::SYSTEM}, {"role": "user", "content": prompt}],
    });
    let mut command = brain::command(curl, folder);
    command.args(["-K", "-"]);
    let config = crate::gemini::config(&address, &format!("Authorization: Bearer {key}"), &body);
    let (mut said, mut raw) = (String::new(), String::new());
    brain::run(command, Some(&config), Duration::from_secs(45), stopped, |line| {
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
    if !said.trim().is_empty() {
        return Ok(said);
    }
    let error = serde_json::from_str::<Value>(&raw).ok().map(|value| value["error"].clone()).unwrap_or_default();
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
        assert_eq!(keep_key(&folder, &format!(" gsk_{rest}\n")), Some("Groq"));
        assert_eq!(keep_key(&folder, &format!("sk-or-v1-{rest}")), Some("OpenRouter"));
        for paid in [format!("xai-{rest}"), format!("sk-proj-{rest}"), format!("sk-ant-{rest}"), "gsk_curta".into(), format!("gsk_{rest} com texto")] {
            assert_eq!(keep_key(&folder, &paid), None, "{paid}");
        }
        assert!(has_key(&folder, Kind::Groq) && !has_key(&folder, Kind::ChatGpt));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_answer_arrives_in_pieces_and_a_limit_is_explained() {
        use std::io::{BufRead, BufReader, Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for turn in 0..2 {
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
                write!(input.get_mut(), "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len()).unwrap();
            }
        });
        let folder = std::env::temp_dir().join(format!("ossk-gratis2-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        keep_key(&folder, "gsk_abcdefghijklmnopqrstuvwxyz0123456789").unwrap();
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
