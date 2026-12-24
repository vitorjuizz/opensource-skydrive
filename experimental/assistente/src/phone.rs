//! Requests from the phone of the person, by a Telegram bot of their own. This computer
//! only asks for news: no port is open. One chat is paired, with a code shown here, and
//! every other one is ignored.
use crate::brain;
use crate::grants::seal;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

const ADDRESS: &str = "https://api.telegram.org";
const TRIES: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Paired(String),
    Text(String),
    Failed(String),
}

/// What is needed to answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    token: String,
    /// 0 until a phone is paired.
    chat: i64,
}

fn file(folder: &Path) -> PathBuf {
    folder.join("celular.dat")
}

pub fn looks_like_token(text: &str) -> bool {
    let Some((id, secret)) = text.trim().split_once(':') else { return false };
    (6..=12).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit()) && (30..=60).contains(&secret.len()) && secret.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

impl Line {
    pub fn new(token: &str) -> Option<Self> {
        looks_like_token(token).then(|| Self { token: token.trim().into(), chat: 0 })
    }

    pub fn open(folder: &Path) -> Option<Self> {
        let value: Value = serde_json::from_str(&std::fs::read(file(folder)).ok().and_then(|data| seal::open(&data))?).ok()?;
        Some(Self { token: value["chave"].as_str()?.into(), chat: value["conversa"].as_i64()? })
    }

    pub fn save(&self, folder: &Path) -> bool {
        seal::close(&json!({"chave": self.token, "conversa": self.chat}).to_string()).is_some_and(|data| std::fs::write(file(folder), data).is_ok())
    }
}

pub fn forget(folder: &Path) {
    let _ = std::fs::remove_file(file(folder));
}

fn curl() -> PathBuf {
    std::env::var_os("SYSTEMROOT").map(|root| PathBuf::from(root).join("System32").join("curl.exe")).filter(|path| path.is_file()).unwrap_or("curl".into())
}

fn address() -> String {
    std::env::var("OSSK_CELULAR_TESTE").ok().filter(|address| cfg!(debug_assertions) && address.starts_with("http://127.0.0.1:")).unwrap_or(ADDRESS.into())
}

/// The token goes only by the input of curl: never in a command line.
fn ask(line: &Line, folder: &Path, method: &str, body: &Value, wait: u64, stopped: &dyn Fn() -> bool) -> Result<Value, String> {
    let quoted = body.to_string().replace('\\', "\\\\").replace('"', "\\\"");
    let config = format!("url = \"{}/bot{}/{method}\"\nheader = \"Content-Type: application/json\"\ndata-raw = \"{quoted}\"\nsilent\nmax-time = {}\n", address(), line.token, wait + 10);
    run(folder, &config, wait + 15, stopped)
}

fn run(folder: &Path, config: &str, limit: u64, stopped: &dyn Fn() -> bool) -> Result<Value, String> {
    let mut command = brain::command(&curl(), folder);
    command.args(["-K", "-"]);
    let mut text = String::new();
    brain::run(command, Some(config), Duration::from_secs(limit), stopped, |line| {
        text.push_str(line);
        Ok(())
    })?;
    let value: Value = serde_json::from_str(&text).map_err(|_| "o Telegram não respondeu; confira a internet")?;
    match value["error_code"].as_u64() {
        None => Ok(value["result"].clone()),
        Some(401 | 404) => Err("chave: o Telegram não aceitou a chave do bot".into()),
        Some(409) => Err("chave: outro programa já usa esse bot".into()),
        Some(code) => Err(format!("o Telegram recusou ({code})")),
    }
}

/// Runs until `on` is off. The chat that sends the code is the only one that is heard.
pub fn listen(mut line: Line, folder: &Path, code: &str, on: &Arc<AtomicBool>, tell: &Sender<Call>) {
    let stopped = || !on.load(Ordering::Relaxed);
    let (mut next, mut wrong, mut fails) = (0_i64, 0, 0_u32);
    // What was sent while this computer was off is old: only its number matters.
    let mut first = true;
    while !stopped() {
        let wait = if first { 0 } else { 25 };
        let body = json!({"offset": if first && next == 0 { -1 } else { next }, "timeout": wait, "allowed_updates": ["message"]});
        let list = match ask(&line, folder, "getUpdates", &body, wait, &stopped) {
            Ok(list) => list,
            Err(_) if stopped() => return,
            Err(why) if why.starts_with("chave: ") => {
                let _ = tell.send(Call::Failed(why.trim_start_matches("chave: ").into()));
                return;
            }
            Err(_) => {
                fails = (fails + 1).min(6);
                for _ in 0..fails * 50 {
                    if stopped() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                continue;
            }
        };
        fails = 0;
        for update in list.as_array().into_iter().flatten() {
            next = next.max(update["update_id"].as_i64().unwrap_or(0) + 1);
            if first {
                continue;
            }
            let message = &update["message"];
            // Never a group: anyone there would command this computer.
            let (Some(chat), Some(text), Some("private")) = (message["chat"]["id"].as_i64(), message["text"].as_str(), message["chat"]["type"].as_str()) else { continue };
            if line.chat == 0 {
                if text.trim() == code && wrong < TRIES {
                    line.chat = chat;
                    line.save(folder);
                    let name = message["from"]["first_name"].as_str().unwrap_or("você").chars().take(40).collect();
                    let _ = send(&line, folder, "Conectado ao Assistente OSSK. Escreva um pedido. \"print\" manda a tela, \"para\" interrompe.");
                    let _ = tell.send(Call::Paired(name));
                } else if text.trim() != "/start" {
                    wrong += 1;
                    if wrong == TRIES {
                        let _ = tell.send(Call::Failed("o código foi errado 5 vezes; comece de novo".into()));
                        return;
                    }
                }
            } else if chat == line.chat {
                let _ = tell.send(Call::Text(text.chars().take(1_000).collect()));
            }
        }
        first = false;
    }
}

pub fn send(line: &Line, folder: &Path, text: &str) -> Result<(), String> {
    ask(line, folder, "sendMessage", &json!({"chat_id": line.chat, "text": text.chars().take(3_500).collect::<String>()}), 10, &|| false).map(|_| ())
}

pub fn picture(line: &Line, folder: &Path, file: &Path) -> Result<(), String> {
    let path = file.to_string_lossy().replace('\\', "/").replace('"', "");
    let config = format!("url = \"{}/bot{}/sendDocument\"\nform-string = \"chat_id={}\"\nform = \"document=@\\\"{path}\\\"\"\nsilent\nmax-time = 60\n", address(), line.token, line.chat);
    run(folder, &config, 65, &|| false).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};

    #[test]
    fn only_the_paired_phone_is_heard() {
        assert!(looks_like_token("123456789:AAabcdefghijklmnopqrstuvwxyz0123456") && !looks_like_token("https://t.me/x") && !looks_like_token("12:ab"));
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let update = |id: i64, chat: i64, kind: &str, text: &str| json!({"update_id": id, "message": {"text": text, "chat": {"id": chat, "type": kind}, "from": {"first_name": "Ana"}}});
        let answers = [
            json!([update(1, 7, "private", "pedido antigo")]),
            json!([update(2, 9, "private", "000000"), update(3, 7, "group", "123123"), update(4, 7, "private", "123123")]),
            json!({}),
            json!([update(5, 9, "private", "abra o banco"), update(6, 7, "private", "abra o \"UOL\"")]),
            json!({}),
            json!({}),
        ];
        let seen = std::thread::spawn(move || {
            let mut heads = Vec::new();
            for answer in answers {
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
                let said = json!({"ok": true, "result": answer}).to_string();
                write!(input.get_mut(), "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len()).unwrap();
                heads.push((head.lines().next().unwrap().to_string(), String::from_utf8_lossy(&data).into_owned()));
            }
            heads
        });
        // SAFETY: no other test reads this name.
        unsafe { std::env::set_var("OSSK_CELULAR_TESTE", format!("http://127.0.0.1:{port}")) };
        let folder = std::env::temp_dir().join(format!("ossk-celular-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let line = Line::new("123456789:AAabcdefghijklmnopqrstuvwxyz0123456").unwrap();
        let (tell, calls) = std::sync::mpsc::channel();
        let on = Arc::new(AtomicBool::new(true));
        let (mine, place) = (on.clone(), folder.clone());
        let ears = std::thread::spawn(move || listen(line, &place, "123123", &mine, &tell));
        assert_eq!(calls.recv_timeout(Duration::from_secs(20)), Ok(Call::Paired("Ana".into())));
        assert_eq!(calls.recv_timeout(Duration::from_secs(20)), Ok(Call::Text("abra o \"UOL\"".into())));
        on.store(false, Ordering::Relaxed);
        ears.join().unwrap();
        let kept = Line::open(&folder).unwrap();
        assert_eq!(kept.chat, 7);
        // The server may still have one question open from the listener.
        let shot = folder.join("tela 1.png");
        std::fs::write(&shot, "imagem").unwrap();
        for _ in 0..2 {
            let _ = picture(&kept, &folder, &shot);
        }
        let heads = seen.join().unwrap();
        assert!(heads.iter().any(|(head, data)| head.contains("/sendDocument") && data.contains("imagem") && data.contains("chat_id")), "{heads:?}");
        assert!(calls.try_recv().is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
