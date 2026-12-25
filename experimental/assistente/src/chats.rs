//! Messages of a conversation in WhatsApp: which ones to erase, and where each one is on
//! the screen. The acts are of the agent.
use ossk_core_types::{AccessibleElement, Observation};
use ossk_policy::dictionary::normalize;

/// The messages that the person wants to erase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Which {
    /// The last ones of the conversation.
    Last(usize),
    /// What the assistant sent the last time.
    Sent,
    /// What the assistant sent about something.
    About(Vec<String>),
    /// The ones that have one of these pieces.
    Pieces(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Erase {
    pub which: Which,
    /// Only here, and not for the others.
    pub only_me: bool,
}

/// "Apague as últimas 3 mensagens", "apague tudo que você mandou sobre as notas".
pub fn parse(text: &str) -> Option<Erase> {
    // "... Não foi assim que eu disse." is not part of the order.
    let first = text.split(['.', '!', ';']).find(|part| !part.trim().is_empty())?;
    let clean = normalize(first);
    let words: Vec<&str> = clean.split(' ').collect();
    if !matches!(words[0], "apague" | "apaga" | "apagar" | "exclua" | "exclui" | "excluir" | "delete" | "deleta" | "deletar" | "remova" | "remove") || words.len() > 22 {
        return None;
    }
    let at = |list: &[&str]| words.iter().position(|word| list.contains(word));
    let sent = words.windows(2).any(|pair| pair[0] == "voce" && matches!(pair[1], "mandou" | "enviou" | "colou" | "digitou" | "escreveu" | "postou"));
    let said = at(&["mensagem", "mensagens"]).is_some();
    if !(said || sent) || at(&["conversa", "conversas", "email", "emails", "nao", "arquivo", "arquivos"]).is_some() {
        return None;
    }
    let only_me = clean.contains("so para mim") || clean.contains("somente para mim") || clean.contains("apenas para mim");
    const NUMBERS: [&str; 11] = ["", "uma", "duas", "tres", "quatro", "cinco", "seis", "sete", "oito", "nove", "dez"];
    let count = words.iter().find_map(|word| word.parse::<usize>().ok().or_else(|| NUMBERS.iter().position(|name| name == word))).filter(|n| (1..=50).contains(n));
    let last = at(&["ultima", "ultimas", "ultimo", "ultimos"]).is_some();
    let which = if let Some(start) = at(&["sobre"]).filter(|_| sent) {
        let about: Vec<String> = words[start + 1..]
            .iter()
            .filter(|word| word.len() > 3 && !matches!(**word, "essas" | "esses" | "essa" | "esse" | "aquela" | "aquelas" | "aqui" | "grupo" | "para" | "mim" | "todos"))
            .map(|word| (*word).to_string())
            .collect();
        if about.is_empty() { Which::Sent } else { Which::About(about) }
    } else {
        match (last, count) {
            (true, Some(count)) => Which::Last(count),
            (true, None) if words.contains(&"ultima") => Which::Last(1),
            _ if sent => Which::Sent,
            _ if matches!(words[1..], ["essa" | "esta" | "a", "mensagem"]) => Which::Last(1),
            _ => return None,
        }
    };
    Some(Erase { which, only_me })
}

/// What was sent, and the request that it was for.
pub type Record = (String, String);

/// The pieces of text to look for in the conversation.
pub fn pieces(which: &Which, sent: &[Record]) -> Vec<String> {
    let lines = |text: &str| text.lines().map(normalize).filter(|line| line.chars().count() > 3).map(|line| line.chars().take(70).collect()).collect::<Vec<String>>();
    match which {
        Which::Last(_) => Vec::new(),
        Which::Sent => sent.last().map(|(_, text)| lines(text)).unwrap_or_default(),
        Which::About(words) => {
            // "Seguradoras" is also "seguradora".
            let about = |text: &str| {
                let clean = normalize(text);
                words.iter().any(|word| clean.contains(word.trim_end_matches('s')))
            };
            sent.iter().filter(|(asked, text)| about(asked) || about(text)).flat_map(|(_, text)| lines(text)).collect()
        }
        Which::Pieces(list) => list.iter().flat_map(|text| lines(text)).collect(),
    }
}

fn is_box(e: &AccessibleElement) -> bool {
    let clean = normalize(&e.name);
    e.role == "CheckBox" || clean.starts_with("caixa de selecao") || clean.starts_with("checkbox")
}

pub fn selecting(o: &Observation) -> bool {
    o.elements.iter().any(is_box)
}

fn ticked(e: &AccessibleElement) -> bool {
    let clean = format!(" {} ", normalize(&e.name));
    clean.contains(" marcada ") || clean.contains(" checked ")
}

/// How many are ticked, by the bar of the page ("3 selecionadas") or by the boxes.
pub fn selected(o: &Observation) -> usize {
    told(o).unwrap_or_else(|| o.elements.iter().filter(|e| is_box(e) && ticked(e)).count())
}

/// What the bar says.
pub fn told(o: &Observation) -> Option<usize> {
    o.elements.iter().find_map(|e| {
        let clean = normalize(&e.name);
        let (count, word) = clean.split_once(' ')?;
        (word.starts_with("selecionad") || word == "selected").then(|| count.parse().ok()).flatten()
    })
}

/// Whether this text of the screen is the message. A short piece has to begin it: "feito"
/// is inside of too many others.
fn same(clean: &str, piece: &str) -> bool {
    let clean = clean.strip_prefix("voce ").unwrap_or(clean);
    clean.starts_with(piece) || (piece.chars().count() >= 12 && clean.contains(piece)) || (clean.chars().count() > 12 && piece.starts_with(clean))
}

/// Whether the whole list was seen: each piece is in some row.
pub fn all_seen(o: &Observation, pieces: &[String], seen: &mut Vec<String>) -> bool {
    for piece in pieces {
        if !seen.contains(piece) && o.elements.iter().any(|e| !is_box(e) && same(&normalize(&e.name), piece)) {
            seen.push(piece.clone());
        }
    }
    seen.len() >= pieces.iter().collect::<std::collections::HashSet<_>>().len()
}

/// The boxes to tick: the row of each one has a piece of the text, or it is one of the
/// last. From the top to the bottom.
pub fn boxes(o: &Observation, which: &Which, pieces: &[String]) -> Vec<usize> {
    let mut list: Vec<usize> = (0..o.elements.len()).filter(|index| is_box(&o.elements[*index]) && o.elements[*index].bounds.height > 0).collect();
    list.sort_by_key(|index| o.elements[*index].bounds.y);
    list.dedup_by_key(|index| o.elements[*index].bounds.y);
    if let Which::Last(count) = which {
        list.retain(|index| !ticked(&o.elements[*index]));
        list.drain(..list.len().saturating_sub(*count));
        return list;
    }
    let middle = |e: &AccessibleElement| e.bounds.y + e.bounds.height as i32 / 2;
    list.retain(|index| {
        let this = &o.elements[*index];
        let row = middle(this);
        // What holds the whole list also crosses this line, and says nothing about it.
        let others = list_middles(o, *index);
        o.elements.iter().enumerate().filter(|(at, e)| at != index && !is_box(e) && !e.name.trim().is_empty()).any(|(_, e)| {
            let (top, bottom) = (e.bounds.y, e.bounds.y + e.bounds.height as i32);
            let beside = top <= row && row <= bottom && e.bounds.x + e.bounds.width as i32 > this.bounds.x;
            beside && !others.iter().any(|other| top <= *other && *other <= bottom) && {
                let clean = normalize(&e.name);
                pieces.iter().any(|piece| same(&clean, piece))
            }
        })
    });
    list.into_iter().filter(|index| !ticked(&o.elements[*index])).collect()
}

fn list_middles(o: &Observation, not: usize) -> Vec<i32> {
    let here = o.elements[not].bounds.y;
    o.elements.iter().filter(|e| is_box(e) && (e.bounds.y - here).abs() > 4).map(|e| e.bounds.y + e.bounds.height as i32 / 2).collect()
}

fn named(o: &Observation, names: &[&str]) -> Vec<usize> {
    o.elements.iter().enumerate().filter(|(_, e)| e.role != "Text" && e.bounds.width > 0 && names.contains(&normalize(&e.name).as_str())).map(|(index, _)| index).collect()
}

/// The menu of the conversation that is open, and not the one of the list at the left.
pub fn menu(o: &Observation) -> Option<usize> {
    let list = named(o, &["mais opcoes", "menu", "more options"]);
    let right = list.iter().map(|index| o.elements[*index].bounds.x).max()?;
    // At the right side; between two there, the lower one is of the conversation.
    list.into_iter().filter(|index| o.elements[*index].bounds.x > right - 120).max_by_key(|index| o.elements[*index].bounds.y)
}

pub fn select(o: &Observation) -> Option<usize> {
    named(o, &["selecionar mensagens", "select messages"]).first().copied()
}

const ERASE: [&str; 10] = ["apagar", "apagar mensagens", "apagar mensagem", "excluir", "excluir mensagens", "excluir mensagem", "deletar", "delete", "delete messages", "delete message"];

pub fn eraser(o: &Observation) -> Option<usize> {
    named(o, &ERASE).into_iter().max_by_key(|index| o.elements[*index].bounds.y)
}

/// The button that confirms. `before` is the one that opened the question.
pub fn confirm(o: &Observation, before: &str, only_me: bool) -> Option<usize> {
    let all = named(o, &["apagar para todos", "excluir para todos", "delete for everyone"]).first().copied();
    let me = named(o, &["apagar para mim", "excluir para mim", "delete for me"]).first().copied();
    let (first, second) = if only_me { (me, all.filter(|_| false)) } else { (all, me) };
    first.or(second).or_else(|| if all.or(me).is_some() { None } else { named(o, &ERASE).into_iter().find(|index| o.elements[*index].id != before) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ossk_core_types::{Rect, WindowRef};

    fn screen(list: &[(&str, &str, i32, i32, u32, u32)]) -> Observation {
        let element = |(i, (role, name, x, y, width, height)): (usize, &(&str, &str, i32, i32, u32, u32))| AccessibleElement {
            id: i.to_string(),
            role: (*role).into(),
            name: (*name).into(),
            bounds: Rect { x: *x, y: *y, width: *width, height: *height },
        };
        Observation {
            id: "o".into(),
            window: WindowRef { id: "w".into(), title: "WhatsApp".into(), process: "chrome.exe".into() },
            elements: list.iter().enumerate().map(element).collect(),
            capabilities: vec![],
        }
    }

    #[test]
    fn understands_which_messages() {
        let which = |text: &str| parse(text).map(|erase| erase.which);
        assert_eq!(which("Apague todos os que você mandou aí sobre essas seguradoras. Não foi assim que eu disse."), Some(Which::About(vec!["seguradoras".into()])));
        assert_eq!(which("apague as últimas 3 mensagens"), Some(Which::Last(3)));
        assert_eq!(which("Apaga as duas últimas mensagens"), Some(Which::Last(2)));
        assert_eq!(which("apague a última mensagem"), Some(Which::Last(1)));
        assert_eq!(which("Exclua as mensagens que você enviou"), Some(Which::Sent));
        assert!(parse("apague a última mensagem só para mim").unwrap().only_me);
        for other in ["apague todas as mensagens", "apague a conversa", "apague esse e-mail", "não apague as mensagens que você enviou", "apague as mensagens da Ana", "apague o arquivo"] {
            assert_eq!(parse(other), None, "{other}");
        }
    }

    #[test]
    fn finds_the_boxes_of_what_was_sent() {
        let sent = vec![("resuma a notícia".to_string(), "Resumo: choveu".to_string()), ("um resumo de cada loja".into(), "Notas do mês\nLOJA A: 9 itens\nLOJA B: 2 itens".into())];
        let pieces = pieces(&Which::About(vec!["lojas".into()]), &sent);
        assert_eq!(pieces, ["notas do mes", "loja a 9 itens", "loja b 2 itens"]);
        let o = screen(&[
            ("Group", "conversa com loja a 9 itens", 100, 0, 900, 900),
            ("Button", "Mais opções", 1300, 100, 30, 30),
            ("Button", "Mais opções", 570, 200, 30, 30),
            ("Button", "Mais opções", 1330, 200, 30, 30),
            ("CheckBox", "Caixa de seleção, desmarcada,", 110, 210, 20, 20),
            ("Text", "Resumo: choveu", 600, 200, 200, 40),
            ("CheckBox", "Caixa de seleção, desmarcada,", 110, 260, 20, 20),
            ("Text", "Notas do mês", 600, 250, 200, 40),
            ("CheckBox", "Caixa de seleção, marcada,", 110, 310, 20, 20),
            ("Text", "LOJA A: 9 itens", 600, 300, 200, 40),
            ("CheckBox", "Caixa de seleção, desmarcada,", 110, 360, 20, 20),
            ("Text", "LOJA B: 2 itens 00:09", 600, 350, 200, 40),
            ("Button", "Apagar", 900, 800, 40, 40),
        ]);
        assert_eq!(boxes(&o, &Which::Sent, &pieces), [6, 10], "the one that is ticked stays");
        assert_eq!(boxes(&o, &Which::Last(2), &[]), [6, 10], "two more besides the ticked one");
        assert_eq!(selected(&o), 1);
        assert!(all_seen(&o, &pieces, &mut Vec::new()) && !all_seen(&o, &["outra coisa".into()], &mut Vec::new()));
        assert!(same("voce feito 00 09", "feito") && !same("ficou bem feito", "feito"));
        assert_eq!((menu(&o), eraser(&o), selecting(&o)), (Some(3), Some(12), true));
        let ask = screen(&[("Button", "Apagar", 900, 800, 40, 40), ("Button", "Apagar para todos", 5, 5, 9, 9), ("Button", "Apagar para mim", 5, 20, 9, 9)]);
        assert_eq!((confirm(&ask, "0", false), confirm(&ask, "0", true)), (Some(1), Some(2)));
        let mine = screen(&[("Button", "Apagar", 900, 800, 40, 40), ("Button", "Apagar para mim", 5, 20, 9, 9)]);
        assert_eq!(confirm(&mine, "0", false), Some(1));
        assert_eq!(confirm(&screen(&[("Button", "Apagar", 9, 8, 4, 4)]), "0", false), None);
    }
}
