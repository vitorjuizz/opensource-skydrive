//! More that needs no model: searches inside known sites, sums, dates, panels of Windows,
//! the first result of a list, notices of cookies, and the many ways to say a command.
use crate::local::{self, Command, encoded, famous};
use ossk_core_types::Observation;
use ossk_policy::dictionary::normalize;

/// What is answered with the clock of this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Hour,
    Date,
    /// Day and month.
    Until(u32, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Today {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

/// What a list of a site has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    Video,
    Product,
    /// Of a search.
    Result,
    /// Whatever the site has.
    Any,
}

pub const ABILITIES: &str = "Sem IA eu faço: \
abrir programas, sites, pastas e perfis; pesquisar no Google, YouTube, Mercado Livre, Amazon, Shopee, OLX, Maps, Drive, Gmail e Wikipédia; \
clicar, escrever, colar, rolar, trocar e fechar abas; abrir o primeiro resultado ou vídeo; aceitar ou recusar cookies; fechar pop-ups; \
mover, minimizar e pôr janelas lado a lado; mover e organizar arquivos; som, print, contas, data e hora; configurações do Windows; \
abrir conversa do WhatsApp; rotinas, horários e lembretes. Os exemplos estão no painel, em Comandos.";

const MONTHS: [&str; 12] = ["janeiro", "fevereiro", "marco", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];

/// Days since a fixed one (Howard Hinnant's algorithm).
fn days(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((i64::from(month) + 9) % 12) + 2) / 5 + i64::from(day) - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year
}

pub fn answer(ask: Ask, now: Today) -> String {
    const WEEK: [&str; 7] = ["quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo", "segunda-feira", "terça-feira"];
    const NAMES: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
    let week = |year, month, day| WEEK[days(year, month, day).rem_euclid(7) as usize];
    match ask {
        Ask::Hour => format!("São {:02}:{:02}.", now.hour, now.minute),
        Ask::Date => format!("Hoje é {}, {} de {} de {}.", week(now.year, now.month, now.day), now.day, NAMES[now.month as usize - 1], now.year),
        Ask::Until(day, month) => {
            let today = days(now.year, now.month, now.day);
            let year = if days(now.year, month, day) < today { now.year + 1 } else { now.year };
            match days(year, month, day) - today {
                0 => "É hoje.".into(),
                1 => format!("Falta 1 dia: {} é amanhã.", week(year, month, day)),
                many => format!("Faltam {many} dias. Cai em {}, {day} de {} de {year}.", week(year, month, day), NAMES[month as usize - 1]),
            }
        }
    }
}

fn date(words: &[&str]) -> Option<(u32, u32)> {
    let words: Vec<&str> = words.iter().copied().skip_while(|word| matches!(*word, "o" | "a" | "dia")).collect();
    match words[..] {
        ["natal"] => Some((25, 12)),
        ["ano", "novo"] | ["ano", "que", "vem"] => Some((1, 1)),
        ["reveillon"] | ["virada", "do", "ano"] | ["fim", "do", "ano"] => Some((31, 12)),
        [day, "de", month] => {
            let month = MONTHS.iter().position(|name| *name == month)? as u32 + 1;
            let day = if matches!(day, "primeiro" | "1o") { 1 } else { day.parse().ok()? };
            let most = if month == 2 { 28 } else { 30 + u32::from(matches!(month, 1 | 3 | 5 | 7 | 8 | 10 | 12)) };
            (1..=most).contains(&day).then_some((day, month))
        }
        _ => None,
    }
}

fn clock(clean: &str) -> Option<Ask> {
    match clean {
        "que horas sao" | "que horas sao agora" | "me diga as horas" | "diga as horas" | "horas" | "que hora e" => return Some(Ask::Hour),
        "que dia e hoje" | "qual a data de hoje" | "qual e a data de hoje" | "que dia da semana e hoje" | "hoje e que dia" | "que data e hoje" => return Some(Ask::Date),
        _ => {}
    }
    let rest = ["quantos dias faltam para ", "quantos dias faltam pro ", "quantos dias faltam pra ", "quantos dias falta para ", "faltam quantos dias para "]
        .iter()
        .find_map(|start| clean.strip_prefix(start))?;
    date(&rest.split(' ').collect::<Vec<_>>()).map(|(day, month)| Ask::Until(day, month))
}

/// "1.234,50" and "0.5", as people write them here.
fn amount(word: &str) -> Option<f64> {
    if !word.starts_with(|c: char| c.is_ascii_digit()) || !word.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b',')) {
        return None;
    }
    let thousands = |text: &str| text.split('.').skip(1).all(|part| part.len() == 3) && text.split('.').next().is_some_and(|first| first.len() <= 3);
    let text = match word.split_once(',') {
        Some((whole, rest)) if !rest.contains([',', '.']) && (thousands(whole) || !whole.contains('.')) => format!("{}.{rest}", whole.replace('.', "")),
        Some(_) => return None,
        None if word.contains('.') && thousands(word) => word.replace('.', ""),
        None => word.into(),
    };
    text.parse().ok()
}

fn shown(value: f64) -> String {
    let text = format!("{:.4}", value.abs());
    let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
    let rest = rest.trim_end_matches('0');
    let mut out = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            out.push('.');
        }
        out.push(digit);
    }
    let sign = if value < 0.0 && (whole != "0" || !rest.is_empty()) { "-" } else { "" };
    if rest.is_empty() { format!("{sign}{out}") } else { format!("{sign}{out},{rest}") }
}

/// "Quanto é 15% de 300", "25 vezes 4 mais 10". Anything else in the sentence leaves it
/// for the model.
fn sum(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches(['?', '.', '!', '=']).to_lowercase();
    let body = ["quanto é", "quanto e", "quanto dá", "quanto da", "quanto são", "quanto sao", "calcule", "calcula", "quanto que é", "quanto que dá"]
        .iter()
        .find_map(|start| text.strip_prefix(start)?.strip_prefix(' '))?;
    let mut body = format!(" {body} ").replace("r$", " ").replace('%', " % ");
    for sign in ['+', '*', '×', '÷', '/'] {
        body = body.replace(sign, &format!(" {sign} "));
    }
    for (said, sign) in [
        (" multiplicado por ", " * "),
        (" dividido por ", " / "),
        (" dividido em ", " / "),
        (" por cento ", " % "),
        (" vezes ", " * "),
        (" mais ", " + "),
        (" menos ", " - "),
        (" x ", " * "),
        (" reais ", " "),
    ] {
        body = body.replace(said, sign);
    }
    // Sums from left to right, with the products first.
    let (mut total, mut term, mut sign, mut value): (f64, Option<f64>, f64, Option<f64>) = (0.0, None, 1.0, None);
    let (mut product, mut signs, mut percent) = (' ', 0, false);
    let words: Vec<&str> = body.split_whitespace().collect();
    let mut at = 0;
    while at < words.len() {
        match words[at] {
            "+" | "-" | "*" | "×" | "/" | "÷" => {
                let number = value.take()?;
                term = Some(apply(term, product, number)?);
                product = ' ';
                match words[at] {
                    "+" | "-" => {
                        total += sign * term.take()?;
                        sign = if words[at] == "+" { 1.0 } else { -1.0 };
                    }
                    "*" | "×" => product = '*',
                    _ => product = '/',
                }
                (signs, percent) = (signs + 1, false);
            }
            "%" => {
                if percent {
                    return None;
                }
                percent = true;
                signs += 1;
                let part = value? / 100.0;
                value = Some(match words.get(at + 1) {
                    Some(&("de" | "do" | "da")) => {
                        at += 2;
                        part * amount(words.get(at)?)?
                    }
                    // "200 mais 10%" is ten percent of the 200.
                    _ if product == ' ' && total != 0.0 => part * total,
                    _ if product != ' ' => part,
                    _ => return None,
                });
            }
            word if value.is_none() => value = Some(amount(word)?),
            _ => return None,
        }
        at += 1;
    }
    total += sign * apply(term, product, value?)?;
    (signs > 0 && total.is_finite() && total.abs() < 1e15).then(|| format!("Dá {}.", shown(total)))
}

fn apply(term: Option<f64>, product: char, number: f64) -> Option<f64> {
    match (term, product) {
        (None, _) => Some(number),
        (Some(term), '*') => Some(term * number),
        (Some(term), '/') if number != 0.0 => Some(term / number),
        _ => None,
    }
}

/// Where each site searches. The words go at the end.
const SEARCHES: [(&[&str], &str); 21] = [
    (&["youtube", "you tube"], "https://www.youtube.com/results?search_query="),
    (&["mercado livre", "mercadolivre"], "https://www.mercadolivre.com.br/jm/search?as_word="),
    (&["amazon"], "https://www.amazon.com.br/s?k="),
    (&["shopee"], "https://shopee.com.br/search?keyword="),
    (&["magalu", "magazine luiza"], "https://www.magazineluiza.com.br/busca/"),
    (&["olx"], "https://www.olx.com.br/brasil?q="),
    (&["google maps", "maps", "mapa", "mapas"], "https://www.google.com/maps/search/?api=1&query="),
    (&["google imagens", "imagens do google", "google fotos de"], "https://www.google.com/search?udm=2&q="),
    (&["google noticias", "noticias do google"], "https://news.google.com/search?hl=pt-BR&gl=BR&ceid=BR:pt-419&q="),
    (&["google shopping"], "https://www.google.com/search?udm=28&q="),
    (&["google drive", "drive", "meu drive"], "https://drive.google.com/drive/search?q="),
    (&["gmail", "meu email", "meu gmail"], "https://mail.google.com/mail/u/0/#search/"),
    (&["wikipedia"], "https://pt.wikipedia.org/w/index.php?search="),
    (&["github"], "https://github.com/search?q="),
    (&["spotify"], "https://open.spotify.com/search/"),
    (&["netflix"], "https://www.netflix.com/search?q="),
    (&["linkedin"], "https://www.linkedin.com/search/results/all/?keywords="),
    (&["tiktok"], "https://www.tiktok.com/search?q="),
    (&["uol"], "https://busca.uol.com.br/result.html?term="),
    (&["g1"], "https://g1.globo.com/busca/?q="),
    (&["bing"], "https://www.bing.com/search?q="),
];

fn search(place: &str, words: &str) -> Option<String> {
    let (_, address) = SEARCHES.iter().find(|(names, _)| names.contains(&place))?;
    // In these the words are part of the path, where a plus is only a plus.
    let path = !address.ends_with('=');
    let words = encoded(words);
    Some(format!("{address}{}", if path { words.replace('+', "%20") } else { words }))
}

/// The last words of the sentence, as they were written.
fn last(text: &str, count: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words[words.len().saturating_sub(count)..].join(" ").trim_matches(['"', '“', '”', '\'', ',', '.', '?', '!', ' ']).into()
}

fn middle(text: &str, from: usize, to: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.get(from..to).map(|words| words.join(" ")).unwrap_or_default().trim_matches(['"', '“', '”', '\'', ',', '.', '?', '!', ' ']).into()
}

const SEEK: [&str; 13] = ["pesquise", "pesquisa", "pesquisar", "procure", "procura", "procurar", "busque", "busca", "buscar", "ache", "toque", "toca", "tocar"];

fn site(clean: &str, text: &str) -> Option<Command> {
    let words: Vec<&str> = clean.split(' ').collect();
    // Each word of one is a word of the other, or the places would not match.
    if words.len() != text.split_whitespace().count() || words.len() > 16 {
        return None;
    }
    let skip = |mut at: usize| {
        while words.get(at).is_some_and(|word| matches!(*word, "por" | "pelo" | "pela" | "o" | "a" | "os" | "as" | "um" | "uma")) {
            at += 1;
        }
        at
    };
    let open = |place: &str, wanted: String| (!wanted.is_empty()).then(|| search(place, &wanted)).flatten().map(Command::Site);
    if SEEK.contains(&words[0]) {
        // "Pesquise tênis nas lojas": one tab for each.
        if let Some(end) = [&["nas", "lojas"][..], &["em", "todas", "as", "lojas"], &["em", "varias", "lojas"]].iter().find_map(|end| words.strip_suffix(*end).map(<[&str]>::len)) {
            let wanted = middle(text, skip(1), end);
            return (!wanted.is_empty()).then(|| Command::Sites(["mercado livre", "amazon", "shopee"].iter().filter_map(|place| search(place, &wanted)).collect()));
        }
        // The site at the end, or right after the verb.
        for size in 1..=3 {
            if let Some(at) = words.len().checked_sub(size + 1).filter(|at| *at > 1 && matches!(words[*at], "no" | "na" | "nos" | "nas" | "pelo")) {
                let command = open(&words[at + 1..].join(" "), middle(text, skip(1), at));
                if command.is_some() {
                    return command;
                }
            }
            if matches!(words.get(1), Some(&("no" | "na"))) && words.len() > 2 + size {
                let command = open(&words[2..2 + size].join(" "), last(text, words.len() - skip(2 + size)));
                if command.is_some() {
                    return command;
                }
            }
        }
        if let ["toque" | "toca" | "tocar", "a", "musica", _, ..] = words[..] {
            return open("youtube", last(text, words.len() - 3));
        }
    }
    let after = |starts: &[&str]| starts.iter().find_map(|start| clean.strip_prefix(start)).filter(|rest| !rest.is_empty()).map(|rest| last(text, rest.split(' ').count()));
    if let Some(place) =
        after(&["como chegar em ", "como chegar no ", "como chegar na ", "como chego em ", "como chego no ", "como chego na ", "rota para ", "trace a rota para ", "me leve para ", "caminho para "])
    {
        return Some(Command::Site(format!("https://www.google.com/maps/dir/?api=1&destination={}", encoded(&place))));
    }
    if let Some(what) = after(&["noticias sobre ", "noticias de ", "noticias do ", "noticias da ", "ultimas noticias sobre ", "quais as noticias sobre "]).filter(|what| normalize(what) != "hoje") {
        return open("google noticias", what);
    }
    if let Some(what) = after(&["imagens de ", "fotos de ", "mostre imagens de ", "mostre fotos de "]) {
        return open("google imagens", what);
    }
    let google = clean == "noticias de hoje"
        || [
            "previsao do tempo",
            "como esta o tempo",
            "vai chover",
            "cotacao do",
            "cotacao da",
            "preco do dolar",
            "resultado da mega",
            "resultado da loto",
            "resultado do jogo",
            "horario do jogo",
            "clima em",
        ]
        .iter()
        .any(|start| clean.starts_with(start));
    google.then(|| Command::Site(format!("https://www.google.com/search?q={}", encoded(text.trim_end_matches(['?', '.', '!'])))))
}

/// Pages of the settings of Windows. Nothing else can be opened this way.
pub const PANELS: [(&[&str], &str); 24] = [
    (&["windows", "do windows", "computador", "sistema", "pc"], "ms-settings:"),
    (&["wifi", "wi fi", "internet", "rede"], "ms-settings:network-status"),
    (&["bluetooth", "dispositivos"], "ms-settings:bluetooth"),
    (&["som", "audio", "volume"], "ms-settings:sound"),
    (&["tela", "video", "monitor", "brilho", "resolucao"], "ms-settings:display"),
    (&["impressora", "impressoras"], "ms-settings:printers"),
    (&["atualizacao", "atualizacoes", "windows update"], "ms-settings:windowsupdate"),
    (&["aplicativos", "programas", "programas instalados", "desinstalar programas"], "ms-settings:appsfeatures"),
    (&["energia", "bateria", "suspensao"], "ms-settings:powersleep"),
    (&["data", "hora", "data e hora", "relogio"], "ms-settings:dateandtime"),
    (&["notificacoes", "notificacao"], "ms-settings:notifications"),
    (&["armazenamento", "espaco", "disco"], "ms-settings:storagesense"),
    (&["papel de parede", "fundo", "plano de fundo", "area de trabalho"], "ms-settings:personalization-background"),
    (&["tema", "cores", "modo escuro"], "ms-settings:colors"),
    (&["barra de tarefas"], "ms-settings:taskbar"),
    (&["mouse"], "ms-settings:mousetouchpad"),
    (&["teclado", "digitacao"], "ms-settings:typing"),
    (&["idioma", "lingua"], "ms-settings:regionlanguage"),
    (&["microfone"], "ms-settings:privacy-microphone"),
    (&["camera"], "ms-settings:privacy-webcam"),
    (&["programas padrao", "aplicativos padrao", "navegador padrao"], "ms-settings:defaultapps"),
    (&["inicializacao", "programas que iniciam", "programas que abrem sozinhos"], "ms-settings:startupapps"),
    (&["vpn"], "ms-settings:network-vpn"),
    (&["informacoes do computador", "sobre o computador", "sobre"], "ms-settings:about"),
];

fn panel(clean: &str) -> Option<Command> {
    let rest = ["abra ", "abre ", "abrir ", "mostre ", "va para ", "va em "].iter().find_map(|start| clean.strip_prefix(start)).unwrap_or(clean);
    let rest = ["as ", "a ", "o "].iter().find_map(|start| rest.strip_prefix(start)).unwrap_or(rest);
    let rest = ["configuracoes ", "configuracao ", "ajustes ", "painel "].iter().find_map(|start| rest.strip_prefix(start))?;
    let name = ["de ", "do ", "da ", "dos ", "das "].iter().find_map(|start| rest.strip_prefix(start)).unwrap_or(rest);
    PANELS.iter().find(|(names, _)| names.contains(&name)).map(|(_, address)| Command::Panel(address))
}

/// Shortcuts by what they do.
fn shortcut(clean: &str) -> Option<&'static str> {
    Some(match clean {
        "desfaca o que digitei" | "desfaca a digitacao" | "desfaca o texto" | "volte o texto" => "ctrl+z",
        "abra uma janela anonima" | "abra uma aba anonima" | "janela anonima" | "nova janela anonima" | "abra o modo anonimo" => "ctrl+shift+n",
        "abra uma nova janela" | "abra outra janela" | "nova janela" => "ctrl+n",
        "abra os downloads do chrome" | "mostre os downloads do chrome" | "abra os downloads do navegador" => "ctrl+j",
        "abra o historico do chrome" | "mostre o historico do chrome" | "abra o historico do navegador" => "ctrl+h",
        "zoom normal" | "volte o zoom" | "tire o zoom" | "volte o zoom ao normal" | "zoom em 100" => "ctrl+0",
        "localize na pagina" | "abra a busca da pagina" | "procure na pagina" | "busque na pagina" => "ctrl+f",
        "favorite essa pagina" | "adicione aos favoritos" | "salve nos favoritos" | "coloque nos favoritos" => "ctrl+d",
        "avance" | "avancar" | "avance a pagina" | "va para a frente" | "pagina seguinte" => "alt+direita",
        "volte a pagina" | "volta a pagina" | "volte para a pagina anterior" | "volte uma pagina" => "alt+esquerda",
        "proximo campo" | "va para o proximo campo" | "pule para o proximo campo" => "tab",
        "campo anterior" | "volte um campo" | "va para o campo anterior" => "shift+tab",
        "primeira aba" | "va para a primeira aba" | "volte para a primeira aba" => "ctrl+1",
        "ultima aba" | "va para a ultima aba" => "ctrl+9",
        "troque de janela" | "alterne a janela" | "alterne as janelas" | "volte para a janela anterior" | "janela anterior" => "alt+tab",
        "mostre as janelas abertas" | "mostre todas as janelas" | "visao de tarefas" => "win+tab",
        "abra a area de transferencia" | "mostre o que copiei" | "abra o historico de copias" => "win+v",
        "abra os emojis" | "mostre os emojis" | "abra os emoticons" => "win+.",
        "abra o explorador de arquivos" | "abra o explorador" | "abra o windows explorer" | "abra meus arquivos" => "win+e",
        "abra o gerenciador de tarefas" | "gerenciador de tarefas" => "ctrl+shift+esc",
        "proximo slide" | "passe o slide" | "avance o slide" | "avance um slide" | "slide seguinte" => "direita",
        "slide anterior" | "volte o slide" | "volte um slide" => "esquerda",
        "comece a apresentacao" | "inicie a apresentacao" | "apresente os slides" => "f5",
        "saia da apresentacao" | "encerre a apresentacao" => "esc",
        _ => return None,
    })
}

fn nth(clean: &str) -> Option<Command> {
    let clean = ["no resultado da pesquisa ", "nos resultados da pesquisa ", "na pesquisa ", "no google "].iter().find_map(|start| clean.strip_prefix(start)).unwrap_or(clean);
    let words: Vec<&str> = clean.split(' ').collect();
    let (first, rest) = words.split_first()?;
    if !matches!(*first, "clique" | "clica" | "clicar" | "abra" | "abre" | "abrir" | "entre" | "toque" | "toca" | "assista" | "veja" | "selecione") {
        return None;
    }
    let rest: Vec<&str> = rest.iter().copied().skip_while(|word| matches!(*word, "o" | "a" | "no" | "na" | "em" | "nesse" | "ao")).collect();
    let (order, thing) = match rest[..] {
        [order, thing] | [order, thing, "da", "lista" | "busca" | "pesquisa"] | [order, thing, "que", "aparecer" | "apareceu" | "aparece"] | [order, thing, "da", "minha", "pesquisa"] => {
            (order, thing)
        }
        [order] => (order, "resultado"),
        _ => return None,
    };
    const ORDERS: [[&str; 2]; 8] =
        [["primeiro", "primeira"], ["segundo", "segunda"], ["terceiro", "terceira"], ["quarto", "quarta"], ["quinto", "quinta"], ["sexto", "sexta"], ["setimo", "setima"], ["oitavo", "oitava"]];
    let number = ORDERS.iter().position(|names| names.contains(&order))? + 1;
    let thing = match thing {
        "video" => Thing::Video,
        "produto" | "anuncio" | "item" => Thing::Product,
        "resultado" | "site" => Thing::Result,
        "link" => Thing::Any,
        _ => return None,
    };
    Some(Command::Nth(thing, number))
}

fn host(link: &str) -> &str {
    let rest = link.split_once("://").map_or("", |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(host)
}

/// What a link is in the list of a site that is known: the same video in two links has
/// the same key.
fn key(link: &str) -> Option<(Thing, String)> {
    let host = host(link);
    if host.ends_with("youtube.com") {
        let id = link.split_once("/watch?v=")?.1.split('&').next()?;
        return Some((Thing::Video, id.into()));
    }
    if host.ends_with("mercadolivre.com.br") {
        let plain = link.split(['?', '#']).next()?;
        let name = plain.split('/').find(|part| part.starts_with("MLB") && part.len() > 8)?;
        return Some((Thing::Product, name.into()));
    }
    if host.ends_with("amazon.com.br") {
        let id = link.split_once("/dp/")?.1.split(['/', '?']).next()?;
        return Some((Thing::Product, id.into()));
    }
    None
}

/// The one of this number in the list, by the links of the page. `page` is its address.
pub fn choose(page: &str, thing: Thing, number: usize, links: &[(usize, String)]) -> Option<usize> {
    let google = host(page).starts_with("google.") && page.contains("/search");
    let mut found: Vec<(String, usize)> = Vec::new();
    for (index, link) in links {
        let name = if google {
            let host = host(link);
            // The menus and the notices of Google itself are not results.
            // Videos and posts that the results show inside a box are not what "the second
            // site" means.
            let post = ["instagram.com", "tiktok.com", "facebook.com", "x.com"].iter().any(|site| host.ends_with(site))
                && ["/reel", "/p/", "/video", "/status", "/watch"].iter().any(|part| link.contains(part));
            if post && thing == Thing::Result {
                continue;
            }
            let own = host.is_empty() || host.contains("google") || host.contains("gstatic") || host.contains("youtube.com") && thing != Thing::Video && !link.contains("/watch");
            if own || matches!(thing, Thing::Video) != link.contains("/watch?v=") && thing == Thing::Video {
                continue;
            }
            link.split('#').next().unwrap_or(link).to_string()
        } else {
            match key(link) {
                Some((kind, name)) if matches!(thing, Thing::Any | Thing::Result) || thing == kind => name,
                _ => continue,
            }
        };
        if !found.iter().any(|(old, _)| *old == name) {
            found.push((name, *index));
        }
    }
    found.get(number.checked_sub(1)?).map(|(_, index)| *index)
}

/// The button of a notice of cookies. The ones that any page may have, such as "OK", are
/// only taken where something speaks of cookies.
pub fn cookies(observation: &Observation, accept: bool) -> Option<usize> {
    const YES: [&str; 14] = [
        "aceitar todos os cookies",
        "aceitar cookies",
        "aceitar os cookies",
        "aceitar todos",
        "aceitar tudo",
        "aceito todos",
        "permitir todos os cookies",
        "permitir todos",
        "accept all",
        "accept all cookies",
        "accept cookies",
        "aceitar e fechar",
        "aceitar e continuar",
        "concordar e fechar",
    ];
    const MAYBE: [&str; 9] = ["aceitar", "aceito", "concordo", "ok", "entendi", "prosseguir", "ciente", "accept", "continuar"];
    const NO: [&str; 18] = [
        "rejeitar todos",
        "rejeitar tudo",
        "rejeitar todos os cookies",
        "rejeitar cookies",
        "rejeitar cookies opcionais",
        "recusar todos",
        "recusar tudo",
        "recusar cookies",
        "recusar cookies opcionais",
        "recusar opcionais",
        "somente necessarios",
        "apenas necessarios",
        "somente os necessarios",
        "usar apenas os necessarios",
        "apenas cookies necessarios",
        "continuar sem aceitar",
        "reject all",
        "only necessary",
    ];
    const PERHAPS: [&str; 4] = ["rejeitar", "recusar", "reject", "decline"];
    let speaks = observation.elements.iter().any(|e| normalize(&e.name).contains("cookie"));
    let (sure, loose): (&[&str], &[&str]) = if accept { (&YES, &MAYBE) } else { (&NO, &PERHAPS) };
    let button = |names: &[&str]| {
        let mut found = observation.elements.iter().enumerate().filter(|(_, e)| matches!(e.role.as_str(), "Button" | "Hyperlink" | "Link") && names.contains(&normalize(&e.name).as_str()));
        let one = found.next().map(|(index, _)| index);
        one.filter(|_| found.next().is_none())
    };
    button(sure).or_else(|| if speaks { button(loose) } else { None })
}

/// What the rules of the person say about cookies: `Some(false)` refuses them.
pub fn cookie_rule(rules: &str) -> Option<bool> {
    rules.split([';', '\n']).map(normalize).filter(|rule| rule.contains("cookie")).find_map(|rule| {
        if rule.contains("recus") || rule.contains("rejeit") || rule.contains("nao aceit") {
            Some(false)
        } else if rule.contains("aceit") {
            Some(true)
        } else {
            None
        }
    })
}

/// "Usar a aba que já está aberta": a site that is open is shown, and not opened again.
pub fn same_tab(rules: &str) -> bool {
    rules.split([';', '\n']).map(normalize).any(|rule| rule.contains("aba") && rule.contains("ja ") && rule.contains("abert") && !rule.starts_with("nao "))
}

/// The front page of a site, and not one inside of it.
pub fn home(address: &str) -> Option<&str> {
    let rest = address.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    path.is_empty().then(|| host.strip_prefix("www.").unwrap_or(host))
}

/// Only whole requests, as in `local::parse`, which calls it when it knows no better.
pub fn parse(clean: &str, text: &str) -> Option<Command> {
    let text = text.trim();
    if let Some(ask) = clock(clean) {
        return Some(Command::Ask(ask));
    }
    if let Some(said) = sum(text) {
        return Some(Command::Tell(said));
    }
    match clean {
        "bloqueie o computador" | "bloqueia o computador" | "bloqueie o pc" | "bloqueie a tela" | "bloqueie o windows" | "trave o computador" => return Some(Command::Lock),
        "salve" | "salva" | "salvar" | "salve isso" | "salve o arquivo" | "salve o documento" | "salve a planilha" => return Some(Command::Save),
        "aceite os cookies" | "aceita os cookies" | "aceitar cookies" | "aceite todos os cookies" | "aceite cookies" => return Some(Command::Cookies(true)),
        "recuse os cookies" | "recusa os cookies" | "rejeite os cookies" | "rejeita os cookies" | "recusar cookies" | "recuse cookies" | "nao aceite os cookies" | "nao aceite cookies" => {
            return Some(Command::Cookies(false));
        }
        "organize os downloads"
        | "organiza os downloads"
        | "organize a pasta downloads"
        | "organize a pasta de downloads"
        | "arrume os downloads"
        | "arrume a pasta downloads"
        | "separe os downloads por tipo" => {
            return Some(Command::Files(crate::files::Job::Tidy));
        }
        "o que voce faz sem ia" | "o que voce sabe fazer sem ia" | "quais comandos nao usam ia" | "liste os comandos" | "quais sao os comandos" | "mostre os comandos" | "comandos sem ia" => {
            return Some(Command::Tell(ABILITIES.into()));
        }
        _ => {}
    }
    if let Some(name) = ["abra ", "abre ", "abrir ", "mostre "].iter().find_map(|start| clean.strip_prefix(start)) {
        let name = ["os meus ", "as minhas ", "meus ", "minhas ", "os ", "o "].iter().find_map(|start| name.strip_prefix(start)).unwrap_or(name);
        let own = clean.contains(" meus ") || clean.contains(" minhas ");
        if matches!(name, "downloads" | "documentos") || (own && matches!(name, "imagens" | "fotos" | "videos" | "musicas")) {
            return Some(Command::Files(crate::files::Job::Open(name.into())));
        }
    }
    const SITE: [&str; 8] = ["feche o site do ", "feche o site da ", "feche o site de ", "feche o site ", "fecha o site do ", "fecha o site da ", "fecha o site de ", "fecha o site "];
    if let Some(name) = SITE.iter().find_map(|start| clean.strip_prefix(start)).filter(|name| name.split(' ').count() <= 4 && !name.split(' ').any(|word| matches!(word, "e" | "que"))) {
        return Some(Command::CloseTab(name.into()));
    }
    if let Some(name) = pointed(clean) {
        return Some(Command::Click(name));
    }
    if let Some(keys) = shortcut(clean) {
        return Some(Command::Key(keys.into()));
    }
    let words: Vec<&str> = clean.split(' ').collect();
    if let ["va", "para", "a", "aba", number] | ["aba", number] | ["aba", "numero", number] | ["va", "para", "a", "aba", "numero", number] = words[..] {
        if let Some(number) = number.parse::<u8>().ok().filter(|number| (1..=8).contains(number)) {
            return Some(Command::Key(format!("ctrl+{number}")));
        }
    }
    if let Some(command) = nth(clean).or_else(|| panel(clean)).or_else(|| site(clean, text)) {
        return Some(command);
    }
    // "Procure pelo contato Marina": the conversation is what comes next.
    let contact = [
        "procure pelo contato ",
        "procure o contato ",
        "procura o contato ",
        "busque o contato ",
        "pesquise o contato ",
        "pesquise pelo contato ",
        "ache o contato ",
        "procurar pelo contato ",
        "abra o contato ",
    ];
    if let Some(name) = contact.iter().find_map(|start| clean.strip_prefix(start)) {
        let name = name.strip_suffix(" no whatsapp").unwrap_or(name);
        if (1..=5).contains(&name.split(' ').count()) && !name.split(' ').any(|word| matches!(word, "e" | "que" | "aqui")) {
            return Some(Command::Chat(name.into()));
        }
    }
    None
}

/// "Clique nesse OK sobre os cookies": the name of the button.
fn pointed(clean: &str) -> Option<String> {
    const STARTS: [&str; 23] = [
        "clique nesse botao ",
        "clique neste botao ",
        "clique no botao de ",
        "clique no link ",
        "clique na opcao ",
        "clique no menu ",
        "clique no item ",
        "clique nesse ",
        "clique neste ",
        "clique nessa ",
        "clique ai em ",
        "clica ai em ",
        "clica ai no ",
        "clica nesse ",
        "clica nessa ",
        "clica no link ",
        "clica na opcao ",
        "aperte o botao ",
        "aperta o botao ",
        "aperte no botao ",
        "aperte em ",
        "aperta em ",
        "aperta no ",
    ];
    let name = STARTS.iter().find_map(|start| clean.strip_prefix(start))?;
    let name = name.split(" sobre ").next().unwrap_or(name);
    // "Nesse vídeo" and "nessa notícia" are for the eyes.
    let vague = name.split(' ').any(|word| {
        matches!(
            word,
            "video"
                | "noticia"
                | "imagem"
                | "foto"
                | "link"
                | "botao"
                | "item"
                | "produto"
                | "aqui"
                | "ai"
                | "que"
                | "e"
                | "primeiro"
                | "primeira"
                | "ultimo"
                | "ultima"
                | "do"
                | "da"
                | "de"
                | "icone"
        )
    });
    (!vague && !name.is_empty() && name.split(' ').count() <= 4).then(|| name.into())
}

/// What is left without the end still says the same. "Mande de novo" is not "mande".
fn leaves(now: &[String], end: &[&str]) -> bool {
    match &now[..now.len() - end.len()] {
        [only] if only.starts_with("mand") || only.starts_with("envi") => end == ["ai"],
        [_] => matches!(end, ["ai" | "agora"] | ["pra" | "para", "mim"] | ["por", "favor"]),
        _ => true,
    }
}

/// The same request in the words that are known: "me abre o UOL aí pra mim" is "abre o
/// UOL". Each change alone is not enough to know it, so they are tried one after the other.
pub fn plain(text: &str) -> Option<String> {
    const OPENINGS: [&str; 24] = [
        "eu quero que voce",
        "quero que voce",
        "eu preciso que voce",
        "preciso que voce",
        "gostaria que voce",
        "agora voce vai",
        "voce vai",
        "voce pode",
        "voce consegue",
        "voce poderia",
        "sera que voce pode",
        "da para",
        "da pra",
        "tem como",
        "por favor",
        "por gentileza",
        "faz favor",
        "agora",
        "assistente",
        "quero",
        "eu quero",
        "preciso",
        "vai e",
        "me",
    ];
    const ENDINGS: [&str; 16] =
        ["para mim", "pra mim", "por favor", "por gentileza", "agora mesmo", "agora", "ai", "rapidinho", "rapido", "de novo", "novamente", "outra vez", "tambem", "de uma vez", "aberto", "beleza"];
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let clean = |words: &[&str]| words.iter().map(|word| normalize(word)).collect::<Vec<_>>();
    let mut changed = false;
    for _ in 0..4 {
        let now = clean(&words);
        let begins = OPENINGS.iter().map(|open| open.split(' ').collect::<Vec<_>>()).filter(|open| now.len() > open.len() && now.iter().zip(open).all(|(a, b)| a == b)).map(|open| open.len()).max();
        let ends = ENDINGS
            .iter()
            .map(|end| end.split(' ').collect::<Vec<_>>())
            .filter(|end| now.len() > end.len() && leaves(&now, end) && now[now.len() - end.len()..].iter().zip(end).all(|(a, b)| a == b))
            .map(|end| end.len())
            .max();
        if begins.is_none() && ends.is_none() {
            break;
        }
        words.truncate(words.len() - ends.unwrap_or(0));
        words.drain(..begins.unwrap_or(0));
        changed = true;
    }
    let now = clean(&words);
    let joined = now.join(" ");
    let named = |starts: &[&str]| starts.iter().find_map(|start| joined.strip_prefix(start)).filter(|rest| !rest.is_empty()).map(|rest| last(&words.join(" "), rest.split(' ').count()));
    if let Some(name) = named(&["volte para a pasta ", "volta para a pasta ", "volte pra pasta ", "volta pra pasta ", "va para a pasta ", "entre na pasta ", "mostre a pasta ", "me mostre a pasta "]) {
        let name = normalize(&name);
        return Some(format!("abra a pasta {}", ["de ", "do ", "da "].iter().find_map(|start| name.strip_prefix(start)).unwrap_or(&name)));
    }
    let same = match joined.as_str() {
        "atualize essa aba"
        | "atualiza essa aba"
        | "atualize esta aba"
        | "atualize a aba"
        | "atualiza a aba"
        | "atualize esse site"
        | "atualize o site"
        | "recarregue essa aba"
        | "recarregue a aba"
        | "recarregue o site"
        | "atualize"
        | "atualiza" => Some("recarregue"),
        "role" | "role a tela" | "rola a tela" | "role um pouco" | "rola um pouco" | "role mais" | "role mais um pouco" | "desca a tela" | "desce a tela" | "desca mais" | "desce mais"
        | "desca um pouco" | "desce um pouco" | "mais para baixo" | "rod para baixo" | "rode para baixo" | "roda para baixo" | "hole para baixo" => Some("role para baixo"),
        "suba a tela" | "sobe a tela" | "suba mais" | "sobe mais" | "suba um pouco" | "sobe um pouco" | "mais para cima" => Some("role para cima"),
        "modo de rolagem" | "modo rolagem" => Some("modo de leitura"),
        text if now.len() <= 7 && now.last().is_some_and(|word| matches!(word.as_str(), "cookies" | "cookie")) => ["aceite", "aceita", "aceitar"]
            .iter()
            .any(|verb| text.starts_with(verb))
            .then_some("aceite os cookies")
            .or_else(|| ["recuse", "recusa", "recusar", "rejeite"].iter().any(|verb| text.starts_with(verb)).then_some("recuse os cookies")),
        _ => None,
    };
    if let Some(same) = same {
        return Some(same.into());
    }
    if matches!(joined.as_str(), "cole a noticia" | "cola a noticia" | "cole o link da noticia" | "cole a materia" | "cole a url" | "cole o que copiei" | "cola o que eu copiei") {
        return Some("cole o link".into());
    }
    // "Vai no Mercado Livre", "entra no YouTube", "quero ver o G1".
    if let Some(name) = named(&[
        "vai no ",
        "vai na ",
        "va no ",
        "va na ",
        "entra no ",
        "entra na ",
        "entre no ",
        "entre na ",
        "ir para o ",
        "ir no ",
        "ver o ",
        "volte para o ",
        "volta para o ",
        "bota no ",
        "coloca no ",
    ]) {
        if famous(&name).is_some() {
            return Some(format!("abra o site {name}"));
        }
    }
    changed.then(|| words.join(" ")).filter(|text| !text.is_empty() && !local::bare(text))
}

/// Routines that come with the program. The person may change and erase them.
pub fn routines() -> Vec<crate::routines::Routine> {
    let list: [(&str, &[&str], &[&str]); 6] = [
        ("ver as notícias", &["minhas notícias", "ler as notícias"], &["abra o site UOL", "abra o site G1", "abra o site CNN"]),
        ("começar o trabalho", &["hora de trabalhar", "início do trabalho"], &["abra o site Gmail", "abra o site Google Agenda", "abra o site Google Drive"]),
        ("entrar em reunião", &["modo reunião", "hora da reunião"], &["minimize tudo", "abra o site Google Meet"]),
        ("ver as lojas", &["minhas lojas"], &["abra o site Mercado Livre", "abra o site Amazon", "abra o site Shopee"]),
        ("arrumar os arquivos", &["faxina nos arquivos"], &["organize os downloads", "abra a pasta downloads"]),
        ("vou sair do computador", &["encerrar o dia"], &["minimize tudo", "bloqueie o computador"]),
    ];
    let own = |list: &[&str]| list.iter().map(ToString::to_string).collect();
    list.iter().map(|(name, aliases, steps)| crate::routines::Routine { name: (*name).into(), aliases: own(aliases), steps: own(steps) }).collect()
}

/// Rules that come with the program, each with the word that tells whether the person
/// already has one about it. They run here, without a model.
pub const RULES: [(&str, &str); 3] =
    [("pop", "Fechar pop-ups ao abrir um site"), ("cookie", "Recusar cookies opcionais ao abrir um site"), ("aba", "Usar a aba que já está aberta em vez de abrir outra")];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Job;
    use ossk_core_types::{AccessibleElement, Rect, WindowRef};

    fn told(text: &str) -> Option<Command> {
        local::request(text).map(|request| request.command)
    }
    fn site(text: &str) -> String {
        match told(text) {
            Some(Command::Site(address)) => address,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn searches_go_to_the_site_that_was_named() {
        for (text, address) in [
            ("Pesquise bolo de fubá no YouTube", "https://www.youtube.com/results?search_query=bolo+de+fub%C3%A1"),
            ("procure por tênis branco no Mercado Livre", "https://www.mercadolivre.com.br/jm/search?as_word=t%C3%AAnis+branco"),
            ("no YouTube", ""),
            ("Pesquise no YouTube por aula de Rust", "https://www.youtube.com/results?search_query=aula+de+Rust"),
            ("busque recibo de aluguel no Gmail", "https://mail.google.com/mail/u/0/#search/recibo%20de%20aluguel"),
            ("procure contrato no meu drive", "https://drive.google.com/drive/search?q=contrato"),
            ("como chegar em Feira de Santana", "https://www.google.com/maps/dir/?api=1&destination=Feira+de+Santana"),
            ("Notícias sobre energia solar", "https://news.google.com/search?hl=pt-BR&gl=BR&ceid=BR:pt-419&q=energia+solar"),
            ("previsão do tempo em Salvador", "https://www.google.com/search?q=previs%C3%A3o+do+tempo+em+Salvador"),
            ("toque a música Asa Branca", "https://www.youtube.com/results?search_query=Asa+Branca"),
            ("pesquise bolo de fubá", "https://www.google.com/search?q=bolo+de+fub%C3%A1"),
            ("vai no Mercado Livre pra mim", "https://www.mercadolivre.com.br/"),
            ("você pode abrir o site do UOL", "https://www.uol.com.br/"),
        ] {
            if address.is_empty() {
                assert_eq!(told(text), None, "{text}");
            } else {
                assert_eq!(site(text), address, "{text}");
            }
        }
        assert!(matches!(told("procure tênis nas lojas"), Some(Command::Sites(list)) if list.len() == 3));
    }

    #[test]
    fn what_needs_thought_still_goes_to_the_model() {
        for text in [
            "Pesquise o Renan no WhatsApp",
            "procure a nota dele no sistema",
            "pesquise tênis no Mercado Livre e me diga o mais barato",
            "quanto é o frete desse produto",
            "quanto dá o total da planilha",
            "responda que horas são boas para mim",
            "salve o contato da Marina",
            "quanto custa um iPhone",
            "organize a planilha por data",
            "escreva uma mensagem no YouTube",
            "quero",
            "me",
            "mande de novo",
            "manda pra mim",
        ] {
            assert_eq!(told(text), None, "{text}");
        }
    }

    #[test]
    fn the_ways_people_say_it() {
        let click = |name: &str| Some(Command::Click(name.into()));
        for (text, command) in [
            ("Clique nesse OK sobre os cookies", click("ok")),
            ("clica aí em Continuar", click("continuar")),
            ("aperte o botão Salvar rascunho", click("salvar rascunho")),
            ("Fecha o site da UOL", Some(Command::CloseTab("uol".into()))),
            ("Fecha esse site aberto", Some(Command::CloseTab(String::new()))),
            ("Volte para a pasta de downloads", Some(Command::Files(Job::Open("downloads".into())))),
            ("abra os meus documentos", Some(Command::Files(Job::Open("documentos".into())))),
            ("Cole a notícia aí", Some(Command::Paste(None))),
            ("E pode enviar", Some(Command::Send)),
            ("Procure pelo contato Marina Alves", Some(Command::Chat("marina alves".into()))),
            ("me abre a calculadora por favor", Some(Command::Open("calculadora".into()))),
            ("quero que você role para baixo", Some(Command::Scroll { down: true, amount: 5 })),
            ("bloqueie o computador", Some(Command::Lock)),
            ("salva aí pra mim", Some(Command::Save)),
            ("aceite os cookies", Some(Command::Cookies(true))),
            ("abra as configurações de bluetooth", Some(Command::Panel("ms-settings:bluetooth"))),
            ("vá para a aba 3", Some(Command::Key("ctrl+3".into()))),
            ("última aba", Some(Command::Key("ctrl+9".into()))),
            ("volte a página", Some(Command::Key("alt+esquerda".into()))),
            ("Abra o primeiro vídeo", Some(Command::Nth(Thing::Video, 1))),
            ("clique no segundo resultado", Some(Command::Nth(Thing::Result, 2))),
            ("organize os downloads", Some(Command::Files(Job::Tidy))),
            ("arraste a pasta 22 do 12 para instaladores", Some(Command::Files(Job::Move { what: "pasta 22 do 12".into(), to: "instaladores".into() }))),
        ] {
            assert_eq!(told(text), command, "{text}");
        }
        for (keys, _) in ["ctrl+z", "ctrl+shift+n", "ctrl+0", "win+.", "win+v", "ctrl+shift+esc", "shift+f12"].map(|keys| (keys, ())) {
            assert!(crate::guard::known_keys(keys), "{keys}");
        }
    }

    #[test]
    fn sums_dates_and_hours() {
        let said = |text: &str| match told(text) {
            Some(Command::Tell(said)) => said,
            other => panic!("{text}: {other:?}"),
        };
        for (text, answer) in [
            ("quanto é 15% de 300?", "Dá 45."),
            ("Quanto é 25 vezes 4 mais 10", "Dá 110."),
            ("quanto é 10 mais 5 vezes 2", "Dá 20."),
            ("quanto dá 1.250,50 dividido por 2", "Dá 625,25."),
            ("calcule 200 mais 10%", "Dá 220."),
            ("quanto é 200 menos 10 por cento", "Dá 180."),
            ("quanto é R$ 1.000.000 - 1", "Dá 999.999."),
            ("quanto é 10 dividido por 3", "Dá 3,3333."),
            ("quanto é 3 - 5", "Dá -2."),
        ] {
            assert_eq!(said(text), answer, "{text}");
        }
        assert_eq!(told("quanto é 5 dividido por 0"), None);
        let now = Today { year: 2026, month: 12, day: 24, hour: 9, minute: 5 };
        assert_eq!(answer(Ask::Hour, now), "São 09:05.");
        assert_eq!(answer(Ask::Date, now), "Hoje é quinta-feira, 24 de dezembro de 2026.");
        assert_eq!(told("quantos dias faltam para o Natal"), Some(Command::Ask(Ask::Until(25, 12))));
        assert_eq!(answer(Ask::Until(25, 12), now), "Falta 1 dia: sexta-feira é amanhã.");
        assert_eq!(answer(Ask::Until(1, 3), now), "Faltam 67 dias. Cai em segunda-feira, 1 de março de 2027.");
        assert_eq!(answer(Ask::Until(24, 12), now), "É hoje.");
    }

    #[test]
    fn counts_each_result_once() {
        let links = |list: &[&str]| list.iter().enumerate().map(|(index, link)| (index, (*link).to_string())).collect::<Vec<_>>();
        let tube = links(&[
            "https://www.youtube.com/",
            "https://www.youtube.com/watch?v=aaa&pp=1",
            "https://www.youtube.com/watch?v=aaa",
            "https://www.youtube.com/@canal",
            "https://www.youtube.com/watch?v=bbb",
        ]);
        let page = "https://www.youtube.com/results?search_query=x";
        assert_eq!(choose(page, Thing::Video, 1, &tube), Some(1));
        assert_eq!(choose(page, Thing::Any, 2, &tube), Some(4));
        assert_eq!(choose(page, Thing::Video, 3, &tube), None);
        assert_eq!(choose(page, Thing::Product, 1, &tube), None);
        let google = links(&["https://accounts.google.com/x", "https://www.google.com/search?q=y", "https://exemplo.com/a", "https://exemplo.com/a#parte", "https://outro.com.br/"]);
        assert_eq!(choose("https://www.google.com/search?q=x", Thing::Any, 1, &google), Some(2));
        assert_eq!(choose("https://www.google.com/search?q=x", Thing::Any, 2, &google), Some(4));
        assert_eq!(choose("https://site.com/", Thing::Any, 1, &google), None);
    }

    #[test]
    fn a_button_of_cookies_is_not_any_ok() {
        let page = |names: &[&str]| Observation {
            id: "1".into(),
            window: WindowRef { id: "1".into(), title: "x".into(), process: "chrome.exe".into() },
            elements: names.iter().map(|name| AccessibleElement { id: (*name).into(), role: "Button".into(), name: (*name).into(), bounds: Rect { x: 0, y: 0, width: 9, height: 9 } }).collect(),
            capabilities: Vec::new(),
        };
        assert_eq!(cookies(&page(&["OK", "Sair"]), true), None);
        assert_eq!(cookies(&page(&["Política de Cookies", "OK"]), true), Some(1));
        assert_eq!(cookies(&page(&["Aceitar todos", "Rejeitar todos"]), false), Some(1));
        assert_eq!(cookies(&page(&["Aceitar todos"]), false), None);
        assert_eq!(cookie_rule(RULES[1].1), Some(false));
        assert_eq!(cookie_rule("Fechar pop-ups"), None);
        assert!(same_tab(RULES[2].1) && local::no_popups(RULES[0].1) && !same_tab("Feche a aba do site"));
        assert_eq!((home("https://www.uol.com.br/"), home("https://www.uol.com.br/x")), (Some("uol.com.br"), None));
    }

    #[test]
    fn what_comes_ready_is_valid() {
        let mut book = crate::routines::Book::default();
        for routine in routines() {
            let name = routine.name.clone();
            assert_eq!(book.keep(None, routine), Ok(()), "{name}");
        }
        assert!(book.find("rode a rotina ver as notícias").is_some() && book.find("começar o trabalho").is_some());
    }

    #[test]
    fn what_was_said_in_real_use_needs_no_model() {
        let command = |text: &str| local::request(text).map(|request| request.command);
        for (said, plain) in [
            ("Abre uma aba no Chrome", "nova aba"),
            ("Atualize essa aba", "recarregue"),
            ("Role a tela", "role para baixo"),
            ("Rod para baixo.", "role para baixo"),
            ("Abra um site da UOL.", "abra o site da UOL"),
            ("Abre uma aba...", "nova aba"),
            ("Aceite esse gerenciamento de cookies", "aceite os cookies"),
            ("Clique em Salvar nessa tela", "clique em Salvar"),
            ("Modo de rolagem", "modo de leitura"),
        ] {
            assert!(command(said).is_some() && command(said) == command(plain), "{said}");
        }
        for half in ["Abra o site", "Traga o sistema", "Abra o grupo"] {
            assert!(command(half).is_none() && local::waits(half).is_some(), "{half}");
        }
        assert_eq!(command("Não, clique em Enviar"), None);
    }
}
