//! The accounts of the person: whether each official program is here and signed in, and
//! how to install it and sign in by the browser. The password is typed on the page of the
//! company, and never passes here.
use crate::brain::{self, Brain, Kind};
use crate::{codex, free, gemini, grok, usage};
use serde_json::json;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Still being seen.
    Looking,
    /// The program is not in this computer.
    Missing,
    /// It is here, and says why it cannot answer.
    Out(String),
    /// A free service without a key.
    NoKey,
    Ready,
}

pub fn state(kind: Kind, folder: &Path) -> State {
    match kind {
        Kind::ChatGpt => {
            if brain::find(kind).is_none() {
                return State::Missing;
            }
            match codex::shared(folder) {
                Ok(server) => {
                    if let Ok(answer) = server.call("account/rateLimits/read", json!({})) {
                        usage::windows(kind, usage::codex(&answer));
                    }
                    State::Ready
                }
                Err(why) => State::Out(why),
            }
        }
        Kind::Claude => match brain::find(kind) {
            None => State::Missing,
            Some(program) => match Brain::new(kind, program, folder.into()).check(&|| false) {
                Ok(()) => State::Ready,
                Err(why) => State::Out(why),
            },
        },
        Kind::Grok => match brain::find(kind) {
            None => State::Missing,
            Some(_) if grok::signed(folder) => State::Ready,
            Some(_) => State::Out("falta entrar na sua conta".into()),
        },
        Kind::Gemini if gemini::has_key(folder) => State::Ready,
        Kind::Gemini => State::NoKey,
        other if free::has_key(folder, other) => State::Ready,
        _ => State::NoKey,
    }
}

/// Where the free keys are made, and what to do there.
pub fn page(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Gemini => ("https://aistudio.google.com/apikey", "Entre com sua conta Google e clique em Criar chave de API."),
        Kind::Groq => ("https://console.groq.com/keys", "Entre com o Google e clique em Create API Key. Groq, com Q, não é o Grok do X."),
        Kind::Mistral => ("https://console.mistral.ai/api-keys", "Entre, escolha o plano grátis (Experiment ou Free) e clique em Create new key."),
        Kind::Router => ("https://openrouter.ai/keys", "Entre com o Google e clique em Create Key. Só uso os modelos sem preço."),
        Kind::ChatGpt => ("https://chatgpt.com/codex/settings/usage", ""),
        Kind::Claude => ("https://claude.ai/settings/usage", ""),
        Kind::Grok => ("https://grok.com/", ""),
    }
}

/// The official installer of each company, and then the sign-in by the browser. It runs
/// in a window that the person sees.
fn script(kind: Kind, folder: &Path, install: bool) -> Option<String> {
    let home = grok::home(folder);
    let (name, get, enter) = match kind {
        Kind::ChatGpt => (
            "Codex, da OpenAI",
            "$env:CODEX_NON_INTERACTIVE='1'; irm https://chatgpt.com/codex/install.ps1 | iex".to_string(),
            "$p = @(\"$env:LOCALAPPDATA\\Programs\\OpenAI\\Codex\\bin\\codex.exe\", (Get-Command codex -ErrorAction SilentlyContinue).Source) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1; & $p login".to_string(),
        ),
        Kind::Claude => (
            "Claude Code, da Anthropic",
            "irm https://claude.ai/install.ps1 | iex".into(),
            "$p = @(\"$env:USERPROFILE\\.local\\bin\\claude.exe\", (Get-Command claude -ErrorAction SilentlyContinue).Source) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1; & $p auth login".into(),
        ),
        Kind::Grok => (
            "Grok Build, da xAI",
            "irm https://x.ai/cli/install.ps1 | iex".into(),
            format!("$env:GROK_HOME='{}'; & \"$env:USERPROFILE\\.grok\\bin\\grok.exe\" login", home.display().to_string().replace('\'', "''")),
        ),
        _ => return None,
    };
    let get = if install { format!("Write-Host 'Instalando o {name}...'; {get}; ") } else { String::new() };
    Some(format!(
        "$Host.UI.RawUI.WindowTitle = 'Assistente: conectar {}'; {get}Write-Host ''; Write-Host 'Agora entre na sua conta no navegador que vai abrir. Depois volte ao assistente.'; {enter}; Write-Host ''; Write-Host 'Pronto. Pode fechar esta janela.'; Start-Sleep 6",
        kind.name()
    ))
}

/// `false` when nothing opened.
pub fn sign_in(kind: Kind, folder: &Path, install: bool) -> bool {
    let Some(script) = script(kind, folder, install) else { return false };
    let _ = std::fs::create_dir_all(grok::home(folder));
    let system = std::env::var_os("SYSTEMROOT").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
    let mut command = Command::new(system.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script]).stdin(Stdio::null());
    // A key in the environment would change who is billed.
    for name in ["OPENAI_API_KEY", "ANTHROPIC_API_KEY", "XAI_API_KEY"] {
        command.env_remove(name);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0000_0010); // CREATE_NEW_CONSOLE
    }
    command.spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_official_addresses_are_run() {
        for (kind, address) in [(Kind::ChatGpt, "https://chatgpt.com/codex/install.ps1"), (Kind::Claude, "https://claude.ai/install.ps1"), (Kind::Grok, "https://x.ai/cli/install.ps1")] {
            let all = script(kind, Path::new("/tmp/o'x"), true).unwrap();
            assert!(all.contains(address) && all.matches("https://").count() == 1 && all.contains("login"), "{all}");
            assert!(!script(kind, Path::new("/tmp"), false).unwrap().contains("https://"));
        }
        assert!(script(Kind::Grok, Path::new("/tmp/o'x"), false).unwrap().contains("o''x"));
        assert!(script(Kind::Groq, Path::new("/tmp"), true).is_none());
    }

    #[test]
    fn a_free_service_waits_for_its_key() {
        let folder = std::env::temp_dir().join(format!("ossk-conta-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(state(Kind::Groq, &folder), State::NoKey);
        free::keep(&folder, Kind::Groq, "gsk_abcdefghijklmnopqrstuvwxyz0123456789").unwrap();
        assert_eq!((state(Kind::Groq, &folder), state(Kind::Gemini, &folder)), (State::Ready, State::NoKey));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
