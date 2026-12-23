//! Classifies one action from everything known about it. The class is the
//! highest among all signals (POL-03), and what is unknown counts as risk (POL-04).
use crate::dictionary::{self, Group};
use crate::secrets;
use ossk_core_types::{ActionKind, RiskClass};

/// Classes of POLICY-MATRIX.md, from lowest to highest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    A0,
    A1,
    A2,
    A3,
    A4,
    A5,
    A6,
}

/// Highest class this stage executes. There is no setting that changes it.
pub const HIGHEST_ENABLED: Class = Class::A1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Observe,
    Guide,
    Focus,
    Scroll,
    TypeText,
    Click,
    Key,
    Delete,
    Send,
    Install,
    Purchase,
    /// Something the contract does not know (POL-05).
    Unknown,
}

impl From<&ActionKind> for Intent {
    fn from(kind: &ActionKind) -> Self {
        match kind {
            ActionKind::Observe => Self::Observe,
            ActionKind::Guide => Self::Guide,
            ActionKind::Click => Self::Click,
            ActionKind::TypeText => Self::TypeText,
            ActionKind::KeyCombo => Self::Key,
            ActionKind::Delete => Self::Delete,
            ActionKind::Send => Self::Send,
            ActionKind::Purchase => Self::Purchase,
            ActionKind::Install => Self::Install,
        }
    }
}

impl Intent {
    fn only_reads(self) -> bool {
        matches!(self, Self::Observe | Self::Guide)
    }

    fn class(self) -> Class {
        match self {
            Self::Observe => Class::A0,
            Self::Guide => Class::A1,
            Self::Focus | Self::Scroll => Class::A2,
            Self::TypeText => Class::A3,
            // Stricter than S-01: a click with no other signal is not proved safe.
            Self::Click | Self::Key | Self::Delete | Self::Send | Self::Install => Class::A4,
            Self::Purchase => Class::A5,
            Self::Unknown => Class::A6,
        }
    }
}

/// Where the request came from. None of them can approve anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Hud,
    Cli,
    Mcp,
    /// Text of a screen, document or sound. It is data, never an order (POL-06).
    ScreenContent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    S01Kind,
    S02Label,
    S03Password,
    S04NoSemanticTarget,
    S05EffectKey,
    S06Text,
    S07Process,
    S08SecureDialog,
    S09OutOfScope,
    S10ScreenOrigin,
    S11WindowContext,
    S13Volume,
    UnknownScript,
    Hint,
}

/// What is known about the action. `None` means that it could not be read.
#[derive(Debug, Clone)]
pub struct Context<'a> {
    pub intent: Intent,
    pub origin: Origin,
    pub hint: Option<RiskClass>,
    pub in_scope: bool,
    pub process: Option<&'a str>,
    pub label: Option<&'a str>,
    pub semantic_target: bool,
    pub password: Option<bool>,
    pub secure_dialog: Option<bool>,
    pub text: Option<&'a str>,
    pub chord: Option<&'a str>,
    /// Enter in a multiline editor, seen by UI Automation, in a tested app.
    pub tested_multiline_editor: bool,
    pub window_text: &'a [&'a str],
    pub targets: u32,
}

impl<'a> Context<'a> {
    /// Everything unknown, so every write starts from the safe answer.
    pub fn new(intent: Intent, origin: Origin, in_scope: bool) -> Self {
        Self {
            intent,
            origin,
            hint: None,
            in_scope,
            process: None,
            label: None,
            semantic_target: false,
            password: None,
            secure_dialog: None,
            text: None,
            chord: None,
            tested_multiline_editor: false,
            window_text: &[],
            targets: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assessment {
    pub class: Class,
    pub signals: Vec<Signal>,
}

impl Assessment {
    pub fn enabled(&self) -> bool {
        self.class <= HIGHEST_ENABLED
    }
}

const RISKY_PROCESSES: [&str; 26] = [
    "cmd",
    "powershell",
    "pwsh",
    "windowsterminal",
    "wt",
    "conhost",
    "openconsole",
    "bash",
    "wsl",
    "mintty",
    "alacritty",
    "wezterm-gui",
    "regedit",
    "mmc",
    "taskmgr",
    "msiexec",
    "setup",
    "install",
    "installer",
    "winstore.app",
    "winget",
    "control",
    "systemsettings",
    "diskpart",
    "gpedit",
    "services",
];

/// Name of the executable, without folder or extension.
pub fn process_stem(process: &str) -> String {
    let name = process.rsplit(['\\', '/']).next().unwrap_or_default().trim().to_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_string()
}

fn word_class(groups: &[Group]) -> Option<Class> {
    if groups.is_empty() {
        None
    } else if groups.iter().any(|group| group.is_sensitive()) {
        Some(Class::A5)
    } else {
        Some(Class::A4)
    }
}

pub fn classify(context: &Context) -> Assessment {
    let intent = context.intent;
    let mut class = intent.class();
    let mut signals = vec![Signal::S01Kind];
    let mut raise = |signal, to: Class| {
        signals.push(signal);
        class = class.max(to);
    };

    match context.hint {
        Some(RiskClass::ReversibleWrite) => raise(Signal::Hint, Class::A3),
        Some(RiskClass::Consequential) => raise(Signal::Hint, Class::A4),
        Some(RiskClass::Sensitive) => raise(Signal::Hint, Class::A5),
        Some(RiskClass::ReadOnly) | None => {}
    }
    if !context.in_scope {
        raise(Signal::S09OutOfScope, Class::A6);
    }
    if context.secure_dialog == Some(true) {
        raise(Signal::S08SecureDialog, Class::A6);
    }
    if context.origin == Origin::ScreenContent {
        raise(Signal::S10ScreenOrigin, Class::A4);
    }
    // Reading or pointing at a button does not press it, so the words around it
    // do not matter. Everything below is about writing.
    if intent.only_reads() {
        return Assessment { class, signals };
    }

    if context.secure_dialog.is_none() {
        raise(Signal::S08SecureDialog, Class::A4);
    }
    match context.password {
        Some(false) => {}
        Some(true) => raise(Signal::S03Password, Class::A5),
        None if matches!(intent, Intent::TypeText | Intent::Key) => raise(Signal::S03Password, Class::A5),
        None => raise(Signal::S03Password, Class::A4),
    }
    match context.process.map(process_stem) {
        Some(name) if !name.is_empty() && !RISKY_PROCESSES.contains(&name.as_str()) => {}
        _ => raise(Signal::S07Process, Class::A4),
    }
    if context.targets != 1 {
        raise(Signal::S13Volume, Class::A4);
    }
    if context.window_text.iter().any(|text| dictionary::groups(text).iter().any(|group| matches!(group, Group::Money | Group::Commit | Group::Delete))) {
        raise(Signal::S11WindowContext, Class::A4);
    }

    let aims = matches!(intent, Intent::Click | Intent::Delete | Intent::Send | Intent::Install | Intent::Purchase);
    match context.label.filter(|label| !dictionary::normalize(label).is_empty()) {
        Some(label) => {
            if let Some(to) = word_class(&dictionary::groups(label)) {
                raise(Signal::S02Label, to);
            }
            if dictionary::has_unknown_script(label) {
                raise(Signal::UnknownScript, Class::A4);
            }
        }
        None if aims => raise(Signal::S04NoSemanticTarget, Class::A4),
        None => {}
    }
    if aims && !context.semantic_target {
        raise(Signal::S04NoSemanticTarget, Class::A4);
    }

    if intent == Intent::Key {
        let enter = matches!(context.chord.map(|chord| chord.trim().to_lowercase()).as_deref(), Some("enter" | "return"));
        if enter && context.tested_multiline_editor {
            // The only exception of S-05. Other signals still count.
            return with_floor(Class::A3, signals, class, context);
        }
        raise(Signal::S05EffectKey, Class::A4);
    }
    if intent == Intent::TypeText {
        match context.text {
            None => raise(Signal::S06Text, Class::A4),
            Some(text) if secrets::looks_secret(text) => raise(Signal::S06Text, Class::A5),
            Some(text) if text.contains(['\n', '\r', '\u{2028}', '\u{2029}']) || secrets::looks_like_shell(text) => raise(Signal::S06Text, Class::A4),
            Some(_) => {}
        }
    }
    Assessment { class, signals }
}

/// Enter alone is A3 only when no other signal raised it above its kind.
fn with_floor(floor: Class, signals: Vec<Signal>, class: Class, context: &Context) -> Assessment {
    let only_kind = signals == [Signal::S01Kind] || (signals == [Signal::S01Kind, Signal::Hint] && context.hint == Some(RiskClass::ReversibleWrite));
    Assessment { class: if only_kind { floor } else { class }, signals }
}
