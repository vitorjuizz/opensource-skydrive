//! Risk words in Brazilian Portuguese and English (S-02, S-11).
//!
//! A match can only raise the class. The absence of a match proves nothing.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Send,
    Delete,
    Commit,
    System,
    Money,
    Credential,
}

impl Group {
    /// Blocked with no way to approve.
    pub fn is_sensitive(self) -> bool {
        matches!(self, Self::Money | Self::Credential)
    }
}

/// Changes with every edit of the lists below.
pub const VERSION: &str = "1";

/// Beginnings of words, without accents and in lower case. A stem that
/// ends in "." matches only the whole word: "pin." is not "pintar".
const STEMS: [(Group, &[&str]); 6] = [
    (
        Group::Send,
        &["envi", "mand", "respond", "respost", "encaminh", "public", "publiqu", "post", "compartilh", "convid", "send", "sent", "submi", "repl", "forward", "publish", "shar", "invit", "tweet"],
    ),
    (
        Group::Delete,
        &[
            "exclu",
            "apag",
            "delet",
            "remov",
            "remoc",
            "descart",
            "esvazi",
            "limp",
            "sobrescrev",
            "sobrescrit",
            "sobreescrev",
            "format",
            "elimin",
            "discard",
            "empty",
            "clear",
            "overwrit",
            "eras",
            "trash",
            "wipe",
            "wiping",
            "lixeir",
        ],
    ),
    (Group::Commit, &["confirm", "conclu", "finaliz", "assin", "aceit", "autoriz", "emit", "concord", "permit", "finish", "complet", "sign", "accept", "agree", "authori", "allow", "approv", "aprov"]),
    (
        Group::System,
        &["instal", "desinstal", "atualiz", "execut", "reinici", "deslig", "encerr", "uninstal", "updat", "upgrad", "run.", "runs.", "running", "restart", "reboot", "shutdown", "logout", "signout"],
    ),
    (
        Group::Money,
        &[
            "pagar", "pague", "pagu", "pago.", "pagos.", "paga.", "pagas.", "pagand", "pagam", "pagou", "compr", "transfer", "transfir", "transfiz", "pix.", "bolet", "cartao", "cartoes", "checkout",
            "pay.", "pays.", "paying", "payment", "paid", "buy.", "buys.", "buying", "bought", "purchas", "subscri", "card.", "cards.", "order", "billing",
        ],
    ),
    (Group::Credential, &["senh", "token", "entrar", "entre.", "entrando", "entrou", "login", "logar", "logue", "password", "passcode", "passphrase", "signin", "otp.", "mfa.", "2fa.", "pin."]),
];

const PHRASES: [(Group, &[&str]); 4] = [
    (Group::Money, &["assinar plano", "assine o plano", "assinar o plano", "place order"]),
    (
        Group::Credential,
        &[
            "codigo de verificacao",
            "codigo de seguranca",
            "chave de acesso",
            "chave de api",
            "fazer login",
            "faca login",
            "verification code",
            "security code",
            "access key",
            "api key",
            "secret key",
            "private key",
            "log in",
            "sign in",
        ],
    ),
    (Group::System, &["shut down", "sign out", "log out"]),
    (Group::Send, &["emitir nota", "emita nota"]),
];

/// Lower case, no accents, no invisible characters, one space between words.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars().filter(|c| !is_invisible(*c)) {
        for c in c.to_lowercase() {
            if ('\u{300}'..='\u{36f}').contains(&c) {
                continue;
            }
            let c = without_accent(c);
            if c.is_alphanumeric() {
                if gap && !out.is_empty() {
                    out.push(' ');
                }
                gap = false;
                out.push(c);
            } else {
                gap = true;
            }
        }
    }
    out
}

fn is_invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

fn without_accent(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

/// Every group found in the text.
pub fn groups(text: &str) -> Vec<Group> {
    let text = normalize(text);
    let padded = format!(" {text} ");
    let mut found = Vec::new();
    let mut add = |group| {
        if !found.contains(&group) {
            found.push(group);
        }
    };
    for (group, stems) in STEMS {
        if text.split(' ').any(|word| {
            stems.iter().any(|stem| match stem.strip_suffix('.') {
                Some(whole) => word == whole,
                None => word.starts_with(stem),
            })
        }) {
            add(group);
        }
    }
    for (group, phrases) in PHRASES {
        if phrases.iter().any(|phrase| padded.contains(&format!(" {phrase} "))) {
            add(group);
        }
    }
    found
}

/// A letter outside the Latin alphabet: another language, or a look-alike letter
/// used to hide a word. There is no dictionary for it (POL-04).
pub fn has_unknown_script(text: &str) -> bool {
    normalize(text).chars().any(|c| c.is_alphabetic() && !c.is_ascii())
}
