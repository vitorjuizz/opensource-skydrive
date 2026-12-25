//! Gemini by its official address, with the free key of the person. The key stays
//! sealed by Windows, and goes to curl only by its input: never in a command line.
use crate::brain;
use crate::grants::seal;
use crate::plan;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

const ADDRESS: &str = "https://generativelanguage.googleapis.com/v1beta/models";
const LIMIT: Duration = Duration::from_secs(65);
/// Each model has its own free limit in the same account.
const FAST: [&str; 3] = ["gemini-3.5-flash-lite", "gemini-3.1-flash-lite", "gemini-3.8-flash"];
const HARD: [&str; 3] = ["gemini-3.8-flash", "gemini-4-hydrogen", "gemini-3.5-flash-lite"];

/// Models whose free minute ended, and until when: asking them again only takes time.
static RESTING: std::sync::Mutex<Vec<(&str, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());

fn resting(model: &str) -> bool {
    RESTING.lock().is_ok_and(|list| list.iter().any(|(name, until)| *name == model && std::time::Instant::now() < *until))
}

fn file(folder: &Path) -> PathBuf {
    folder.join("gemini.dat")
}

pub fn has_key(folder: &Path) -> bool {
    file(folder).is_file()
}

pub fn looks_like_key(text: &str) -> bool {
    let text = text.trim();
    (30..=120).contains(&text.len()) && (text.starts_with("AIza") || text.starts_with("AQ.")) && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

pub fn keep_key(folder: &Path, key: &str) -> bool {
    looks_like_key(key) && seal::close(key.trim()).is_some_and(|data| std::fs::write(file(folder), data).is_ok())
}

pub(crate) fn base64(data: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for part in data.chunks(3) {
        let n = u32::from(part[0]) << 16 | u32::from(*part.get(1).unwrap_or(&0)) << 8 | u32::from(*part.get(2).unwrap_or(&0));
        for index in 0..4 {
            out.push(if index <= part.len() { char::from(LETTERS[(n >> (18 - 6 * index) & 63) as usize]) } else { '=' });
        }
    }
    out
}

fn body(system: &str, prompt: &str, schema: Option<&Value>, picture: Option<&Path>) -> Value {
    let mut parts = vec![json!({"text": prompt})];
    if let Some(data) = picture.and_then(|picture| std::fs::read(picture).ok()) {
        parts.push(json!({"inlineData": {"mimeType": "image/jpeg", "data": base64(&data)}}));
    }
    let mut body = json!({
        "systemInstruction": {"parts": [{"text": system}]},
        "contents": [{"role": "user", "parts": parts}],
    });
    if let Some(schema) = schema {
        body["generationConfig"] = json!({"responseFormat": {"text": {"mimeType": "application/json", "schema": schema}}});
    }
    body
}

/// What curl reads: quotes and bars have to be escaped.
pub(crate) fn config(address: &str, key: &str, body: &Value) -> String {
    let quoted = body.to_string().replace('\\', "\\\\").replace('"', "\\\"");
    format!("url = \"{address}\"\nheader = \"{key}\"\nheader = \"Content-Type: application/json\"\ndata-raw = \"{quoted}\"\nsilent\nno-buffer\nmax-time = 60\n")
}

fn answer(text: &str) -> Result<String, String> {
    let value: Value = serde_json::from_str(text).map_err(|_| "o Gemini não respondeu; confira a internet")?;
    if let Some(code) = value["error"]["code"].as_u64() {
        return Err(match code {
            429 => "o limite grátis do Gemini acabou por enquanto".into(),
            400 if !value["error"].to_string().to_lowercase().contains("api key") => format!("o Gemini recusou o formato ({code})"),
            400 | 401 | 403 => format!("o Gemini recusou a chave ({code})"),
            _ => format!("o Gemini está com problema ({code})"),
        });
    }
    let parts = value["candidates"][0]["content"]["parts"].as_array().ok_or("o Gemini respondeu vazio")?;
    Ok(parts.iter().filter(|part| part["thought"] != true).filter_map(|part| part["text"].as_str()).collect())
}

pub fn ask(curl: &Path, folder: &Path, hard: bool, picture: Option<&Path>, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
    let schema = serde_json::from_str(&plan::schema()).map_err(|_| "formato inválido")?;
    let key = std::fs::read(file(folder)).ok().and_then(|data| seal::open(&data)).ok_or("não achei a chave do Gemini")?;
    let address = std::env::var("OSSK_GEMINI_TESTE").ok().filter(|address| cfg!(debug_assertions) && address.starts_with("http://127.0.0.1:")).unwrap_or(ADDRESS.into());
    let mut asked = body(plan::SYSTEM, prompt, Some(&schema), picture);
    let mut last = String::new();
    let models = if hard { HARD } else { FAST };
    let all = models.iter().all(|model| resting(model));
    for model in models.into_iter().filter(|model| all || !resting(model)) {
        // The larger ones think for seconds before the first word.
        if asked["generationConfig"].is_object() {
            asked["generationConfig"]["thinkingConfig"] = if model.contains("lite") { Value::Null } else { json!({"thinkingLevel": "low"}) };
            if asked["generationConfig"]["thinkingConfig"].is_null() {
                asked["generationConfig"].as_object_mut().and_then(|config| config.remove("thinkingConfig"));
            }
        }
        let mut command = brain::command(curl, folder);
        command.args(["-K", "-"]);
        let (mut text, mut said) = (String::new(), String::new());
        brain::run(command, Some(&config(&format!("{address}/{model}:streamGenerateContent?alt=sse"), &format!("x-goog-api-key: {key}"), &asked)), LIMIT, stopped, |line| {
            match line.strip_prefix("data:") {
                Some(piece) => {
                    if let Ok(more) = answer(piece) {
                        said.push_str(&more);
                        partial(&said);
                    } else if said.is_empty() {
                        text = piece.into();
                    }
                }
                None => {
                    text.push_str(line);
                    text.push('\n');
                }
            }
            Ok(())
        })?;
        if !said.trim().is_empty() {
            return Ok(said);
        }
        match answer(&text) {
            Ok(said) => return Ok(said),
            Err(error) => {
                if let (true, Ok(mut list)) = (error.contains("limite"), RESTING.lock()) {
                    list.retain(|(name, _)| *name != model);
                    list.push((model, std::time::Instant::now() + Duration::from_secs(60)));
                }
                if error.contains("formato") {
                    // The instructions already tell the format.
                    asked = body(plan::SYSTEM, prompt, None, picture);
                }
                last = error;
            }
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_and_the_answer() {
        assert!(looks_like_key(" AIzaSyA-0123456789_abcdefghijklmnopqrs \n") && !looks_like_key("https://aistudio.google.com/apikey") && !looks_like_key("AIza com espaços e mais texto aqui dentro"));
        assert_eq!(answer(r#"{"candidates":[{"content":{"parts":[{"text":"pensando","thought":true},{"text":"{\"fim\":"},{"text":"true}"}]}}]}"#).as_deref(), Ok(r#"{"fim":true}"#));
        assert!(answer(r#"{"error":{"code":429,"message":"x"}}"#).unwrap_err().contains("limite"));
        assert!(answer("<html>").is_err());
        for (data, text) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(data.as_bytes()), text);
        }
    }

    /// The real curl, with what a screen may have in its names.
    #[test]
    fn asks_by_curl_without_the_key_in_the_command() {
        use std::io::{BufRead, BufReader, Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let seen = std::thread::spawn(move || {
            let mut list = Vec::new();
            for turn in 0..2 {
                let (stream, _) = server.accept().unwrap();
                let mut input = BufReader::new(stream);
                let (mut head, mut size) = (String::new(), 0);
                loop {
                    let mut line = String::new();
                    input.read_line(&mut line).unwrap();
                    if let Some(length) = line.to_lowercase().strip_prefix("content-length:") {
                        size = length.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                    head.push_str(&line);
                }
                let mut data = vec![0; size];
                input.read_exact(&mut data).unwrap();
                let said = if turn == 0 { r#"{"error":{"code":429}}"#.to_string() } else { json!({"candidates": [{"content": {"parts": [{"text": "certo"}]}}]}).to_string() };
                write!(input.get_mut(), "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len()).unwrap();
                list.push((head, serde_json::from_slice::<Value>(&data).unwrap()));
            }
            list
        });
        let folder = std::env::temp_dir().join(format!("ossk-gemini-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(!keep_key(&folder, "nada") && keep_key(&folder, "AIzaSyA-0123456789_abcdefghijklmnopqrs"));
        // SAFETY: no other test reads this name.
        unsafe { std::env::set_var("OSSK_GEMINI_TESTE", format!("http://127.0.0.1:{port}")) };
        let prompt = "e1 Button \"Salvar\" C:\\Notas\\ção\nlinha 2 \t fim";
        let said = ask(Path::new("curl"), &folder, false, None, prompt, &|| false, &mut |_| false);
        assert_eq!(said.as_deref(), Ok("certo"));
        let list = seen.join().unwrap();
        assert!(list[0].0.contains(FAST[0]) && list[1].0.contains(FAST[1]) && list[0].0.contains("x-goog-api-key: AIza"));
        assert_eq!(list[1].1["contents"][0]["parts"][0]["text"], prompt);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
