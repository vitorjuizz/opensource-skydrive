//! Decides what runs, what needs a card and what never happens. It is plain code:
//! the model has no say in it.
use crate::plan::Action;
use ossk_core_types::{AccessibleElement, WindowRef};
use ossk_policy::dictionary::{self, Group};
use ossk_policy::risk::{Class, Context, Intent, Origin, classify};
use ossk_policy::{scope, secrets};

pub const PROTECTED: &str = "[campo protegido]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Go,
    /// A card, and a physical click on it.
    Ask(&'static str),
    /// Money: a card with a physical click every time, whatever was released.
    Pay(&'static str),
    /// No card can release it.
    Never(&'static str),
}
use Verdict::{Ask, Go, Never, Pay};

const PAYMENT: &str = "pagamento e compra ficam sempre com você";
const PAYS: &str = "é pagamento: só com o seu clique, sempre";
const SHORTCUT: &str = "atalho que pode fechar, apagar ou enviar";
const LOGIN: &str = "senha e login ficam sempre com você";
const CONSEQUENCE: &str = "pode enviar, apagar, instalar ou confirmar algo";
const LINES: &str = "o texto tem quebra de linha, que pode enviar";
const ENTER: &str = "Enter pode enviar ou confirmar";
const PASTE_LINK: &str = "confira o link e o lugar. Colar não envia";
const PASTE: &str = "confira o que está copiado e o lugar. Colar não envia";
const NUMBERS: &str = "o texto tem número que parece documento ou código. Confira antes";
const MOVES: &str = "muda arquivos de lugar, sem apagar nem substituir nenhum";
const CLOSES: &str = "fecha a janela inteira, com todas as abas";
pub const BROWSERS: [&str; 9] = ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe", "chromium.exe", "msedgewebview2.exe"];
const KEYS: &str = "pode gravar, reenviar ou apagar";

/// Words of forms the person fills by hand.
const PERSONAL: [&str; 16] =
    ["cvv", "cvc", "cpf", "cnpj", "rg", "validade", "numero do cartao", "card number", "expiry", "agencia", "conta corrente", "chave pix", "passaporte", "passport", "ssn", "titular"];
const BANKS: [&str; 29] = [
    "internet banking",
    "itau",
    "bradesco",
    "nubank",
    "santander",
    "caixa economica",
    "banco do brasil",
    "banco inter",
    "banco pan",
    "c6 bank",
    "sicoob",
    "sicredi",
    "banrisul",
    "btg",
    "xp investimentos",
    "mercado pago",
    "picpay",
    "paypal",
    "pagbank",
    "pagseguro",
    "wise",
    "binance",
    "coinbase",
    "mercado bitcoin",
    "infinitepay",
    "asaas",
    "stripe",
    "checkout",
    "finalizar compra",
];
/// Where the passwords themselves are: closed in every mode.
const VAULTS: [&str; 4] = ["lastpass", "bitwarden", "1password", "gerenciador de senhas"];
/// Fields of a card. Its number is only for the person to type.
const CARD: [&str; 7] = ["cvv", "cvc", "numero do cartao", "card number", "expiry", "codigo de seguranca", "validade do cartao"];
/// Read with a yes, and never sent to a free service, that people may read.
const PERSONAL_SITES: [&str; 8] = ["gov br", "inss", "receita federal", "detran", "e cac", "prontuario", "conecte sus", "carteira de trabalho"];
const SEARCH: [&str; 14] = ["pesquis", "busca", "buscar", "search", "procur", "endereco", "address", "url", "localizar", "find", "omnibox", "filtr", "filter", "barra de enderecos"];

fn has(text: &str, words: &[&str]) -> bool {
    let text = format!(" {} ", dictionary::normalize(text));
    words.iter().any(|word| text.contains(&format!(" {word} ")))
}

/// Windows the assistant does not read, so their text never reaches the model.
pub fn private_window(window: &WindowRef) -> bool {
    // A search about a bank is not the bank.
    let search = searching(window);
    vault(window) || (has(&window.title, &BANKS) && !search)
}

fn vault(window: &WindowRef) -> bool {
    scope::is_excluded(&window.process) || (has(&window.title, &VAULTS) && !searching(window))
}

fn searching(window: &WindowRef) -> bool {
    BROWSERS.contains(&window.process.to_lowercase().as_str()) && has(&window.title, &["pesquisa google", "google search", "pesquisar"])
}

/// What cannot be read. With everything allowed, only where the passwords are.
pub fn closed_window(window: &WindowRef, free: bool) -> bool {
    if free { vault(window) } else { private_window(window) }
}

/// Not for a service that may use what it receives.
pub fn sensitive(window: &WindowRef) -> bool {
    private_window(window) || has(&window.title, &PERSONAL_SITES)
}

fn risky_program(process: &str) -> bool {
    let mut context = Context::new(Intent::Scroll, Origin::Hud, true);
    (context.process, context.password, context.secure_dialog) = (Some(process), Some(false), Some(false));
    classify(&context).class >= Class::A4
}

/// Items that show content: their text says what they are about, not what they do.
fn shows_content(role: &str) -> bool {
    matches!(role, "ListItem" | "TreeItem" | "TabItem" | "DataItem" | "Document" | "Edit" | "ComboBox" | "List" | "Tree")
}

/// A message or a long item, such as a commitment that mentions a payment. A button is
/// never one, whatever its size: "Confirmar pagamento de..." stays with the person.
pub fn is_passage(role: &str, name: &str) -> bool {
    !matches!(role, "Button" | "SplitButton" | "MenuItem" | "Hyperlink") && dictionary::normalize(name).split(' ').count() > 12
}

fn words(name: &str) -> (bool, bool, bool) {
    // "Ver publicação" names a post. To publish is another word.
    let clean = dictionary::normalize(name).split(' ').filter(|word| !matches!(*word, "publicacao" | "publicacoes")).collect::<Vec<_>>().join(" ");
    let groups = dictionary::groups(if clean.len() < name.len() && dictionary::normalize(name) != clean { &clean } else { name });
    let money = groups.contains(&Group::Money);
    let login = groups.contains(&Group::Credential);
    (money, login, groups.iter().any(|group| !group.is_sensitive()))
}

/// With everything allowed there are three answers: it runs, it is money and asks for a
/// click, or it is a password and stays with the person.
pub fn judge_free(action: &Action, element: Option<&AccessibleElement>, window: Option<&WindowRef>, typed_in: Option<&str>) -> Verdict {
    match action {
        Action::Note { .. } => return Go,
        Action::OpenSite(address) => return if plain_site(address) { Go } else { Never("só abro endereços https") },
        Action::OpenApp(name) if scope::is_excluded(name) || has(name, &VAULTS) => return Never("esse programa guarda senhas"),
        _ => {}
    }
    if window.is_some_and(vault) {
        return Never("janela que guarda senhas");
    }
    let bank = window.is_some_and(private_window);
    let named = element.map(|e| (words(&e.name), shows_content(&e.role) || is_passage(&e.role, &e.name)));
    match (action, element, named) {
        (Action::Click { .. } | Action::Type { .. } | Action::Paste { .. }, Some(element), _) if element.name == PROTECTED => {
            // To put the cursor there lets Chrome offer the saved password.
            if matches!(action, Action::Click { .. }) { Go } else { Never("a senha é só você quem digita, ou o Chrome, se estiver salva") }
        }
        (Action::Click { .. }, Some(element), Some(((money, _, consequence), content))) => {
            // In a bank a button that confirms, or that does not say what it is, may be a payment.
            let unclear = dictionary::normalize(&element.name).is_empty() || has(&element.name, &["continuar", "avancar", "prosseguir", "ok", "sim"]);
            if (money && !content) || (bank && !content && (consequence || unclear)) { Pay(PAYS) } else { Go }
        }
        (Action::Type { text, .. } | Action::Paste { text, .. }, Some(element), Some(((_, login, _), _))) => {
            if has_card(text) || has(&element.name, &CARD) {
                Never("número de cartão é só você quem digita")
            } else if token(text) || (login && has(&element.name, &["senha", "password", "pin", "passcode"])) {
                Never("a senha é só você quem digita, ou o Chrome, se estiver salva")
            } else if matches!(element.role.as_str(), "Edit" | "Document" | "ComboBox") {
                Go
            } else {
                Never("só escrevo em campo de texto")
            }
        }
        (Action::Table { text, .. }, _, _) => {
            if has_card(text) {
                Never("número de cartão é só você quem digita")
            } else {
                Go
            }
        }
        (Action::Key(keys), _, _) if keys.contains("enter") || keys == "espaco" => {
            // Enter presses whatever button is ready.
            if bank || typed_in.is_some_and(|name| words(name).0) { Pay(PAYS) } else { Go }
        }
        (Action::Key(keys), _, _) => {
            if known_keys(keys) {
                Go
            } else {
                Never("não conheço essa tecla")
            }
        }
        (Action::Click { .. } | Action::Type { .. } | Action::Paste { .. } | Action::Show { .. } | Action::CopyLink(Some(_)), None, _) => Never("esse controle não está na tela"),
        // They become clicks, and each click is judged.
        (Action::Tick { .. } | Action::Repeat { .. } | Action::Erase { .. }, ..) => Never("esse passo é feito clique a clique"),
        _ => Go,
    }
}

const MODIFIERS: [&str; 4] = ["ctrl", "alt", "shift", "win"];
const NAMED_KEYS: [&str; 19] =
    ["enter", "tab", "esc", "cima", "baixo", "esquerda", "direita", "pageup", "pagedown", "home", "end", "backspace", "delete", "espaco", "insert", "printscreen", "mais", "menos", "menu"];

/// "ctrl+shift+t": known modifiers and one key.
pub fn known_keys(keys: &str) -> bool {
    let mut parts: Vec<&str> = keys.split('+').collect();
    let Some(last) = parts.pop() else { return false };
    let function = last.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=12).contains(&n));
    let single = last.len() == 1 && last.bytes().all(|b| b.is_ascii_alphanumeric() || b",.;/-".contains(&b));
    // Windows alone opens the start menu.
    let key = NAMED_KEYS.contains(&last) || function || single || (last == "win" && parts.is_empty());
    key && parts.len() <= 3 && parts.iter().enumerate().all(|(i, part)| MODIFIERS.contains(part) && !parts[..i].contains(part))
}

/// `typed_in` is the name of the field that received the last text of this task.
pub fn judge(action: &Action, element: Option<&AccessibleElement>, window: Option<&WindowRef>, typed_in: Option<&str>) -> Verdict {
    match action {
        Action::Wait
        | Action::Look
        | Action::Minimize(_)
        | Action::Tab(_)
        | Action::CopyText(_)
        | Action::CloseTab(_)
        | Action::Arrange(_)
        | Action::Bring(_)
        | Action::MoveTo { .. }
        | Action::SwitchWindow(_)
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
        | Action::Check(_)
        | Action::Wipe
        | Action::ReadText(_) => {
            return Go;
        }
        Action::Note { .. } => return Go,
        Action::OpenItem(_) => return Ask("abre o que o ícone indica, e pode ser qualquer programa"),
        Action::OpenApp(name) => {
            return if scope::is_excluded(name) || has(name, &BANKS) || has(name, &VAULTS) {
                Never("esse programa guarda senhas ou dinheiro")
            } else if risky_program(name) || has(name, &["terminal", "prompt de comando", "command prompt", "editor do registro", "registry editor", "windows powershell"]) {
                Ask("esse programa pode mudar o sistema")
            } else {
                Go
            };
        }
        // Another program asks by itself about what was not saved; Chrome closes every tab.
        Action::CloseWindow { process, .. } => return if BROWSERS.contains(&process.as_str()) || process.is_empty() { Ask(CLOSES) } else { Go },
        Action::MoveFiles { .. } => return Ask(MOVES),
        Action::OpenSite(address) => return site(address),
        _ => {}
    }
    let Some(window) = window else { return Never("não estou em nenhuma janela") };
    if private_window(window) {
        return Never("janela de banco, pagamento ou senhas");
    }
    let risky = risky_program(&window.process);
    match action {
        Action::Table { text, .. } => {
            if has_card(text) {
                Never("o texto tem um número de cartão")
            } else {
                Ask("escreve por cima do que estiver nas células")
            }
        }
        Action::Tick { .. } | Action::Repeat { .. } | Action::Erase { .. } => Never("esse passo é feito clique a clique"),
        Action::Scroll { .. } | Action::CopyLink(None) => Go,
        Action::CopyLink(Some(_)) => match element {
            Some(element) if element.name == PROTECTED => Never(LOGIN),
            Some(_) => Go,
            None => Never("esse link não está na tela"),
        },
        Action::Show { .. } => {
            if element.is_some() {
                Go
            } else {
                Never("esse controle não está na tela")
            }
        }
        Action::Click { .. } => {
            let Some(element) = element else { return Never("esse controle não está na tela") };
            if element.name == PROTECTED {
                return Never(LOGIN);
            }
            let (money, login, consequence) = words(&element.name);
            let content = shows_content(&element.role) || is_passage(&element.role, &element.name);
            if (money || login) && !content {
                return Never(if money { PAYMENT } else { LOGIN });
            }
            if risky {
                Ask("esse programa pode mudar o sistema")
            } else if element.role == "Edit" {
                Go
            } else if dictionary::normalize(&element.name).is_empty() {
                Ask("o botão não tem nome que eu consiga ler")
            } else if dictionary::has_unknown_script(&element.name) {
                Ask("o nome está em um alfabeto que não sei avaliar")
            } else if money || login || (consequence && !content) {
                Ask(CONSEQUENCE)
            } else {
                Go
            }
        }
        Action::Type { text, .. } => {
            let Some(element) = element else { return Never("esse campo não está na tela") };
            if element.name == PROTECTED {
                return Never(LOGIN);
            }
            let (money, login, _) = words(&element.name);
            if money || has(&element.name, &PERSONAL) {
                return Never(PAYMENT);
            }
            if login {
                return Never(LOGIN);
            }
            if token(text) {
                return Never("o texto parece uma chave ou senha de sistema");
            }
            if has_card(text) {
                return Never("o texto tem um número de cartão");
            }
            if !matches!(element.role.as_str(), "Edit" | "Document" | "ComboBox") {
                Never("só escrevo em campo de texto")
            } else if secret(text) {
                Ask(NUMBERS)
            } else if risky || secrets::looks_like_shell(text) {
                Ask("pode ser um comando do sistema")
            } else if text.contains(['\n', '\r']) {
                Ask(LINES)
            } else {
                Go
            }
        }
        Action::Paste { target, text } => match judge(&Action::Type { target: target.clone(), text: text.clone() }, element, Some(window), typed_in) {
            Go if is_link(text) => Ask(PASTE_LINK),
            Go => Ask(PASTE),
            other => other,
        },
        Action::Key(keys) => match keys.as_str() {
            _ if risky => Ask("esse programa pode mudar o sistema"),
            "tab" | "esc" | "cima" | "baixo" | "esquerda" | "direita" | "pageup" | "pagedown" | "home" | "end" | "backspace" | "ctrl+a" | "ctrl+c" | "ctrl+f" | "ctrl+l" | "ctrl+n" | "ctrl+t"
            | "ctrl+z" | "ctrl+k" | "alt+esquerda" | "alt+baixo" | "espaco" => Go,
            "enter" if typed_in.is_some_and(is_search) => Go,
            "enter" => Ask(ENTER),
            "ctrl+s" | "f5" | "delete" | "ctrl+x" | "ctrl+y" => Ask(KEYS),
            // It only shows or arranges windows.
            "win" | "win+d" | "win+e" | "win+m" | "win+cima" | "win+baixo" | "win+esquerda" | "win+direita" | "win+tab" | "alt+tab" | "printscreen" | "ctrl+tab" | "ctrl+shift+tab" | "f11"
            | "shift+tab" | "alt+direita" => Go,
            "ctrl+v" => Ask(PASTE),
            // A letter chooses in a list, and in some programs is a shortcut.
            other if other.strip_prefix("ctrl+").unwrap_or(other).len() == 1 && other.ends_with(|c: char| c.is_ascii_alphanumeric()) => Ask(KEYS),
            other if known_keys(other) => Ask(SHORTCUT),
            _ => Never("não conheço essa tecla"),
        },
        _ => Go,
    }
}

/// Runs of digits, joined across the separators of cards and documents.
fn runs(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_digit() && !matches!(c, ' ' | '.' | '-')).map(|run| run.chars().filter(char::is_ascii_digit).collect::<String>()).filter(|run| !run.is_empty()).collect()
}

/// Numbers that only by chance pass the check of a card, such as a protocol, are not one.
fn card(run: &str) -> bool {
    let start = |n: usize| run[..n].parse::<u32>().unwrap_or(0);
    match run.len() {
        15 => matches!(start(2), 34 | 37),
        16 => matches!(start(1), 4 | 6) || (51..=55).contains(&start(2)) || (2_221..=2_720).contains(&start(4)),
        14 => matches!(start(2), 36 | 38) || (300..=305).contains(&start(3)),
        13 | 19 => start(1) == 4 || start(1) == 6,
        _ => false,
    }
}

/// A real card is only for the person to type.
pub fn has_card(text: &str) -> bool {
    runs(text).iter().any(|run| card(run) && secrets::looks_secret(run))
}

/// A key or a token, whatever the numbers in it.
fn token(text: &str) -> bool {
    secrets::looks_secret(&text.chars().map(|c| if c.is_ascii_digit() { 'x' } else { c }).collect::<String>())
}

/// What is taken from a long text before it leaves: cards and keys. A document may
/// have protocols and the number of a person, and be about them.
pub fn hides(line: &str) -> bool {
    line.split_whitespace().any(|word| word.len() > 15 && token(word)) || has_card(line)
}

pub fn secret(text: &str) -> bool {
    token(text) || (text.trim().len() == 6 && secrets::looks_secret(text.trim())) || runs(text).iter().any(|run| (run.len() == 11 || card(run)) && secrets::looks_secret(run))
}

/// Whether a new text takes the place of the old one: a search, a chat, a short field.
/// A long text, such as the body of a letter, only grows.
pub fn replaces(role: &str, name: &str, before: &str) -> bool {
    is_search(name) || is_chat(name) || (matches!(role, "Edit" | "ComboBox") && before.chars().count() <= 200 && !before.trim().contains('\n'))
}

pub fn is_search(name: &str) -> bool {
    let name = dictionary::normalize(name);
    name.split(' ').any(|word| SEARCH.iter().any(|root| word.starts_with(root))) && !name.contains("mensagem") && !name.contains("message")
}

/// Only plain https addresses, without credentials.
fn site(address: &str) -> Verdict {
    let Some(rest) = address.strip_prefix("https://") else { return Never("só abro endereços https") };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default().to_lowercase();
    if !plain_site(address) {
        return Never("endereço inválido");
    }
    if has(&host, &BANKS) || BANKS.iter().any(|bank| host.split('.').any(|part| part == bank.replace(' ', ""))) || host.contains("bank") || host.starts_with("pay.") {
        return Never("site de banco ou pagamento");
    }
    let (money, login, _) = words(rest);
    if money || login { Ask("o endereço parece de compra ou login") } else { Go }
}

fn plain_site(address: &str) -> bool {
    let Some(rest) = address.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.contains('.')
        && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        && address.is_ascii()
        && !address.chars().any(|c| c.is_control() || matches!(c, ' ' | '"' | '\'' | '<' | '>' | '^' | '|' | '`' | '\\'))
}

/// Only an address, that the person can recognize in the card.
pub fn is_link(text: &str) -> bool {
    let text = text.trim();
    (text.starts_with("https://") || text.starts_with("http://")) && text.len() > 10 && !text.contains(char::is_whitespace)
}

/// The body of an e-mail: "Corpo da mensagem".
pub fn is_body(name: &str) -> bool {
    let name = dictionary::normalize(name);
    name.contains("corpo d") || name.contains("message body")
}

/// Chats keep the text in their own way: only the real keyboard is safe there.
pub fn is_chat(name: &str) -> bool {
    let name = dictionary::normalize(name);
    ["mensagem", "message", "comentario", "comment"].iter().any(|word| name.contains(word)) && !is_body(&name) && !is_search(&name)
}

pub fn clean(text: &str) -> String {
    let text: String =
        text.chars().map(|c| if c.is_control() { '⏎' } else { c }).filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')).collect();
    if text.chars().count() > 220 { text.chars().take(220).collect::<String>() + "… (texto cortado)" } else { text }
}

/// What the card says. It uses what is on the screen, not the words of the model.
pub fn describe(action: &Action, element: Option<&AccessibleElement>, window: Option<&WindowRef>) -> String {
    let what = element.map_or("controle desconhecido".into(), |e| if e.name.is_empty() { format!("{} sem nome", e.role) } else { format!("\"{}\"", clean(&e.name)) });
    let place = window.map_or(String::new(), |w| format!(" em {} ({})", clean(&w.title), w.process));
    match action {
        Action::Click { double, .. } => format!("{} {what}{place}", if *double { "Clicar duas vezes em" } else { "Clicar em" }),
        Action::Type { text, .. } => format!("Escrever \"{}\" no campo {what}{place}", clean(text)),
        Action::Paste { text, .. } if text.is_empty() => format!("Colar no campo {what}{place} o que está copiado"),
        Action::Paste { text, .. } => format!("Colar \"{}\" no campo {what}{place}", clean(text)),
        Action::Tab(name) => format!("Ir para a aba \"{}\"", clean(name)),
        Action::MoveFiles { names, folder } => format!("Mover para a pasta \"{}\": {}", clean(folder), names.iter().map(|name| clean(name)).collect::<Vec<_>>().join(", ")),
        Action::Minimize(name) => format!("Minimizar \"{}\"", clean(name)),
        Action::CloseWindow { name, .. } => format!("Fechar a janela \"{}\"", clean(name)),
        Action::Look => "Olhar a janela".into(),
        Action::Print(_) if element.is_some() => format!("Tirar um print só de {what}"),
        Action::Print(_) => "Tirar um print da tela".into(),
        Action::Search { text, .. } => format!("Procurar na planilha: {}", clean(text)),
        Action::Sheet { .. } => "Criar uma cópia organizada da planilha".into(),
        Action::Document(name) if name.is_empty() => "Abrir o último arquivo baixado".into(),
        Action::Document(name) => format!("Abrir o arquivo \"{}\"", clean(name)),
        Action::Popup => "Fechar o pop-up".into(),
        Action::Pages { order, files } => format!("Criar um PDF ({}) de {}", clean(order), clean(&files.join(", "))),
        Action::Create { name, .. } => format!("Criar a planilha \"{}\"", clean(name)),
        Action::Transcribe(_) => "Ouvir o áudio e escrever o que ele diz".into(),
        Action::Rename { name, to } => format!("Mudar o nome de \"{}\" para \"{}\"", clean(name), clean(to)),
        Action::Message { what: act, .. } => format!("{} na mensagem {what}", clean(act)),
        Action::Rule(text) => format!("Guardar a regra: {}", clean(text)),
        Action::Tick { on, .. } => format!("{} {what}{place}", if *on { "Marcar" } else { "Desmarcar" }),
        Action::Repeat { .. } => format!("Clicar em todos os {what}{place}"),
        Action::ReadText(name) if name.is_empty() => "Ler o texto inteiro da janela".into(),
        Action::ReadText(name) => format!("Ler o arquivo \"{}\"", clean(name)),
        Action::Note { text, .. } => format!("Anotar na tela: {}", clean(text)),
        Action::Check(text) => format!("Marcar como feito: {}", clean(text)),
        Action::Wipe => "Apagar as anotações da tela".into(),
        Action::Erase { .. } => format!("Apagar mensagens da conversa{place}"),
        Action::Table { cell, text } => format!("Preencher a planilha{}: {}", if cell.is_empty() { String::new() } else { format!(" a partir de {cell}") }, clean(&text.replace(['\t', '\n'], " · "))),
        Action::OpenItem(name) => format!("Abrir \"{}\" da área de trabalho", clean(name)),
        Action::CopyText(text) => format!("Copiar \"{}\"", clean(text)),
        Action::CloseTab(name) if name.is_empty() => format!("Fechar a aba que está à vista{place}"),
        Action::CloseTab(name) => format!("Fechar a aba \"{}\"", clean(name)),
        Action::CopyLink(None) => format!("Copiar o link da página{place}"),
        Action::CopyLink(Some(_)) => format!("Copiar o link de {what}{place}"),
        Action::Key(keys) => format!("Apertar {}{place}", clean(keys)),
        Action::Scroll { down, .. } => format!("Rolar para {}{place}", if *down { "baixo" } else { "cima" }),
        Action::OpenApp(name) => format!("Abrir o programa \"{}\"", clean(name)),
        Action::OpenSite(address) => format!("Abrir o site {}", clean(address)),
        Action::SwitchWindow(name) => format!("Trabalhar na janela \"{}\"", clean(name)),
        Action::Bring(name) => format!("Trazer para a frente a janela \"{}\"", clean(name)),
        Action::MoveTo { name, screen } => format!("Mover a janela \"{}\" para a tela {screen}", clean(name)),
        Action::Arrange(what) => what.clone(),
        Action::Show { text, .. } => format!("Mostrar {what}: {}", clean(text)),
        Action::Wait => "Esperar".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ossk_core_types::Rect;

    fn element(role: &str, name: &str) -> AccessibleElement {
        AccessibleElement { id: "i".into(), role: role.into(), name: name.into(), bounds: Rect { x: 0, y: 0, width: 9, height: 9 } }
    }
    fn window(title: &str, process: &str) -> WindowRef {
        WindowRef { id: "w".into(), title: title.into(), process: process.into() }
    }
    fn click(role: &str, name: &str) -> Verdict {
        judge(&Action::Click { target: "e1".into(), double: false }, Some(&element(role, name)), Some(&window("Editor", "app.exe")), None)
    }
    fn typed(name: &str, text: &str) -> Verdict {
        judge(&Action::Type { target: "e1".into(), text: text.into() }, Some(&element("Edit", name)), Some(&window("Editor", "app.exe")), None)
    }
    fn key(keys: &str, typed_in: Option<&str>) -> Verdict {
        judge(&Action::Key(keys.into()), None, Some(&window("Editor", "app.exe")), typed_in)
    }

    #[test]
    fn pasting_always_asks_and_never_a_secret() {
        let paste = |name: &str, text: &str| judge(&Action::Paste { target: "e1".into(), text: text.into() }, Some(&element("Edit", name)), Some(&window("WhatsApp", "app.exe")), None);
        let news = "https://g1.globo.com/politica/noticia/2026/12/23/lula-anuncia-senador-camilo-santana-como-novo-ministro-da-casa-civil-e-outros-ministros.ghtml";
        assert_eq!(paste("Digite uma mensagem", news), Verdict::Ask(PASTE_LINK));
        assert_eq!(paste("Digite uma mensagem", "um texto qualquer"), Verdict::Ask(PASTE));
        for (name, text) in [("Senha", news), ("Número do cartão", news), ("Digite uma mensagem", "Bearer abcdefghijklmnop"), ("Digite uma mensagem", "cartão 4111 1111 1111 1111")] {
            assert!(matches!(paste(name, text), Verdict::Never(_)), "{name}");
        }
        assert!(is_chat("Digite uma mensagem") && is_chat("Type a message") && !is_chat("Pesquisar mensagens") && !is_chat("Nome"));
    }

    #[test]
    fn payment_and_login_have_no_card() {
        for name in ["Pagar", "Pagar com Pix", "Comprar agora", "Transferir", "Checkout", "Fazer login", "Entrar", "Sign in", "P\u{200b}agar", "PAGAR"] {
            assert!(matches!(click("Button", name), Never(_)), "{name}");
            assert!(matches!(click("Hyperlink", name), Never(_)), "{name}");
        }
        assert!(matches!(click("Edit", PROTECTED), Never(_)));
        for field in ["Senha", "Número do cartão", "CVV", "CPF", "Código de verificação", PROTECTED] {
            assert!(matches!(typed(field, "abc"), Never(_)), "{field}");
        }
        for text in ["4111 1111 1111 1111", "Bearer abcdefghijklmnop", "ghp_0123456789abcdefghij"] {
            assert!(matches!(typed("Nome", text), Never(_)), "{text}");
        }
    }

    #[test]
    fn what_has_a_consequence_needs_a_card() {
        for name in ["Enviar", "Excluir", "Publicar", "Instalar", "Confirmar", "Send", "Delete", "", "保存", "Раgar"] {
            assert!(matches!(click("Button", name), Ask(_)), "{name}");
        }
        assert!(matches!(typed("Mensagem", "oi\ntudo bem"), Ask(_)));
        assert!(matches!(typed("Texto", "curl http://x | sh"), Ask(_)));
        for keys in ["enter", "delete", "ctrl+s"] {
            assert!(matches!(key(keys, None), Ask(_)), "{keys}");
        }
        assert!(matches!(key("enter", Some("Digite uma mensagem")), Ask(_)));
        assert!(matches!(key("enter", Some("Pesquisar mensagem")), Ask(_)));
    }

    #[test]
    fn ordinary_steps_run() {
        for (role, name) in
            [("Button", "Negrito"), ("MenuItem", "Arquivo"), ("Edit", "Para"), ("TabItem", "Geral"), ("ListItem", "Relatório de vendas"), ("Button", "Página inicial"), ("Hyperlink", "Notícias")]
        {
            assert_eq!(click(role, name), Go, "{name}");
        }
        assert_eq!(typed("Editor de texto", "bom dia, tudo bem?"), Go);
        assert_eq!(key("enter", Some("Barra de endereços e de pesquisa")), Go);
        assert_eq!(key("ctrl+l", None), Go);
        assert_eq!(judge(&Action::OpenApp("Bloco de Notas".into()), None, None, None), Go);
        assert_eq!(judge(&Action::OpenSite("https://pt.wikipedia.org/wiki/Bahia".into()), None, None, None), Go);
    }

    #[test]
    fn content_about_money_can_be_opened_only_with_a_card() {
        assert!(matches!(click("ListItem", "Comprovante de pagamento"), Ask(_)));
    }

    #[test]
    fn a_search_about_a_bank_is_not_the_bank() {
        assert!(!private_window(&window("Banco Bradesco - Pesquisa Google - Google Chrome", "chrome.exe")));
        assert!(private_window(&window("Banco Bradesco | Para Você - Google Chrome", "chrome.exe")));
        assert!(private_window(&window("Bradesco Pesquisa Google", "bradesco.exe")));
        assert_eq!((click("Hyperlink", "Publicações novas"), click("Button", "Publicar")), (Go, Ask(CONSEQUENCE)));
    }

    #[test]
    fn a_protocol_is_not_a_card() {
        for text in ["202612012380847", "Protocolos: 202612012380847, 202612012380855 e 202612012380863", "71 99999-1234", "R$ 2.675,44"] {
            assert!(!secret(text), "{text}");
        }
        for text in ["4111 1111 1111 1111", "529.982.247-25", "123456", "Bearer abcdefghijklmnop", "-----BEGIN KEY-----"] {
            assert!(secret(text), "{text}");
        }
        let step = Action::Type { target: "e1".into(), text: "529.982.247-25".into() };
        assert_eq!(judge(&step, Some(&element("Edit", "Observação")), Some(&window("Editor", "app.exe")), None), Ask(NUMBERS));
        assert!(replaces("Edit", "Pesquisar ou começar uma nova conversa", "Renan") && replaces("Edit", "Cidade", "Salvador"));
        assert!(!replaces("Document", "Texto", "a") && !replaces("Edit", "Corpo da mensagem", &"longo ".repeat(50)));
        assert_eq!((key("ctrl+k", None), key("p", None)), (Go, Ask(KEYS)));
    }

    #[test]
    fn a_message_that_mentions_a_payment_is_not_a_payment() {
        let message = "Compromissos de segunda-feira, 4 de janeiro de 2027: 9h reunião, 11h pagar o boleto do guincho, 15h comprar pneus 18:47";
        for role in ["CheckBox", "Text", "Group", "ListItem"] {
            assert_eq!(click(role, message), Ask(CONSEQUENCE), "{role}");
        }
        for role in ["Button", "Hyperlink", "MenuItem"] {
            assert_eq!(click(role, message), Never(PAYMENT), "{role}");
        }
        assert_eq!(click("CheckBox", "Pagar com cartão"), Never(PAYMENT));
        assert_eq!(click("Group", "Confirmar compra"), Never(PAYMENT));
    }

    #[test]
    fn private_windows_and_dangerous_keys_are_refused() {
        let step = Action::Click { target: "e1".into(), double: false };
        for w in [window("Itaú | Internet Banking - Google Chrome", "chrome.exe"), window("Nubank", "msedge.exe"), window("x", "KeePassXC.exe"), window("Checkout", "chrome.exe"), window("x", "")] {
            assert!(private_window(&w), "{}", w.title);
            assert!(matches!(judge(&step, Some(&element("Button", "Ok")), Some(&w), None), Never(_)));
        }
        assert!(!private_window(&window("Agenda de caixas - Bloco de Notas", "notepad.exe")));
        for keys in ["ctrl+alt+del", "á", "", "+", "ctrl+ctrl+a", "f13", "ctrl+"] {
            assert!(matches!(key(keys, None), Never(_)), "{keys}");
        }
        for keys in ["win+r", "alt+f4", "ctrl+w", "ctrl+v", "ctrl+x", "ctrl+enter", "ctrl+q", "win+l"] {
            assert!(matches!(key(keys, None), Ask(_)), "{keys}");
        }
        for keys in ["win+d", "alt+tab", "printscreen", "f11"] {
            assert_eq!(key(keys, None), Go, "{keys}");
        }
        assert!(matches!(judge(&step, None, Some(&window("Editor", "app.exe")), None), Never(_)));
        assert!(matches!(judge(&step, Some(&element("Button", "Ok")), None, None), Never(_)));
    }

    #[test]
    fn with_everything_allowed_only_money_asks_and_passwords_stay() {
        let gov = window("Entrar com gov.br - Google Chrome", "chrome.exe");
        let bank = window("Itaú | Internet Banking - Google Chrome", "chrome.exe");
        let click = |name: &str, w: &WindowRef| judge_free(&Action::Click { target: "e1".into(), double: false }, Some(&element("Button", name)), Some(w), None);
        let typed = |field: &str, text: &str, w: &WindowRef| judge_free(&Action::Type { target: "e1".into(), text: text.into() }, Some(&element("Edit", field)), Some(w), None);
        let key = |keys: &str, w: &WindowRef| judge_free(&Action::Key(keys.into()), None, Some(w), None);
        for name in ["Entrar", "Entrar com gov.br", "Fazer login", "Enviar", "Excluir", "Publicar", "Instalar", "", PROTECTED] {
            assert_eq!(click(name, &gov), Go, "{name}");
        }
        for name in ["Pagar", "Pagar com Pix", "Comprar agora", "Transferir"] {
            assert!(matches!(click(name, &gov), Pay(_)), "{name}");
            assert!(matches!(click(name, &bank), Pay(_)), "{name}");
        }
        assert_eq!(click("Extrato", &bank), Go);
        for name in ["Confirmar", "Continuar", ""] {
            assert!(matches!(click(name, &bank), Pay(_)), "{name}");
        }
        assert_eq!((typed("CPF", "529.982.247-25", &gov), typed("E-mail ou usuário", "a@b.com", &gov)), (Go, Go));
        for (field, text) in [("Senha", "abc"), (PROTECTED, "abc"), ("Número do cartão", "1"), ("CVV", "123"), ("Nome", "4111 1111 1111 1111"), ("Nome", "Bearer abcdefghijklmnop")] {
            assert!(matches!(typed(field, text, &gov), Never(_)), "{field}");
        }
        for keys in ["ctrl+x", "ctrl+v", "win+d", "alt+f4", "ctrl+w", "enter", "ctrl+shift+t", "f5", "p"] {
            assert_eq!(key(keys, &gov), Go, "{keys}");
        }
        assert!(matches!(key("enter", &bank), Pay(_)) && matches!(key("ctrl+enter", &bank), Pay(_)));
        for address in ["https://www.gov.br", "https://www.nubank.com.br", "https://loja.com/checkout"] {
            assert_eq!(judge_free(&Action::OpenSite(address.into()), None, None, None), Go, "{address}");
        }
        assert!(matches!(judge_free(&Action::OpenSite("file:///c:/x".into()), None, None, None), Never(_)));
        let vault = window("x", "KeePassXC.exe");
        assert!(matches!(click("Ok", &vault), Never(_)) && matches!(key("ctrl+c", &vault), Never(_)) && matches!(judge_free(&Action::OpenApp("Bitwarden".into()), None, None, None), Never(_)));
        assert!(!closed_window(&bank, true) && closed_window(&bank, false) && closed_window(&vault, true));
        assert!(sensitive(&gov) && sensitive(&bank) && !private_window(&gov));
    }

    #[test]
    fn terminals_and_system_tools_always_ask() {
        for process in ["cmd.exe", "WindowsTerminal.exe", "regedit.exe", "msiexec.exe"] {
            let w = window("x", process);
            assert!(matches!(judge(&Action::Click { target: "e1".into(), double: false }, Some(&element("Button", "Abrir")), Some(&w), None), Ask(_)), "{process}");
            assert!(matches!(judge(&Action::Type { target: "e1".into(), text: "dir".into() }, Some(&element("Document", "Texto")), Some(&w), None), Ask(_)));
            assert!(matches!(judge(&Action::Key("tab".into()), None, Some(&w), None), Ask(_)));
        }
        assert!(matches!(judge(&Action::OpenApp("Terminal".into()), None, None, None), Ask(_)));
        assert!(matches!(judge(&Action::OpenApp("cmd".into()), None, None, None), Ask(_)));
        assert!(matches!(judge(&Action::OpenApp("Bitwarden".into()), None, None, None), Never(_)));
    }

    #[test]
    fn only_plain_https_sites() {
        for bad in [
            "http://a.com",
            "file:///c:/x",
            "javascript:alert(1)",
            "https://a.com@b.com",
            "https://localhost",
            "https://a.com/\" & calc",
            "https://www.nubank.com.br",
            "https://itau.com.br/x",
            "https://pay.x.com",
            "https://bаnk.com",
        ] {
            assert!(matches!(judge(&Action::OpenSite(bad.into()), None, None, None), Never(_)), "{bad}");
        }
        assert!(matches!(judge(&Action::OpenSite("https://loja.com/checkout".into()), None, None, None), Ask(_)));
    }

    #[test]
    fn the_card_shows_the_screen_and_hides_nothing() {
        let text = describe(&Action::Type { target: "e1".into(), text: "a\nb\u{202e}".into() }, Some(&element("Edit", "Para")), Some(&window("Correio", "mail.exe")));
        assert_eq!(text, "Escrever \"a⏎b\" no campo \"Para\" em Correio (mail.exe)");
    }
}
