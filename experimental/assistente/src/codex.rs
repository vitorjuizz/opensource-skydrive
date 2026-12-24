//! One Codex, opened once and kept open, for the requests and for the voice. It is
//! the official program with the sign-in of the person: this app never sees the
//! credential, and refuses anything billed apart from the plan.
use crate::brain;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const REPLY: Duration = Duration::from_secs(25);
/// Tools of Codex that never open here: this app has its own hands and rules.
const OFF: [&str; 12] =
    ["shell_tool", "apps", "plugins", "hooks", "image_generation", "browser_use", "computer_use", "in_app_browser", "multi_agent", "goals", "tool_suggest", "skill_mcp_dependency_install"];

type Waiting = Mutex<HashMap<u64, Sender<Result<Value, String>>>>;

#[derive(Default)]
struct Desk {
    waiting: Waiting,
    /// Who follows each conversation.
    threads: Mutex<HashMap<String, Sender<Value>>>,
    closed: AtomicBool,
    /// Last thing the program complained about, to explain why it closed.
    complaint: Mutex<String>,
}

pub struct Server {
    child: Mutex<Child>,
    input: Arc<Mutex<ChildStdin>>,
    desk: Arc<Desk>,
    next: AtomicU64,
    folder: PathBuf,
    /// Servers of tools in the settings of the person, to turn off by name.
    tools: Vec<String>,
    models: Models,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Models {
    pub fast: Choice,
    pub best: Choice,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choice {
    model: Option<String>,
    effort: Option<String>,
    tier: Option<String>,
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Ok(child) = self.child.get_mut() {
            brain::kill(child);
        }
    }
}

static OPEN: Mutex<Option<Arc<Server>>> = Mutex::new(None);

/// The Codex already open, or a new one. Tries each installed program, because an
/// old one can stay beside the one of the ChatGPT app.
pub fn shared(folder: &Path) -> Result<Arc<Server>, String> {
    let mut open = OPEN.lock().map_err(|_| "o Codex fechou")?;
    if let Some(server) = open.as_ref().filter(|server| server.alive()) {
        return Ok(server.clone());
    }
    *open = None;
    let mut failure = String::from("instale o aplicativo do ChatGPT ou o Codex, e entre com a sua conta");
    for program in brain::find_all(brain::Kind::ChatGpt) {
        match Server::start(&program, folder, &[]) {
            Ok(server) => {
                let server = Arc::new(server);
                *open = Some(server.clone());
                return Ok(server);
            }
            Err(error) => failure = error,
        }
    }
    Err(failure)
}

/// Ends the shared Codex, when this program ends.
pub fn close() {
    if let Ok(mut open) = OPEN.lock() {
        *open = None;
    }
}

impl Server {
    pub fn start(program: &Path, folder: &Path, extra: &[&str]) -> Result<Self, String> {
        let server = Self::open(program, folder, extra)?;
        let config = server.call("config/read", json!({"includeLayers": false}))?["config"].take();
        // Another address in the settings of the person would see what is said here.
        if extra.is_empty() && config["openai_base_url"].as_str().is_some_and(|url| !url.is_empty()) {
            drop(server);
            return Self::open(program, folder, &["openai_base_url=\"https://chatgpt.com/backend-api/codex\""])?.ready(&config);
        }
        server.ready(&config)
    }

    fn open(program: &Path, folder: &Path, extra: &[&str]) -> Result<Self, String> {
        let empty = folder.join("vazio");
        std::fs::create_dir_all(&empty).map_err(|_| "sem acesso à pasta do programa")?;
        let mut command = brain::command(program, &empty);
        command.arg("app-server");
        for setting in ["model_provider=\"openai\"", "forced_login_method=\"chatgpt\""].iter().chain(extra) {
            command.args(["-c", setting]);
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| "não consegui iniciar o Codex")?;
        let input = Arc::new(Mutex::new(child.stdin.take().ok_or("sem entrada")?));
        let output = child.stdout.take().ok_or("sem saída")?;
        let desk = Arc::new(Desk::default());
        if let Some(errors) = child.stderr.take() {
            let mail = desk.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(errors).split(b'\n').map_while(Result::ok) {
                    let line = String::from_utf8_lossy(&line).trim().to_string();
                    if let (false, Ok(mut last)) = (line.is_empty(), mail.complaint.lock()) {
                        *last = short(&line);
                    }
                }
            });
        }
        let (mail, answers) = (desk.clone(), input.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { break };
                if let Ok(message) = serde_json::from_str(&line) {
                    deliver(&mail, &answers, message);
                }
            }
            mail.closed.store(true, Ordering::Relaxed);
            // Dropping the senders wakes who waits.
            if let Ok(mut waiting) = mail.waiting.lock() {
                waiting.clear();
            }
            if let Ok(mut threads) = mail.threads.lock() {
                threads.clear();
            }
        });
        let server = Self { child: Mutex::new(child), input, desk, next: AtomicU64::new(1), folder: empty, tools: Vec::new(), models: Models::default() };
        let hello = json!({"clientInfo": {"name": "assistente_ossk", "title": "Assistente OSSK", "version": env!("CARGO_PKG_VERSION")}, "capabilities": {"experimentalApi": true}});
        if let Err(error) = server.call("initialize", hello) {
            // The complaint may arrive a moment after the end.
            std::thread::sleep(Duration::from_millis(100));
            let why = server.desk.complaint.lock().map(|text| text.clone()).unwrap_or_default();
            return Err(if why.is_empty() { error } else { format!("{error}: {why}") });
        }
        server.send(&json!({"method": "initialized"}))?;
        Ok(server)
    }

    fn ready(mut self, config: &Value) -> Result<Self, String> {
        self.tools = config["mcp_servers"].as_object().map(|servers| servers.keys().cloned().collect()).unwrap_or_default();
        plan_of(&self.call("account/read", json!({"refreshToken": false}))?)?;
        // Without the list, the model is the one Codex uses.
        self.models = self.call("model/list", json!({})).map(|list| choose(&list["data"])).unwrap_or_default();
        Ok(self)
    }

    pub fn alive(&self) -> bool {
        !self.desk.closed.load(Ordering::Relaxed)
    }

    fn send(&self, message: &Value) -> Result<(), String> {
        let mut input = self.input.lock().map_err(|_| "o Codex fechou")?;
        writeln!(input, "{message}").and_then(|()| input.flush()).map_err(|_| "o Codex fechou".into())
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (send, receive) = channel();
        self.desk.waiting.lock().map_err(|_| "o Codex fechou")?.insert(id, send);
        self.send(&json!({"id": id, "method": method, "params": params}))?;
        // The reader may have closed between the two lines above.
        let deadline = Instant::now() + REPLY;
        loop {
            match receive.recv_timeout(Duration::from_millis(200)) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Disconnected) => return Err("o Codex fechou".into()),
                Err(RecvTimeoutError::Timeout) if !self.alive() => return Err("o Codex fechou".into()),
                Err(RecvTimeoutError::Timeout) if Instant::now() > deadline => return Err("o Codex demorou demais para responder".into()),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// Sends without waiting for the answer.
    fn tell(&self, method: &str, params: Value) {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let _ = self.send(&json!({"id": id, "method": method, "params": params}));
    }

    fn thread(self: &Arc<Self>, mut params: Value) -> Result<Thread, String> {
        let features: Value = OFF.iter().map(|name| ((*name).to_string(), Value::Bool(false))).collect::<serde_json::Map<_, _>>().into();
        let tools: Value = self.tools.iter().map(|name| (name.clone(), json!({"enabled": false}))).collect::<serde_json::Map<_, _>>().into();
        params["cwd"] = self.folder.to_string_lossy().into();
        params["modelProvider"] = "openai".into();
        params["ephemeral"] = true.into();
        params["sandbox"] = "read-only".into();
        params["approvalPolicy"] = "never".into();
        params["environments"] = json!([]);
        params["config"] = json!({"features": features, "web_search": "disabled", "mcp_servers": tools});
        let answer = self.call("thread/start", params)?;
        if answer["modelProvider"].as_str().or(answer["thread"]["modelProvider"].as_str()) != Some("openai") {
            return Err("o Codex está usando outro provedor, que pode cobrar à parte. Parei".into());
        }
        let id = answer["thread"]["id"].as_str().ok_or("o Codex não abriu a conversa")?.to_string();
        let (send, events) = channel();
        self.desk.threads.lock().map_err(|_| "o Codex fechou")?.insert(id.clone(), send);
        Ok(Thread { server: self.clone(), id, events })
    }

    /// A conversation with no tools and nothing of the settings or files of the person.
    pub fn conversation(self: &Arc<Self>, system: &str, best: bool) -> Result<Conversation, String> {
        let choice = if best { &self.models.best } else { &self.models.fast };
        let thread = self.thread(json!({
            "model": choice.model,
            "serviceTier": choice.tier,
            "baseInstructions": system,
            "developerInstructions": "Não use nenhuma ferramenta. Preencha com null os campos que a ação não usa.",
            "isolatedDynamicTools": true,
            "dynamicTools": [],
        }))?;
        Ok(Conversation { thread, effort: choice.effort.clone().unwrap_or("low".into()) })
    }

    /// Starts a voice call and gives the answer to the offer. The conversation behind
    /// it exists only because Codex requires one.
    pub fn call_voice(self: &Arc<Self>, offer: &str, prompt: &str) -> Result<(Thread, String), String> {
        let thread = self.thread(json!({
            "model": self.models.fast.model,
            "baseInstructions": "Responda apenas: ok. Nunca faça mais nada.",
            "developerInstructions": "Nunca use ferramentas.",
        }))?;
        self.call(
            "thread/realtime/start",
            json!({
                "threadId": thread.id,
                "version": "v3",
                "outputModality": "audio",
                "transport": {"type": "webrtc", "sdp": offer},
                "includeStartupContext": false,
                "clientManagedHandoffs": true,
                "delegationAckFiller": false,
                "prompt": prompt,
            }),
        )?;
        let deadline = Instant::now() + Duration::from_secs(12);
        loop {
            let event = thread.events.recv_timeout(deadline.saturating_duration_since(Instant::now())).map_err(|_| "a voz do ChatGPT não respondeu")?;
            match event["method"].as_str() {
                Some("thread/realtime/sdp") => {
                    let sdp = event["params"]["sdp"].as_str().ok_or("a voz do ChatGPT respondeu sem os dados da chamada")?.to_string();
                    return Ok((thread, sdp));
                }
                Some("thread/realtime/error") => return Err(short(event["params"]["message"].as_str().unwrap_or("a voz do ChatGPT falhou"))),
                Some("thread/realtime/closed") => return Err(short(event["params"]["reason"].as_str().unwrap_or("a voz do ChatGPT fechou"))),
                _ => {}
            }
        }
    }
}

fn deliver(desk: &Desk, input: &Mutex<ChildStdin>, mut message: Value) {
    let id = message["id"].clone();
    if message["method"].is_string() && !id.is_null() {
        // A request for permission or for a tool. Nothing here allows it.
        if let Ok(mut input) = input.lock() {
            let _ = writeln!(input, "{}", json!({"id": id, "error": {"code": -32601, "message": "not supported"}})).and_then(|()| input.flush());
        }
    } else if let Some(id) = id.as_u64() {
        let sender = desk.waiting.lock().ok().and_then(|mut waiting| waiting.remove(&id));
        if let Some(sender) = sender {
            let error = message["error"]["message"].as_str().map(short);
            let _ = sender.send(match error {
                Some(error) => Err(format!("Codex: {error}")),
                None => Ok(message["result"].take()),
            });
        }
        return;
    }
    let thread = message["params"]["threadId"].as_str().or(message["params"]["thread"]["id"].as_str()).map(String::from);
    if let (Some(thread), Ok(threads)) = (thread, desk.threads.lock()) {
        if let Some(sender) = threads.get(&thread) {
            let _ = sender.send(message);
        }
    }
}

fn short(text: &str) -> String {
    text.chars().take(200).collect()
}

fn plan_of(answer: &Value) -> Result<(), String> {
    match answer["account"]["type"].as_str() {
        Some("chatgpt") => Ok(()),
        None => Err("entre com a sua conta no aplicativo do ChatGPT (Codex), ou abra o Terminal e digite codex login".into()),
        Some(_) => Err("o Codex não está com o login do ChatGPT, e chave de API cobra à parte. Use: codex login".into()),
    }
}

/// The list comes with the newest first. "Luna" are the light ones and "Sol" the ones
/// for every day.
fn choose(list: &Value) -> Models {
    let list = list.as_array().map(Vec::as_slice).unwrap_or_default();
    let named = |name: &str| list.iter().find(|model| model["id"].as_str().is_some_and(|id| id.contains(name)));
    let default = list.iter().find(|model| model["isDefault"] == true);
    let choice = |model: Option<&Value>, light: bool| {
        let model = model.or(default);
        // The faster service only where it does not spend more of the plan.
        let tier = model
            .and_then(|model| model["serviceTiers"].as_array())
            .into_iter()
            .flatten()
            .find(|tier| tier["id"] == "priority" && tier["description"].as_str().is_some_and(|text| !text.contains("usage")));
        // How much it thinks before the first action: the least that the light one accepts.
        let efforts: Vec<&str> =
            model.and_then(|model| model["supportedReasoningEfforts"].as_array()).into_iter().flatten().filter_map(|effort| effort["reasoningEffort"].as_str().or(effort.as_str())).collect();
        let effort = if light { ["none", "minimal", "low"].into_iter().find(|effort| efforts.contains(effort)) } else { None };
        Choice { effort: effort.map(Into::into), model: model.and_then(|model| model["id"].as_str()).map(Into::into), tier: tier.and_then(|tier| tier["id"].as_str()).map(Into::into) }
    };
    Models { fast: choice(named("luna"), true), best: choice(named("sol"), false) }
}

pub struct Thread {
    server: Arc<Server>,
    id: String,
    pub events: Receiver<Value>,
}

impl Thread {
    /// The voice may start a turn by itself. It is not a request of the person.
    pub fn interrupt(&self, event: &Value) {
        if let Some(turn) = event["params"]["turn"]["id"].as_str() {
            self.server.tell("turn/interrupt", json!({"threadId": self.id, "turnId": turn}));
        }
    }

    pub fn closed(&self) -> bool {
        !self.server.alive()
    }

    pub fn end_voice(&self) {
        self.server.tell("thread/realtime/stop", json!({"threadId": self.id}));
    }
}

impl Drop for Thread {
    fn drop(&mut self) {
        if let Ok(mut threads) = self.server.desk.threads.lock() {
            threads.remove(&self.id);
        }
        self.server.tell("thread/unsubscribe", json!({"threadId": self.id}));
    }
}

pub struct Conversation {
    thread: Thread,
    effort: String,
}

impl Conversation {
    pub fn alive(&self) -> bool {
        self.thread.server.alive()
    }

    pub fn ask(&self, prompt: &str, picture: Option<&Path>, schema: &Value, limit: Duration, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
        let thread = &self.thread;
        let mut input = vec![json!({"type": "text", "text": prompt, "text_elements": []})];
        if let Some(picture) = picture {
            input.push(json!({"type": "localImage", "path": picture}));
        }
        let turn = thread.server.call("turn/start", json!({"threadId": thread.id, "input": input, "effort": self.effort, "outputSchema": schema}))?;
        let result = self.wait(limit, stopped, partial);
        if result.is_err() {
            thread.interrupt(&json!({"params": turn}));
        }
        result
    }

    fn wait(&self, limit: Duration, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
        let (mut item, mut written) = (Value::Null, String::new());
        let mut deadline = Instant::now() + limit;
        let mut answer = None;
        loop {
            match self.thread.events.recv_timeout(Duration::from_millis(50)) {
                Ok(event) => {
                    if event["method"] == "item/agentMessage/delta" {
                        if let Some(more) = event["params"]["delta"].as_str() {
                            if item != event["params"]["itemId"] {
                                item = event["params"]["itemId"].clone();
                                written.clear();
                            }
                            written.push_str(more);
                            let before = Instant::now();
                            partial(&written);
                            // A card may wait for the person in the middle.
                            deadline += before.elapsed();
                        }
                        continue;
                    }
                    if turn_event(&event, &mut answer)? {
                        return answer.ok_or("o Codex terminou sem responder".into());
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return Err("o Codex fechou sem responder".into()),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if stopped() {
                return Err("parado".into());
            }
            if Instant::now() > deadline {
                return Err("o ChatGPT demorou demais para responder".into());
            }
        }
    }
}

/// `true` at the end of the turn.
fn turn_event(event: &Value, answer: &mut Option<String>) -> Result<bool, String> {
    let params = &event["params"];
    let failure = |error: &Value| match error["codexErrorInfo"].as_str() {
        Some("usageLimitExceeded") => "acabou o limite do seu plano do ChatGPT por enquanto".to_string(),
        _ => format!("ChatGPT: {}", short(error["message"].as_str().unwrap_or("erro no Codex"))),
    };
    if !event["id"].is_null() {
        return Err("o Codex tentou usar uma ferramenta própria, então parei por segurança".into());
    }
    match event["method"].as_str() {
        // It tries again by itself.
        Some("error") if params["willRetry"] == true => Ok(false),
        Some("error") => Err(failure(&params["error"])),
        Some("item/started" | "item/completed") => match params["item"]["type"].as_str() {
            Some("agentMessage") => {
                if event["method"] == "item/completed" && params["item"]["phase"] != "commentary" {
                    *answer = params["item"]["text"].as_str().map(Into::into);
                }
                Ok(false)
            }
            Some("userMessage" | "reasoning" | "contextCompaction") => Ok(false),
            // A command, a file change, a search or anything new.
            _ => Err("o Codex tentou usar uma ferramenta própria, então parei por segurança".into()),
        },
        Some("turn/completed") => match params["turn"]["status"].as_str() {
            Some("completed") => Ok(true),
            _ => Err(failure(&params["turn"]["error"])),
        },
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_login_of_chatgpt_is_accepted() {
        assert!(plan_of(&json!({"account": {"type": "chatgpt", "planType": "plus"}})).is_ok());
        for account in [json!(null), json!({"type": "apiKey"}), json!({"type": "amazonBedrock"}), json!({"type": "novidade"})] {
            assert!(plan_of(&json!({"account": account})).is_err());
        }
    }

    #[cfg(unix)]
    #[test]
    fn tells_why_codex_closed() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("assistente-codex-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("codex");
        std::fs::write(&program, "#!/bin/sh\necho 'error: unexpected argument' >&2\nexit 2\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let error = Server::start(&program, &folder, &[]).err().unwrap();
        assert!(error.contains("unexpected argument"), "{error}");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_tool_a_request_or_an_error_ends_the_turn_and_a_new_try_does_not() {
        let mut answer = None;
        let item = |kind: &str| json!({"method": "item/started", "params": {"item": {"type": kind}}});
        for kind in ["commandExecution", "fileChange", "mcpToolCall", "webSearch", "dynamicToolCall", "novidade"] {
            assert!(turn_event(&item(kind), &mut answer).is_err(), "{kind}");
        }
        assert!(turn_event(&json!({"id": 3, "method": "item/commandExecution/requestApproval", "params": {}}), &mut answer).is_err());
        assert_eq!(turn_event(&json!({"method": "error", "params": {"willRetry": true, "error": {"message": "Reconnecting"}}}), &mut answer), Ok(false));
        let limit = json!({"method": "error", "params": {"willRetry": false, "error": {"message": "x", "codexErrorInfo": "usageLimitExceeded"}}});
        assert!(turn_event(&limit, &mut answer).unwrap_err().contains("limite"));
        let said = |phase: Value, text: &str| json!({"method": "item/completed", "params": {"item": {"type": "agentMessage", "phase": phase, "text": text}}});
        assert_eq!(turn_event(&said(json!("commentary"), "vou ver"), &mut answer), Ok(false));
        assert_eq!(answer, None);
        assert_eq!(turn_event(&said(Value::Null, "{}"), &mut answer), Ok(false));
        assert_eq!(turn_event(&json!({"method": "turn/completed", "params": {"turn": {"status": "completed"}}}), &mut answer), Ok(true));
        assert_eq!(answer.as_deref(), Some("{}"));
        assert!(turn_event(&json!({"method": "turn/completed", "params": {"turn": {"status": "interrupted"}}}), &mut answer).is_err());
    }

    #[test]
    fn chooses_the_light_model_and_the_speed_that_costs_the_same() {
        let tier = |text: &str| json!([{"id": "priority", "description": text}]);
        let list = json!([
            {"id": "gpt-9-astra", "isDefault": true, "serviceTiers": tier("2x speed, increased usage")},
            {"id": "gpt-9-sol", "serviceTiers": tier("2x speed, increased usage")},
            {"id": "gpt-9-luna", "serviceTiers": tier("1.5x speed"), "supportedReasoningEfforts": [{"reasoningEffort": "low"}, {"reasoningEffort": "minimal"}]},
            {"id": "gpt-8-luna"},
        ]);
        let models = choose(&list);
        assert_eq!(models.fast, Choice { effort: Some("minimal".into()), model: Some("gpt-9-luna".into()), tier: Some("priority".into()) });
        assert_eq!(models.best, Choice { effort: None, model: Some("gpt-9-sol".into()), tier: None });
        assert_eq!(choose(&json!([{"id": "outro", "isDefault": true}])).fast.model.as_deref(), Some("outro"));
        assert_eq!(choose(&Value::Null), Models::default());
    }
}
