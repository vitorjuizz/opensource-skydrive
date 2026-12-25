//! Short commands that need no model: they run at once and work without a plan.
use ossk_core_types::Observation;
use ossk_policy::dictionary::normalize;

/// Control of the reading of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// Scrolls without end. `None` keeps the last speed.
    Start(Option<Pace>),
    /// An arrow follows the line.
    Arrow,
    Pause,
    Resume,
    Slower,
    Faster,
    NextLine,
    LineBefore,
    End,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    Slow,
    Normal,
    Fast,
}

/// The monitor the person means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Number(usize),
    Other,
    Left,
    Right,
    Main,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Full,
    Normal,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Up,
    Down,
    Mute,
    Pause,
    Next,
    Back,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Stop,
    /// A program, or a profile of Chrome.
    Open(String),
    /// Only a profile of Chrome.
    OpenProfile(String),
    /// Brings to the person.
    Show(String),
    Move(String, Screen),
    /// Empty is the window in front, here and in the next ones.
    Minimize(String),
    MinimizeAll,
    CloseWindow(String),
    Size(String, Size),
    /// Two windows, side by side.
    Beside(String, String),
    /// Goes to a tab of the browser by its title.
    Tab(String),
    /// The next tab, or the one before.
    StepTab(bool),
    Files(crate::files::Job),
    Sound(Sound),
    Where(String),
    /// Works from now on in this window, without bringing it.
    Use(String),
    Click(String),
    Write {
        text: String,
        field: String,
    },
    Scroll {
        down: bool,
        amount: u32,
    },
    /// What is copied, in the only field for text, or in the one that is named.
    Paste(Option<String>),
    CopyLink,
    /// Empty is the tab that is seen.
    CloseTab(String),
    Key(String),
    /// A picture of the screen, kept and copied.
    Print,
    /// An icon of the desktop.
    Item(String),
    /// A document of the person, by the name. Empty is the last one that was downloaded.
    Document(String),
    /// A conversation of WhatsApp, by who is in it.
    Chat(String),
    /// Who wrote and was not read yet.
    Unread,
    /// The last voice message that was downloaded, as text.
    Transcribe,
    /// Closes what the page opened on top of itself.
    Popup,
    /// Every tab with this name.
    CloseTabs(String),
    /// The message that is ready.
    Send,
    /// Messages of the conversation that is open.
    Erase(crate::chats::Erase),
    /// Takes the notes from the screen.
    Wipe,
    /// What is open in the browser.
    Tabs,
    Site(String),
    /// The same search in more than one site.
    Sites(Vec<String>),
    /// Already answered: a sum.
    Tell(String),
    Ask(crate::easy::Ask),
    /// A page of the settings of Windows.
    Panel(&'static str),
    Lock,
    /// The shortcut is not the same in every program.
    Save,
    /// Accepts, or refuses.
    Cookies(bool),
    /// The first video, the second result.
    Nth(crate::easy::Thing, usize),
    Wait(u64),
    Read(Reading),
}

/// A whole request that needs no model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub command: Command,
    /// "no perfil João Vitor".
    pub target: Option<String>,
    /// "em segundo plano": nothing comes to the front.
    pub behind: bool,
}

fn reading(clean: &str) -> Option<Reading> {
    Some(match clean {
        "role devagar" | "rola devagar" | "rolar devagar" | "role lentamente" | "rolagem lenta" | "desce devagar" | "va rolando devagar" | "vai rolando devagar" => Reading::Start(Some(Pace::Slow)),
        "role a pagina" | "rola a pagina" | "role sozinho" | "rolagem automatica" | "rolagem continua" | "rolagem suave" | "va rolando" | "vai rolando" | "role continuamente" | "modo de leitura"
        | "modo leitura" | "comecar a leitura" | "comece a leitura" => Reading::Start(Some(Pace::Normal)),
        "role rapido" | "rola rapido" | "rolar rapido" => Reading::Start(Some(Pace::Fast)),
        "acompanhe a leitura"
        | "acompanha a leitura"
        | "seta de leitura"
        | "mostre a seta de leitura"
        | "ligue a seta"
        | "liga a seta"
        | "siga a linha"
        | "leitura por linha"
        | "leitura com seta"
        | "acompanhe a linha" => Reading::Arrow,
        "pausa" | "pause" | "pausar" | "pausa a leitura" | "pausa a rolagem" | "pause a leitura" | "espera" | "espere" => Reading::Pause,
        "continue" | "continua" | "continuar" | "retome" | "retoma" | "retomar" | "pode continuar" | "continue a leitura" | "volte a rolar" => Reading::Resume,
        "mais lento" | "mais devagar" | "devagar" | "diminui a velocidade" | "diminua a velocidade" | "mais lenta" | "um pouco mais lento" | "um pouco mais devagar" => Reading::Slower,
        "mais rapido" | "mais depressa" | "acelera" | "acelere" | "aumenta a velocidade" | "aumente a velocidade" | "um pouco mais rapido" => Reading::Faster,
        "proxima linha" | "avance uma linha" | "avanca uma linha" | "linha de baixo" => Reading::NextLine,
        "linha anterior" | "volte uma linha" | "volta uma linha" | "linha de cima" => Reading::LineBefore,
        "sair da leitura" | "saia da leitura" | "sai da leitura" | "encerrar a leitura" | "encerre a leitura" | "termine a leitura" | "pare de rolar" | "para de rolar" => Reading::End,
        _ => return None,
    })
}

fn number(word: &str) -> Option<usize> {
    Some(match word {
        "um" | "uma" | "primeira" | "primeiro" => 1,
        "dois" | "duas" | "segunda" | "segundo" => 2,
        "tres" | "terceira" | "terceiro" => 3,
        "quatro" | "quarta" | "quarto" => 4,
        _ => return word.parse().ok().filter(|n| (1..=99).contains(n)),
    })
}

/// Which of the numbered options: "o segundo", "2", "número dois".
pub fn ordinal(text: &str) -> Option<usize> {
    let clean = normalize(text);
    let word = clean
        .split(' ')
        .filter(|word| !matches!(*word, "o" | "a" | "numero" | "opcao" | "quero" | "e" | "janela" | "perfil" | "tela" | "primeira" | "esse" | "essa") || *word == "primeira")
        .collect::<Vec<_>>();
    if let [word] = word[..] { number(word) } else { None }
}

const SCREENS: [&str; 3] = ["tela", "monitor", "telas"];

/// "o chrome perfil joão para a tela 2" gives the window and the monitor.
fn to_screen(words: &[&str]) -> Option<(String, Screen)> {
    let at = words.iter().rposition(|word| SCREENS.contains(word))?;
    let after: Vec<&str> = words[at + 1..].iter().copied().filter(|word| !matches!(*word, "da" | "de" | "do" | "a" | "numero" | "o" | "lado")).collect();
    let (screen, mut end) = match (words.get(at.wrapping_sub(1)).copied(), &after[..]) {
        (Some("outra" | "outro"), []) => (Screen::Other, at - 1),
        (Some(word), []) if number(word).is_some() => (Screen::Number(number(word)?), at - 1),
        (_, ["esquerda"]) => (Screen::Left, at),
        (_, ["direita"]) => (Screen::Right, at),
        (_, ["principal"]) => (Screen::Main, at),
        (_, [word]) => (Screen::Number(number(word)?), at),
        _ => return None,
    };
    while end > 0 && matches!(words[end - 1], "a" | "o" | "para" | "pra" | "pro" | "na" | "no" | "ao" | "em" | "ate") {
        end -= 1;
    }
    let name = named(&words[..end])?;
    Some((name, screen))
}

/// The name, without what only connects.
/// "a tela do Foxit" is the window of the Foxit. A plain "essa tela" is for the model.
fn window_name(words: &[&str]) -> Option<String> {
    // What is inside a page or a program has its own way to close.
    const INSIDE: [&str; 20] =
        ["conversa", "pesquisa", "busca", "post", "publicacao", "mensagem", "imagem", "foto", "menu", "video", "aviso", "voce", "abriu", "pagina", "chat", "tudo", "isso", "esse", "aba", "arquivo"];
    if words.iter().any(|word| INSIDE.contains(word)) {
        return None;
    }
    let rest = match words {
        ["a" | "essa" | "esta" | "minha", rest @ ..] => rest,
        all => all,
    };
    match rest {
        ["tela" | "janela", "do" | "da" | "de", rest @ ..] => named(rest),
        ["tela" | "janela" | "aba" | "guia", ..] => None,
        rest => named(rest),
    }
}

fn named(words: &[&str]) -> Option<String> {
    let mut rest = words;
    while matches!(rest.first(), Some(&("o" | "a" | "os" | "as" | "no" | "na" | "em" | "do" | "da" | "programa" | "aplicativo" | "app" | "botao" | "janela"))) {
        rest = &rest[1..];
    }
    (!rest.is_empty()).then(|| rest.join(" "))
}

/// "chrome do perfil joão", "perfil joão do chrome" and "chrome perfil joão" name a profile.
fn profile(name: &str) -> Option<String> {
    let words: Vec<&str> = name.split(' ').collect();
    let browser = |word: &&str| matches!(*word, "chrome" | "google" | "navegador");
    let at = words.iter().position(|word| *word == "perfil");
    if let Some(at) = at {
        let rest: Vec<&str> = words[at + 1..].iter().copied().filter(|word| !browser(word)).collect();
        let rest = rest.join(" ");
        let rest = rest.trim_end_matches(" do").trim_end_matches(" no");
        return (!rest.is_empty()).then(|| rest.strip_prefix("do ").or(rest.strip_prefix("da ")).or(rest.strip_prefix("de ")).unwrap_or(rest).into());
    }
    match words[..] {
        ["chrome", "do" | "da" | "de", ref rest @ ..] | ["google", "chrome", "do" | "da" | "de", ref rest @ ..] if !rest.is_empty() => Some(rest.join(" ")),
        _ => None,
    }
}

pub(crate) fn encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(byte.into()),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
        out
    })
}

/// "exemplo.com.br/pagina", as written.
fn address(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches('.');
    let rest = text.strip_prefix("https://").unwrap_or(text);
    let host = rest.split('/').next()?;
    let plain = host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    (plain && !rest.contains(' ')).then(|| format!("https://{rest}"))
}

/// The words after the first ones, with the letters of the person.
fn after<'a>(text: &'a str, starts: &[&str]) -> Option<&'a str> {
    let text = text.trim();
    starts.iter().find_map(|start| {
        let mut rest = text;
        for word in start.split(' ') {
            rest = rest.trim_start();
            let end = rest.find(' ').unwrap_or(rest.len());
            if normalize(&rest[..end]) != word {
                return None;
            }
            rest = &rest[end..];
        }
        Some(rest.trim()).filter(|rest| !rest.is_empty())
    })
}

fn quoted(text: &str) -> String {
    text.trim().trim_matches(['"', '“', '”', '\'']).into()
}

/// Requests whose words matter as they were written.
/// "copie o link da página" and "cole o link", with nothing else that needs thought.
fn copying(words: &[&str]) -> Option<Command> {
    let (first, rest) = words.split_first()?;
    match *first {
        "copie" | "copia" | "copiar" => {
            const KNOWN: [&str; 26] = [
                "o",
                "a",
                "link",
                "endereco",
                "url",
                "da",
                "do",
                "de",
                "dessa",
                "desta",
                "deste",
                "desse",
                "essa",
                "esta",
                "pagina",
                "noticia",
                "site",
                "materia",
                "artigo",
                "reportagem",
                "aba",
                "aberta",
                "aberto",
                "que",
                "chrome",
                "atual",
            ];
            let link = rest.iter().any(|word| matches!(*word, "link" | "endereco" | "url"));
            (link && rest.iter().all(|word| KNOWN.contains(word))).then_some(Command::CopyLink)
        }
        "cole" | "cola" | "colar" => {
            let field = rest.iter().position(|word| *word == "campo").map(|at| (at, rest[at + 1..].join(" ")));
            let what = field.as_ref().map_or(rest, |(at, _)| &rest[..*at]);
            const WHAT: [&str; 16] = ["o", "a", "link", "endereco", "texto", "isso", "aqui", "ai", "que", "copiei", "copiou", "voce", "eu", "esta", "copiado", "no"];
            (what.iter().all(|word| WHAT.contains(word)) && field.as_ref().is_none_or(|(_, name)| !name.is_empty())).then(|| Command::Paste(field.map(|(_, name)| name)))
        }
        _ => None,
    }
}

/// "feche a aba do Google Agenda no Chrome". Never the window.
fn closing(words: &[&str]) -> Option<Command> {
    let (first, rest) = words.split_first()?;
    let at = rest.iter().position(|word| matches!(*word, "aba" | "guia"))?;
    if !matches!(*first, "feche" | "fecha" | "fechar") || !rest[..at].iter().all(|word| matches!(*word, "a" | "essa" | "esta" | "minha")) {
        return None;
    }
    let mut name = &rest[at + 1..];
    for end in [&["no", "google", "chrome"][..], &["no", "chrome"], &["do", "chrome"], &["no", "navegador"]] {
        name = name.strip_suffix(end).unwrap_or(name);
    }
    // "A aba do UOL aberta no Chrome", whatever the voice wrote for Chrome.
    if let Some(at) = name.iter().position(|word| matches!(*word, "aberta" | "aberto")).filter(|at| *at > 0 && name.len() - at <= 4) {
        name = &name[..at];
    }
    const FILL: [&str; 11] = ["do", "da", "de", "que", "esta", "aberta", "tambem", "atual", "aqui", "ai", "chamada"];
    while let Some((_, others)) = name.split_first().filter(|(word, _)| FILL.contains(word)) {
        name = others;
    }
    while let Some((_, others)) = name.split_last().filter(|(word, _)| FILL.contains(word)) {
        name = others;
    }
    // "a aba que você abriu", "em branco" and "de pesquisa" need the memory or the eyes.
    if name.iter().any(|word| matches!(*word, "voce" | "abriu" | "branco" | "pesquisa" | "busca" | "primeira" | "ultima" | "outra" | "e")) && name.len() < 5 {
        return None;
    }
    Some(Command::CloseTab(name.join(" ")))
}

/// "Digite a mensagem para o Renan": the text is still to come.
fn lacking(clean: &str) -> bool {
    let mut words = clean.split(' ').peekable();
    let verbs = ["digite", "digita", "digitar", "escreva", "escreve", "escrever", "responda", "responde", "responder", "mande", "manda", "diga", "fale"];
    if !words.next().is_some_and(|first| verbs.contains(&first)) {
        return false;
    }
    while let Some(word) = words.next() {
        match word {
            "a" | "o" | "uma" | "um" | "mensagem" | "correta" | "esse" | "essa" | "este" | "ultimo" | "ultima" | "audio" | "dele" | "dela" | "de" | "novo" | "dizendo" | "assim" | "que" => {}
            // The name of who receives it.
            "para" | "pra" | "pro" | "ao" | "do" | "da" | "no" | "na" | "com" => {
                words.next_if(|next| matches!(*next, "o" | "a"));
                words.next();
            }
            _ => return false,
        }
    }
    true
}

/// It would close the tab that is seen: "do Chat" may still come.
pub fn hasty(text: &str) -> bool {
    matches!(parse(text), Some(Command::CloseTab(name)) if name.is_empty())
}

/// Speaks of something that only the eyes find.
pub fn visual(text: &str) -> bool {
    normalize(text).split(' ').any(|word| {
        matches!(
            word,
            "icone"
                | "icones"
                | "seta"
                | "setinha"
                | "casinha"
                | "casa"
                | "desenho"
                | "figura"
                | "imagem"
                | "foto"
                | "mouse"
                | "canto"
                | "lado"
                | "bolinha"
                | "quadradinho"
                | "engrenagem"
                | "lapis"
                | "lixeira"
                | "lupa"
                | "sino"
                | "azul"
                | "verde"
                | "vermelho"
                | "amarelo"
                | "laranja"
                | "preto"
                | "roxo"
                | "cinza"
        )
    })
}

/// The model says that it could not, or gives the work back.
pub fn gave_up(say: &str) -> bool {
    let clean = normalize(say);
    ["nao consigo", "nao consegui", "nao vejo", "nao achei", "nao encontr", "nao identifi", "nao aparec", "nao mostr", "nao localiz", "ainda esta carregando", "me avise", "preciso alternar"]
        .iter()
        .any(|root| clean.contains(root))
}

/// Asks for something to be done: silence would be no answer.
pub fn orders(text: &str) -> bool {
    normalize(text).split(' ').any(|word| {
        matches!(
            word,
            "abra"
                | "abre"
                | "abrir"
                | "clique"
                | "clica"
                | "clicar"
                | "pesquise"
                | "pesquisa"
                | "digite"
                | "digita"
                | "envie"
                | "envia"
                | "mande"
                | "manda"
                | "feche"
                | "fecha"
                | "cole"
                | "cola"
                | "copie"
                | "copia"
                | "apague"
                | "apaga"
                | "role"
                | "selecione"
                | "marque"
                | "veja"
                | "mostre"
                | "procure"
                | "responda"
                | "leia"
                | "resuma"
                | "volte"
                | "aperta"
                | "aperte"
                | "corrija"
                | "escreva"
        )
    })
}

/// What is said to a card. Only whole phrases that nobody says by chance: `Some(true)`
/// is for always.
pub fn permits(text: &str) -> Option<bool> {
    match normalize(text).as_str() {
        "permitir sempre"
        | "permita sempre"
        | "permite sempre"
        | "clique em permitir sempre"
        | "clica em permitir sempre"
        | "autorizar sempre"
        | "autorizo sempre"
        | "autorize sempre"
        | "pode permitir sempre" => Some(true),
        "permitir" | "permita" | "permite" | "permito" | "permitir uma vez" | "clique em permitir" | "autorizo" | "autorizado" | "autorizar" | "pode permitir" => Some(false),
        _ => None,
    }
}

/// "Pare de permitir tudo" works by voice. The other way needs a click.
pub fn revokes(text: &str) -> bool {
    matches!(
        normalize(text).as_str(),
        "pare de permitir tudo"
            | "para de permitir tudo"
            | "desligue o permitir tudo"
            | "desliga o permitir tudo"
            | "volte a perguntar"
            | "volta a perguntar"
            | "volte a pedir permissao"
            | "revogue as permissoes"
            | "revogar permissoes"
    )
}

/// Speaks to another helper in the room.
pub fn for_another(text: &str) -> bool {
    let clean = normalize(text);
    ["alexa", "ok google", "hey google", "ei google", "hey siri", "e ai siri"].iter().any(|name| clean.starts_with(name))
}

/// Speaks of who or what was in the last request.
pub fn continues(text: &str) -> bool {
    let clean = normalize(text);
    clean.split(' ').any(|word| {
        matches!(
            word,
            "ele"
                | "ela"
                | "dele"
                | "dela"
                | "nele"
                | "nela"
                | "isso"
                | "mensagem"
                | "mensagens"
                | "audio"
                | "conversa"
                | "envia"
                | "envie"
                | "enviar"
                | "manda"
                | "mande"
                | "responda"
                | "responde"
                | "apaga"
                | "apague"
                | "corrija"
                | "digitou"
                | "digite"
                | "digita"
                | "coloque"
        )
    })
}

/// Only the first word of an order: what it is about is still to come.
pub fn bare(text: &str) -> bool {
    matches!(
        normalize(text).as_str(),
        "copie"
            | "copia"
            | "copiar"
            | "clique"
            | "clica"
            | "abra"
            | "abre"
            | "abrir"
            | "va"
            | "vai"
            | "pesquise"
            | "pesquisa"
            | "procure"
            | "feche"
            | "fecha"
            | "tire"
            | "tira"
            | "coloque"
            | "coloca"
            | "responda"
            | "pergunte"
            | "marque"
            | "desmarque"
            | "remova"
            | "apague"
            | "selecione"
            | "mostre"
            | "traga"
            | "leia"
            | "faca o seguinte"
            | "eu preciso"
            | "eu quero"
            | "eu preciso que voce"
    )
}

/// How long to wait for the other half of a sentence, in milliseconds.
pub fn waits(text: &str) -> Option<u64> {
    if bare(text) {
        return Some(1_300);
    }
    let whole = text.trim().trim_end_matches(['.', '…', ',', ' ']);
    const LOOSE: [&str; 20] = ["o", "a", "os", "as", "um", "uma", "de", "do", "da", "no", "na", "em", "e", "que", "para", "pra", "com", "por", "pela", "sobre"];
    let last = normalize(whole);
    let loose = last.split(' ').next_back().is_some_and(|word| LOOSE.contains(&word));
    // An order that is already whole does not wait for a dot that the voice did not put.
    (unfinished(text) && (loose || request(whole).is_none())).then_some(2_600)
}

/// The half that waited, with what was said after it.
pub fn join(half: &str, more: &str) -> String {
    let (old, new) = (normalize(half), normalize(more));
    let restarts = new.split(' ').next().is_some_and(|first| STARTS.contains(&first)) && !old.ends_with(" e") && !old.ends_with(" depois");
    if new.starts_with(&old) || restarts { more.trim().into() } else { format!("{} {}", half.trim().trim_end_matches(['.', '…', ',', ' ']), more.trim()) }
}

/// "Desça": a "para" that comes right after is not an order to stop.
pub fn moving(text: &str) -> bool {
    let clean = normalize(light(text));
    let words: Vec<&str> = clean.split(' ').collect();
    words.len() <= 3 && matches!(words[0], "desca" | "desce" | "descer" | "role" | "rola" | "rolar" | "suba" | "sobe" | "subir" | "va" | "vai" | "volte" | "volta" | "mande" | "mova" | "passe")
}

/// The words of a sentence without the ones that only open it: "É... pode, então, ".
pub fn light(text: &str) -> &str {
    let mut rest = text.trim();
    loop {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let word = normalize(&rest[..end]);
        let next = rest[end..].trim_start();
        let opening = matches!(word.as_str(), "" | "e" | "eh" | "ok" | "pronto" | "agora" | "isso" | "entao" | "ta" | "bom" | "ai" | "olha" | "perfeito" | "certo" | "beleza" | "ah" | "tudo" | "bem");
        // "Pode fechar" is "feche". "Pode" alone is an answer.
        let allows = word == "pode" && normalize(next).split(' ').next().is_some_and(|verb| verb.len() > 3 && verb.ends_with('r'));
        if next.is_empty() || !(opening || allows) {
            return rest;
        }
        rest = next;
    }
}

/// What the person teaches for every request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    Keep(String),
    /// The words of the rule. Empty is all of them.
    Forget(String),
    List,
}

pub fn rule(text: &str) -> Option<Rule> {
    let text = light(text).trim_end_matches(['.', '!']);
    let clean = normalize(text);
    if matches!(clean.as_str(), "quais sao as regras" | "quais as regras" | "mostre as regras" | "diga as regras" | "quais regras voce tem" | "liste as regras") {
        return Some(Rule::List);
    }
    for start in
        ["esqueca a regra", "esquece a regra", "apague a regra", "apaga a regra", "remova a regra", "esqueca as regras", "apague as regras", "apague todas as regras", "esqueca todas as regras"]
    {
        if let Some(rest) = clean.strip_prefix(start) {
            let rest = rest.trim_start().trim_start_matches("de ").trim_start_matches("do ").trim_start_matches("da ").trim_start_matches("dos ").trim_start_matches("das ");
            // "Esqueça a regra" does not say which one.
            return (start.ends_with('s') || !rest.is_empty()).then(|| Rule::Forget(rest.into()));
        }
    }
    let words = |text: &str| normalize(text).split(' ').filter(|word| !word.is_empty()).count();
    const NAMED: [&str; 9] = ["crie essa regra", "crie esta regra", "crie uma regra", "cria essa regra", "cria uma regra", "guarde essa regra", "guarde esta regra", "grave essa regra", "nova regra"];
    if let Some(rest) = after(text, &NAMED) {
        let rest = rest.trim_start_matches([':', ',', '.', ' ']);
        return (words(rest) >= 3).then(|| Rule::Keep(rest.into()));
    }
    let always = ["toda vez que", "todas as vezes que", "sempre que", "a partir de agora", "de agora em diante", "quando eu falar", "quando eu disser"]
        .iter()
        .any(|start| clean.starts_with(&format!("{start} ")));
    (always && words(text) >= 6 && !unfinished(text)).then(|| Rule::Keep(text.into()))
}

/// The person asked, once and for all, for what pages open on top to be closed.
pub fn no_popups(rules: &str) -> bool {
    rules.split([';', '\n']).map(normalize).any(|rule| (rule.contains("pop up") || rule.contains("popup")) && rule.contains("fech") && !rule.contains("nao fech"))
}

/// The buttons that only close what is on top of a page, the clearest first.
pub fn closers(observation: &Observation) -> Vec<usize> {
    // The window has its own "Fechar", above the page: that one would close everything.
    let Some(page) = observation.elements.iter().position(|e| e.role == "Document") else { return Vec::new() };
    let area = &observation.elements[page].bounds;
    let within = |r: &ossk_core_types::Rect| {
        let (x, y) = (r.x + r.width as i32 / 2, r.y + r.height as i32 / 2);
        r.width > 0 && x >= area.x && y >= area.y && x < area.x + area.width as i32 && y < area.y + area.height as i32
    };
    const BEST: [&str; 15] = [
        "fechar",
        "close",
        "fechar pop up",
        "fechar popup",
        "fechar modal",
        "fechar anuncio",
        "fechar aviso",
        "fechar banner",
        "fechar dialogo",
        "close dialog",
        "close modal",
        "close ad",
        "close popup",
        "dispensar",
        "dismiss",
    ];
    const LATER: [&str; 13] = [
        "agora nao",
        "em outro momento",
        "mais tarde",
        "nao obrigado",
        "nao obrigada",
        "nao quero",
        "not now",
        "no thanks",
        "rejeitar todos",
        "recusar todos",
        "rejeitar tudo",
        "recusar tudo",
        "continuar sem aceitar",
    ];
    let mut found: Vec<(usize, usize)> = observation
        .elements
        .iter()
        .enumerate()
        .skip(page)
        .filter(|(_, e)| matches!(e.role.as_str(), "Button" | "Hyperlink" | "Link" | "Image" | "Custom") && within(&e.bounds))
        .filter_map(|(index, e)| {
            let clean = normalize(&e.name);
            let rank = if BEST.contains(&clean.as_str()) || matches!(e.name.trim(), "×" | "✕" | "✖" | "X" | "x") {
                0
            } else if LATER.contains(&clean.as_str()) {
                1
            } else {
                return None;
            };
            Some((rank, index))
        })
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, index)| index).collect()
}

/// Speaks of a page, and not of the program that is in front.
pub fn of_page(text: &str) -> bool {
    normalize(text).split(' ').any(|word| matches!(word, "pagina" | "site" | "noticia" | "materia" | "artigo" | "navegador" | "slide"))
}

/// A step as it is told after it is done: "Cliquei em \"Continuar\"".
pub fn told(step: &str) -> String {
    let step = step.trim_start_matches("feito: ");
    // The window is what the person is looking at.
    let step = match step.strip_suffix(')').and_then(|rest| rest.rsplit_once(" (")) {
        Some((rest, process)) if process.to_lowercase().ends_with(".exe") => rest.rfind("\" em ").map(|at| &rest[..=at]).or(rest.split_once(" em ").map(|(before, _)| before)).unwrap_or(rest),
        _ => step,
    };
    const VERBS: [(&str, &str); 19] = [
        ("Clicar duas vezes em", "Cliquei duas vezes em"),
        ("Clicar em", "Cliquei em"),
        ("Escrever", "Escrevi"),
        ("Colar", "Colei"),
        ("Rolar", "Rolei"),
        ("Abrir", "Abri"),
        ("Fechar", "Fechei"),
        ("Apertar", "Apertei"),
        ("Ir para", "Fui para"),
        ("Copiar", "Copiei"),
        ("Trabalhar na", "Passei para a"),
        ("Trazer", "Trouxe"),
        ("Minimizar", "Minimizei"),
        ("Preencher", "Preenchi"),
        ("Mover", "Movi"),
        ("Tirar", "Tirei"),
        ("Marcar", "Marquei"),
        ("Mostrar", "Mostrei"),
        ("Criar", "Criei"),
    ];
    let said = VERBS.iter().find_map(|(verb, done)| step.strip_prefix(verb).map(|rest| format!("{done}{rest}"))).unwrap_or(step.into());
    if said.chars().count() <= 90 { said } else { format!("{}…\"", said.chars().take(88).collect::<String>().trim_end()) }
}

/// Long numbers that were said, such as a CPF, do not stay in what is written down.
pub fn masked(text: &str) -> String {
    const DIGITS: [&str; 12] = ["zero", "um", "dois", "tres", "quatro", "cinco", "seis", "meia", "sete", "oito", "nove", "uma"];
    let words: Vec<&str> = text.split(' ').collect();
    let size = |word: &str| {
        let clean = normalize(word);
        let numbers = clean.bytes().filter(u8::is_ascii_digit).count();
        if DIGITS.contains(&clean.as_str()) {
            1
        } else if numbers > 0 && word.chars().all(|c| c.is_ascii_digit() || ".,-/".contains(c)) {
            numbers
        } else {
            0
        }
    };
    let (mut out, mut at): (Vec<&str>, usize) = (Vec::new(), 0);
    while at < words.len() {
        let mut end = at;
        let mut total = 0;
        while end < words.len() && size(words[end]) > 0 {
            total += size(words[end]);
            end += 1;
        }
        // Eleven is a CPF; a phone and a card are close to it.
        if total >= 10 {
            out.push("[número ocultado]");
            at = end;
        } else {
            out.push(words[at]);
            at += 1;
        }
    }
    out.join(" ")
}

/// The sentence stops in a word that asks for another: the person is only thinking.
pub fn unfinished(text: &str) -> bool {
    let trimmed = text.trim_end();
    let clean = normalize(text);
    let last = clean.split(' ').next_back().unwrap_or_default();
    trimmed.ends_with("...")
        || trimmed.ends_with('…')
        || trimmed.ends_with(',')
        || [
            "o", "a", "os", "as", "um", "uma", "de", "do", "da", "dos", "das", "no", "na", "nos", "nas", "em", "e", "ou", "que", "para", "pra", "pro", "por", "pelo", "pela", "com", "ao", "ate", "se",
            "mas", "nesse", "nessa", "neste", "nesta", "desse", "dessa", "deste", "desta", "voce", "ultimo", "ultima", "dizendo", "meu", "minha", "esse", "essa", "este", "esta", "quando", "porque",
            "sobre",
        ]
        .contains(&last)
        || matches!(last, "modulo" | "programa" | "perfil" | "pasta" | "site" | "sistema" | "conversa" | "grupo" | "botao" | "clique" | "abra" | "digite" | "pesquise") && clean.split(' ').count() <= 6
        // A place, and nothing to do there yet.
        || (matches!(clean.split(' ').next(), Some("no" | "na" | "nesse" | "nessa")) && clean.split(' ').count() <= 4)
        || lacking(&clean)
}

fn literal(text: &str) -> Option<Command> {
    let text = text.trim().trim_end_matches('.');
    if let Some(rest) = after(text, &["escreva", "escreve", "escrever", "digite", "digita", "digitar"]) {
        let lower = rest.to_lowercase();
        let (at, size) = [" no campo ", " na caixa "].iter().filter_map(|mark| Some((lower.rfind(mark)?, mark.len()))).max()?;
        // Lowercase may change the size of a letter; then the model handles it.
        let (words, field) = (rest.get(..at)?, rest.get(at + size..)?);
        let (words, field) = (quoted(words), quoted(field));
        return (!words.is_empty() && !field.is_empty()).then_some(Command::Write { text: words, field });
    }
    if let Some(rest) =
        after(text, &["pesquise no google por", "pesquise no google", "pesquisar no google", "procure no google por", "procure no google", "pesquise por", "pesquise", "pesquisa", "pesquisar"])
    {
        // "Pesquise o Renan no WhatsApp" is not for the web.
        let (named, clean) = (normalize(text).contains("google"), format!(" {} ", normalize(rest)));
        // "Pesquise novamente": what was searched before, which is not in these words.
        if clean.split_whitespace().all(|word| matches!(word, "novamente" | "de" | "novo" | "outra" | "vez" | "entao" | "agora" | "isso" | "ai" | "tambem" | "aqui")) {
            return None;
        }
        let bar = [" na barra de endereço", " na barra de endereços", " na barra de enderecos", " na barra do navegador", " na barra do Chrome"];
        let (rest, clean) = match bar.iter().find_map(|end| rest.trim_end_matches('.').strip_suffix(end)) {
            Some(less) => (less, format!(" {} ", normalize(less))),
            None => (rest, clean),
        };
        let elsewhere = [" no ", " na ", " conversa ", " grupo ", " contato ", " modulo ", " mensagem ", " aqui ", " nesse ", " nessa ", " neste ", " nesta "].iter().any(|word| clean.contains(word));
        if elsewhere && !named {
            return None;
        }
        let rest = rest.strip_suffix(" no Google").or(rest.strip_suffix(" no google")).unwrap_or(rest);
        return (rest.len() <= 200).then(|| Command::Site(format!("https://www.google.com/search?q={}", encoded(&quoted(rest)))));
    }
    if let Some(name) = after(
        text,
        &[
            "abra o site",
            "abra um site",
            "abre um site",
            "abrir o site",
            "abre o site",
            "abrir site",
            "va para o site",
            "entre no site",
            "acesse o site",
            "acesse o",
            "acesse",
            "com o site",
            "entre no",
            "va para o",
            "abra a pagina",
        ],
    ) {
        if let Some(address) = famous(name) {
            return Some(Command::Site(address.into()));
        }
        // A site that is not known by its name: the search finds it.
        let said = normalize(text);
        if said.contains(" site ")
            && address(name).is_none()
            && name.split(' ').count() <= 5
            && !normalize(name).split(' ').any(|word| matches!(word, "que" | "esse" | "essa" | "aberto" | "e" | "em" | "no" | "na"))
        {
            let name = ["do ", "da ", "de ", "dos ", "das ", "o ", "a "].iter().find_map(|start| name.strip_prefix(start)).unwrap_or(name);
            return (!name.trim().is_empty()).then(|| Command::Site(format!("https://www.google.com/search?q={}", encoded(&quoted(name)))));
        }
    }
    after(text, &["abra o site", "abrir o site", "abre o site", "abrir site", "abra a pagina", "va para o site", "entre no site", "abra", "abrir", "abre"]).and_then(address).map(Command::Site)
}

/// Two requests in one sentence, or a doubt, need the model.
fn mixed(words: &[&str], text: &str) -> bool {
    words.iter().any(|w| matches!(*w, "e" | "depois" | "entao" | "se" | "quando" | "nao")) || text.trim().trim_end_matches(',').contains(',')
}

/// "pesquise gatos e clique no primeiro" is more than a search; "gatos e cães" is not.
fn chained(clean: &str) -> bool {
    const VERBS: [&str; 18] = ["clique", "clica", "abra", "abre", "escreva", "escreve", "digite", "mande", "manda", "envie", "envia", "role", "salve", "salva", "mova", "copie", "me", "depois"];
    let words: Vec<&str> = clean.split(' ').collect();
    words.contains(&"depois") || words.windows(2).any(|pair| pair[0] == "e" && VERBS.contains(&pair[1]))
}

fn polite(clean: &str) -> &str {
    let clean = clean.strip_prefix("por favor ").unwrap_or(clean);
    clean.strip_suffix(" por favor").unwrap_or(clean)
}

/// The same, with the words as they were written.
fn polite_text(text: &str) -> &str {
    let mut text = text.trim().trim_end_matches(['.', '!', '?']);
    if normalize(text).starts_with("por favor ") {
        text = text.splitn(3, ' ').nth(2).unwrap_or(text);
    }
    if normalize(text).ends_with(" por favor") {
        text = text.rsplitn(3, ' ').nth(2).unwrap_or(text);
    }
    text.trim_end_matches(',')
}

/// Where the words of a folder begin: "para a pasta das notas" gives the ones before it
/// and the name.
fn folder<'a>(words: &'a [&'a str]) -> Option<(&'a [&'a str], String)> {
    let at = words.iter().rposition(|word| *word == "pasta")?;
    let mut name = &words[at + 1..];
    while let Some((_, rest)) = name.split_first().filter(|(word, _)| matches!(**word, "de" | "do" | "da" | "dos" | "das" | "chamada")) {
        name = rest;
    }
    let mut before = &words[..at];
    while let Some((_, rest)) = before.split_last().filter(|(word, _)| matches!(**word, "a" | "o" | "para" | "pra" | "na" | "dentro" | "da" | "essa" | "minha")) {
        before = rest;
    }
    (!name.is_empty()).then(|| (before, name.join(" ")))
}

/// Folders, files, tabs, windows and sound: nothing here needs a model.
fn desk(words: &[&str], text: &str) -> Option<Command> {
    use crate::files::Job;
    let (first, rest) = words.split_first()?;
    let clean = words.join(" ");
    match clean.as_str() {
        "desfaca" | "desfazer" | "desfaz" | "desfaca isso" | "desfaca a mudanca" | "volte os arquivos" | "devolva os arquivos" => return Some(Command::Files(Job::Undo)),
        "minimize tudo" | "minimiza tudo" | "minimize todas as janelas" | "minimize todas" | "mostre a area de trabalho" | "mostra a area de trabalho" => return Some(Command::MinimizeAll),
        "proxima aba" | "aba seguinte" | "va para a proxima aba" | "passe para a proxima aba" | "avance a aba" => return Some(Command::StepTab(true)),
        "aba anterior" | "volte uma aba" | "va para a aba anterior" | "volte para a aba anterior" => return Some(Command::StepTab(false)),
        "nova aba"
        | "abra a nova aba"
        | "abre a nova aba"
        | "abra uma aba no chrome"
        | "abre uma aba no chrome"
        | "abra uma aba nova no chrome"
        | "abre uma aba nova no chrome"
        | "abra uma nova aba no chrome"
        | "abre uma nova aba no chrome"
        | "abra outra aba"
        | "abre outra aba"
        | "abra uma aba"
        | "abra uma nova aba"
        | "abre uma nova aba"
        | "abre uma aba"
        | "abra uma aba nova"
        | "abrir nova aba" => {
            return Some(Command::Site("https://www.google.com/".into()));
        }
        "aumente o volume" | "aumenta o volume" | "suba o volume" | "mais alto" | "aumente o som" => return Some(Command::Sound(Sound::Up)),
        "abaixe o volume" | "abaixa o volume" | "diminua o volume" | "mais baixo" | "abaixe o som" => return Some(Command::Sound(Sound::Down)),
        "tire o som" | "tira o som" | "mudo" | "silencie" | "volte o som" | "ligue o som" => return Some(Command::Sound(Sound::Mute)),
        "pause a musica" | "pausa a musica" | "pause o video" | "continue a musica" | "continue o video" | "toque a musica" => return Some(Command::Sound(Sound::Pause)),
        "proxima musica" | "pule a musica" | "passe a musica" => return Some(Command::Sound(Sound::Next)),
        "musica anterior" | "volte a musica" => return Some(Command::Sound(Sound::Back)),
        _ => {}
    }
    let front = |rest: &[&str]| matches!(rest, [] | ["essa" | "esta" | "a", "janela" | "tela"] | ["esse" | "este" | "o", "programa"] | ["isso" | "essa" | "esta"]);
    let named_or_front = |rest: &[&str]| if front(rest) { Some(String::new()) } else { window_name(rest) };
    match *first {
        "abra" | "abre" | "abrir" | "entre" | "va" | "acesse" => {
            if let Some((before, name)) = folder(rest).filter(|(before, _)| before.is_empty()) {
                return before.is_empty().then_some(Command::Files(Job::Open(name)));
            }
            let at = rest.iter().position(|word| *word == "aba")?;
            let plain = rest[..at].iter().all(|word| matches!(*word, "a" | "para" | "pra" | "na"));
            let name: Vec<&str> = rest[at + 1..].iter().copied().skip_while(|word| matches!(*word, "do" | "da" | "de")).collect();
            (plain && !name.is_empty()).then(|| Command::Tab(name.join(" ")))
        }
        "clique" | "clica" | "mude" | "muda" | "troque" | "selecione" => {
            let at = rest.iter().position(|word| *word == "aba")?;
            let plain = rest[..at].iter().all(|word| matches!(*word, "a" | "para" | "pra" | "na"));
            let name: Vec<&str> = rest[at + 1..].iter().copied().skip_while(|word| matches!(*word, "do" | "da" | "de")).collect();
            (plain && !name.is_empty() && !name.contains(&"primeira")).then(|| Command::Tab(name.join(" ")))
        }
        "crie" | "cria" | "criar" | "faca" => {
            let (before, _) = folder(rest)?;
            if !matches!(before, [] | ["uma"] | ["uma", "nova"] | ["nova"]) {
                return None;
            }
            // The name as it was said, with its accents.
            let lower = text.to_lowercase();
            let mut name = text.get(lower.rfind("pasta")? + 5..)?.trim();
            for start in ["chamada ", "com o nome ", "com nome ", "de nome "] {
                name = name.strip_prefix(start).unwrap_or(name);
            }
            Some(Command::Files(Job::Create(name.trim_end_matches(['.', '!']).trim().into())))
        }
        "arraste" | "arrasta" | "arrastar" | "mova" | "move" | "mover" | "jogue" | "joga" | "coloque" | "coloca" | "passe" | "passa" | "leve" | "leva" | "mande" | "manda" | "bota" | "ponha"
        | "guarde" | "guarda" => {
            if let ["o" | "a", name @ .., "na" | "para" | "pra" | "em", "frente" | "cima"] = rest {
                return (!name.is_empty() && name.len() <= 4).then(|| Command::Show(name.join(" ")));
            }
            if let Some(at) = rest.iter().position(|word| matches!(*word, "esquerda" | "direita")).filter(|at| at + 1 == rest.len()) {
                let mut name = &rest[..at];
                while let Some((_, before)) = name.split_last().filter(|(word, _)| matches!(**word, "na" | "a" | "para" | "pra" | "do" | "no" | "lado" | "metade" | "da" | "tela" | "canto")) {
                    name = before;
                }
                // "para a tela da esquerda" is another monitor.
                if !rest.contains(&"tela") && !rest.contains(&"monitor") {
                    return named_or_front(name).map(|name| Command::Size(name, if rest[at] == "esquerda" { Size::Left } else { Size::Right }));
                }
            }
            if let [names @ .., "lado", "a" | "ao", "lado"] = rest {
                let and = names.iter().position(|word| *word == "e")?;
                return Some(Command::Beside(named(&names[..and])?, named(&names[and + 1..])?));
            }
            // "Arraste a pasta notas para a pasta 2026": the folder itself moves.
            if let ["a" | "essa", "pasta", names @ ..] = rest {
                let at = names.iter().rposition(|word| matches!(*word, "para" | "pra"))?;
                let to: Vec<&str> = names[at + 1..].iter().copied().skip_while(|word| matches!(*word, "a" | "o" | "dentro" | "da" | "do" | "pasta")).collect();
                return (at > 0 && !to.is_empty()).then(|| Command::Files(Job::Move { what: format!("pasta {}", names[..at].join(" ")), to: to.join(" ") }));
            }
            const NOT_FILES: [&str; 6] = ["janela", "conversa", "whatsapp", "mensagem", "aba", "tela"];
            if words.iter().any(|word| NOT_FILES.contains(word)) {
                return None;
            }
            let (what, to) = folder(rest).or_else(|| {
                // Without "pasta" only the folders that everyone has.
                let at = rest.iter().rposition(|word| matches!(*word, "para" | "pra" | "em" | "nos" | "nas" | "na"))?;
                let to = rest[at + 1..].iter().copied().skip_while(|word| matches!(*word, "o" | "a" | "os" | "as")).collect::<Vec<_>>().join(" ");
                matches!(to.as_str(), "downloads" | "documentos" | "area de trabalho" | "imagens" | "videos" | "musicas").then_some((&rest[..at], to))
            })?;
            (!what.is_empty()).then(|| Command::Files(Job::Move { what: what.join(" "), to }))
        }
        "maximize" | "maximiza" | "maximizar" => named_or_front(rest).map(|name| Command::Size(name, Size::Full)),
        "restaure" | "restaura" | "restaurar" => named_or_front(rest).map(|name| Command::Size(name, Size::Normal)),
        "minimize" | "minimiza" | "minimizar" if front(rest) => Some(Command::Minimize(String::new())),
        "feche" | "fecha" | "fechar" if !rest.is_empty() && front(rest) && !matches!(rest, ["isso" | "essa" | "esta"]) => Some(Command::CloseWindow(String::new())),
        "feche" | "fecha" | "fechar" => {
            let (before, name) = folder(rest)?;
            before.is_empty().then_some(Command::CloseWindow(name))
        }
        _ => None,
    }
}

/// Keys as people say them: "control shift t", "alt f4", "a tecla enter".
fn keys(words: &[&str]) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    let mut words = words.iter().copied().skip_while(|word| matches!(*word, "a" | "o" | "as" | "tecla" | "teclas" | "botao" | "atalho" | "em")).peekable();
    while let Some(word) = words.next() {
        out.push(match word {
            "mais" | "e" | "com" | "o" | "a" if words.peek().is_some() && !out.is_empty() => continue,
            "control" | "ctrl" | "controle" | "contro" => "ctrl".into(),
            "alt" => "alt".into(),
            "shift" | "xift" => "shift".into(),
            "windows" | "win" | "janela" => "win".into(),
            "enter" | "entra" | "entrar" => "enter".into(),
            "tab" => "tab".into(),
            "esc" | "escape" | "esque" => "esc".into(),
            "delete" | "del" | "deletar" => "delete".into(),
            "backspace" | "bequispeice" => "backspace".into(),
            "espaco" => "espaco".into(),
            "insert" => "insert".into(),
            "home" => "home".into(),
            "end" => "end".into(),
            "print" | "printscreen" => {
                words.next_if(|next| matches!(*next, "screen" | "scrin"));
                "printscreen".into()
            }
            "page" => format!("page{}", words.next().filter(|next| matches!(*next, "up" | "down"))?),
            "seta" | "para" | "pra" => continue,
            "cima" | "baixo" | "esquerda" | "direita" => word.into(),
            "xis" => "x".into(),
            "ce" => "c".into(),
            "ve" => "v".into(),
            "ze" => "z".into(),
            other => other.into(),
        });
    }
    let keys = out.join("+");
    crate::guard::known_keys(&keys).then_some(keys)
}

/// Phrases that are a whole request by themselves.
fn whole(clean: &str) -> Option<Command> {
    let key = |keys: &str| Some(Command::Key(keys.into()));
    let words: Vec<&str> = clean.split(' ').collect();
    // "Tira print dessa tela", "tire um print", "print da tela".
    if words.len() <= 8 && words.iter().any(|word| matches!(*word, "print" | "printe" | "printscreen" | "screenshot")) && !words.contains(&"tecla") {
        const PLAIN: [&str; 29] = [
            "aperte",
            "aperta",
            "tira",
            "tire",
            "tirar",
            "faz",
            "faca",
            "bate",
            "bata",
            "de",
            "da",
            "do",
            "um",
            "uma",
            "o",
            "a",
            "essa",
            "dessa",
            "desta",
            "tela",
            "print",
            "printe",
            "screen",
            "screenshot",
            "printscreen",
            "aqui",
            "agora",
            "inteira",
            "toda",
        ];
        if words.iter().all(|word| PLAIN.contains(word)) {
            return Some(Command::Print);
        }
    }
    match clean {
        "envie"
        | "envia"
        | "enviar"
        | "pode enviar"
        | "pode mandar"
        | "manda"
        | "mande"
        | "pode enviar a mensagem"
        | "envie a mensagem"
        | "envia a mensagem"
        | "pode enviar isso"
        | "pode enviar isso no grupo" => {
            return Some(Command::Send);
        }
        "limpe a tela" | "limpa a tela" | "apague as anotacoes" | "apaga as anotacoes" | "tire as anotacoes" | "tira as anotacoes" | "limpe as anotacoes" => return Some(Command::Wipe),
        "recorte" | "recorta" | "recortar" | "recorte isso" | "recorta isso" | "recorte o texto" | "recorte a selecao" | "recorta o texto" => return key("ctrl+x"),
        "copie" | "copia" | "copie isso" | "copia isso" | "copie o texto" | "copie a selecao" | "copia o texto" | "copie o que esta selecionado" => return key("ctrl+c"),
        "selecione tudo" | "seleciona tudo" | "selecionar tudo" => return key("ctrl+a"),
        "refaca" | "refaz" | "refazer" => return key("ctrl+y"),
        "atualize a pagina"
        | "atualiza a pagina"
        | "recarregue a pagina"
        | "recarrega a pagina"
        | "recarregue essa pagina"
        | "recarrega essa pagina"
        | "atualize essa pagina"
        | "recarregue"
        | "recarrega"
        | "atualize a tela" => return key("f5"),
        "tela cheia" | "coloque em tela cheia" | "saia da tela cheia" => return key("f11"),
        "imprima" | "imprime" | "imprimir" => return key("ctrl+p"),
        "de enter" | "da enter" | "aperte enter" | "aperta enter" | "enter" => return key("enter"),
        "abra o menu iniciar" | "abre o menu iniciar" | "menu iniciar" => return key("win"),
        "reabra a aba" | "abra a aba que fechou" | "reabra a ultima aba" | "abra a ultima aba fechada" | "volte a aba que fechou" => return key("ctrl+shift+t"),
        "aumente o zoom" | "aumenta o zoom" => return key("ctrl+mais"),
        "diminua o zoom" | "diminui o zoom" => return key("ctrl+menos"),
        "quais abas estao abertas" | "que abas estao abertas" | "quais as abas abertas" | "quais sao as abas abertas" | "liste as abas" | "diga as abas abertas" => return Some(Command::Tabs),
        "feche essa pagina"
        | "fecha essa pagina"
        | "feche esta pagina"
        | "feche a pagina"
        | "fecha a pagina"
        | "feche essa pagina tambem"
        | "fecha essa pagina tambem"
        | "feche esse site"
        | "fecha esse site"
        | "feche essa tambem"
        | "fecha essa tambem" => return Some(Command::CloseTab(String::new())),
        _ => {}
    }
    match words[..] {
        ["aperte" | "aperta" | "apertar" | "tecle" | "tecla" | "pressione" | "pressiona" | "use" | "usa" | "da" | "de", ref rest @ ..] if rest.len() <= 7 && !rest.is_empty() => {
            // "Use o Chrome" is a window.
            let shortcut = !matches!(words[0], "use" | "usa" | "da" | "de") || matches!(rest[0], "control" | "ctrl" | "controle" | "alt" | "shift") || rest.contains(&"tecla");
            keys(rest).filter(|_| shortcut).map(Command::Key)
        }
        ["control" | "ctrl" | "controle" | "alt" | "shift", ref rest @ ..] if (1..=4).contains(&rest.len()) => keys(&words).map(Command::Key),
        _ => icon(&words),
    }
}

/// "Na área de trabalho, clique em Hibernar" and "abra o Hibernar da área de trabalho".
fn icon(words: &[&str]) -> Option<Command> {
    const PLACE: [&[&str]; 3] = [&["area", "de", "trabalho"], &["tela", "de", "trabalho"], &["desktop"]];
    let (at, size) = PLACE.iter().find_map(|place| Some((words.windows(place.len()).position(|part| part == *place)?, place.len())))?;
    let (before, after) = (&words[..at], &words[at + size..]);
    let verb = |word: &&str| matches!(*word, "clique" | "clica" | "clicar" | "abra" | "abre" | "abrir" | "execute" | "rode");
    let mut rest: Vec<&str> = if after.is_empty() { before.to_vec() } else { [before, after].concat() };
    let start = rest.iter().position(verb)?;
    if rest[..start].iter().any(|word| !matches!(*word, "na" | "no" | "da" | "do" | "minha" | "la")) {
        return None;
    }
    rest.drain(..=start);
    while rest.last().is_some_and(|word| matches!(*word, "na" | "no" | "da" | "do" | "que" | "esta" | "fica")) {
        rest.pop();
    }
    let name = rest.into_iter().skip_while(|word| matches!(*word, "em" | "no" | "na" | "o" | "a" | "icone" | "atalho" | "do" | "da" | "de" | "duas" | "vezes")).collect::<Vec<_>>();
    // "Abra a pasta X da área de trabalho" has its own way.
    (!name.is_empty() && name.len() <= 6 && !name.contains(&"pasta") && !name.contains(&"e")).then(|| Command::Item(name.join(" ")))
}

/// Sites that people call by the name.
pub fn famous(name: &str) -> Option<&'static str> {
    const SITES: [(&str, &str); 52] = [
        ("uol", "https://www.uol.com.br/"),
        ("g1", "https://g1.globo.com/"),
        ("globo", "https://www.globo.com/"),
        ("ge", "https://ge.globo.com/"),
        ("folha", "https://www.folha.uol.com.br/"),
        ("estadao", "https://www.estadao.com.br/"),
        ("terra", "https://www.terra.com.br/"),
        ("r7", "https://www.r7.com/"),
        ("cnn", "https://www.cnnbrasil.com.br/"),
        ("youtube", "https://www.youtube.com/"),
        ("google", "https://www.google.com/"),
        ("gmail", "https://mail.google.com/"),
        ("google agenda", "https://calendar.google.com/"),
        ("agenda do google", "https://calendar.google.com/"),
        ("google drive", "https://drive.google.com/"),
        ("drive", "https://drive.google.com/"),
        ("google maps", "https://www.google.com/maps"),
        ("maps", "https://www.google.com/maps"),
        ("google tradutor", "https://translate.google.com/"),
        ("tradutor", "https://translate.google.com/"),
        ("gemini", "https://gemini.google.com/"),
        ("chat gpt", "https://chatgpt.com/"),
        ("chatgpt", "https://chatgpt.com/"),
        ("claude", "https://claude.ai/"),
        ("grok", "https://grok.com/"),
        ("google meet", "https://meet.google.com/"),
        ("meet", "https://meet.google.com/"),
        ("whatsapp web", "https://web.whatsapp.com/"),
        ("instagram", "https://www.instagram.com/"),
        ("facebook", "https://www.facebook.com/"),
        ("linkedin", "https://www.linkedin.com/"),
        ("twitter", "https://x.com/"),
        ("tiktok", "https://www.tiktok.com/"),
        ("netflix", "https://www.netflix.com/"),
        ("spotify", "https://open.spotify.com/"),
        ("mercado livre", "https://www.mercadolivre.com.br/"),
        ("amazon", "https://www.amazon.com.br/"),
        ("shopee", "https://shopee.com.br/"),
        ("magalu", "https://www.magazineluiza.com.br/"),
        ("olx", "https://www.olx.com.br/"),
        ("correios", "https://www.correios.com.br/"),
        ("gov", "https://www.gov.br/"),
        ("gov br", "https://www.gov.br/"),
        ("gov ponto br", "https://www.gov.br/"),
        ("receita federal", "https://www.gov.br/receitafederal/"),
        ("meu inss", "https://meu.inss.gov.br/"),
        ("inss", "https://meu.inss.gov.br/"),
        ("wikipedia", "https://pt.wikipedia.org/"),
        ("canva", "https://www.canva.com/"),
        ("github", "https://github.com/"),
        ("cloudflare", "https://dash.cloudflare.com/"),
        ("notion", "https://www.notion.so/"),
    ];
    let name = normalize(name);
    let name = name.trim_start_matches("site ").trim_start_matches("do ").trim_start_matches("da ").trim_end_matches(" no chrome");
    SITES.iter().find(|(known, _)| *known == name).map(|(_, address)| *address)
}

/// "Toda vez que eu estalar os dedos, envie": `Some(true)` begins, `Some(false)` ends.
pub fn snapping(text: &str) -> Option<bool> {
    let clean = normalize(text);
    let snap = ["estalar", "estalo", "estralar", "estalar os dedos", "bater palma", "bater uma palma"].iter().any(|word| clean.contains(word));
    if !snap {
        return None;
    }
    if ["pare de", "para de", "nao envie mais", "desligue", "esqueca", "sem estalo"].iter().any(|word| clean.contains(word)) {
        return Some(false);
    }
    (["toda vez", "sempre que", "quando eu", "cada vez"].iter().any(|word| clean.contains(word)) && ["envi", "mand"].iter().any(|root| clean.contains(root))).then_some(true)
}

/// Asks for the guided demonstration.
pub fn tour(text: &str) -> bool {
    matches!(
        normalize(text).as_str(),
        "mostre como funciona"
            | "mostra como funciona"
            | "me mostre como funciona"
            | "me mostra como voce funciona"
            | "me mostre como voce funciona"
            | "mostre como voce funciona"
            | "faca uma demonstracao"
            | "demonstracao"
            | "o que voce faz"
            | "ajuda"
    )
}

/// A request in a few words, until the model gives a better name.
pub fn title(text: &str) -> String {
    let text = text.trim().trim_end_matches(['.', '!', '?', ',']);
    let mut out = String::new();
    for word in text.split_whitespace() {
        if out.chars().count() + word.chars().count() > 30 {
            return format!("{}…", out.trim_end_matches([',', ' ']));
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// "Os dois", "todas": every option of the question.
pub fn every(text: &str) -> bool {
    let clean = normalize(text);
    let clean = clean.trim_start_matches("minimize ").trim_start_matches("feche ").trim_start_matches("fecha ").trim_start_matches("minimiza ");
    matches!(clean, "os dois" | "as duas" | "ambos" | "ambas" | "todos" | "todas" | "todos eles" | "todas elas" | "os tres" | "as tres" | "os 2" | "as 2" | "os 3" | "1 e 2" | "um e dois")
}

/// Wants what is written in a whole document, not only what is seen.
pub fn about_document(text: &str) -> bool {
    let clean = normalize(text);
    let words: Vec<&str> = clean.split(' ').collect();
    let what = words.iter().any(|word| matches!(*word, "pdf" | "documento" | "contrato" | "artigo" | "materia" | "noticia" | "texto" | "pagina" | "relatorio" | "arquivo"));
    let how = words.iter().any(|word| matches!(*word, "leia" | "le" | "ler" | "resuma" | "resume" | "resumir" | "resumo" | "explique" | "explica" | "analise" | "analisa" | "traduza" | "traduz"))
        || clean.contains("o que diz")
        || clean.contains("o que fala")
        || clean.contains("do que se trata");
    what && how
}

const STARTS: [&str; 72] = [
    "abra",
    "abre",
    "abrir",
    "clique",
    "clica",
    "pesquise",
    "pesquisa",
    "procure",
    "feche",
    "fecha",
    "minimize",
    "minimiza",
    "maximize",
    "maximiza",
    "role",
    "rola",
    "escreva",
    "escreve",
    "digite",
    "digita",
    "copie",
    "copia",
    "cole",
    "cola",
    "recorte",
    "recorta",
    "mostre",
    "mostra",
    "traga",
    "traz",
    "mova",
    "move",
    "arraste",
    "arrasta",
    "coloque",
    "coloca",
    "va",
    "vai",
    "entre",
    "acesse",
    "tire",
    "tira",
    "aperte",
    "aperta",
    "salve",
    "salva",
    "envie",
    "envia",
    "mande",
    "manda",
    "leia",
    "resuma",
    "crie",
    "cria",
    "aumente",
    "aumenta",
    "abaixe",
    "abaixa",
    "selecione",
    "seleciona",
    "volte",
    "volta",
    "desfaca",
    "espere",
    "espera",
    "apague",
    "apaga",
    "responda",
    "marque",
    "baixe",
    "pause",
    "pausa",
];

/// The orders of one sentence, in the order they were said. A text that is dictated is
/// never cut.
pub fn parts(text: &str) -> Vec<String> {
    let whole = || vec![text.trim().to_string()];
    let clean = normalize(text);
    let words: Vec<&str> = text.split_whitespace().collect();
    let plain: Vec<String> = words.iter().map(|word| normalize(word)).collect();
    let dictated = ["escreva", "escreve", "digite", "digita", "responda", "dizendo", "mensagem", "mande", "manda", "se", "quando", "nao", "cada"];
    if clean.is_empty() || plain.iter().any(|word| dictated.contains(&word.as_str())) || text.contains(['"', '“']) {
        return whole();
    }
    let mut out: Vec<Vec<&str>> = vec![Vec::new()];
    let mut index = 0;
    while index < words.len() {
        let link = |word: &str| matches!(word, "e" | "depois" | "entao" | "ai" | "tambem" | "agora" | "em" | "seguida");
        let mut next = index;
        while next < words.len() && link(&plain[next]) {
            next += 1;
        }
        let comma = index > 0 && words[index - 1].ends_with([',', '.', ';']);
        if index > 0 && (next > index || comma) && next < words.len() && STARTS.contains(&plain[next].as_str()) && out.last().is_some_and(|part| !part.is_empty()) {
            out.push(Vec::new());
            index = next;
        }
        if let Some(part) = out.last_mut() {
            part.push(words[index]);
        }
        index += 1;
    }
    out.into_iter().map(|part| part.join(" ").trim_end_matches([',', '.', ';']).to_string()).collect()
}

/// What may begin while the rest of the sentence is still being said: nothing here sends,
/// erases or closes.
pub fn ready_part(text: &str) -> Option<Request> {
    request(text).filter(|request| {
        matches!(
            request.command,
            Command::Open(_)
                | Command::OpenProfile(_)
                | Command::Site(_)
                | Command::Panel(_)
                | Command::Show(_)
                | Command::Tab(_)
                | Command::StepTab(_)
                | Command::Files(crate::files::Job::Open(_))
                | Command::Minimize(_)
                | Command::MinimizeAll
                | Command::Size(..)
                | Command::Beside(..)
                | Command::Move(..)
                | Command::Scroll { .. }
                | Command::Sound(_)
                | Command::CopyLink
                | Command::Print
        )
    })
}

/// What of a sentence already began while the person was still speaking.
#[derive(Debug, Default)]
pub struct Speech(Vec<String>);

impl Speech {
    /// The parts that can begin now: each one is whole when the next one starts.
    pub fn begin(&mut self, text: &str) -> Vec<String> {
        let parts = parts(text);
        let ready: Vec<String> = parts[..parts.len() - 1].iter().skip(self.0.len()).take_while(|part| ready_part(part).is_some()).cloned().collect();
        self.0.extend(ready.iter().cloned());
        ready
    }

    /// What is left of the sentence. `None` when nothing is.
    pub fn rest(&self, text: &str) -> Option<String> {
        if self.0.is_empty() {
            return Some(text.into());
        }
        let left = parts(text).into_iter().skip(self.0.len()).collect::<Vec<_>>().join(" e ");
        (!left.is_empty()).then_some(left)
    }
}

/// "Desça mais um pouco a página", "role até o final".
fn rolling(clean: &str) -> Option<Command> {
    let words: Vec<&str> = clean.split(' ').collect();
    let (first, rest) = words.split_first()?;
    let down = match *first {
        "desce" | "desca" | "descer" => true,
        "sobe" | "suba" | "subir" => false,
        "role" | "rola" | "rolar" => !matches!(*rest.iter().find(|word| matches!(**word, "baixo" | "cima" | "final" | "fim" | "topo" | "inicio"))?, "cima" | "topo" | "inicio"),
        _ => return None,
    };
    const FILL: [&str; 26] = [
        "a",
        "o",
        "mais",
        "um",
        "pouco",
        "pouquinho",
        "para",
        "pra",
        "baixo",
        "cima",
        "ate",
        "essa",
        "esta",
        "esse",
        "dessa",
        "da",
        "do",
        "pagina",
        "tela",
        "noticia",
        "site",
        "materia",
        "artigo",
        "aqui",
        "ai",
        "tambem",
    ];
    if rest.is_empty() || rest.len() > 9 {
        return None;
    }
    let ends = |word: &&str| matches!(*word, "final" | "fim" | "topo" | "inicio");
    if !rest.iter().all(|word| FILL.contains(word) || ends(word)) {
        return None;
    }
    if rest.iter().any(ends) {
        return Some(Command::Key(if down { "end" } else { "home" }.into()));
    }
    Some(Command::Scroll { down, amount: if rest.contains(&"pouco") || rest.contains(&"pouquinho") { 3 } else { 6 } })
}

/// "Abra a conversa com a Marina", "vá na conversa do grupo da família".
fn talks(clean: &str) -> Option<Command> {
    match clean {
        "quem me mandou mensagem" | "tem mensagem nova" | "tenho mensagem nova" | "quais mensagens nao li" | "quais mensagens eu nao li" | "mensagens nao lidas" | "quais conversas nao li" => {
            return Some(Command::Unread);
        }
        "transcreva o audio" | "transcreve o audio" | "transcreva o audio que baixei" | "transcreva o audio que baixou" | "transcreva o ultimo audio" | "o que diz o audio que baixei" => {
            return Some(Command::Transcribe);
        }
        _ => {}
    }
    let rest = ["abra ", "abre ", "abrir ", "va na ", "va para a ", "vai na ", "entre na ", "pesquise pelo ", "pesquise o ", "procure pelo ", "procure o ", "entre no ", "va no ", "vai no "]
        .iter()
        .find_map(|start| clean.strip_prefix(start))?;
    let rest = rest.strip_prefix("a ").unwrap_or(rest);
    let name = ["conversa com ", "conversa do ", "conversa da ", "conversa de ", "conversa no ", "conversa ", "o grupo ", "grupo "].iter().find_map(|start| rest.strip_prefix(start))?;
    let name = ["a ", "o ", "grupo "].iter().fold(name, |name, start| name.strip_prefix(start).unwrap_or(name));
    let words: Vec<&str> = name.split(' ').collect();
    let plain = !name.is_empty()
        && words.len() <= 5
        && !words.iter().any(|word| matches!(*word, "e" | "que" | "aqui" | "anterior" | "grupo" | "dela" | "dele" | "whatsapp" | "cole" | "envie" | "escreva" | "diga"));
    plain.then(|| Command::Chat(name.into()))
}

/// Who a chat says that receives: "Digite uma mensagem para Marina".
pub fn receiver(field: &str) -> Option<String> {
    let clean = normalize(field);
    let name = [" para ", " to "].iter().find_map(|mark| clean.split_once(mark)).map(|(_, name)| name)?;
    let name = ["o grupo ", "a ", "o ", "group "].iter().fold(name, |name, start| name.strip_prefix(start).unwrap_or(name));
    (!name.is_empty()).then(|| name.into())
}

/// Who the person said that receives.
pub fn meant_for(text: &str) -> Option<String> {
    let clean = format!("{} ", normalize(text.lines().last().unwrap_or(text)));
    let marks = ["no grupo ", "do grupo ", "para o grupo ", "conversa com a ", "conversa com o ", "conversa com ", "conversa da ", "conversa do "];
    let (at, mark) = marks.iter().filter_map(|mark| Some((clean.rfind(mark)?, *mark))).max_by_key(|(at, mark)| at + mark.len())?;
    let stop = |word: &&str| !matches!(*word, "" | "e" | "que" | "dizendo" | "o" | "a" | "um" | "uma" | "cole" | "envie" | "escreva" | "no" | "na");
    let name = clean[at + mark.len()..].split(' ').take_while(stop).take(4).collect::<Vec<_>>().join(" ");
    (name.len() > 2 && !matches!(name.as_str(), "whatsapp" | "ela" | "ele")).then_some(name)
}

/// Needs the model that thinks more from the start.
pub fn heavy(text: &str) -> bool {
    const ROOTS: [&str; 12] = ["compar", "analis", "resum", "calcul", "extrai", "extrair", "relatorio", "contrato", "melhor preco", "mais barat", "planej", "reflexao"];
    let clean = normalize(text);
    let words = clean.split(' ').count();
    words > 45 || (words > 4 && ROOTS.iter().any(|root| clean.contains(root)))
}

/// Documents, pop-ups and groups of tabs.
fn paper(clean: &str) -> Option<Command> {
    if let Some(command) = talks(clean) {
        return Some(command);
    }
    let words: Vec<&str> = clean.split(' ').collect();
    let (first, rest) = words.split_first()?;
    let has = |list: &[&str]| rest.iter().any(|word| list.contains(word));
    if words.len() > 10 || has(&["e", "depois"]) {
        return None;
    }
    match *first {
        "abra" | "abre" | "abrir" => {
            if has(&["baixou", "baixado", "baixada", "baixei", "download"]) && has(&["arquivo", "planilha", "pdf", "documento", "ultimo", "download"]) && !has(&["pasta", "botao"]) {
                return Some(Command::Document(String::new()));
            }
            let name = clean.strip_prefix(first)?.trim_start().strip_prefix("o ").unwrap_or_default().strip_prefix("arquivo ")?;
            let vague = name.split(' ').any(|word| matches!(word, "que" | "de" | "eu" | "do" | "da" | "esse" | "ai"));
            (!vague && !name.is_empty()).then(|| Command::Document(name.into()))
        }
        "feche" | "fecha" | "fechar" => {
            if has(&["abas"]) && has(&["todas", "as"]) {
                let at = rest.iter().position(|word| *word == "abas")?;
                let name = rest[at + 1..].iter().copied().filter(|word| !matches!(*word, "do" | "da" | "de" | "dos" | "das" | "que" | "estao" | "abertas")).collect::<Vec<_>>().join(" ");
                return (!name.is_empty()).then_some(Command::CloseTabs(name));
            }
            let popup = has(&["popup", "popups"]) || clean.contains("pop up");
            const FILL: [&str; 16] = ["o", "os", "esse", "esses", "este", "pop", "up", "ups", "popup", "popups", "ai", "aqui", "tambem", "todos", "outro", "da"];
            (popup && rest.iter().all(|word| FILL.contains(word) || matches!(*word, "tela" | "pagina" | "de" | "login" | "propaganda"))).then_some(Command::Popup)
        }
        _ => None,
    }
}

/// Only whole and simple requests. Everything else goes to the model.
/// The page of results, in the title of its tab.
pub const SEARCH: &str = "pesquisa google";

/// "Abra o site": which one is still to come.
fn vague(name: &str) -> bool {
    let first = name.split(' ').next().unwrap_or_default();
    matches!(first, "ele" | "ela" | "esse" | "essa" | "este" | "esta" | "isso" | "link" | "links")
        || matches!(name, "site" | "sistema" | "programa" | "aplicativo" | "pagina" | "grupo" | "conversa" | "mensagem" | "novamente" | "de novo" | "perfil" | "modulo")
}

pub fn parse(text: &str) -> Option<Command> {
    let clean = normalize(text);
    let clean = polite(&clean);
    match clean {
        "pare" | "parar" | "para" | "para tudo" | "pare tudo" | "cancela" | "cancelar" | "cancele" | "stop" => return Some(Command::Stop),
        "role para baixo" | "rolar para baixo" | "rola para baixo" | "desce" | "desca" | "descer" | "para baixo" | "desce a pagina" => return Some(Command::Scroll { down: true, amount: 5 }),
        "role para cima" | "rolar para cima" | "rola para cima" | "sobe" | "suba" | "subir" | "para cima" | "sobe a pagina" => return Some(Command::Scroll { down: false, amount: 5 }),
        "volte a pesquisa"
        | "volta a pesquisa"
        | "volte na pesquisa"
        | "volta na pesquisa"
        | "volte para a pesquisa"
        | "volta para a pesquisa"
        | "voltar para a pesquisa"
        | "volte para os resultados" => {
            return Some(Command::Tab(SEARCH.into()));
        }
        "voltar"
        | "volta"
        | "volte"
        | "pagina anterior"
        | "clique na seta de voltar"
        | "clica na seta de voltar"
        | "clique na setinha de voltar"
        | "clica na setinha de voltar"
        | "clique em voltar"
        | "clica em voltar"
        | "seta de voltar"
        | "volte clicando na seta de voltar"
        | "volte uma pagina"
        | "volta uma pagina"
        | "volte a pagina" => return Some(Command::Key("alt+esquerda".into())),
        "fim da pagina" | "ir para o fim" => return Some(Command::Key("end".into())),
        "inicio da pagina" | "ir para o inicio" | "topo da pagina" => return Some(Command::Key("home".into())),
        _ => {}
    }
    if let Some(erase) = crate::chats::parse(text) {
        return Some(Command::Erase(erase));
    }
    if let Some(command) = crate::easy::parse(clean, polite_text(text)) {
        return Some(command);
    }
    if let Some(command) = whole(clean) {
        return Some(command);
    }
    if let Some(command) = rolling(clean).or_else(|| paper(clean)) {
        return Some(command);
    }
    if let Some(reading) = reading(clean) {
        return Some(Command::Read(reading));
    }
    if let Some(command) = literal(text) {
        return (!chained(clean)).then_some(command);
    }
    let words: Vec<&str> = clean.split(' ').collect();
    let first = *words.first()?;
    if words.len() <= 14 && !text.trim().trim_end_matches(',').contains(',') {
        if let Some(command) = desk(&words, text) {
            return Some(command);
        }
    }
    if words.len() > 12 || mixed(&words, text) {
        return None;
    }
    if let Some(command) = closing(&words) {
        return Some(command);
    }
    if let Some(command) = copying(&words) {
        return Some(command);
    }
    let rest = &words[1..];
    let short = |command: Option<Command>| command.filter(|_| words.len() <= 7);
    match first {
        "abrir" | "abra" | "abre" | "abri" => {
            let name = named(rest)?;
            // "Abra o arquivo que eu preciso" speaks of something that only the model finds.
            if vague(&name) || name.starts_with("arquivo") || name.split(' ').any(|word| word == "que") {
                return None;
            }
            profile(&name).map(Command::OpenProfile).or_else(|| {
                let size = software(&name).map_or(words.len(), |name| name.split(' ').count() + 2);
                (size <= 7).then_some(Command::Open(name))
            })
        }
        "clicar" | "clique" | "clica" if matches!(rest, ["em", "minimizar", ..]) => window_name(&rest[2..]).map(Command::Minimize),
        "clicar" | "clique" | "clica" if matches!(rest, ["em", "fechar", _, ..]) => window_name(&rest[2..]).map(Command::CloseWindow),
        "feche" | "fecha" | "fechar" => short(window_name(rest).map(Command::CloseWindow)),
        "clicar" | "clique" | "clica" | "clic" | "clico" | "cliquei" | "clickei" => {
            // The place where it is says nothing more: the window is the one that is seen.
            let places = [" nesse pop up", " neste pop up", " nessa tela", " nesta tela", " nessa pagina", " nesta pagina", " nessa janela", " ai", " aqui"];
            short(named(rest).map(|name| Command::Click(places.iter().find_map(|place| name.strip_suffix(place)).unwrap_or(&name).into())))
        }
        "mostre" | "mostra" | "mostrar" | "traga" | "traz" | "trazer" => {
            let end = rest.iter().position(|word| matches!(*word, "para" | "pra" | "aqui")).unwrap_or(rest.len());
            if rest.iter().any(|word| matches!(*word, "onde" | "como")) {
                return None;
            }
            short(window_name(&rest[..end]).filter(|name| !vague(name)).map(Command::Show))
        }
        "mova" | "move" | "mover" | "passe" | "passa" | "passar" | "leve" | "leva" | "levar" | "jogue" | "joga" | "jogar" | "coloque" | "coloca" | "colocar" | "manda" | "mande" | "bota" | "ponha" => {
            to_screen(rest).map(|(name, screen)| Command::Move(name, screen))
        }
        "minimize" | "minimiza" | "minimizar" => short(window_name(rest).map(Command::Minimize)),
        "onde" if matches!(rest.first(), Some(&("esta" | "ta" | "fica"))) && rest.len() <= 5 => {
            let name = named(&rest[1..])?;
            // "onde fica o filtro" is a lesson about the screen, not a window.
            (rest[0] != "fica").then_some(Command::Where(name))
        }
        "estamos" | "nos" | "trabalhe" | "fique" if matches!(words[..], ["nos", "estamos", "trabalhando", ..] | ["estamos", "trabalhando", ..] | ["trabalhe", ..] | ["fique", ..]) => {
            let at = words.iter().position(|word| matches!(*word, "na" | "no" | "em"))?;
            let name = words[at + 1..].iter().copied().skip_while(|word| *word == "aba").collect::<Vec<_>>().join(" ");
            (!name.is_empty()).then(|| if words.get(at + 1) == Some(&"aba") { Command::Tab(name) } else { Command::Use(name) })
        }
        "use" | "usa" | "usar" => short(named(rest).map(Command::Use)),
        // "Vá em Full Super": something of the page.
        "va" | "vai" | "entre" | "entra" if rest.first() == Some(&"em") && rest.len() <= 5 => named(&rest[1..]).map(Command::Click),
        "espere" | "espera" | "esperar" | "aguarde" => match rest {
            [n, "segundo" | "segundos"] => number(n).filter(|n| *n <= 60).map(|n| Command::Wait(n as u64)),
            _ => None,
        },
        _ => None,
    }
}

/// The request with where it happens: "role devagar no perfil João Vitor".
pub fn request(text: &str) -> Option<Request> {
    let other = crate::hearing::english(text);
    let text = other.as_deref().unwrap_or(text);
    let short = light(text);
    exact(text).or_else(|| Some(short).filter(|short| *short != text.trim()).and_then(exact)).or_else(|| crate::easy::plain(short.trim_end_matches(['.', '!', '?'])).and_then(|text| exact(&text)))
}

fn exact(text: &str) -> Option<Request> {
    let mut text = text.trim().trim_end_matches(['.', '!', '?']).trim().to_string();
    let mut behind = false;
    for mark in [" em segundo plano", " sem me atrapalhar", " por tras"] {
        let lower = text.to_lowercase().replace('á', "a");
        if lower.len() == text.len() && lower.ends_with(mark) {
            text.truncate(text.len() - mark.len());
            behind = true;
        } else if mark == " por tras" && text.to_lowercase().ends_with(" por trás") {
            text.truncate(text.len() - " por trás".len());
            behind = true;
        }
    }
    let make = |command, target| Some(Request { command, target, behind });
    // The place first: "clique em Salvar no perfil X" is not a button named so.
    let lower = text.to_lowercase();
    if lower.len() == text.len() {
        for mark in [" no perfil ", " no chrome do ", " no chrome da ", " no chrome perfil ", " na janela do ", " na janela da ", " na janela "] {
            if let Some(at) = lower.rfind(mark) {
                let command = parse(&text[..at]);
                let name = normalize(&text[at + mark.len()..]);
                if let Some(command) = command.filter(|command| {
                    !name.is_empty()
                        && matches!(
                            command,
                            Command::Click(_)
                                | Command::Paste(_)
                                | Command::CopyLink
                                | Command::CloseTab(_)
                                | Command::Tab(_)
                                | Command::StepTab(_)
                                | Command::Write { .. }
                                | Command::Scroll { .. }
                                | Command::Key(_)
                                | Command::Site(_)
                                | Command::Read(Reading::Start(_) | Reading::Arrow)
                        )
                }) {
                    let profile = mark.contains("chrome") || mark.contains("perfil");
                    return make(command, Some(if profile { format!("perfil {name}") } else { name }));
                }
            }
        }
        // "cole o link no WhatsApp". A group or a person inside it is for the model.
        if let Some(at) = [" no ", " na "].iter().filter_map(|mark| lower.rfind(mark)).max() {
            let place = normalize(&text[at + 4..]);
            let inside = place.split(' ').any(|word| matches!(word, "grupo" | "conversa" | "contato" | "chat" | "campo" | "mensagem"));
            if let Some(command @ (Command::Paste(None) | Command::CopyLink)) = parse(&text[..at]).filter(|_| !inside && !place.is_empty()) {
                return make(command, Some(place));
            }
        }
        // The name alone only where nothing else could be meant.
        for mark in [" no ", " na "] {
            if let Some(at) = lower.rfind(mark) {
                if let Some(command @ (Command::Read(Reading::Start(_) | Reading::Arrow) | Command::Scroll { .. })) = parse(&text[..at]) {
                    return make(command, Some(normalize(&text[at + mark.len()..])));
                }
            }
        }
    }
    parse(&text).and_then(|command| make(command, None))
}

/// Safe to begin before the sentence is over: it can be undone and nothing that
/// may still be said would make it another request.
pub fn early(request: &Request) -> bool {
    // "Abra o Chrome" may still say which profile.
    let more = |name: &str| name.contains("chrome") || name.contains("navegador") || name.split(' ').any(|word| matches!(word, "no" | "na" | "sistema" | "modulo"));
    if matches!(&request.command, Command::Open(name) if more(name)) {
        return false;
    }
    matches!(
        request.command,
        Command::Stop
            | Command::Read(_)
            | Command::Scroll { .. }
            | Command::Move(..)
            | Command::Minimize(_)
            | Command::MinimizeAll
            | Command::Open(_)
            | Command::Show(_)
            | Command::Site(_)
            | Command::Tab(_)
            | Command::Panel(_)
            | Command::StepTab(_)
            | Command::Sound(_)
            | Command::Print
            | Command::Files(crate::files::Job::Open(_))
    )
}

/// "não, no João Vitor": another place for what is already running.
pub fn correction(text: &str) -> Option<String> {
    let clean = normalize(text);
    let clean = clean.strip_prefix("nao ").or(clean.strip_prefix("quer dizer ")).or(clean.strip_prefix("corrigindo ")).unwrap_or(&clean);
    let clean = clean.strip_prefix("e ").unwrap_or(clean);
    ["no perfil ", "na janela do ", "na janela da ", "na janela ", "no chrome do ", "no chrome da ", "no ", "na "]
        .iter()
        .find_map(|mark| clean.strip_prefix(mark).map(|name| (mark, name)))
        .filter(|(_, name)| !name.is_empty() && name.split(' ').count() <= 5)
        .map(|(mark, name)| if mark.contains("perfil") || mark.contains("chrome") { format!("perfil {name}") } else { name.into() })
}

/// In the open microphone a loose word is noise, unless it is a command.
pub fn worth(text: &str) -> bool {
    let clean = normalize(text);
    let words = clean.split(' ').filter(|word| !matches!(*word, "" | "ah" | "eh" | "hum" | "hm" | "uh" | "oh" | "ne" | "ta" | "ok" | "tipo" | "entao")).count();
    words >= 2 || request(text).is_some()
}

/// The control that has this name, or the only one that has it inside its own. With a
/// doubt, the model decides.
pub fn find(observation: &Observation, name: &str) -> Option<usize> {
    let elements = &observation.elements;
    let acts = |role: &str| matches!(role, "Button" | "Hyperlink" | "Link" | "MenuItem" | "TabItem" | "CheckBox" | "RadioButton" | "ListItem" | "TreeItem" | "SplitButton");
    let inside = |a: usize, b: usize| {
        let (a, b) = (&elements[a].bounds, &elements[b].bounds);
        a.x >= b.x && a.y >= b.y && a.x + a.width as i32 <= b.x + b.width as i32 && a.y + a.height as i32 <= b.y + b.height as i32
    };
    // A link with a button inside is only one thing for the person.
    let one = |list: Vec<usize>| {
        let first = *list.first()?;
        list.iter().all(|other| inside(*other, first) || inside(first, *other)).then_some(())?;
        list.iter().copied().find(|index| acts(&elements[*index].role)).or(Some(first))
    };
    let list = |test: &dyn Fn(&ossk_core_types::AccessibleElement) -> bool| elements.iter().enumerate().filter(|(_, e)| e.role != "Text" && test(e)).map(|(index, _)| index).collect::<Vec<_>>();
    // What is seen comes before what is further down in the page.
    let page = elements.first().filter(|e| e.role == "Document" && e.id.starts_with("web-")).map(|e| e.bounds.clone());
    let seen = |e: &ossk_core_types::AccessibleElement| page.as_ref().is_none_or(|page| e.bounds.y < page.y + page.height as i32 && e.bounds.y + e.bounds.height as i32 > page.y);
    let near = list(&|e| normalize(&e.name) == name && seen(e));
    let same = if near.is_empty() { list(&|e| normalize(&e.name) == name) } else { near };
    if !same.is_empty() || name.len() < 5 {
        return one(same);
    }
    let close = |text: &str| text.replace(' ', "");
    let wanted = close(name);
    // "Caixa de entrada 12 não lidas": the only one that begins so. And "imagem" is "Imagens".
    let begins = || list(&|e| acts(&e.role) && seen(e) && normalize(&e.name).strip_prefix(name).is_some_and(|rest| rest.starts_with(' ')));
    let stem = |text: &str| {
        let word = |word: &str| word.strip_suffix("ns").or(word.strip_suffix('m')).or(word.strip_suffix('s')).unwrap_or(word).to_string();
        text.split(' ').map(word).collect::<Vec<_>>().join(" ")
    };
    let alike = || list(&|e| acts(&e.role) && seen(e) && stem(&normalize(&e.name)) == stem(name));
    one(list(&|e| {
        let clean = normalize(&e.name);
        acts(&e.role) && (format!(" {clean} ").contains(&format!(" {name} ")) || (close(&clean).contains(&wanted) && close(&clean).len() <= wanted.len() + 6))
    }))
    .or_else(|| one(begins()))
    .or_else(|| one(alike()))
}

/// "Programa de gestão", "sistema gestão no meu PC": the name of what is installed.
pub fn software(name: &str) -> Option<String> {
    let mut rest = name.trim();
    let mut said = false;
    for start in ["programa ", "sistema ", "aplicativo ", "app ", "software "] {
        if let Some(less) = rest.strip_prefix(start) {
            (rest, said) = (less, true);
        }
    }
    for start in ["de ", "do ", "da "] {
        if let Some(less) = rest.strip_prefix(start) {
            (rest, said) = (less, true);
        }
    }
    for end in [" para a frente", " para frente", " instalado", " que esta", " no meu pc", " do meu pc", " no pc", " no meu computador", " do meu computador", " no computador"] {
        if let Some(less) = rest.strip_suffix(end) {
            (rest, said) = (less.trim_end_matches(" que esta").trim_end_matches(" instalado"), true);
        }
    }
    (said && !rest.is_empty()).then(|| rest.into())
}

/// The control that has every word that was said, even when one of them came a little
/// different. `None` when two are as good, or when the act is not one to guess.
pub fn nearest(observation: &Observation, name: &str) -> Option<usize> {
    const LOOSE: [&str; 30] = [
        "o", "a", "os", "as", "um", "uma", "de", "do", "da", "dos", "das", "no", "na", "em", "nesse", "nessa", "neste", "nesta", "esse", "essa", "este", "esta", "botao", "link", "opcao", "menu",
        "aba", "grupo", "item", "campo",
    ];
    const GRAVE: [&str; 16] = ["exclu", "apag", "remov", "delet", "envi", "pag", "compr", "confirm", "finaliz", "sair", "cancel", "transfer", "assin", "public", "encerr", "descart"];
    let said = normalize(name);
    let words: Vec<String> = said.split(' ').filter(|word| !LOOSE.contains(word)).map(crate::places::sound).collect();
    if words.is_empty() || words.iter().all(|word| word.chars().count() < 3) || words.len() > 8 {
        return None;
    }
    let page = observation.elements.first().filter(|e| e.role == "Document" && e.id.starts_with("web-")).map(|e| e.bounds.clone());
    let mut found: Vec<(usize, usize, usize, usize)> = Vec::new();
    for (index, e) in observation.elements.iter().enumerate() {
        let acts = matches!(
            e.role.as_str(),
            "Button" | "Hyperlink" | "Link" | "MenuItem" | "TabItem" | "CheckBox" | "RadioButton" | "ListItem" | "DataItem" | "TreeItem" | "SplitButton" | "Custom" | "Group"
        );
        let seen = page.as_ref().is_none_or(|page| e.bounds.y < page.y + page.height as i32 && e.bounds.y + e.bounds.height as i32 > page.y);
        if !acts || !seen || e.name.trim().is_empty() {
            continue;
        }
        let clean = normalize(&e.name);
        // What erases, sends or pays is only for who said so.
        if clean.split(' ').any(|word| GRAVE.iter().any(|root| word.starts_with(root)) && !said.split(' ').any(|other| other == word)) && clean.split(' ').count() < 8 {
            continue;
        }
        let parts: Vec<String> = clean.split(' ').map(crate::places::sound).collect();
        let place = |word: &String| parts.iter().position(|part| part == word).map(|at| (at, 0)).or_else(|| parts.iter().position(|part| crate::places::akin(word, part)).map(|at| (at, 1)));
        let Some(places) = words.iter().map(place).collect::<Option<Vec<_>>>() else { continue };
        let changed = places.iter().map(|(_, changed)| changed).sum::<usize>();
        let (first, last) = (places.iter().map(|(at, _)| *at).min().unwrap_or(0), places.iter().map(|(at, _)| *at).max().unwrap_or(0));
        // Together before spread, and a short name before a long one.
        found.push((changed, (last - first + 1).saturating_sub(words.len()).min(6), parts.len().saturating_sub(words.len()).min(12), index));
    }
    found.sort_unstable();
    let best = *found.first()?;
    let inside = |a: usize, b: usize| {
        let (a, b) = (&observation.elements[a].bounds, &observation.elements[b].bounds);
        a.x >= b.x && a.y >= b.y && a.x + a.width as i32 <= b.x + b.width as i32 && a.y + a.height as i32 <= b.y + b.height as i32
    };
    let rival = found.iter().skip(1).find(|other| !inside(other.3, best.3) && !inside(best.3, other.3));
    rival.is_none_or(|other| (other.0, other.1, other.2) > (best.0, best.1, best.2)).then_some(best.3)
}

/// "Abra", "traga", "mostre".
pub fn wants_to_see(text: &str) -> bool {
    normalize(light(text)).split(' ').any(|word| matches!(word, "abra" | "abre" | "abrir" | "abrindo" | "traga" | "traz" | "trazer" | "trazendo" | "mostre" | "mostra" | "frente"))
}

/// One act on the screen, that a short question answers.
pub fn brief(text: &str) -> bool {
    const ACTS: [&str; 46] = [
        "clique",
        "clica",
        "clicar",
        "abra",
        "abre",
        "abrir",
        "va",
        "vai",
        "entre",
        "entra",
        "feche",
        "fecha",
        "fechar",
        "role",
        "rola",
        "desca",
        "desce",
        "suba",
        "sobe",
        "selecione",
        "seleciona",
        "marque",
        "marca",
        "volte",
        "volta",
        "traga",
        "traz",
        "aperte",
        "aperta",
        "copie",
        "copia",
        "cole",
        "cola",
        "tire",
        "tira",
        "tirado",
        "tirar",
        "mude",
        "muda",
        "mostre",
        "avance",
        "expanda",
        "separar",
        "separe",
        "duplo",
        "de",
    ];
    const LONG: [&str; 24] = [
        "pesquis", "procur", "planilha", "pdf", "arquivo", "pasta", "resum", "leia", "escrev", "digit", "mensagem", "respo", "print", "regra", "sempre", "email", "descri", "imagem", "audio", "todos",
        "todas", "depois", "onde", "como",
    ];
    let clean = normalize(light(text));
    let words: Vec<&str> = clean.split(' ').collect();
    words.len() <= 11 && !text.contains('?') && !text.contains('\n') && ACTS.contains(&words[0]) && !words.iter().any(|word| *word == "e" || LONG.iter().any(|root| word.starts_with(root)))
}

/// The field that the person names: the whole name, or the only one that has it.
pub fn find_field(observation: &Observation, name: &str) -> Option<usize> {
    let wanted = crate::places::sound(name);
    let fields = || observation.elements.iter().enumerate().filter(|(_, e)| matches!(e.role.as_str(), "Edit" | "ComboBox" | "Document"));
    let only = |mut list: Vec<usize>| if list.len() == 1 { list.pop() } else { None };
    only(fields().filter(|(_, e)| crate::places::sound(&e.name) == wanted).map(|(i, _)| i).collect())
        .or_else(|| only(fields().filter(|(_, e)| e.role != "Document" && format!(" {} ", crate::places::sound(&e.name)).contains(&format!(" {wanted} "))).map(|(i, _)| i).collect()))
}

/// Where a text is pasted when no field was named: the message, or the only field.
pub fn paste_field(observation: &Observation) -> Option<usize> {
    let fields: Vec<(usize, &str)> = observation.elements.iter().enumerate().filter(|(_, e)| e.role == "Edit").map(|(index, e)| (index, e.name.as_str())).collect();
    let only = |list: Vec<usize>| if let [one] = list[..] { Some(one) } else { None };
    only(fields.iter().filter(|(_, name)| crate::guard::is_chat(name) || crate::guard::is_body(name)).map(|(index, _)| *index).collect())
        .or_else(|| only(fields.iter().filter(|(_, name)| !crate::guard::is_search(name)).map(|(index, _)| *index).collect()))
}

/// Best program for a spoken name.
pub fn choose_app<'a>(apps: &'a [(String, String)], name: &str) -> Option<&'a (String, String)> {
    let wanted = normalize(name);
    if wanted.len() < 2 {
        return None;
    }
    let mut best: Option<(u32, usize, &(String, String))> = None;
    for app in apps {
        let title = normalize(&app.0);
        let score = if title == wanted {
            4
        } else if title.starts_with(&format!("{wanted} ")) {
            3
        } else if title.ends_with(&format!(" {wanted}")) || title.contains(&format!(" {wanted} ")) {
            2
        } else if title.replace(' ', "") == wanted.replace(' ', "") {
            3
        } else {
            continue;
        };
        if title.contains("desinstalar") || title.contains("uninstall") {
            continue;
        }
        if best.is_none_or(|(s, len, _)| score > s || (score == s && title.len() < len)) {
            best = Some((score, title.len(), app));
        }
    }
    best.map(|(_, _, app)| app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_is_cut_where_another_order_begins() {
        let cut = |text: &str| parts(text);
        assert_eq!(cut("Abra o Chrome e pesquise notícias do dia"), ["Abra o Chrome", "pesquise notícias do dia"]);
        assert_eq!(cut("abra o UOL, depois role a página e tire um print"), ["abra o UOL", "role a página", "tire um print"]);
        for whole in ["pesquise gatos e cães", "escreva oi e envie", "digite abra o Chrome e feche tudo", "mande mensagem para o Renan e abra o Chrome", "abra o Chrome", "não abra e feche", ""] {
            assert_eq!(cut(whole).len(), 1, "{whole}");
        }
        for text in ["abra o Chrome", "minimize tudo", "vá para a aba do Gmail", "abra a pasta Downloads", "tira print"] {
            assert!(ready_part(text).is_some(), "{text}");
        }
        for text in ["feche a aba", "feche o Word", "clique em Enviar", "aperte enter", "cole o link", "arraste o recibo para a pasta X", "abra o ícone Hibernar da área de trabalho"] {
            assert!(ready_part(text).is_none(), "{text}");
        }
    }

    #[test]
    fn begins_while_the_person_still_speaks() {
        let mut speech = Speech::default();
        let said = [
            "Abra o",
            "Abra o UOL",
            "Abra o UOL e",
            "Abra o UOL e pesquise",
            "Abra o UOL e pesquise notícias do dia",
            "Abra o UOL e pesquise notícias do dia, depois feche",
            "Abra o UOL e pesquise notícias do dia, depois feche a aba",
        ];
        let began: Vec<Vec<String>> = said.iter().map(|text| speech.begin(text)).collect();
        assert_eq!(began.iter().map(Vec::len).collect::<Vec<_>>(), [0, 0, 0, 1, 0, 1, 0]);
        assert_eq!((began[3][0].as_str(), began[5][0].as_str()), ("Abra o UOL", "pesquise notícias do dia"));
        assert_eq!(speech.rest(said[6]).as_deref(), Some("feche a aba"));
        assert_eq!(speech.rest(said[4]), None);
        // What sends, erases or closes waits for the end.
        let mut speech = Speech::default();
        assert!(speech.begin("feche o Word e abra o UOL").is_empty());
        assert_eq!(speech.rest("feche o Word e abra o UOL").as_deref(), Some("feche o Word e abra o UOL"));
    }

    #[test]
    fn keys_prints_icons_and_sites_need_no_model() {
        for (text, keys) in [
            ("aperte control x", "ctrl+x"),
            ("Aperta Ctrl + Shift + T", "ctrl+shift+t"),
            ("pressione a tecla enter", "enter"),
            ("aperte alt f4", "alt+f4"),
            ("tecle windows d", "win+d"),
            ("control ve", "ctrl+v"),
            ("recorte isso", "ctrl+x"),
            ("aperte seta para baixo", "baixo"),
            ("aperte a tecla print screen", "printscreen"),
            ("reabra a aba", "ctrl+shift+t"),
        ] {
            assert_eq!(parse(text), Some(Command::Key(keys.into())), "{text}");
        }
        assert_eq!(parse("use o Chrome"), Some(Command::Use("chrome".into())));
        assert_eq!(parse("aperte o botão Salvar"), Some(Command::Click("salvar".into())));
        for text in ["Tira print dessa tela", "tire um print", "print da tela"] {
            assert_eq!(parse(text), Some(Command::Print), "{text}");
        }
        for text in ["na área de trabalho, clique em hibernar", "Clique em hibernar na tela de trabalho", "abra o ícone hibernar da área de trabalho"] {
            assert_eq!(parse(text), Some(Command::Item("hibernar".into())), "{text}");
        }
        assert_eq!(parse("abra a pasta Notas da área de trabalho").map(|c| matches!(c, Command::Item(_))), Some(false));
        assert_eq!(parse("Abra o site do Gov"), Some(Command::Site("https://www.gov.br/".into())));
        assert_eq!(parse("abra o site do UOL"), Some(Command::Site("https://www.uol.com.br/".into())));
        assert_eq!(parse("Quais abas estão abertas"), Some(Command::Tabs));
        assert_eq!(parse("Fecha essa página também"), Some(Command::CloseTab(String::new())));
        assert_eq!((parse("Pode enviar"), parse("limpe a tela")), (Some(Command::Send), Some(Command::Wipe)));
        assert_eq!(snapping("Toda vez que eu estalar os dedos, você pode enviar"), Some(true));
        assert_eq!((snapping("pare de enviar quando eu estalar"), snapping("envie a mensagem")), (Some(false), None));
        assert_eq!(title("Abra o Excel e simule uma viagem para a Tailândia, com hotel."), "Abra o Excel e simule uma…");
        assert!(every("Os dois") && every("ambos") && !every("vértice"));
        assert!(about_document("resuma esse PDF") && about_document("o que diz esse contrato") && !about_document("abra o PDF"));
    }

    #[test]
    fn the_words_that_only_open_a_sentence_do_not_need_the_model() {
        let is = |text: &str, command: Command| assert_eq!(request(text).map(|r| r.command), Some(command), "{text}");
        is("É... role para baixo", Command::Scroll { down: true, amount: 5 });
        is("Pode rolar mais pra baixo", Command::Scroll { down: true, amount: 6 });
        is("É... desça essa notícia", Command::Scroll { down: true, amount: 6 });
        is("Pronto, desça até o final", Command::Key("end".into()));
        is("Recarrega essa página", Command::Key("f5".into()));
        is("Pode fechar essa aba", Command::CloseTab(String::new()));
        is("Feche esse pop-up", Command::Popup);
        is("Feche o pop-up aí", Command::Popup);
        is("Feche todas as abas do Mercado Livre", Command::CloseTabs("mercado livre".into()));
        is("Abra o arquivo que baixou", Command::Document(String::new()));
        is("Abra o arquivo Imoveis 2921807", Command::Document("imoveis 2921807".into()));
        is("Vá em Full Super", Command::Click("full super".into()));
        is("Nós estamos trabalhando na aba Memória Globo", Command::Tab("memoria globo".into()));
        for text in ["Pode ser", "Desça essa notícia para a parte textual", "Abra o arquivo que eu preciso", "Feche essa e a próxima", "Pode descobrir o preço"] {
            assert_eq!(request(text), None, "{text}");
        }
    }

    #[test]
    fn conversations_by_name() {
        let is = |text: &str, command: Command| assert_eq!(request(text).map(|r| r.command), Some(command), "{text}");
        is("Abra a conversa com a Marina", Command::Chat("marina".into()));
        is("Pesquise pelo grupo Vitrine", Command::Chat("vitrine".into()));
        is("Abra o grupo Vitrine", Command::Chat("vitrine".into()));
        is("Feche a aba do UOL aberta no colo", Command::CloseTab("uol".into()));
        is("Abra a nova aba", parse("nova aba").unwrap());
        is("Apague as últimas 3 mensagens", Command::Erase(crate::chats::Erase { which: crate::chats::Which::Last(3), only_me: false }));
        is("É... abra a conversa do grupo Vitrine Azul", Command::Chat("vitrine azul".into()));
        is("Tem mensagem nova?", Command::Unread);
        assert_eq!(request("abra a conversa com a Marina e cole o link"), None);
        let who = ["Digite uma mensagem para Marina Alves", "Type a message to group Família", "Digite uma mensagem"].map(receiver);
        assert_eq!(who, [Some("marina alves".into()), Some("familia".into()), None]);
        let who = ["cole na conversa do grupo Rascunho o versículo", "mande oi", "escreva no grupo Rascunho e envie"].map(meant_for);
        assert_eq!(who, [Some("rascunho".into()), None, Some("rascunho".into())]);
        assert!(heavy("compare o preço desse perfume em três lojas") && !heavy("clique em salvar"));
    }

    #[test]
    fn half_a_sentence_waits_for_the_other_half() {
        for text in ["Entre no site da", "Abra o WhatsApp no", "reflexão sobre", "Abra a conversa no grupo", "e pesquise pela"] {
            assert!(unfinished(text), "{text}");
        }
        assert!(bare("Copie") && bare("Eu preciso") && !bare("Copie o link"));
        assert!(moving("descer") && moving("Role") && !moving("abra o Chrome"));
        assert_eq!([waits("Copie"), waits("Abra o WhatsApp no"), waits("Copie o link do site"), waits("Role para baixo..."), waits("abra o Chrome")], [Some(1_300), Some(2_600), None, None, None]);
        assert_eq!(join("Copie", "o link dessa notícia e cole no grupo"), "Copie o link dessa notícia e cole no grupo");
        assert_eq!(join("Abra a conversa no", "Abra a conversa no grupo Vitrine"), "Abra a conversa no grupo Vitrine");
        assert_eq!(join("Gere uma pequena reflexão sobre", "o versículo."), "Gere uma pequena reflexão sobre o versículo.");
        assert_eq!(join("Eu preciso que você...", "abra o Chrome"), "abra o Chrome");
        assert!(!request("Abra o WhatsApp no sistema").is_some_and(|r| early(&r)));
    }

    #[test]
    fn a_rule_is_kept_and_forgotten() {
        let keep = |text: &str| Some(Rule::Keep(text.into()));
        assert_eq!(
            rule("É... crie essa regra. Toda vez que você abrir um site e tiver pop-up, pode fechar os pop-ups"),
            keep("Toda vez que você abrir um site e tiver pop-up, pode fechar os pop-ups")
        );
        assert_eq!(rule("Quando eu falar próximo é próximo slide."), keep("Quando eu falar próximo é próximo slide"));
        assert_eq!(rule("Quais são as regras?"), Some(Rule::List));
        assert_eq!(rule("Esqueça a regra dos pop-ups"), Some(Rule::Forget("pop ups".into())));
        assert_eq!(rule("Apague todas as regras"), Some(Rule::Forget(String::new())));
        assert_eq!((rule("crie essa regra"), rule("sempre que der"), rule("abra o Chrome")), (None, None, None));
        assert!(no_popups("Use o Chrome; Toda vez que abrir um site, pode fechar os pop-ups") && !no_popups("Não feche os pop-ups") && !no_popups(""));
    }

    #[test]
    fn a_step_is_told_as_people_speak_and_a_long_number_is_not_kept() {
        assert_eq!(told("feito: Clicar em \"Digite seu CPF\" em gov.br - Acesse sua conta - Google Chrome (chrome.exe)"), "Cliquei em \"Digite seu CPF\"");
        assert_eq!(told("feito: Rolar para baixo em VivaBem - Google Chrome (chrome.exe)"), "Rolei para baixo");
        assert_eq!(told("feito: Abrir o site https://www.uol.com.br/"), "Abri o site https://www.uol.com.br/");
        assert_eq!(masked("Digite zero um dois três quatro cinco seis sete oito nove zero"), "Digite [número ocultado]");
        assert_eq!(masked("digite 111.222.333-44 no campo"), "digite [número ocultado] no campo");
        assert_eq!(masked("abra o de 147 e o dois"), "abra o de 147 e o dois");
    }

    #[test]
    fn finds_a_control_by_a_part_of_its_name_only_without_a_doubt() {
        // Name, and place. The page begins at 100.
        let screen = |list: &[(&str, &str, i32)]| Observation {
            id: "1".into(),
            window: ossk_core_types::WindowRef { id: "w".into(), title: "UOL".into(), process: "chrome.exe".into() },
            elements: list
                .iter()
                .map(|(role, name, x)| ossk_core_types::AccessibleElement {
                    id: name.to_string(),
                    role: (*role).into(),
                    name: (*name).into(),
                    bounds: match *role {
                        "Document" => ossk_core_types::Rect { x: 0, y: 100, width: 900, height: 500 },
                        _ => ossk_core_types::Rect { x: *x, y: if *x < 0 { 5 } else { 150 }, width: 50, height: 20 },
                    },
                })
                .collect(),
            capabilities: vec![],
        };
        let page = screen(&[
            ("Button", "Fechar", 0),
            ("Document", "UOL", 0),
            ("Hyperlink", "SiteVIVABEM", 100),
            ("Hyperlink", "Rede Bahia", 200),
            ("Hyperlink", "Ir para Memória Globo", 300),
            ("Hyperlink", "Continuar", 400),
            ("Button", "Continuar", 400),
            ("Button", "Agora não", 500),
            ("Button", "×", 600),
            ("Button", "Fechar", -100),
        ]);
        assert_eq!([find(&page, "viva bem"), find(&page, "memoria globo"), find(&page, "continuar"), find(&page, "rede")], [Some(2), Some(4), Some(5), None]);
        assert_eq!(closers(&page), [8, 7]);
        let two = screen(&[("Button", "Excluir", 0), ("Button", "Excluir", 100)]);
        assert_eq!(find(&two, "excluir"), None);
    }

    #[test]
    fn simple_requests_are_local_and_the_rest_is_not() {
        assert_eq!(parse("Abrir o Bloco de Notas."), Some(Command::Open("bloco de notas".into())));
        assert_eq!(parse("Clique em Salvar"), Some(Command::Click("salvar".into())));
        assert_eq!(parse("Pare!"), Some(Command::Stop));
        assert_eq!(parse("Role para baixo, por favor."), Some(Command::Scroll { down: true, amount: 5 }));
        assert_eq!(parse("volta"), Some(Command::Key("alt+esquerda".into())));
        for text in [
            "",
            "abrir",
            "abra o chrome e pesquise gatos",
            "não clique em enviar",
            "escreva um e-mail para a Ana",
            "onde fica o filtro da planilha",
            "mostre como faço isso",
            "pesquise gatos e clique no primeiro",
            "mova isso",
            "mande a mensagem",
            "abra o Word, depois salve",
            "clique",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn finds_profiles_screens_and_places_in_the_words() {
        let command = |text: &str| request(text).map(|r| r.command);
        for text in ["Abra o perfil João Vitor", "abrir o Chrome do João Vitor", "abre o chrome no perfil João Vitor", "abra o perfil João Vitor do Chrome."] {
            assert_eq!(command(text), Some(Command::OpenProfile("joao vitor".into())), "{text}");
        }
        assert_eq!(command("Mostre o João Vitor"), Some(Command::Show("joao vitor".into())));
        assert_eq!(command("traga o chrome para mim"), Some(Command::Show("chrome".into())));
        for (text, name, screen) in [
            ("Mova o Chrome perfil João Vitor para a tela 2", "chrome perfil joao vitor", Screen::Number(2)),
            ("passa o WhatsApp pra outra tela", "whatsapp", Screen::Other),
            ("joga o Word para o monitor da esquerda", "word", Screen::Left),
            ("coloque a janela do Excel na segunda tela", "excel", Screen::Number(2)),
            ("leve o Chrome para a tela principal", "chrome", Screen::Main),
            ("move o bloco de notas pra tela dois", "bloco de notas", Screen::Number(2)),
        ] {
            assert_eq!(command(text), Some(Command::Move(name.into(), screen)), "{text}");
        }
        assert_eq!(command("onde está o WhatsApp?"), Some(Command::Where("whatsapp".into())));
        assert_eq!(command("espere 3 segundos"), Some(Command::Wait(3)));
        let r = request("Role devagar no João Vitor em segundo plano").unwrap();
        assert_eq!((r.command, r.target.as_deref(), r.behind), (Command::Read(Reading::Start(Some(Pace::Slow))), Some("joao vitor"), true));
        let r = request("clique em Salvar no perfil João Vitor").unwrap();
        assert_eq!((r.command, r.target.as_deref()), (Command::Click("salvar".into()), Some("perfil joao vitor")));
        assert_eq!(request("clique em Salvar no Word").unwrap().target, None);
    }

    #[test]
    fn keeps_the_letters_of_what_is_written_and_searched() {
        assert_eq!(parse("Escreva Olá, João! Tudo bem? no campo Mensagem"), Some(Command::Write { text: "Olá, João! Tudo bem?".into(), field: "Mensagem".into() }));
        assert_eq!(parse("escreva oi no campo Nome e clique em Salvar"), None);
        assert_eq!(parse("pesquise bolo de fubá e café"), Some(Command::Site("https://www.google.com/search?q=bolo+de+fub%C3%A1+e+caf%C3%A9".into())));
        assert_eq!(parse("Pesquise no Google por preço do dólar"), Some(Command::Site("https://www.google.com/search?q=pre%C3%A7o+do+d%C3%B3lar".into())));
        assert_eq!(parse("abra o site uol.com.br"), Some(Command::Site("https://uol.com.br".into())));
        assert_eq!(parse("abrir https://example.com"), Some(Command::Site("https://example.com".into())));
    }

    #[test]
    fn copies_pastes_and_waits_for_the_rest() {
        let parts = |text: &str| request(text).map(|r| (r.command, r.target));
        for text in ["Copie o link da notícia", "copia o link dessa página", "copie o endereço do site"] {
            assert_eq!(parts(text), Some((Command::CopyLink, None)), "{text}");
        }
        assert_eq!(parts("copie o link no perfil Trabalho"), Some((Command::CopyLink, Some("perfil trabalho".into()))));
        for text in ["cole o link", "Cole aqui.", "cola o que eu copiei", "cole"] {
            assert_eq!(parts(text), Some((Command::Paste(None), None)), "{text}");
        }
        assert_eq!(parts("cole o link no WhatsApp"), Some((Command::Paste(None), Some("whatsapp".into()))));
        assert_eq!(parts("cole o link no campo Mensagem"), Some((Command::Paste(Some("mensagem".into())), None)));
        for text in ["Cole no grupo Rascunho o link", "cole o link no grupo Rascunho", "copie o link e cole no WhatsApp", "copie o primeiro parágrafo"] {
            assert_eq!(parts(text), None, "{text}");
        }
        for text in ["O link que você acabou de", "Você copiou a notícia, que estava aberta no", "WhatsApp, do lado do Visual...", "abre o"] {
            assert!(unfinished(text), "{text}");
        }
        for text in ["cole o link", "Para tudo.", "Abra o programa Gestão"] {
            assert!(!unfinished(text), "{text}");
        }
    }

    #[test]
    fn a_search_inside_a_program_is_not_for_the_web() {
        for text in ["Pesquise por Rascunho no módulo WhatsApp do sistema gestão", "pesquise pela conversa Renan", "Pesquise pelo grupo Rascunho no WhatsApp"] {
            assert_eq!(request(text), None, "{text}");
        }
        assert!(matches!(parse("pesquise bolo de fubá"), Some(Command::Site(_))) && matches!(parse("pesquise no google por pneu na bahia"), Some(Command::Site(_))));
        for text in ["No módulo WhatsApp", "Abra o programa gestão no módulo", "Abra o programa"] {
            assert!(unfinished(text), "{text}");
        }
        assert!(!unfinished("No módulo WhatsApp, pesquise a conversa do Renan") && !unfinished("Abra o sistema gestão"));
        assert!(for_another("Alexa, ligar o ar-condicionado") && !for_another("abra a Alexa"));
        assert!(gave_up("Não consigo ver onde está o mouse.") && gave_up("Selecione Premium e me avise.") && !gave_up("Pronto, abri."));
        assert!(visual("clica na casinha que aparece aí") && !visual("abra o módulo Caixa"));
    }

    #[test]
    fn folders_files_tabs_windows_and_sound_need_no_model() {
        use crate::files::Job;
        let files = |text: &str| match parse(text) {
            Some(Command::Files(job)) => job,
            other => panic!("{text}: {other:?}"),
        };
        let moves = |what: &str, to: &str| Job::Move { what: what.into(), to: to.into() };
        assert_eq!(files("Abra a pasta Arquivo Único"), Job::Open("arquivo unico".into()));
        assert_eq!(files("entre na pasta de Notas Fiscais"), Job::Open("notas fiscais".into()));
        assert_eq!(files("Arraste o recibo para a pasta Documentos"), moves("o recibo", "documentos"));
        assert_eq!(files("mova os instaladores para a pasta Instaladores"), moves("os instaladores", "instaladores"));
        assert_eq!(files("jogue as imagens na pasta Mídia"), moves("as imagens", "midia"));
        assert_eq!(files("mova os PDFs para Documentos"), moves("os pdfs", "documentos"));
        assert_eq!(files("Crie uma pasta chamada Notas de Março"), Job::Create("Notas de Março".into()));
        assert_eq!(files("desfaça"), Job::Undo);
        for (text, command) in [
            ("Vá para a aba do Gmail", Command::Tab("gmail".into())),
            ("clique na aba do Bradesco", Command::Tab("bradesco".into())),
            ("próxima aba", Command::StepTab(true)),
            ("minimize tudo", Command::MinimizeAll),
            ("minimize essa tela", Command::Minimize(String::new())),
            ("maximize o Chrome", Command::Size("chrome".into(), Size::Full)),
            ("maximize essa janela", Command::Size(String::new(), Size::Full)),
            ("coloque o Chrome na esquerda", Command::Size("chrome".into(), Size::Left)),
            ("coloque o Chrome e o WhatsApp lado a lado", Command::Beside("chrome".into(), "whatsapp".into())),
            ("coloque o Foxit na frente", Command::Show("foxit".into())),
            ("mova o Chrome para a tela 2", Command::Move("chrome".into(), Screen::Number(2))),
            ("feche a pasta Downloads", Command::CloseWindow("downloads".into())),
            ("aumente o volume", Command::Sound(Sound::Up)),
        ] {
            assert_eq!(parse(text), Some(command), "{text}");
        }
        assert!(matches!(parse("abra uma nova aba"), Some(Command::Site(_))));
        for text in ["Pegue a imagem que você baixou e jogue na conversa Rascunho", "mande a mensagem para a pasta do Renan", "clique na primeira aba", "organize a pasta de fotos por ano"] {
            assert!(!matches!(parse(text), Some(Command::Files(_) | Command::Tab(_))), "{text}");
        }
    }

    #[test]
    fn only_whole_phrases_answer_a_card() {
        assert_eq!((permits("Permitir sempre."), permits("Permitir"), permits("autorizo")), (Some(true), Some(false), Some(false)));
        for text in ["sim", "ok", "pode", "sempre", "não permitir", "ele vai permitir sempre que eu quiser"] {
            assert_eq!(permits(text), None, "{text}");
        }
        assert!(revokes("Pare de permitir tudo.") && !revokes("permitir tudo"));
    }

    #[test]
    fn closes_and_minimizes_a_window() {
        assert_eq!(parse("feche essa tela"), Some(Command::CloseWindow(String::new())));
        assert_eq!(parse("Clique em minimizar a tela do Foxit"), Some(Command::Minimize("foxit".into())));
        assert_eq!(parse("Feche o Explorador de Arquivos"), Some(Command::CloseWindow("explorador de arquivos".into())));
        assert_eq!(parse("minimize a janela do Chrome"), Some(Command::Minimize("chrome".into())));
        for text in [
            "Feche a pesquisa",
            "Feche a conversa com Domenico",
            "Feche esse perfil que você abriu",
            "fechar esse post do Francesco",
            "Feche a aba de pesquisa",
            "Feche a aba que você abriu",
            "Traga a tela para cima",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
        assert!(unfinished("Abra a pasta") && unfinished("Abra o perfil") && hasty("Feche essa aba") && !hasty("feche a aba do UOL"));
        assert_eq!((ordinal("A tela um"), ordinal("Um"), ordinal("a segunda janela")), (Some(1), Some(1), Some(2)));
    }

    #[test]
    fn closes_a_tab_and_waits_for_the_message() {
        let parts = |text: &str| request(text).map(|r| (r.command, r.target));
        for (text, name) in [
            ("Feche essa aba", ""),
            ("Feche essa aba do Google Agenda", "google agenda"),
            ("Feche a aba do Google Agenda no Google Chrome", "google agenda"),
            ("feche a aba Sky que está aberta também", "sky"),
        ] {
            assert_eq!(parts(text), Some((Command::CloseTab(name.into()), None)), "{text}");
        }
        assert_eq!(parts("Feche essa aba da agenda no perfil Vértice"), Some((Command::CloseTab("agenda".into()), Some("perfil vertice".into()))));
        assert!(!matches!(parts("feche o Chrome"), Some((Command::CloseTab(_), _))));
        for text in [
            "Digite a mensagem",
            "Digite a mensagem para o Renan",
            "Digita a mensagem para a Beatriz",
            "Digite a mensagem para ela.",
            "Responda esse áudio dele",
            "Dê play nesse",
            "Veja o que que você",
        ] {
            assert!(unfinished(text), "{text}");
        }
        for text in ["Digite a mensagem para ele OK já vou", "Abra a conversa com o Renan", "Pode enviar a mensagem para ela", "Responda o Renan dizendo já vou"] {
            assert!(!unfinished(text), "{text}");
        }
    }

    #[test]
    fn reading_and_corrections() {
        for (text, wanted) in [
            ("Role devagar", Reading::Start(Some(Pace::Slow))),
            ("mais lento", Reading::Slower),
            ("Pausa.", Reading::Pause),
            ("continue", Reading::Resume),
            ("acompanhe a leitura", Reading::Arrow),
            ("volte uma linha", Reading::LineBefore),
        ] {
            assert_eq!(parse(text), Some(Command::Read(wanted)), "{text}");
        }
        assert_eq!(correction("Não, no João Vitor"), Some("joao vitor".into()));
        assert_eq!(correction("no perfil Trabalho"), Some("perfil trabalho".into()));
        assert_eq!(correction("não clique aí"), None);
        assert_eq!((ordinal("o segundo"), ordinal("2"), ordinal("a primeira"), ordinal("Trabalho")), (Some(2), Some(2), Some(1), None));
        assert!(early(&request("mova o chrome para a tela 2").unwrap()) && !early(&request("abra o chrome").unwrap()));
    }

    #[test]
    fn chooses_the_closest_program() {
        let apps: Vec<(String, String)> =
            ["Google Chrome", "Desinstalar Google Chrome", "Bloco de Notas", "Notepad++", "Word", "WordPad", "Microsoft Word Viewer"].iter().map(|n| (n.to_string(), n.to_lowercase())).collect();
        let pick = |name| choose_app(&apps, name).map(|a| a.0.as_str());
        assert_eq!(pick("chrome"), Some("Google Chrome"));
        assert_eq!(pick("bloco de notas"), Some("Bloco de Notas"));
        assert_eq!(pick("word"), Some("Word"));
        assert_eq!(pick("photoshop"), None);
        assert_eq!(pick("o"), None);
    }

    #[test]
    fn a_name_that_came_a_little_different_finds_its_control() {
        let screen = |names: &[&str]| Observation {
            id: "o".into(),
            window: ossk_core_types::WindowRef { id: "w".into(), title: "Sistema".into(), process: "sistema.exe".into() },
            elements: names
                .iter()
                .enumerate()
                .map(|(i, name)| ossk_core_types::AccessibleElement {
                    id: i.to_string(),
                    role: "Button".into(),
                    name: (*name).into(),
                    bounds: ossk_core_types::Rect { x: 0, y: i as i32 * 30, width: 90, height: 20 },
                })
                .collect(),
            capabilities: vec![],
        };
        let o = screen(&[
            "Base / Particulares",
            "Caminhão agregado",
            "A receber 12",
            "Tirar da conferência",
            "Excluir cadastro",
            "3 mensagens não lidas Promoções de livros 22:01 Oferta",
            "Nota 1",
            "Nota 2",
            "Enviar relatório",
            "Promoções",
        ]);
        let at = |name: &str| nearest(&o, name).map(|index| o.elements[index].name.as_str());
        assert_eq!(at("particulares"), Some("Base / Particulares"));
        assert_eq!(at("caminho agregado"), Some("Caminhão agregado"));
        assert_eq!(at("receber"), Some("A receber 12"));
        assert_eq!(at("nesse grupo promocoes de livros"), Some("3 mensagens não lidas Promoções de livros 22:01 Oferta"));
        for none in ["nota", "cadastro", "relatorio", "configuracoes", "o", ""] {
            assert_eq!(at(none), None, "{none}");
        }
        assert_eq!(at("excluir cadastro"), Some("Excluir cadastro"));
    }

    #[test]
    fn the_name_of_a_program_and_a_small_request() {
        for (said, name) in [("sistema de gestao", "gestao"), ("de gestao", "gestao"), ("sistema gestao no meu pc", "gestao"), ("programa de vendas para frente", "vendas")] {
            assert_eq!(software(said).as_deref(), Some(name));
        }
        assert_eq!(software("bloco de notas"), None);
        assert!(brief("Clique no protocolo final 4154") && brief("Vai em Repasses.") && brief("Pode clicar."));
        for large in ["Procure um notebook mais barato", "Escreva uma resposta para a Ana", "Abra o site e clique em entrar", "Clique em todos", "O que está aberto?", "Abra a planilha de vendas"] {
            assert!(!brief(large), "{large}");
        }
    }
}
