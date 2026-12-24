//! Grok by Grok Build, the official program of xAI, with the account of the person: she
//! signs in by the browser, and no key of the paid API is used. It has a folder of its
//! own, without the settings of other programs, and what it writes there is erased.
use crate::{brain, plan};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(90);

/// Where the sign-in of this program lives, apart from the one the person may have.
pub fn home(folder: &Path) -> PathBuf {
    folder.join("grok")
}

pub fn signed(folder: &Path) -> bool {
    home(folder).join("auth.json").is_file()
}

pub fn sign_out(folder: &Path) -> bool {
    std::fs::remove_dir_all(home(folder)).is_ok()
}

pub fn ask(program: &Path, folder: &Path, hard: bool, prompt: &str, stopped: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
    if !signed(folder) {
        return Err("entre na conta do Grok em IAs e limites".into());
    }
    let (empty, file) = (folder.join("vazio"), home(folder).join("pedido.txt"));
    std::fs::create_dir_all(&empty).and_then(|()| std::fs::write(&file, prompt)).map_err(|_| "sem acesso à pasta do programa")?;
    let mut command = brain::command(program, &empty);
    command.env("GROK_HOME", home(folder)).env("GROK_MEMORY", "0").env("GROK_DISABLE_AUTOUPDATER", "1");
    for name in ["AGENTS", "HOOKS", "MCPS", "RULES", "SKILLS"] {
        command.env(format!("GROK_CLAUDE_{name}_ENABLED"), "0").env(format!("GROK_CURSOR_{name}_ENABLED"), "0");
    }
    command.arg("--prompt-file").arg(&file).arg("--cwd").arg(&empty);
    command.args(["--output-format", "streaming-messages-json", "--include-partial-messages", "--verbatim", "--no-subagents", "--no-plan", "--disable-web-search", "--max-turns", "1"]);
    // Only a tool that touches nothing, and even so each kind is denied.
    command.args(["--tools", "todo_write", "--system-prompt-override", plan::SYSTEM]);
    for kind in ["Bash", "Edit", "Write", "Read", "Grep", "WebFetch", "MCPTool"] {
        command.args(["--deny", kind]);
    }
    if !hard {
        command.args(["--effort", "low"]);
    }
    let (mut said, mut end) = (String::new(), None);
    let result = brain::run(command, None, LIMIT, stopped, |line| {
        match read(line)? {
            Some(Piece::More(more)) => {
                said.push_str(&more);
                partial(&said);
            }
            Some(Piece::End(text)) => end = Some(text),
            None => {}
        }
        Ok(())
    });
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir_all(home(folder).join("sessions"));
    result?;
    end.filter(|text| !text.trim().is_empty()).or(Some(said).filter(|said| !said.trim().is_empty())).ok_or("o Grok não respondeu".into())
}

#[derive(Debug, PartialEq)]
enum Piece {
    More(String),
    End(String),
}

fn read(line: &str) -> Result<Option<Piece>, String> {
    let Ok(event) = serde_json::from_str::<Value>(line) else { return Ok(None) };
    let words = |value: &Value| value.as_str().unwrap_or_default().to_string();
    match event["type"].as_str() {
        Some("system") if event["subtype"] == "init" => {
            if event["apiKeySource"] != "oauth" {
                return Err("o Grok está com chave de API, que cobra à parte. Parei".into());
            }
            if event["mcp_servers"].as_array().is_some_and(|list| !list.is_empty()) {
                return Err("o Grok abriu com ferramentas de fora, então parei por segurança".into());
            }
            Ok(None)
        }
        Some("stream_event") => {
            let delta = &event["event"]["delta"];
            Ok((delta["type"] == "text_delta").then(|| Piece::More(words(&delta["text"]))))
        }
        Some("result") if event["is_error"] == true || event["subtype"] != "success" => {
            let why = format!("{} {}", words(&event["result"]), event["errors"]).to_lowercase();
            Err(if ["limit", "quota", "credit", "usage"].iter().any(|word| why.contains(word)) { "o limite da sua conta do Grok acabou por enquanto".into() } else { "o Grok não respondeu".into() })
        }
        Some("result") => Ok(Some(Piece::End(words(&event["result"])))),
        Some("error") => Err("o Grok não respondeu; confira o login em IAs e limites".into()),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_account_of_the_person_and_no_tools_from_outside() {
        let init = |source: &str, servers: &str| read(&format!(r#"{{"type":"system","subtype":"init","apiKeySource":"{source}","mcp_servers":{servers}}}"#));
        assert_eq!(init("oauth", "[]"), Ok(None));
        assert!(init("user", "[]").is_err() && init("oauth", r#"[{"name":"x"}]"#).is_err());
        assert_eq!(read(r#"{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"oi"}}}"#), Ok(Some(Piece::More("oi".into()))));
        assert_eq!(read(r#"{"type":"result","subtype":"success","is_error":false,"result":"{}"}"#), Ok(Some(Piece::End("{}".into()))));
        assert!(read(r#"{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["usage limit"]}"#).unwrap_err().contains("limite"));
        assert_eq!(read("não é json"), Ok(None));
    }

    #[cfg(unix)]
    #[test]
    fn the_question_goes_by_a_file_that_is_erased() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("ossk-grok-{}", std::process::id()));
        std::fs::create_dir_all(home(&folder).join("sessions")).unwrap();
        let program = folder.join("grok.sh");
        std::fs::write(&program, "#!/bin/sh\necho '{\"type\":\"system\",\"subtype\":\"init\",\"apiKeySource\":\"oauth\",\"mcp_servers\":[]}'\necho \"{\\\"type\\\":\\\"result\\\",\\\"subtype\\\":\\\"success\\\",\\\"is_error\\\":false,\\\"result\\\":\\\"$(cat \"$2\") key=$XAI_API_KEY\\\"}\"\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let ask = || ask(&program, &folder, false, "a tela", &|| false, &mut |_| false);
        assert!(ask().unwrap_err().contains("entre na conta"));
        std::fs::write(home(&folder).join("auth.json"), "{}").unwrap();
        assert_eq!(ask().as_deref(), Ok("a tela key="));
        assert!(!home(&folder).join("pedido.txt").exists() && !home(&folder).join("sessions").exists() && signed(&folder));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
