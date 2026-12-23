//! Short commands that need no model: they run at once and work without a plan.
use ossk_core_types::Observation;
use ossk_policy::dictionary::normalize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Stop,
    Open(String),
    Click(String),
    Scroll { down: bool, amount: u32 },
    Key(&'static str),
}

/// Only whole and simple requests. Everything else goes to the model.
pub fn parse(text: &str) -> Option<Command> {
    let clean = normalize(text);
    let clean = clean.strip_prefix("por favor ").unwrap_or(&clean);
    let clean = clean.strip_suffix(" por favor").unwrap_or(clean);
    match clean {
        "pare" | "parar" | "para" | "para tudo" | "pare tudo" | "cancela" | "cancelar" | "stop" => return Some(Command::Stop),
        "role para baixo" | "rolar para baixo" | "rola para baixo" | "desce" | "desca" | "descer" | "para baixo" | "desce a pagina" => return Some(Command::Scroll { down: true, amount: 5 }),
        "role para cima" | "rolar para cima" | "rola para cima" | "sobe" | "suba" | "subir" | "para cima" | "sobe a pagina" => return Some(Command::Scroll { down: false, amount: 5 }),
        "voltar" | "volta" | "volte" | "pagina anterior" => return Some(Command::Key("alt+esquerda")),
        "fim da pagina" | "ir para o fim" => return Some(Command::Key("end")),
        "inicio da pagina" | "ir para o inicio" | "topo da pagina" => return Some(Command::Key("home")),
        _ => {}
    }
    let words: Vec<&str> = clean.split(' ').collect();
    // Two requests in one sentence need the model.
    if words.len() > 7 || words.iter().any(|w| matches!(*w, "e" | "depois" | "entao" | "se" | "quando" | "nao")) || text.contains(',') {
        return None;
    }
    let rest = |skip: usize| {
        let mut rest = &words[skip..];
        while matches!(rest.first(), Some(&("o" | "a" | "os" | "as" | "no" | "na" | "em" | "programa" | "aplicativo" | "app" | "botao"))) {
            rest = &rest[1..];
        }
        (!rest.is_empty()).then(|| rest.join(" "))
    };
    match *words.first()? {
        "abrir" | "abra" | "abre" | "abri" => rest(1).map(Command::Open),
        "clicar" | "clique" | "clica" | "clic" | "clico" | "cliquei" | "clickei" => rest(1).map(Command::Click),
        _ => None,
    }
}

/// In the open microphone a loose word is noise, unless it is a command.
pub fn worth(text: &str) -> bool {
    let clean = normalize(text);
    let words = clean.split(' ').filter(|word| !matches!(*word, "" | "ah" | "eh" | "hum" | "hm" | "uh" | "oh" | "ne" | "ta" | "ok" | "tipo" | "entao")).count();
    words >= 2 || parse(text).is_some()
}

/// The only control with exactly this name. Two or none: let the model decide.
pub fn find(observation: &Observation, name: &str) -> Option<usize> {
    let mut found = observation.elements.iter().enumerate().filter(|(_, e)| e.role != "Text" && normalize(&e.name) == name);
    let first = found.next()?.0;
    found.next().is_none().then_some(first)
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
        for text in ["", "abrir", "abra o chrome e pesquise gatos", "não clique em enviar", "escreva um e-mail para a Ana", "abra o Word, depois salve", "clique"] {
            assert_eq!(parse(text), None, "{text}");
        }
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
