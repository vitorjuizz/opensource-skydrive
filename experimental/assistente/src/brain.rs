//! Talks to the official Claude Code or Codex already installed and signed in by
//! the person. It never sees the credential, and refuses anything billed apart
//! from the plan.
use crate::{codex, grok, plan, usage};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Claude,
    ChatGpt,
    Gemini,
    Groq,
    Router,
    Mistral,
    /// The account of the person, by the program of xAI.
    Grok,
}

impl Kind {
    pub fn chatgpt(self) -> bool {
        self == Self::ChatGpt
    }
    /// May use what it receives, and has people who may read it.
    pub fn costs_nothing(self) -> bool {
        matches!(self, Self::Gemini | Self::Groq | Self::Router | Self::Mistral | Self::Grok)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT",
            Self::Claude => "Claude",
            Self::Gemini => "Gemini",
            Self::Groq => "Groq",
            Self::Router => "OpenRouter",
            Self::Mistral => "Mistral",
            Self::Grok => "Grok",
        }
    }
}

const ANSWER: Duration = Duration::from_secs(90);
const CHECK: Duration = Duration::from_secs(25);

/// The child sees only these. A key or another address in the environment could
/// change who is billed or where the text goes.
const ENVIRONMENT: [&str; 31] = [
    "CODEX_HOME",
    "PATH",
    "PATHEXT",
    "SYSTEMROOT",
    "SYSTEMDRIVE",
    "WINDIR",
    "COMSPEC",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "USERNAME",
    "USERDOMAIN",
    "HOMEDRIVE",
    "HOMEPATH",
    "HOME",
    "APPDATA",
    "LOCALAPPDATA",
    "PROGRAMDATA",
    "PROGRAMFILES",
    "PROGRAMFILES(X86)",
    "PROGRAMW6432",
    "COMMONPROGRAMFILES",
    "COMMONPROGRAMFILES(X86)",
    "COMMONPROGRAMW6432",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "OS",
    "COMPUTERNAME",
    "PUBLIC",
    "ALLUSERSPROFILE",
    "LANG",
];

pub(crate) fn command(program: &Path, folder: &Path) -> Command {
    let mut command = Command::new(program);
    command.env_clear().current_dir(folder).stderr(Stdio::null());
    for (name, value) in std::env::vars_os() {
        if name.to_str().is_some_and(|name| ENVIRONMENT.contains(&name.to_uppercase().as_str())) {
            command.env(name, value);
        }
    }
    command.env("DISABLE_AUTOUPDATER", "1").env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

pub fn find(kind: Kind) -> Option<PathBuf> {
    find_all(kind).into_iter().next()
}

/// Where the official installers put each program, then the PATH.
pub fn find_all(kind: Kind) -> Vec<PathBuf> {
    if kind == Kind::Grok {
        let mut folders: Vec<PathBuf> = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|home| PathBuf::from(home).join(".grok").join("bin")).into_iter().collect();
        folders.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
        return folders.into_iter().map(|folder| folder.join("grok").with_extension(if cfg!(windows) { "exe" } else { "" })).filter(|path| path.is_file()).collect();
    }
    if kind.costs_nothing() {
        // Only for who gave a key.
        let ready = std::env::var_os("LOCALAPPDATA").is_some_and(|data| {
            let folder = PathBuf::from(data).join("OSSK Assistente");
            if kind == Kind::Gemini { crate::gemini::has_key(&folder) } else { crate::free::has_key(&folder, kind) }
        });
        return if ready { vec![crate::free::curl()] } else { Vec::new() };
    }
    let name = if kind.chatgpt() { "codex" } else { "claude" };
    let mut folders = Vec::new();
    if let Some(data) = std::env::var_os("LOCALAPPDATA").filter(|_| kind.chatgpt()) {
        // The ChatGPT app keeps its own, up to date, in a folder for each version.
        let mut versions: Vec<_> = std::fs::read_dir(PathBuf::from(data).join("OpenAI").join("Codex").join("bin"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| Some((std::fs::metadata(entry.path().join("codex.exe")).ok()?.modified().ok()?, entry.path())))
            .collect();
        versions.sort();
        folders.extend(versions.into_iter().rev().map(|(_, folder)| folder));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        folders.push(PathBuf::from(home).join(".local").join("bin"));
    }
    if let Some(data) = std::env::var_os("APPDATA") {
        let npm = PathBuf::from(data).join("npm");
        let modules = npm.join("node_modules");
        folders.push(if kind.chatgpt() {
            modules.join(r"@openai\codex\node_modules\@openai\codex-win32-x64\vendor\x86_64-pc-windows-msvc\bin")
        } else {
            modules.join("@anthropic-ai").join("claude-code").join("bin")
        });
        folders.push(npm);
    }
    if let Some(data) = std::env::var_os("LOCALAPPDATA") {
        folders.push(PathBuf::from(&data).join("Programs").join("OpenAI").join("Codex").join("bin"));
        folders.push(PathBuf::from(data).join("Microsoft").join("WinGet").join("Links"));
    }
    folders.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let extensions: &[&str] = if cfg!(windows) { &["exe", "cmd"] } else { &[""] };
    folders.iter().flat_map(|folder| extensions.iter().map(move |extension| folder.join(name).with_extension(extension))).filter(|path| path.is_file()).collect()
}

/// Runs to the end, or kills it when the time is over or the person stops.
pub(crate) fn run(mut command: Command, input: Option<&str>, limit: Duration, stopped: &dyn Fn() -> bool, mut line: impl FnMut(&str) -> Result<(), String>) -> Result<bool, String> {
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|_| "não consegui iniciar o programa")?;
    let mut stdin = child.stdin.take().ok_or("sem entrada")?;
    if let Some(input) = input {
        let _ = stdin.write_all(input.as_bytes());
    }
    drop(stdin);
    let lines = reader(&mut child)?;
    let deadline = Instant::now() + limit;
    let mut result = Ok(());
    loop {
        match lines.recv_timeout(Duration::from_millis(50)) {
            Ok(text) => result = line(&text),
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if result.is_ok() && stopped() {
            result = Err("parado".into());
        } else if result.is_ok() && Instant::now() > deadline {
            result = Err("demorou demais para responder".into());
        }
        if let Err(error) = result {
            kill(&mut child);
            return Err(error);
        }
    }
    child.wait().map(|status| status.success()).map_err(|_| "terminou com erro".into())
}

fn reader(child: &mut Child) -> Result<Receiver<String>, String> {
    let output = child.stdout.take().ok_or("sem saída")?;
    let (send, receive) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines() {
            let Ok(line) = line else { break };
            if send.send(line).is_err() {
                break;
            }
        }
    });
    Ok(receive)
}

pub(crate) fn kill(child: &mut Child) {
    // A .cmd starts another process, which has to end too.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let system = std::env::var_os("SYSTEMROOT").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
        let _ = Command::new(system.join("System32").join("taskkill.exe"))
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .creation_flags(0x0800_0000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

struct Claude {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    limits: Vec<usage::Window>,
    turns: u32,
}

pub struct Brain {
    kind: Kind,
    program: PathBuf,
    folder: PathBuf,
    checked: bool,
    claude: Option<Claude>,
    chat: Option<codex::Conversation>,
    /// Being opened for the next question: each one carries all it needs, and a
    /// conversation that grows pays for every screen again.
    next: Option<std::thread::JoinHandle<Result<codex::Conversation, String>>>,
    /// The model that thinks more.
    hard: bool,
    picture: Option<PathBuf>,
}

/// One account of each service, in the order of the person. When one fails, or its limit
/// ends, the next one answers.
pub struct Relay {
    list: Vec<Brain>,
    at: usize,
    /// Until when each one rests, after its limit ended.
    asleep: Vec<Option<Instant>>,
    /// The fastest answers first, whatever the order.
    fastest: bool,
    aid: (bool, Option<PathBuf>),
    /// The question has a page of a bank or of the government.
    pub guarded: bool,
    /// Why the first one did not answer.
    pub note: Option<String>,
}

impl Relay {
    /// `None` begins with the fastest. `off` has the ones the person does not want.
    pub fn new(first: Option<Kind>, off: &[Kind], folder: &Path) -> Option<Self> {
        let mut kinds: Vec<Kind> = usage::KINDS.into_iter().filter(|kind| !off.contains(kind) && (*kind != Kind::Grok || grok::signed(folder))).collect();
        match first {
            // The free ones are one choice: all of them come before the plans, or after.
            Some(first) => kinds.sort_by_key(|kind| if first.costs_nothing() { !kind.costs_nothing() } else { *kind != first }),
            None => kinds.sort_by_key(|kind| usage::pace(*kind)),
        }
        let list: Vec<Brain> = kinds.into_iter().filter_map(|kind| Some(Brain::new(kind, find(kind)?, folder.into()))).collect();
        Self::of(list, first.is_none())
    }

    fn of(list: Vec<Brain>, fastest: bool) -> Option<Self> {
        (!list.is_empty()).then(|| Self { asleep: vec![None; list.len()], list, at: 0, fastest, aid: (false, None), guarded: false, note: None })
    }

    fn awake(&self, index: usize) -> bool {
        self.asleep[index].is_none_or(|until| Instant::now() >= until)
    }

    pub fn aid(&mut self, hard: bool, picture: Option<&Path>) {
        self.aid = (hard, picture.map(Into::into));
        self.list[self.at].aid(hard, picture);
    }

    pub fn ask(&mut self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String> {
        self.follow(prompt, stopped, &mut |_| false)
    }

    pub fn follow(&mut self, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
        let mut tried = vec![false; self.list.len()];
        loop {
            tried[self.at] = true;
            let kind = self.list[self.at].kind;
            let (mut acted, began) = (false, Instant::now());
            let refused = self.guarded && kind.costs_nothing();
            let result = if refused {
                Err("página de banco ou do governo não vai para IA grátis".into())
            } else {
                // A free one that is slow today gives its place while nothing was written.
                let others = kind.costs_nothing() && (0..self.list.len()).any(|index| !tried[index] && self.awake(index) && self.list[index].kind.costs_nothing());
                let patience = Duration::from_millis(if self.aid.0 || self.aid.1.is_some() { 9_000 } else { 4_000 });
                let wrote = std::cell::Cell::new(false);
                let late = || others && !wrote.get() && began.elapsed() > patience;
                let result = self.list[self.at].follow(prompt, &|| stopped() || late(), &mut |text| {
                    wrote.set(true);
                    acted |= partial(text);
                    acted
                });
                if result.is_err() && late() && !stopped() { Err("demorou".into()) } else { result }
            };
            let error = match result {
                Ok(answer) => {
                    usage::answered(kind, began.elapsed());
                    return Ok(answer);
                }
                Err(error) => error,
            };
            if !stopped() && !refused && !error.contains("imagens") && !error.contains("grande demais") {
                usage::failed(kind, &error);
                if error.contains("limite") || error.contains("limit") {
                    // The free ones count by the minute, the plans by the hour.
                    self.asleep[self.at] = Some(Instant::now() + Duration::from_secs(if kind.costs_nothing() { 70 } else { 3_600 }));
                } else if kind.costs_nothing() && !error.contains("formato") {
                    // A key that is refused, or a service that is down, costs time in each request.
                    self.asleep[self.at] = Some(Instant::now() + Duration::from_secs(if error == "demorou" { 90 } else { 300 }));
                }
            }
            // The ones that rest have their turn only when nobody else is left.
            let left: Vec<usize> = (0..self.list.len()).filter(|index| !tried[*index]).collect();
            let next = left.iter().copied().find(|index| self.awake(*index)).or(left.first().copied());
            let Some(next) = next.filter(|_| !stopped()) else {
                // For a page that is not protected, the first one has its chance again.
                self.at = (0..self.list.len()).find(|index| self.awake(*index)).unwrap_or(0);
                return Err(error);
            };
            // The free ones take turns all the time: only the end of a plan is news.
            self.note = (!kind.costs_nothing()).then(|| format!("{} não respondeu ({error}). Usei o {}.", kind.name(), self.list[next].kind.name()));
            self.at = next;
            let (hard, picture) = self.aid.clone();
            self.list[self.at].aid(hard, picture.as_deref());
            if acted {
                // The next one gets the screen as it is now.
                return Err(error);
            }
        }
    }

    /// Among the free ones, the fastest is always asked first: when its limit ends, it
    /// rests and the next one has its turn.
    fn turn(&mut self) {
        let used = self.at;
        if self.fastest {
            let mut order: Vec<usize> = (0..self.list.len()).collect();
            order.sort_by_key(|index| usage::pace(self.list[*index].kind));
            self.sort(&order);
        } else if self.list[used].kind.costs_nothing() {
            let start = self.list.iter().position(|brain| brain.kind.costs_nothing()).unwrap_or(used);
            let end = self.list.iter().rposition(|brain| brain.kind.costs_nothing()).unwrap_or(used);
            let mut order: Vec<usize> = (0..self.list.len()).collect();
            order[start..=end].sort_by_key(|index| usage::pace(self.list[*index].kind));
            self.sort(&order);
        }
    }

    fn sort(&mut self, order: &[usize]) {
        let mut list: Vec<Option<Brain>> = std::mem::take(&mut self.list).into_iter().map(Some).collect();
        self.asleep = order.iter().map(|index| self.asleep[*index]).collect();
        self.list = order.iter().filter_map(|index| list[*index].take()).collect();
    }

    /// Ready for the next request. The first one gets another chance after some time.
    pub fn rest(&mut self) {
        let old = self.at;
        self.list[old].aid(false, None);
        self.list[old].reset();
        self.turn();
        self.at = (0..self.list.len()).find(|index| self.awake(*index)).unwrap_or(0);
        let brain = &mut self.list[self.at];
        brain.aid(false, None);
        brain.warm();
    }

    pub fn now(&self) -> Kind {
        self.list[self.at].kind
    }
}

impl Drop for Brain {
    fn drop(&mut self) {
        self.reset();
    }
}

impl Brain {
    /// `folder` is private to this app: its files hold only our own instructions.
    pub fn new(kind: Kind, program: PathBuf, folder: PathBuf) -> Self {
        Self { kind, program, folder, checked: false, claude: None, chat: None, next: None, hard: false, picture: None }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Forgets the conversation. Each request of the person starts a new one.
    pub fn reset(&mut self) {
        if let Some(mut claude) = self.claude.take() {
            kill(&mut claude.child);
        }
        (self.chat, self.next) = (None, None);
    }

    fn empty_folder(&self) -> Result<PathBuf, String> {
        // Nothing here for the tool to read as project instructions.
        let folder = self.folder.join("vazio");
        std::fs::create_dir_all(&folder).map_err(|_| "sem acesso à pasta do programa")?;
        Ok(folder)
    }

    /// Confirms that the sign-in is the one of the plan.
    pub fn check(&mut self, stopped: &dyn Fn() -> bool) -> Result<(), String> {
        if self.checked {
            return Ok(());
        }
        let folder = self.empty_folder()?;
        let mut text = String::new();
        let mut command = command(&self.program, &folder);
        // The others check when they open.
        if self.kind == Kind::Claude {
            command.args(["auth", "status"]);
            run(command, None, CHECK, stopped, |line| {
                text.push_str(line);
                Ok(())
            })?;
            let status: Value = serde_json::from_str(&text).map_err(|_| "não consegui conferir o login do Claude Code. Atualize com: claude update")?;
            claude_plan(&status)?;
        }
        self.checked = true;
        Ok(())
    }

    /// The next question goes to the model that thinks more, with a picture or not.
    pub fn aid(&mut self, hard: bool, picture: Option<&Path>) {
        if self.hard != hard {
            self.hard = hard;
            // Each question carries all it needs, so another conversation can answer.
            self.reset();
        }
        self.picture = picture.map(Into::into);
    }

    /// Gets ready before the person asks, to answer sooner.
    pub fn warm(&mut self) {
        if self.kind.chatgpt() {
            if self.chat.as_ref().is_none_or(|chat| !chat.alive()) {
                self.chat = self.start_chat().ok();
            }
        } else if self.kind == Kind::Claude && self.claude.is_none() {
            // The sign-in is seen now, and not when the person already waits for the answer.
            let began = Instant::now();
            if self.check(&|| began.elapsed() > Duration::from_secs(5)).is_ok() {
                self.claude = self.start_claude().ok();
            }
        }
    }

    pub fn ask(&mut self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String> {
        self.follow(prompt, stopped, &mut |_| false)
    }

    /// `partial` gets all that was written until now, each time more is.
    pub fn follow(&mut self, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
        self.check(stopped)?;
        let answer = match self.kind {
            Kind::ChatGpt => self.ask_chat(prompt, stopped, partial),
            Kind::Claude => self.ask_claude(prompt, stopped, partial),
            Kind::Gemini => {
                let picture = self.picture.take();
                crate::gemini::ask(&self.program, &self.folder, self.hard, picture.as_deref(), prompt, stopped, partial)
            }
            Kind::Grok => {
                if self.picture.take().is_some() {
                    return Err("o Grok por aqui não vê imagens".into());
                }
                grok::ask(&self.program, &self.folder, self.hard, prompt, stopped, partial)
            }
            kind => crate::free::ask(kind, &self.program, &self.folder, self.picture.take().is_some(), prompt, stopped, partial),
        };
        if answer.is_err() {
            self.reset();
        }
        answer
    }

    fn start_chat(&self) -> Result<codex::Conversation, String> {
        codex::shared(&self.folder)?.conversation(plan::SYSTEM, self.hard)
    }

    fn ask_chat(&mut self, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
        let ready = self.chat.take().or_else(|| self.next.take()?.join().ok()?.ok()).filter(codex::Conversation::alive);
        let chat = match ready {
            Some(chat) => chat,
            None => self.start_chat()?,
        };
        let picture = self.picture.take();
        let schema = serde_json::from_str(&plan::schema()).map_err(|_| "formato inválido")?;
        let answer = chat.ask(prompt, picture.as_deref(), &schema, ANSWER, stopped, partial);
        let (folder, hard) = (self.folder.clone(), self.hard);
        self.next = Some(std::thread::spawn(move || codex::shared(&folder)?.conversation(plan::SYSTEM, hard)));
        answer
    }

    fn start_claude(&self) -> Result<Claude, String> {
        let folder = self.empty_folder()?;
        let system = self.folder.join("instrucoes.txt");
        std::fs::write(&system, plan::SYSTEM).map_err(|_| "sem acesso à pasta do programa")?;
        let mut command = command(&self.program, &folder);
        command.args([
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--tools",
            "",
            "--strict-mcp-config",
            "--setting-sources",
            "",
            "--no-session-persistence",
            "--disable-slash-commands",
        ]);
        command.args(["--model", if self.hard { "sonnet" } else { "haiku" }]).arg("--system-prompt-file").arg(&system);
        if self.hard {
            command.args(["--effort", "low"]);
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|_| "não consegui iniciar o Claude Code")?;
        let input = child.stdin.take().ok_or("sem entrada")?;
        let lines = reader(&mut child)?;
        Ok(Claude { turns: 0, child, input, lines, limits: usage::of(Kind::Claude).windows })
    }

    fn ask_claude(&mut self, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
        let answer = self.ask_claude_here(prompt, stopped, partial)?;
        if self.claude.as_mut().is_some_and(|claude| {
            claude.turns += 1;
            claude.turns >= 3
        }) {
            // Opens while the actions run.
            self.reset();
            self.claude = self.start_claude().ok();
        }
        Ok(answer)
    }

    fn ask_claude_here(&mut self, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
        if self.claude.is_none() {
            self.claude = Some(self.start_claude()?);
        }
        let claude = self.claude.as_mut().ok_or("sem processo")?;
        let message = json!({"type": "user", "message": {"role": "user", "content": [{"type": "text", "text": prompt}]}});
        writeln!(claude.input, "{message}").and_then(|()| claude.input.flush()).map_err(|_| "o Claude Code fechou")?;
        let mut deadline = Instant::now() + ANSWER;
        let mut written = String::new();
        loop {
            match claude.lines.recv_timeout(Duration::from_millis(50)) {
                Ok(line) => {
                    if line.contains("rate_limit_event") {
                        let event = serde_json::from_str(&line).unwrap_or_default();
                        if let Some(window) = usage::claude(&event)? {
                            claude.limits.retain(|other| other.minutes != window.minutes);
                            claude.limits.push(window);
                            usage::windows(Kind::Claude, claude.limits.clone());
                        }
                        continue;
                    }
                    if let Some(answer) = claude_line(&line)? {
                        return Ok(answer);
                    }
                    if let Some(more) = claude_piece(&line) {
                        written.push_str(&more);
                        let before = Instant::now();
                        partial(&written);
                        // A card may wait for the person in the middle.
                        deadline += before.elapsed();
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return Err("o Claude Code fechou sem responder".into()),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if stopped() {
                return Err("parado".into());
            }
            if Instant::now() > deadline {
                return Err("o Claude demorou demais para responder".into());
            }
        }
    }
}

fn claude_plan(status: &Value) -> Result<(), String> {
    if status["loggedIn"] != true {
        return Err("entre no Claude Code primeiro: abra o Terminal e digite claude".into());
    }
    if status["authMethod"] == "claude.ai" && status["apiProvider"] == "firstParty" {
        Ok(())
    } else {
        Err("o Claude Code está com chave ou outro provedor, que cobram à parte. Entre com o login do seu plano".into())
    }
}

fn claude_piece(line: &str) -> Option<String> {
    let event: Value = serde_json::from_str(line).ok()?;
    let delta = &event["event"]["delta"];
    (event["type"] == "stream_event" && delta["type"] == "text_delta").then(|| delta["text"].as_str().map(Into::into)).flatten()
}

/// `Ok(Some)` ends the turn. The first line says what the session can do.
fn claude_line(line: &str) -> Result<Option<String>, String> {
    let Ok(event) = serde_json::from_str::<Value>(line) else { return Ok(None) };
    match event["type"].as_str() {
        Some("system") if event["subtype"] == "init" => {
            let empty = |name: &str| event[name].as_array().is_some_and(Vec::is_empty);
            if !empty("tools") || !empty("mcp_servers") {
                return Err("o Claude Code abriu com ferramentas próprias, então parei por segurança".into());
            }
            if event["apiKeySource"] != "none" {
                return Err("o Claude Code está usando chave de API, que cobra à parte. Parei".into());
            }
            Ok(None)
        }
        Some("result") => {
            if event["is_error"] == true || event["subtype"] != "success" {
                let text = event["result"].as_str().unwrap_or("erro no Claude Code").chars().take(200).collect::<String>();
                return Err(format!("Claude: {text}"));
            }
            Ok(event["result"].as_str().map(Into::into))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_login_of_the_plan_is_accepted() {
        assert!(claude_plan(&json!({"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty"})).is_ok());
        for status in [
            json!({}),
            json!({"loggedIn": false, "authMethod": "none", "apiProvider": "firstParty"}),
            json!({"loggedIn": true, "authMethod": "api_key", "apiProvider": "firstParty"}),
            json!({"loggedIn": true, "authMethod": "api_key_helper", "apiProvider": "firstParty"}),
            json!({"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "bedrock"}),
            json!({"loggedIn": true}),
        ] {
            assert!(claude_plan(&status).is_err(), "{status}");
        }
    }

    #[test]
    fn a_session_with_tools_or_a_key_is_refused() {
        let init = |tools: Value, key: &str| claude_line(&json!({"type": "system", "subtype": "init", "tools": tools, "mcp_servers": [], "apiKeySource": key}).to_string());
        assert_eq!(init(json!([]), "none"), Ok(None));
        assert!(init(json!(["Bash"]), "none").is_err() && init(json!([]), "ANTHROPIC_API_KEY").is_err() && init(Value::Null, "none").is_err());
        assert_eq!(claude_line(r#"{"type":"result","subtype":"success","is_error":false,"result":"{}"}"#), Ok(Some("{}".into())));
        assert!(claude_line(r#"{"type":"result","subtype":"success","is_error":true,"result":"limit"}"#).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_child_gets_a_clean_environment_and_a_stop_ends_it() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("assistente-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("claude");
        std::fs::write(
            &program,
            r#"#!/bin/sh
if [ "$1" = auth ]; then echo '{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"firstParty"}'; exit; fi
echo '{"type":"system","subtype":"init","tools":[],"mcp_servers":[],"apiKeySource":"none"}'
while read -r line; do
  case "$line" in *dormir*) sleep 30;; esac
  echo "{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"key=$ANTHROPIC_API_KEY test=$CARGO_MANIFEST_DIR home=${HOME:+yes}\"}"
done
"#,
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut brain = Brain::new(Kind::Claude, program, folder.clone());
        assert_eq!(brain.ask("oi", &|| false).unwrap(), "key= test= home=yes");
        assert_eq!(brain.ask("de novo", &|| false).unwrap(), "key= test= home=yes");
        let start = Instant::now();
        assert_eq!(brain.ask("dormir", &|| start.elapsed() > Duration::from_millis(200)), Err("parado".into()));
        assert!(start.elapsed() < Duration::from_secs(3) && brain.claude.is_none());
        drop(brain);
        let _ = std::fs::remove_dir_all(folder);
    }
}
