//! "Permitir sempre": what the person released for good, how far each release
//! goes, and where it is kept. The model neither sees nor changes this list.
use crate::guard::{self, Verdict};
use crate::plan::Action;
use ossk_core_types::{AccessibleElement, WindowRef};
use ossk_policy::dictionary::normalize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// One kind of step, in one program, on one control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    key: String,
    /// Released a step that has a consequence, and not only one of the careful mode.
    strong: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub scope: Scope,
    pub since: u64,
    pub uses: u64,
}

/// Buttons that say nothing about what they confirm.
const GENERIC: [&str; 17] =
    ["ok", "sim", "yes", "confirmar", "confirm", "continuar", "continue", "aceitar", "accept", "aceito", "concordo", "agree", "aplicar", "apply", "permitir", "allow", "avancar"];
use crate::guard::BROWSERS;

/// Counters such as "(3)" change all the time and are not part of the place.
fn place(title: &str) -> String {
    normalize(title).split(' ').filter(|word| !word.chars().all(|c| c.is_ascii_digit())).collect::<Vec<_>>().join(" ")
}

/// The site is the last part of a title: "Notícia | g1 - Google Chrome".
fn site(title: &str) -> String {
    let parts: Vec<String> = crate::places::parts(title).iter().map(|part| place(part)).filter(|part| !part.is_empty()).collect();
    let browser = |part: &String| ["google chrome", "microsoft edge", "mozilla firefox", "brave", "opera", "vivaldi"].iter().any(|name| part.contains(name));
    parts.iter().rev().find(|part| !browser(part)).cloned().unwrap_or_default()
}

/// How far "sempre" goes for this step: every card has one. `None` only for what never
/// runs, or when the program cannot be known.
pub fn scope(action: &Action, element: Option<&AccessibleElement>, window: Option<&WindowRef>, typed_in: Option<&str>) -> Option<Scope> {
    let verdict = guard::judge(action, element, window, typed_in);
    let strong = match &verdict {
        // Money is never released for good.
        Verdict::Never(_) | Verdict::Pay(_) => return None,
        Verdict::Ask(_) => true,
        Verdict::Go => false,
    };
    let make = |parts: &[&str], label: String| Some(Scope { key: json!(parts).to_string(), strong, label });
    match action {
        Action::OpenApp(name) => return make(&["abrir", &normalize(name)], format!("Abrir o programa \"{}\"", guard::clean(name))),
        Action::OpenSite(address) => {
            let host = address.strip_prefix("https://")?.split(['/', '?', '#']).next()?.to_lowercase();
            return make(&["site", &host], format!("Abrir páginas de {host}"));
        }
        Action::SwitchWindow(_) | Action::Bring(_) | Action::MoveTo { .. } | Action::Arrange(_) => return make(&["janela"], "Abrir, trazer, mover e minimizar janelas".into()),
        Action::CopyText(_) => return make(&["copiar_texto"], "Copiar textos da tela".into()),
        Action::CloseWindow { process, .. } => return if process.is_empty() { None } else { make(&["fechar", process], format!("Fechar janelas de {process}")) },
        Action::MoveFiles { .. } => return make(&["mover_arquivos"], "Mover arquivos para subpastas da mesma pasta".into()),
        Action::Tab(_) => return make(&["aba"], "Trocar de aba no Chrome".into()),
        Action::Minimize(_) => return make(&["minimizar"], "Minimizar janelas".into()),
        Action::CloseTab(_) => return make(&["fechar_aba"], "Fechar abas do Chrome".into()),
        Action::OpenItem(name) => return make(&["icone", &normalize(name)], format!("Abrir \"{}\" da área de trabalho", guard::clean(name))),
        Action::Wait
        | Action::Look
        | Action::Show { .. }
        | Action::Print(_)
        | Action::Search { .. }
        | Action::Sheet { .. }
        | Action::Document(_)
        | Action::Popup
        | Action::Pages { .. }
        | Action::Create { .. }
        | Action::Transcribe(_)
        | Action::Rename { .. }
        | Action::Message { .. }
        | Action::Rule(_)
        | Action::Tick { .. }
        | Action::Repeat { .. }
        | Action::ReadText(_)
        | Action::Note { .. }
        | Action::Check(_)
        | Action::Erase { .. }
        | Action::Wipe => return None,
        _ => {}
    }
    let window = window?;
    let program = window.process.to_lowercase();
    // A name in letters that are not read here still tells one control from another.
    let name = element.map(|e| Some(normalize(&e.name)).filter(|name| !name.is_empty()).unwrap_or_else(|| e.name.trim().to_lowercase())).unwrap_or_default();
    let generic = name.is_empty() || GENERIC.contains(&name.as_str());
    if program.is_empty() {
        return None;
    }
    // A plain "OK" is another thing in another question. On the web the site counts.
    let whole = matches!(action, Action::Click { .. }) && generic || matches!(action, Action::Key(keys) if strong && keys == "enter");
    let web = BROWSERS.contains(&program.as_str());
    let title = if whole {
        place(&window.title)
    } else if web {
        site(&window.title)
    } else {
        String::new()
    };
    let at = match (whole, web) {
        (true, _) => format!(" na janela \"{}\" de {program}", guard::clean(&window.title)),
        (_, true) => format!(" no site \"{}\" em {program}", guard::clean(&title)),
        _ => format!(" em {program}"),
    };
    let called = |e: &AccessibleElement| if e.name.trim().is_empty() { "sem nome".to_string() } else { format!("\"{}\"", guard::clean(&e.name)) };
    match action {
        Action::Click { double, .. } => {
            let element = element?;
            // Each message has its own text: what is released is to click on messages.
            if guard::is_passage(&element.role, &element.name) {
                return make(&["texto", &program, &title, if *double { "2" } else { "1" }], format!("Clicar em mensagens e textos longos{at}"));
            }
            let (kind, verb) = if *double { ("clicar2", "Clicar duas vezes em") } else { ("clicar", "Clicar em") };
            make(&[kind, &program, &title, &element.role, &name], format!("{verb} {}{at}", called(element)))
        }
        // A card or a document is another matter than any text.
        Action::Type { text, .. } | Action::Paste { text, .. } if guard::secret(text) => {
            make(&["numeros", &program, &title, &name], format!("Escrever também números de documento, cartão ou código no campo {}{at}", called(element?)))
        }
        Action::Type { .. } => make(&["escrever", &program, &title, &name], format!("Escrever qualquer texto no campo {}{at}", called(element?))),
        Action::Paste { text, .. } if guard::is_link(text) => make(&["colar_link", &program, &title, &name], format!("Colar links no campo {}{at}", called(element?))),
        Action::Paste { .. } => make(&["colar", &program, &title, &name], format!("Colar qualquer texto no campo {}{at}", called(element?))),
        Action::CopyLink(_) => make(&["copiar_link", &program], format!("Copiar links em {program}")),
        Action::Key(keys) if keys == "enter" && strong => {
            let field = typed_in.map(normalize).unwrap_or_default();
            let after = if field.is_empty() { String::new() } else { format!(" depois de escrever em \"{}\"", guard::clean(typed_in?)) };
            make(&["enter", &program, &title, &field], format!("Apertar Enter{after}{at}"))
        }
        Action::Key(keys) => make(&["tecla", &program, &title, keys], format!("Apertar {keys}{at}")),
        Action::Table { .. } => make(&["tabela", &program], format!("Preencher células de planilhas em {program}")),
        Action::Scroll { .. } => make(&["rolar", &program, &title], format!("Rolar a tela{at}")),
        _ => None,
    }
}

/// The steps that use the mouse and the keyboard of the person, in one program.
pub fn takeover(process: &str) -> Scope {
    let process = process.to_lowercase();
    Scope { key: json!(["assumir", process]).to_string(), strong: true, label: format!("Usar seu mouse e teclado em {process}, quando não der para agir por trás") }
}

/// The texts of the windows of one program go to the model of the plan.
/// A picture shows more than the names of the controls: it has its own card.
pub fn seeing(process: &str) -> Scope {
    let process = process.to_lowercase();
    Scope { key: json!(["ver", process]).to_string(), strong: true, label: format!("Enviar ao seu plano a imagem das janelas de {process} quando a lista de botões não bastar") }
}

pub fn sending(process: &str) -> Scope {
    let process = process.to_lowercase();
    Scope { key: json!(["enviar", process]).to_string(), strong: true, label: format!("Enviar ao seu plano os textos das janelas de {process} nos pedidos que precisam de IA") }
}

#[derive(Debug, Default)]
pub struct Store {
    file: Option<PathBuf>,
    list: Vec<Grant>,
}

impl Store {
    /// A file that is missing, damaged or was written by another account gives an
    /// empty list: everything is asked again.
    pub fn open(file: &Path) -> Self {
        let list = std::fs::read(file).ok().and_then(|data| seal::open(&data)).and_then(|text| parse(&text)).unwrap_or_default();
        Self { file: Some(file.into()), list }
    }

    pub fn list(&self) -> &[Grant] {
        &self.list
    }

    pub fn allows(&self, scope: &Scope) -> bool {
        self.list.iter().any(|grant| grant.scope.key == scope.key && (grant.scope.strong || !scope.strong))
    }

    pub fn used(&mut self, scope: &Scope) {
        if let Some(grant) = self.list.iter_mut().find(|grant| grant.scope.key == scope.key) {
            grant.uses += 1;
            let _ = self.save();
        }
    }

    /// Fails when it could not be written: then it was not registered.
    pub fn keep(&mut self, scope: &Scope) -> Result<(), String> {
        let before = self.list.clone();
        self.list.retain(|grant| grant.scope.key != scope.key);
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        self.list.push(Grant { scope: scope.clone(), since, uses: 0 });
        self.save().inspect_err(|_| self.list = before)
    }

    pub fn remove(&mut self, index: usize) -> Result<(), String> {
        if index < self.list.len() {
            self.list.remove(index);
        }
        self.save()
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.list.clear();
        self.save()
    }

    fn save(&self) -> Result<(), String> {
        let Some(file) = &self.file else { return Ok(()) };
        let list: Vec<Value> = self.list.iter().map(|g| json!({"chave": g.scope.key, "forte": g.scope.strong, "texto": g.scope.label, "desde": g.since, "usos": g.uses})).collect();
        let data = seal::close(&json!({"versao": 1, "permissoes": list}).to_string()).ok_or("o Windows não protegeu o registro")?;
        let part = file.with_extension("novo");
        std::fs::write(&part, data).and_then(|()| std::fs::rename(&part, file)).map_err(|_| "não consegui gravar o registro".into())
    }
}

fn parse(text: &str) -> Option<Vec<Grant>> {
    let value: Value = serde_json::from_str(text).ok()?;
    if value["versao"] != 1 {
        return None;
    }
    value["permissoes"]
        .as_array()?
        .iter()
        .map(|g| {
            Some(Grant { scope: Scope { key: g["chave"].as_str()?.into(), strong: g["forte"].as_bool()?, label: g["texto"].as_str()?.into() }, since: g["desde"].as_u64()?, uses: g["usos"].as_u64()? })
        })
        .collect()
}

/// Sealed by Windows for this account, so text typed into the file is refused.
#[cfg(windows)]
pub(crate) mod seal {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};
    use windows::core::PCWSTR;

    const PURPOSE: &[u8] = b"OSSK Assistente: permissoes";

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() }
    }
    fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        // SAFETY: Windows gave this memory with this size, and it is freed once.
        unsafe {
            let data = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(Some(HLOCAL(out.pbData.cast())));
            data
        }
    }
    pub fn close(text: &str) -> Option<Vec<u8>> {
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: the inputs live during the call and are only read.
        unsafe { CryptProtectData(&blob(text.as_bytes()), PCWSTR::null(), Some(&blob(PURPOSE)), None, None, CRYPTPROTECT_UI_FORBIDDEN, &raw mut out) }.ok()?;
        Some(take(out))
    }
    pub fn open(data: &[u8]) -> Option<String> {
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: as above.
        unsafe { CryptUnprotectData(&blob(data), None, Some(&blob(PURPOSE)), None, None, CRYPTPROTECT_UI_FORBIDDEN, &raw mut out) }.ok()?;
        String::from_utf8(take(out)).ok()
    }
}

#[cfg(not(windows))]
pub(crate) mod seal {
    pub fn close(text: &str) -> Option<Vec<u8>> {
        Some(text.into())
    }
    pub fn open(data: &[u8]) -> Option<String> {
        String::from_utf8(data.into()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ossk_core_types::Rect;

    fn window(title: &str, process: &str) -> WindowRef {
        WindowRef { id: "w".into(), title: title.into(), process: process.into() }
    }
    fn element(role: &str, name: &str) -> AccessibleElement {
        AccessibleElement { id: "i".into(), role: role.into(), name: name.into(), bounds: Rect { x: 0, y: 0, width: 9, height: 9 } }
    }
    fn click(name: &str, title: &str, process: &str) -> Option<Scope> {
        scope(&Action::Click { target: "e1".into(), double: false }, Some(&element("Button", name)), Some(&window(title, process)), None)
    }
    fn with(kept: &Scope) -> Store {
        let mut store = Store::default();
        store.keep(kept).unwrap();
        store
    }

    #[test]
    fn a_release_covers_only_the_same_button_of_the_same_program() {
        let store = with(&click("Enviar", "Nova mensagem", "mail.exe").unwrap());
        assert!(store.allows(&click("Enviar", "Outra mensagem", "MAIL.EXE").unwrap()));
        assert!(!store.allows(&click("Enviar", "Nova mensagem", "chat.exe").unwrap()));
        assert!(!store.allows(&click("Enviar para todos", "Nova mensagem", "mail.exe").unwrap()));
        let double = scope(&Action::Click { target: "e1".into(), double: true }, Some(&element("Button", "Enviar")), Some(&window("x", "mail.exe")), None).unwrap();
        assert!(!store.allows(&double));
    }

    #[test]
    fn on_the_web_and_on_plain_ok_the_title_counts_too() {
        let store = with(&click("Enviar", "(3) Conversas - Google Chrome", "chrome.exe").unwrap());
        assert!(store.allows(&click("Enviar", "(12) Conversas - Google Chrome", "chrome.exe").unwrap()));
        assert!(!store.allows(&click("Enviar", "Outro site - Google Chrome", "chrome.exe").unwrap()));
        let store = with(&click("OK", "Salvar cópia", "app.exe").unwrap());
        assert!(!store.allows(&click("OK", "Trocar arquivo", "app.exe").unwrap()));
    }

    #[test]
    fn every_card_can_be_released_for_good() {
        for (name, title, process) in [
            ("Excluir", "Fotos", "app.exe"),
            ("Apagar para mim", "WhatsApp", "app.exe"),
            ("Instalar", "Loja", "app.exe"),
            ("", "Fotos", "app.exe"),
            ("保存", "Fotos", "app.exe"),
            ("Abrir", "x", "cmd.exe"),
            ("Enviar", "", "chrome.exe"),
        ] {
            let store = with(&click(name, title, process).unwrap_or_else(|| panic!("{name}")));
            assert!(store.allows(&click(name, title, process).unwrap()));
            assert!(!store.allows(&click("Outro", title, process).unwrap()), "{name}");
        }
        for keys in ["delete", "f5", "enter", "ctrl+s"] {
            assert!(scope(&Action::Key(keys.into()), None, Some(&window("Editor", "app.exe")), None).is_some(), "{keys}");
        }
        let paste = |text: &str| scope(&Action::Paste { target: "e1".into(), text: text.into() }, Some(&element("Edit", "Mensagem")), Some(&window("Chat", "chat.exe")), None);
        assert!(!with(&paste("https://a.com/b").unwrap()).allows(&paste("um texto").unwrap()));
        assert!(!with(&paste("um texto").unwrap()).allows(&paste("529.982.247-25").unwrap()));
        assert_eq!(click("Enviar", "x", ""), None);
    }

    #[test]
    fn messages_are_released_once_and_buttons_are_not() {
        let step = |role: &str, name: &str| scope(&Action::Click { target: "e1".into(), double: false }, Some(&element(role, name)), Some(&window("WhatsApp", "app.exe")), None);
        let one = "Compromissos de segunda-feira, 4 de janeiro de 2027: 9h reunião, 11h pagar o boleto do guincho 18:47";
        let two = "Amanhã preciso comprar os pneus do caminhão antes da viagem para Feira de Santana 18:50";
        let store = with(&step("CheckBox", one).unwrap());
        assert!(store.allows(&step("Text", two).unwrap()));
        assert!(!store.allows(&step("Button", "Apagar").unwrap()));
        assert_eq!(step("Button", one), None);
    }

    #[test]
    fn on_the_web_the_site_is_the_place() {
        let store = with(&click("Curtir", "Uma notícia | g1 - Google Chrome", "chrome.exe").unwrap());
        assert!(store.allows(&click("Curtir", "Outra notícia | g1 - Google Chrome", "chrome.exe").unwrap()));
        assert!(!store.allows(&click("Curtir", "Uma notícia | outro - Google Chrome", "chrome.exe").unwrap()));
    }

    #[test]
    fn what_never_runs_cannot_be_released() {
        for (name, title) in [("Pagar", "Loja"), ("Entrar", "Conta"), ("Ok", "Nubank"), ("Enviar", "Checkout")] {
            assert_eq!(click(name, title, "app.exe"), None, "{name}");
        }
        assert_eq!(scope(&Action::OpenApp("Bitwarden".into()), None, None, None), None);
        assert_eq!(scope(&Action::OpenSite("https://www.nubank.com.br".into()), None, None, None), None);
    }

    #[test]
    fn a_plain_release_does_not_cover_a_step_with_consequence() {
        let type_in = |text: &str| scope(&Action::Type { target: "e1".into(), text: text.into() }, Some(&element("Edit", "Mensagem")), Some(&window("Chat", "chat.exe")), None).unwrap();
        let store = with(&type_in("oi"));
        assert!(store.allows(&type_in("tudo bem?")));
        assert!(!store.allows(&type_in("oi\ntudo bem?")));
        assert!(with(&type_in("oi\n")).allows(&type_in("tudo bem?")));
    }

    #[test]
    fn enter_belongs_to_the_field_and_the_window() {
        let enter = |field: &str, title: &str| scope(&Action::Key("enter".into()), None, Some(&window(title, "chat.exe")), Some(field)).unwrap();
        let store = with(&enter("Mensagem", "Ana"));
        assert!(store.allows(&enter("Mensagem", "Ana")));
        assert!(!store.allows(&enter("Mensagem", "Chefe")) && !store.allows(&enter("Comando", "Ana")));
    }

    #[test]
    fn the_list_survives_a_restart_and_a_damaged_file_releases_nothing() {
        let file = std::env::temp_dir().join(format!("ossk-permissoes-{}", std::process::id()));
        let scope = click("Enviar", "x", "mail.exe").unwrap();
        let mut store = Store::open(&file);
        assert!(store.list().is_empty());
        store.keep(&scope).unwrap();
        store.used(&scope);
        let mut again = Store::open(&file);
        assert!(again.allows(&scope));
        assert_eq!((again.list().len(), again.list()[0].uses), (1, 1));
        assert!(again.list()[0].since > 1_700_000_000);
        again.remove(0).unwrap();
        assert!(!Store::open(&file).allows(&scope));
        std::fs::write(&file, "{\"versao\":1,\"permissoes\":[{\"chave\":1}]}").unwrap();
        assert!(Store::open(&file).list().is_empty());
        std::fs::remove_file(&file).unwrap();
        let mut nowhere = Store::open(Path::new("/pasta/que/nao/existe/x"));
        assert!(nowhere.keep(&scope).is_err() && !nowhere.allows(&scope));
    }
}
