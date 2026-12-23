//! What a session may read. Only a window the person chose enters it.
use crate::risk::process_stem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource<'a> {
    Window(&'a str),
    Folder(&'a str),
    Domain(&'a str),
}

/// Apps whose windows are never listed or read. A web page is not covered: the
/// process is the browser.
const EXCLUDED: [&str; 26] = [
    "1password",
    "bitwarden",
    "keepass",
    "keepassxc",
    "keeper",
    "keeperpasswordmanager",
    "lastpass",
    "dashlane",
    "nordpass",
    "enpass",
    "roboform",
    "protonpass",
    "proton pass",
    "authy",
    "authy desktop",
    "winauth",
    "authenticator",
    "credentialuibroker",
    "consent",
    "logonui",
    "lockapp",
    "certmgr",
    "ledger live",
    "trezor suite",
    "exodus",
    "electrum",
];

pub fn is_excluded(process: &str) -> bool {
    let name = process_stem(process);
    // A process that cannot be named cannot be cleared either.
    name.is_empty() || EXCLUDED.contains(&name.as_str())
}

#[derive(Debug, Default)]
pub struct Scope {
    window: Option<String>,
}

impl Scope {
    /// One window at a time: a new choice replaces the old one.
    pub fn choose_window(&mut self, id: &str) {
        self.window = Some(id.into()).filter(|id: &String| !id.trim().is_empty());
    }

    /// Folders and domains have no operation at this stage, so none is allowed.
    pub fn allows(&self, resource: Resource) -> bool {
        match resource {
            Resource::Window(id) => self.window.as_deref() == Some(id),
            Resource::Folder(_) | Resource::Domain(_) => false,
        }
    }
}
