//! Talks to the official Claude Code or Codex already installed and signed in by
//! the person. It never sees the credential, and refuses anything billed apart
//! from the plan.
use crate::plan;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    ClaudeFast,
    ClaudeBest,
    ChatGpt,
}

const ANSWER: Duration = Duration::from_secs(90);
const CHECK: Duration = Duration::from_secs(25);

/// The child sees only these. A key or another address in the environment could
/// change who is billed or where the text goes.
const ENVIRONMENT: [&str; 30] = [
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

fn command(program: &Path, folder: &Path) -> Command {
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

/// Where the official installers put each program, then the PATH.
pub fn find(kind: Kind) -> Option<PathBuf> {
    let name = if kind == Kind::ChatGpt { "codex" } else { "claude" };
    let mut folders = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        folders.push(PathBuf::from(home).join(".local").join("bin"));
    }
    if let Some(data) = std::env::var_os("APPDATA") {
        let npm = PathBuf::from(data).join("npm");
        if kind != Kind::ChatGpt {
            folders.push(npm.join("node_modules").join("@anthropic-ai").join("claude-code").join("bin"));
        }
        folders.push(npm);
    }
    if let Some(data) = std::env::var_os("LOCALAPPDATA") {
        folders.push(PathBuf::from(&data).join("Programs").join("OpenAI").join("Codex").join("bin"));
        folders.push(PathBuf::from(data).join("Microsoft").join("WinGet").join("Links"));
    }
    folders.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let extensions: &[&str] = if cfg!(windows) { &["exe", "cmd"] } else { &[""] };
    folders.iter().flat_map(|folder| extensions.iter().map(move |extension| folder.join(name).with_extension(extension))).find(|path| path.is_file())
}

/// Runs to the end, or kills it when the time is over or the person stops.
fn run(mut command: Command, input: Option<&str>, limit: Duration, stopped: &dyn Fn() -> bool, mut line: impl FnMut(&str) -> Result<(), String>) -> Result<bool, String> {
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

fn kill(child: &mut Child) {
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
}

pub struct Brain {
    kind: Kind,
    program: PathBuf,
    folder: PathBuf,
    checked: bool,
    claude: Option<Claude>,
}

impl Drop for Brain {
    fn drop(&mut self) {
        self.reset();
    }
}

impl Brain {
    /// `folder` is private to this app: its files hold only our own instructions.
    pub fn new(kind: Kind, program: PathBuf, folder: PathBuf) -> Self {
        Self { kind, program, folder, checked: false, claude: None }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Forgets the conversation. Each request of the person starts a new one.
    pub fn reset(&mut self) {
        if let Some(mut claude) = self.claude.take() {
            kill(&mut claude.child);
        }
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
        match self.kind {
            Kind::ClaudeFast | Kind::ClaudeBest => {
                command.args(["auth", "status"]);
                run(command, None, CHECK, stopped, |line| {
                    text.push_str(line);
                    Ok(())
                })?;
                let status: Value = serde_json::from_str(&text).map_err(|_| "não consegui conferir o login do Claude Code. Atualize com: claude update")?;
                claude_plan(&status)?;
            }
            Kind::ChatGpt => {
                // The answer comes in the error output.
                command.args(["login", "status"]).stdin(Stdio::null());
                let output = command.stderr(Stdio::piped()).output().map_err(|_| "não consegui iniciar o Codex")?;
                let text = String::from_utf8_lossy(&output.stderr).into_owned() + &String::from_utf8_lossy(&output.stdout);
                codex_plan(&text)?;
            }
        }
        self.checked = true;
        Ok(())
    }

    /// Gets ready before the person asks, to answer sooner.
    pub fn warm(&mut self) {
        if self.checked && self.kind != Kind::ChatGpt && self.claude.is_none() {
            self.claude = self.start_claude().ok();
        }
    }

    pub fn ask(&mut self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String> {
        self.check(stopped)?;
        let answer = if self.kind == Kind::ChatGpt { self.ask_codex(prompt, stopped) } else { self.ask_claude(prompt, stopped) };
        if answer.is_err() {
            self.reset();
        }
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
            "--tools",
            "",
            "--strict-mcp-config",
            "--setting-sources",
            "",
            "--no-session-persistence",
            "--disable-slash-commands",
        ]);
        command.args(["--model", if self.kind == Kind::ClaudeFast { "haiku" } else { "sonnet" }]).arg("--system-prompt-file").arg(&system);
        if self.kind == Kind::ClaudeBest {
            command.args(["--effort", "low"]);
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|_| "não consegui iniciar o Claude Code")?;
        let input = child.stdin.take().ok_or("sem entrada")?;
        let lines = reader(&mut child)?;
        Ok(Claude { child, input, lines })
    }

    fn ask_claude(&mut self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String> {
        if self.claude.is_none() {
            self.claude = Some(self.start_claude()?);
        }
        let claude = self.claude.as_mut().ok_or("sem processo")?;
        let message = json!({"type": "user", "message": {"role": "user", "content": [{"type": "text", "text": prompt}]}});
        writeln!(claude.input, "{message}").and_then(|()| claude.input.flush()).map_err(|_| "o Claude Code fechou")?;
        let deadline = Instant::now() + ANSWER;
        loop {
            match claude.lines.recv_timeout(Duration::from_millis(50)) {
                Ok(line) => {
                    if let Some(answer) = claude_line(&line)? {
                        return Ok(answer);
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

    fn ask_codex(&self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String> {
        let folder = self.empty_folder()?;
        let schema = self.folder.join("formato.json");
        std::fs::write(&schema, plan::schema()).map_err(|_| "sem acesso à pasta do programa")?;
        let mut command = command(&self.program, &folder);
        command.args([
            "exec",
            "--json",
            "--ephemeral",
            "--ignore-user-config",
            "--ignore-rules",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--web-search",
            "disabled",
            "--no-subagents",
            "--effort",
            "low",
        ]);
        for feature in ["shell_tool", "apps", "plugins", "hooks", "image_generation", "browser_use", "computer_use", "in_app_browser"] {
            command.args(["--disable", feature]);
        }
        command.args(["-c", "forced_login_method=chatgpt", "--output-schema"]).arg(&schema).arg("-");
        let mut answer = None;
        let input = format!("{}\n\nNão use nenhuma ferramenta. Preencha com null os campos que a ação não usa.\n\n{prompt}", plan::SYSTEM);
        let ok = run(command, Some(&input), ANSWER, stopped, |line| {
            if let Some(text) = codex_line(line)? {
                answer = Some(text);
            }
            Ok(())
        })?;
        answer.filter(|_| ok).ok_or("o Codex não respondeu. Veja se ainda há limite no seu plano".into())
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

fn codex_plan(text: &str) -> Result<(), String> {
    let text = text.to_lowercase();
    if text.contains("logged in using chatgpt") {
        Ok(())
    } else if text.contains("not logged in") {
        Err("entre no Codex primeiro: abra o Terminal e digite codex login".into())
    } else {
        Err("o Codex não está com o login do ChatGPT, e chave de API cobra à parte. Use: codex login".into())
    }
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

fn codex_line(line: &str) -> Result<Option<String>, String> {
    let Ok(event) = serde_json::from_str::<Value>(line) else { return Ok(None) };
    let kind = event["type"].as_str().unwrap_or_default();
    if kind == "error" || kind == "turn.failed" {
        let text = event["message"].as_str().or(event["error"]["message"].as_str()).unwrap_or("erro no Codex");
        return Err(format!("Codex: {}", text.chars().take(200).collect::<String>()));
    }
    if !kind.starts_with("item.") {
        return Ok(None);
    }
    match event["item"]["type"].as_str() {
        Some("agent_message") => Ok((kind == "item.completed").then(|| event["item"]["text"].as_str().unwrap_or_default().to_string())),
        Some("reasoning" | "error" | "todo_list") => Ok(None),
        // A command, a file change, a search or anything new.
        _ => Err("o Codex tentou usar uma ferramenta própria, então parei por segurança".into()),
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
        assert!(codex_plan("WARNING: x\nLogged in using ChatGPT\n").is_ok());
        for text in ["Not logged in", "Logged in using an API key - sk-***", ""] {
            assert!(codex_plan(text).is_err());
        }
    }

    #[test]
    fn a_session_with_tools_or_a_key_is_refused() {
        let init = |tools: Value, key: &str| claude_line(&json!({"type": "system", "subtype": "init", "tools": tools, "mcp_servers": [], "apiKeySource": key}).to_string());
        assert_eq!(init(json!([]), "none"), Ok(None));
        assert!(init(json!(["Bash"]), "none").is_err() && init(json!([]), "ANTHROPIC_API_KEY").is_err() && init(Value::Null, "none").is_err());
        assert_eq!(claude_line(r#"{"type":"result","subtype":"success","is_error":false,"result":"{}"}"#), Ok(Some("{}".into())));
        assert!(claude_line(r#"{"type":"result","subtype":"success","is_error":true,"result":"limit"}"#).is_err());
        assert_eq!(codex_line(r#"{"type":"item.completed","item":{"type":"agent_message","text":"x"}}"#), Ok(Some("x".into())));
        for tool in ["command_execution", "file_change", "mcp_tool_call", "web_search", "novidade"] {
            assert!(codex_line(&json!({"type": "item.started", "item": {"type": tool}}).to_string()).is_err());
        }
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
        let mut brain = Brain::new(Kind::ClaudeFast, program, folder.clone());
        assert_eq!(brain.ask("oi", &|| false).unwrap(), "key= test= home=yes");
        assert_eq!(brain.ask("de novo", &|| false).unwrap(), "key= test= home=yes");
        let start = Instant::now();
        assert_eq!(brain.ask("dormir", &|| start.elapsed() > Duration::from_millis(200)), Err("parado".into()));
        assert!(start.elapsed() < Duration::from_secs(3) && brain.claude.is_none());
        drop(brain);
        let _ = std::fs::remove_dir_all(folder);
    }
}
