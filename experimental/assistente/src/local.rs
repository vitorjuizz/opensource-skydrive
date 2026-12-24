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
    Key(&'static str),
    Site(String),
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

fn encoded(text: &str) -> String {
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
        let elsewhere = [" no ", " na ", " conversa ", " grupo ", " contato ", " modulo ", " mensagem ", " aqui ", " nesse ", " nessa ", " neste ", " nesta "].iter().any(|word| clean.contains(word));
        if elsewhere && !named {
            return None;
        }
        let rest = rest.strip_suffix(" no Google").or(rest.strip_suffix(" no google")).unwrap_or(rest);
        return (rest.len() <= 200).then(|| Command::Site(format!("https://www.google.com/search?q={}", encoded(&quoted(rest)))));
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
        "nova aba" | "abra uma aba" | "abra uma nova aba" | "abre uma nova aba" | "abre uma aba" | "abra uma aba nova" | "abrir nova aba" => {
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

/// Only whole and simple requests. Everything else goes to the model.
pub fn parse(text: &str) -> Option<Command> {
    let clean = normalize(text);
    let clean = polite(&clean);
    match clean {
        "pare" | "parar" | "para" | "para tudo" | "pare tudo" | "cancela" | "cancelar" | "cancele" | "stop" => return Some(Command::Stop),
        "role para baixo" | "rolar para baixo" | "rola para baixo" | "desce" | "desca" | "descer" | "para baixo" | "desce a pagina" => return Some(Command::Scroll { down: true, amount: 5 }),
        "role para cima" | "rolar para cima" | "rola para cima" | "sobe" | "suba" | "subir" | "para cima" | "sobe a pagina" => return Some(Command::Scroll { down: false, amount: 5 }),
        "voltar" | "volta" | "volte" | "pagina anterior" => return Some(Command::Key("alt+esquerda")),
        "fim da pagina" | "ir para o fim" => return Some(Command::Key("end")),
        "inicio da pagina" | "ir para o inicio" | "topo da pagina" => return Some(Command::Key("home")),
        _ => {}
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
            profile(&name).map(Command::OpenProfile).or_else(|| short(Some(Command::Open(name))))
        }
        "clicar" | "clique" | "clica" if matches!(rest, ["em", "minimizar", ..]) => window_name(&rest[2..]).map(Command::Minimize),
        "clicar" | "clique" | "clica" if matches!(rest, ["em", "fechar", _, ..]) => window_name(&rest[2..]).map(Command::CloseWindow),
        "feche" | "fecha" | "fechar" => short(window_name(rest).map(Command::CloseWindow)),
        "clicar" | "clique" | "clica" | "clic" | "clico" | "cliquei" | "clickei" => short(named(rest).map(Command::Click)),
        "mostre" | "mostra" | "mostrar" | "traga" | "traz" | "trazer" => {
            let end = rest.iter().position(|word| matches!(*word, "para" | "pra" | "aqui")).unwrap_or(rest.len());
            if rest.iter().any(|word| matches!(*word, "onde" | "como")) {
                return None;
            }
            short(window_name(&rest[..end]).map(Command::Show))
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
        "use" | "usa" | "usar" => short(named(rest).map(Command::Use)),
        "espere" | "espera" | "esperar" | "aguarde" => match rest {
            [n, "segundo" | "segundos"] => number(n).filter(|n| *n <= 60).map(|n| Command::Wait(n as u64)),
            _ => None,
        },
        _ => None,
    }
}

/// The request with where it happens: "role devagar no perfil João Vitor".
pub fn request(text: &str) -> Option<Request> {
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
    matches!(request.command, Command::Stop | Command::Read(_) | Command::Scroll { .. } | Command::Move(..) | Command::Minimize(_))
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

/// The only control with exactly this name. Two or none: let the model decide.
pub fn find(observation: &Observation, name: &str) -> Option<usize> {
    let mut found = observation.elements.iter().enumerate().filter(|(_, e)| e.role != "Text" && normalize(&e.name) == name);
    let first = found.next()?.0;
    found.next().is_none().then_some(first)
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
    fn simple_requests_are_local_and_the_rest_is_not() {
        assert_eq!(parse("Abrir o Bloco de Notas."), Some(Command::Open("bloco de notas".into())));
        assert_eq!(parse("Clique em Salvar"), Some(Command::Click("salvar".into())));
        assert_eq!(parse("Pare!"), Some(Command::Stop));
        assert_eq!(parse("Role para baixo, por favor."), Some(Command::Scroll { down: true, amount: 5 }));
        assert_eq!(parse("volta"), Some(Command::Key("alt+esquerda")));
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
        for text in ["Pegue a imagem que você baixou e jogue na conversa Rascunho", "mande a mensagem para a pasta do Renan", "clique na primeira aba", "organize a pasta Downloads"] {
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
            "Digita a mensagem para a Thalita",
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
}
