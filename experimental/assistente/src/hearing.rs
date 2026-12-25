//! What the voice wrote wrong, put right before anything else sees it, and the same
//! commands in English.
use crate::local;
use ossk_policy::dictionary::normalize;
use std::sync::atomic::{AtomicBool, Ordering};

/// The person allowed requests in English.
pub static ENGLISH: AtomicBool = AtomicBool::new(false);

/// Words that sound like the ones of a command, and mean nothing in its place.
pub fn mend(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() || words.len() > 9 {
        return text.into();
    }
    let plain: Vec<String> = words.iter().map(|word| normalize(word)).collect();
    let mut out: Vec<String> = words.iter().map(|word| (*word).to_string()).collect();
    let put = |out: &mut Vec<String>, at: usize, new: &str| {
        // The dot at the end stays, and what separated the words in the middle does not.
        let end: String = if at + 1 == words.len() { words[at].chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect() } else { String::new() };
        out[at] = format!("{new}{end}");
    };
    let at = |index: usize| plain.get(index).map_or("", String::as_str);
    const TAB: [&str; 12] = ["arma", "alma", "abba", "ava", "abra", "harpa", "raba", "abas", "asa", "agua", "tabela", "aba"];
    if matches!(at(0), "feixe" | "peixe" | "fexe" | "fexa" | "fechi" | "fex" | "seis" | "6" | "beche" | "feichi" | "feiche" | "fechei") && words.len() > 1 {
        let next = if matches!(at(1), "a" | "o" | "essa" | "esse" | "esta" | "este") { at(2) } else { at(1) };
        if TAB.contains(&next) || matches!(next, "pop" | "popup" | "pop-up" | "pop up" | "janela" | "tudo" | "guia") {
            put(&mut out, 0, "Feche");
        }
    }
    let closes = |word: &str| word.starts_with("fech") || matches!(word, "feixe" | "peixe" | "fexe" | "fexa" | "seis" | "6");
    if closes(at(0)) {
        for index in 1..words.len().min(3) {
            if TAB.contains(&at(index)) && at(index) != "aba" && matches!(at(index - 1), "a" | "essa" | "esta" | "minha" | "feixe" | "peixe" | "fecha" | "feche") {
                put(&mut out, index, "aba");
            }
        }
        // "Fecha sábado a notícia" is "fecha essa aba da notícia".
        if matches!(at(1), "sabado" | "chaba" | "chave") && words.len() > 2 {
            put(&mut out, 1, "a aba");
            if matches!(at(2), "a" | "o") {
                put(&mut out, 2, if at(2) == "a" { "da" } else { "do" });
            }
        }
        // "Fecha a Bda Amazon".
        for index in 1..words.len().min(3) {
            if matches!(at(index), "bda" | "abda" | "abada" | "bada" | "batida") {
                put(&mut out, index, if at(index - 1) == "a" { "aba da" } else { "a aba da" });
            }
        }
    }
    // "Clique na sete de volta", "na seção de votar".
    if let Some(index) = plain.iter().position(|word| matches!(word.as_str(), "votar" | "volta" | "voltar" | "voltas")).filter(|index| *index >= 2 && at(index - 1) == "de") {
        if matches!(at(index - 2), "sete" | "seta" | "setinha" | "secao" | "sessao" | "cetinha" | "certa" | "cesta" | "sexta" | "botao") {
            put(&mut out, index - 2, "seta");
            put(&mut out, index, "voltar");
        }
    }
    if matches!(at(0), "olhe" | "olha" | "fole" | "fale" | "pole" | "ole" | "hole") && at(1) == "para" && matches!(at(2), "baixo" | "cima") && words.len() == 3 {
        put(&mut out, 0, "Role");
    }
    if matches!(at(0), "fique" | "flique" | "crick" | "glic") && matches!(at(1), "em" | "no" | "na" | "nesse" | "nessa") && words.len() > 2 {
        put(&mut out, 0, "Clique");
    }
    if matches!(at(0), "apro" | "abro" | "abrou" | "abrau" | "abriu" | "abri") && words.len() > 1 && words.len() < 6 {
        put(&mut out, 0, "Abra");
    }
    if matches!(at(0), "rod" | "rode" | "roda" | "hole" | "rolle" | "roli" | "role" | "rol") && plain.iter().any(|word| matches!(word.as_str(), "baixo" | "cima")) {
        put(&mut out, 0, "Role");
    }
    if matches!(at(0), "clic" | "click" | "clik" | "clicke" | "crique" | "chique" | "critique" | "clico") && words.len() > 1 {
        put(&mut out, 0, "Clique");
    }
    // "Minimize o cloud", "abra a janela do Clau".
    const HANDLE: [&str; 24] = [
        "minimize",
        "minimiza",
        "maximize",
        "maximiza",
        "abra",
        "abre",
        "feche",
        "fecha",
        "mostre",
        "mostra",
        "traga",
        "traz",
        "mova",
        "move",
        "use",
        "o",
        "a",
        "do",
        "da",
        "janela",
        "tela",
        "programa",
        "no",
        "aplicativo",
    ];
    if let Some(index) = plain.iter().position(|word| matches!(word.as_str(), "cloud" | "claud" | "clau" | "clode" | "claude" | "cloudy" | "claudi" | "clod" | "klaud")).filter(|index| *index > 0) {
        if plain[..index].iter().all(|word| HANDLE.contains(&word.as_str())) && at(index + 1) != "flare" {
            put(&mut out, index, "Claude");
        }
    }
    for (index, word) in plain.iter().enumerate() {
        if matches!(word.as_str(), "utub" | "iutube" | "youtub" | "iutub" | "yutube") {
            put(&mut out, index, "YouTube");
        }
        if matches!(word.as_str(), "whtapp" | "watzap" | "zapzap" | "whatsap" | "watsapp" | "wattsapp" | "uatsap") {
            put(&mut out, index, "WhatsApp");
        }
    }
    let out = out.join(" ");
    if local::request(&out).is_some() {
        return out;
    }
    // One letter of difference in the verb, when with it the request is whole.
    const VERBS: [&str; 22] = [
        "feche",
        "abra",
        "clique",
        "volte",
        "pesquise",
        "escreva",
        "copie",
        "envie",
        "minimize",
        "maximize",
        "mostre",
        "traga",
        "desca",
        "suba",
        "atualize",
        "recarregue",
        "aceite",
        "recuse",
        "procure",
        "selecione",
        "aumente",
        "diminua",
    ];
    if words.len() > 1 && !VERBS.contains(&at(0)) {
        for verb in VERBS.iter().filter(|verb| crate::places::akin(at(0), verb)) {
            let other = std::iter::once(*verb).chain(out.split(' ').skip(1)).collect::<Vec<_>>().join(" ");
            if local::request(&other).is_some() {
                return other;
            }
        }
    }
    out
}

/// "Close the tab" is "feche a aba". Only when the person allowed English.
pub fn english(text: &str) -> Option<String> {
    if !ENGLISH.load(Ordering::Relaxed) {
        return None;
    }
    translate(text)
}

fn translate(text: &str) -> Option<String> {
    let clean = normalize(text);
    let mut clean = clean.as_str();
    for start in ["please ", "can you ", "could you ", "hey ", "ok ", "now "] {
        clean = clean.strip_prefix(start).unwrap_or(clean);
    }
    let clean = clean.strip_suffix(" please").unwrap_or(clean);
    let whole = match clean {
        "close the tab" | "close tab" | "close this tab" => "feche a aba",
        "close all tabs" => "feche todas as abas",
        "new tab" | "open a new tab" | "open new tab" | "open a tab" => "nova aba",
        "next tab" => "próxima aba",
        "previous tab" => "aba anterior",
        "reopen the tab" | "reopen tab" => "reabra a aba",
        "scroll down" | "down" | "page down" => "role para baixo",
        "scroll up" | "up" | "page up" => "role para cima",
        "go back" | "back" => "volte",
        "refresh" | "reload" | "refresh the page" | "reload the page" => "recarregue",
        "stop" | "cancel" => "pare",
        "pause" => "pausa",
        "continue" | "go on" => "continue",
        "minimize everything" | "minimize all" | "show desktop" => "minimize tudo",
        "paste" | "paste it" | "paste here" => "cole aqui",
        "copy the link" | "copy link" | "copy the page link" => "copie o link da página",
        "close the popup" | "close the pop up" | "close popup" => "feche o pop-up",
        "accept cookies" | "accept the cookies" => "aceite os cookies",
        "reject cookies" | "reject the cookies" => "recuse os cookies",
        "send" | "send it" => "envie",
        "what time is it" => "que horas são",
        "take a screenshot" | "screenshot" => "tire um print",
        "volume up" | "turn it up" => "aumente o volume",
        "volume down" | "turn it down" => "diminua o volume",
        "mute" => "mudo",
        "lock the computer" | "lock my computer" => "bloqueie o computador",
        _ => "",
    };
    if !whole.is_empty() {
        return Some(whole.into());
    }
    const ORDERS: [(&str, &str); 5] = [("first ", "primeiro"), ("second ", "segundo"), ("third ", "terceiro"), ("fourth ", "quarto"), ("fifth ", "quinto")];
    // The words of the person keep their letters: a name is written as it is.
    let kept = |size: usize| {
        let words: Vec<&str> = text.split_whitespace().collect();
        words[words.len().saturating_sub(size)..].join(" ").trim_end_matches(['.', '!', '?', ',']).to_string()
    };
    let rest = |starts: &[&str]| starts.iter().find_map(|start| clean.strip_prefix(start)).filter(|rest| !rest.is_empty());
    if let Some(what) = rest(&["click the ", "click on the ", "open the "]) {
        for (order, said) in ORDERS {
            if let Some(thing) = what.strip_prefix(order) {
                let thing = if thing.starts_with("video") { "vídeo" } else { "resultado" };
                return Some(format!("clique no {said} {thing}"));
            }
        }
    }
    if let Some(what) = rest(&["type ", "write "]) {
        let (_, field) = what.rsplit_once(" in the ").or_else(|| what.rsplit_once(" in "))?;
        let words = kept(what.split(' ').count());
        let lower = words.to_lowercase();
        let end = lower.rfind(" in ")?;
        return Some(format!("escreva {} no campo {}", words.get(..end)?, field.trim_end_matches(" field")));
    }
    let (verb, what) = [
        ("pesquise por", &["search for ", "search ", "google ", "look up "][..]),
        ("clique em", &["click on the ", "click on ", "click the ", "click ", "press the ", "press "]),
        ("minimize", &["minimize the ", "minimize "]),
        ("traga", &["bring the ", "bring ", "show me the ", "show me ", "show the ", "show ", "switch to the ", "switch to "]),
        ("abra a conversa com", &["open the chat with ", "open chat with ", "open the conversation with "]),
        ("abra", &["open the ", "open ", "launch ", "go to the ", "go to "]),
        ("feche", &["close the ", "close "]),
    ]
    .into_iter()
    .find_map(|(verb, starts)| Some((verb, rest(starts)?)))?;
    let what = kept(what.split(' ').count());
    let what = if verb == "feche" { what.strip_suffix(" tab").map(|name| format!("a aba do {name}")).unwrap_or(what) } else { what };
    Some(format!("{verb} {what}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_right_what_was_heard_wrong() {
        for (heard, meant) in [
            ("Fecha essa arma.", "Fecha essa aba."),
            ("feixe, aba", "Feche aba"),
            ("6, esse pop-up.", "Feche esse pop-up."),
            ("Fecha a Bda Amazon.", "Fecha a aba da Amazon."),
            ("clique na seção de votar", "clique na seta de voltar"),
            ("Clique na sete de volta.", "Clique na seta de voltar."),
            ("Fecha sábado a notícia.", "Fecha a aba da notícia."),
            ("Minimize o cloud.", "Minimize o Claude."),
            ("Abra o cloud.", "Abra o Claude."),
            ("Mova a janela do Clau para a tela 2", "Mova a janela do Claude para a tela 2"),
            ("Rod para baixo.", "Role para baixo."),
            ("Olhe para baixo.", "Role para baixo."),
            ("Fique em conferir serviços.", "Clique em conferir serviços."),
            ("Abra utub.", "Abra YouTube."),
            ("Abre o Whtapp.", "Abre o WhatsApp."),
            ("Atualise a página", "atualize a página"),
        ] {
            assert_eq!(mend(heard), meant, "{heard}");
        }
        for right in [
            "Abra a pasta Alma",
            "Clique em Seção de votos",
            "Fecha a janela",
            "Escreva peixe no campo Busca",
            "Seis e meia",
            "A arma do jogo",
            "Volta para a aba do Gmail",
            "Pesquise por the news",
            "Olhe para baixo da mesa",
            "Fique aqui",
        ] {
            assert_eq!(mend(right), right);
        }
    }

    #[test]
    fn english_becomes_the_same_commands() {
        let command = |text: &str| local::request(&translate(text)?).map(|request| request.command);
        for (said, plain) in [
            ("Close the tab.", "feche a aba"),
            ("Open YouTube", "abra o YouTube"),
            ("Please scroll down", "role para baixo"),
            ("Search for The News.", "pesquise por The News"),
            ("Click on Send", "clique em send"),
            ("Click the second result", "clique no segundo resultado"),
            ("Minimize everything", "minimize tudo"),
            ("Open the chat with John", "abra a conversa com John"),
            ("Type Hello John in the search field", "escreva Hello John no campo search"),
        ] {
            assert!(command(said).is_some(), "{said}");
            assert_eq!(command(said), local::request(plain).map(|request| request.command), "{said}");
        }
        for other in ["feche a aba", "clique em Enviar", "what do you think about this"] {
            assert_eq!(translate(other), None, "{other}");
        }
    }
}
