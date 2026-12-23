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
    /// No card can release it.
    Never(&'static str),
}
use Verdict::{Ask, Go, Never};

const PAYMENT: &str = "pagamento e compra ficam sempre com você";
const LOGIN: &str = "senha e login ficam sempre com você";
const CONSEQUENCE: &str = "pode enviar, apagar, instalar ou confirmar algo";
const LINES: &str = "o texto tem quebra de linha, que pode enviar";
const ENTER: &str = "Enter pode enviar ou confirmar";
const PASTE_LINK: &str = "confira o link e o lugar. Colar não envia";
const PASTE: &str = "confira o que está copiado e o lugar. Colar não envia";
const KEYS: &str = "pode gravar, reenviar ou apagar";

/// Words of forms the person fills by hand.
const PERSONAL: [&str; 16] =
    ["cvv", "cvc", "cpf", "cnpj", "rg", "validade", "numero do cartao", "card number", "expiry", "agencia", "conta corrente", "chave pix", "passaporte", "passport", "ssn", "titular"];
const BANKS: [&str; 34] = [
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
    "gov br",
    "lastpass",
    "bitwarden",
    "1password",
    "gerenciador de senhas",
];
const SEARCH: [&str; 14] = ["pesquis", "busca", "buscar", "search", "procur", "endereco", "address", "url", "localizar", "find", "omnibox", "filtr", "filter", "barra de enderecos"];

fn has(text: &str, words: &[&str]) -> bool {
    let text = format!(" {} ", dictionary::normalize(text));
    words.iter().any(|word| text.contains(&format!(" {word} ")))
}

/// Windows the assistant does not read, so their text never reaches the model.
pub fn private_window(window: &WindowRef) -> bool {
    scope::is_excluded(&window.process) || has(&window.title, &BANKS)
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
    let groups = dictionary::groups(name);
    let money = groups.contains(&Group::Money);
    let login = groups.contains(&Group::Credential);
    (money, login, groups.iter().any(|group| !group.is_sensitive()))
}

/// `typed_in` is the name of the field that received the last text of this task.
pub fn judge(action: &Action, element: Option<&AccessibleElement>, window: Option<&WindowRef>, typed_in: Option<&str>) -> Verdict {
    match action {
        Action::Wait | Action::CloseTab(_) | Action::Arrange(_) | Action::Bring(_) | Action::MoveTo { .. } | Action::SwitchWindow(_) => return Go,
        Action::OpenApp(name) => {
            return if scope::is_excluded(name) || has(name, &BANKS) {
                Never("esse programa guarda senhas ou dinheiro")
            } else if risky_program(name) || has(name, &["terminal", "prompt de comando", "command prompt", "editor do registro", "registry editor", "windows powershell"]) {
                Ask("esse programa pode mudar o sistema")
            } else {
                Go
            };
        }
        Action::OpenSite(address) => return site(address),
        _ => {}
    }
    let Some(window) = window else { return Never("não estou em nenhuma janela") };
    if private_window(window) {
        return Never("janela de banco, pagamento ou senhas");
    }
    let risky = risky_program(&window.process);
    match action {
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
            if secrets::looks_secret(text) {
                return Never("o texto parece senha, cartão, documento ou código");
            }
            if !matches!(element.role.as_str(), "Edit" | "Document" | "ComboBox") {
                Never("só escrevo em campo de texto")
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
            | "ctrl+z" | "alt+esquerda" => Go,
            "enter" if typed_in.is_some_and(is_search) => Go,
            "enter" => Ask(ENTER),
            "ctrl+s" | "f5" | "delete" => Ask(KEYS),
            _ => Never("essa tecla não é permitida"),
        },
        _ => Go,
    }
}

pub fn is_search(name: &str) -> bool {
    let name = dictionary::normalize(name);
    name.split(' ').any(|word| SEARCH.iter().any(|root| word.starts_with(root))) && !name.contains("mensagem") && !name.contains("message")
}

/// Only plain https addresses, without credentials.
fn site(address: &str) -> Verdict {
    let Some(rest) = address.strip_prefix("https://") else { return Never("só abro endereços https") };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default().to_lowercase();
    let plain = host.contains('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));
    if !plain || !address.is_ascii() || address.chars().any(|c| c.is_control() || matches!(c, ' ' | '"' | '\'' | '<' | '>' | '^' | '|' | '`' | '\\')) {
        return Never("endereço inválido");
    }
    if has(&host, &BANKS) || BANKS.iter().any(|bank| host.split('.').any(|part| part == bank.replace(' ', ""))) || host.contains("bank") || host.starts_with("pay.") {
        return Never("site de banco ou pagamento");
    }
    let (money, login, _) = words(rest);
    if money || login { Ask("o endereço parece de compra ou login") } else { Go }
}

/// Only an address, that the person can recognize in the card.
pub fn is_link(text: &str) -> bool {
    let text = text.trim();
    (text.starts_with("https://") || text.starts_with("http://")) && text.len() > 10 && !text.contains(char::is_whitespace)
}

/// Chats keep the text in their own way: only the real keyboard is safe there.
pub fn is_chat(name: &str) -> bool {
    let name = dictionary::normalize(name);
    ["mensagem", "message", "comentario", "comment"].iter().any(|word| name.contains(word)) && !is_search(&name)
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
        for (name, text) in [("Senha", news), ("Número do cartão", news), ("Digite uma mensagem", "4111 1111 1111 1111"), ("Digite uma mensagem", "123456")] {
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
        for text in ["4111 1111 1111 1111", "529.982.247-25", "123456", "ghp_0123456789abcdefghij"] {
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
        for keys in ["win+r", "alt+f4", "ctrl+alt+del", "ctrl+w", "ctrl+v", "ctrl+enter", "a", ""] {
            assert!(matches!(key(keys, None), Never(_)), "{keys}");
        }
        assert!(matches!(judge(&step, None, Some(&window("Editor", "app.exe")), None), Never(_)));
        assert!(matches!(judge(&step, Some(&element("Button", "Ok")), None, None), Never(_)));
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
