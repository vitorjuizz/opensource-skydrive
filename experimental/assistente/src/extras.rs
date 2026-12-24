//! What the person sets by voice for this computer: words to hear better, a name to call,
//! short names for requests, personal data for forms, and hours to run something.
use crate::grants::seal;
use crate::local;
use crate::places::sound;
use ossk_policy::dictionary::normalize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// When something runs by itself. The minute is counted from midnight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    /// Sunday is the first of the days.
    Days([bool; 7], u32),
    /// Seconds since 1970.
    Once(u64),
    Download,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errand {
    pub when: When,
    pub what: String,
    /// The last minute in which it ran, so that it does not run twice.
    pub ran: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extra {
    Word(String),
    NoWord(String),
    Words,
    /// Empty turns it off.
    Wake(String),
    Alias(String, String),
    Schedule(When, String),
    Schedules,
    NoSchedule(String),
    Data(String, String),
    NoData(String),
    AllData,
    Watch(String),
    Report,
    History,
    NoHistory,
    Update,
    Phone,
    NoPhone,
    /// The extension of Chrome: how to turn it on, or whether it is.
    Extension,
    /// Only what needs no model, or everything again.
    Alone(bool),
    /// How the person calls the assistant.
    Name(String),
    /// Only what comes after the name counts, or everything.
    ByName(bool),
    /// Something that does not go in, and why.
    Refused(&'static str),
}

/// The local clock: seconds since 1970, day of the week and minute of the day.
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    pub now: u64,
    pub day: usize,
    pub minute: u32,
}

fn number(word: &str) -> Option<u32> {
    const NAMES: [&str; 24] = [
        "zero",
        "uma",
        "duas",
        "tres",
        "quatro",
        "cinco",
        "seis",
        "sete",
        "oito",
        "nove",
        "dez",
        "onze",
        "doze",
        "treze",
        "catorze",
        "quinze",
        "dezesseis",
        "dezessete",
        "dezoito",
        "dezenove",
        "vinte",
        "vinte e uma",
        "vinte e duas",
        "vinte e tres",
    ];
    word.parse().ok().or_else(|| NAMES.iter().position(|name| *name == word).map(|n| n as u32)).or(match word {
        "um" => Some(1),
        "dois" => Some(2),
        "trinta" => Some(30),
        "meia" => Some(30),
        "quarenta" => Some(40),
        "cinquenta" => Some(50),
        _ => None,
    })
}

/// "8h30", "8 e meia", "15 horas", "8:05". Gives the minute and how many words it took.
fn hour(words: &[&str]) -> Option<(u32, usize)> {
    let first = words.first()?;
    if matches!(*first, "meio" | "meia") && matches!(words.get(1), Some(&("dia" | "noite"))) {
        return Some((if *first == "meio" { 720 } else { 0 }, 2));
    }
    let (hour, mut minute, mut used) = match first.split_once('h') {
        Some((hour, minute)) => (hour.parse().ok()?, if minute.is_empty() { 0 } else { minute.parse().ok()? }, 1),
        None => (number(first)?, 0, 1),
    };
    if matches!(words.get(used), Some(&("horas" | "hora" | "h"))) {
        used += 1;
    }
    if words.get(used) == Some(&"e") {
        if let Some(more) = words.get(used + 1).and_then(|word| number(word)).filter(|more| *more < 60) {
            (minute, used) = (more, used + 2);
        }
    } else if !first.contains('h') {
        // "8:05" arrives as two numbers.
        if let Some(more) = words.get(used).filter(|word| word.len() == 2).and_then(|word| word.parse::<u32>().ok()).filter(|more| *more < 60) {
            (minute, used) = (more, used + 1);
        }
    }
    if words.get(used) == Some(&"da") && matches!(words.get(used + 1), Some(&("manha" | "tarde" | "noite"))) {
        let late = words[used + 1] != "manha" && hour < 12;
        return (hour < 24 && minute < 60).then_some(((hour + if late { 12 } else { 0 }) * 60 + minute, used + 2));
    }
    (hour < 24 && minute < 60).then_some((hour * 60 + minute, used))
}

/// The words of the person after the first `count` words.
fn tail(text: &str, count: usize) -> String {
    let mut seen = 0;
    let mut rest = text;
    while seen < count {
        let trimmed = rest.trim_start();
        let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
        // "8:05" is one word that counts as two.
        seen += normalize(&trimmed[..end]).split(' ').filter(|word| !word.is_empty()).count();
        rest = &trimmed[end..];
        if rest.is_empty() {
            break;
        }
    }
    rest.trim().trim_matches([',', '.', ':', ' ']).into()
}

/// "Me lembre de ligar para a Ana": only said, at the hour.
pub fn reminder(text: &str) -> Option<String> {
    let clean = normalize(text);
    ["me lembre", "me lembra", "me avise", "me avisa", "lembrar", "lembre"].iter().find(|start| clean.starts_with(&format!("{start} "))).map(|start| {
        let rest = tail(text, start.split(' ').count());
        let rest = ["de ", "que ", "para "].iter().find_map(|word| rest.strip_prefix(word)).unwrap_or(&rest);
        rest.to_string()
    })
}

/// Talk that only has an hour in it is not something to do.
fn doable(what: &str) -> bool {
    reminder(what).is_some() || local::request(what).is_some() || local::orders(what) || ["rode ", "roda ", "execute ", "faca "].iter().any(|start| normalize(what).starts_with(start))
}

fn schedule(text: &str, clock: Clock) -> Option<Extra> {
    let clean = normalize(text);
    let words: Vec<&str> = clean.split(' ').collect();
    for start in [
        "quando baixar um arquivo",
        "quando eu baixar um arquivo",
        "toda vez que baixar um arquivo",
        "toda vez que eu baixar um arquivo",
        "sempre que baixar um arquivo",
        "sempre que eu baixar um arquivo",
    ] {
        if clean.starts_with(start) {
            let what = tail(text, start.split(' ').count());
            return doable(&what).then_some(Extra::Schedule(When::Download, what));
        }
    }
    if let ["daqui", "a" | "ha", count, unit, ..] = words[..] {
        let size = match unit {
            "minuto" | "minutos" => 60,
            "hora" | "horas" => 3_600,
            _ => return None,
        };
        let what = tail(text, 4);
        return doable(&what).then_some(Extra::Schedule(When::Once(clock.now + u64::from(number(count)?) * size), what));
    }
    const DAYS: [&str; 7] = ["domingo", "segunda", "terca", "quarta", "quinta", "sexta", "sabado"];
    let (mut days, mut at) = ([false; 7], 0);
    match words[..] {
        ["todo", "dia", ..] | ["todos", "os", "dias", ..] => (days, at) = ([true; 7], if words[0] == "todo" { 2 } else { 3 }),
        ["em", "dias", "uteis", ..] | ["nos", "dias", "uteis", ..] => {
            days[1..6].fill(true);
            at = 3;
        }
        ["toda" | "todo", day, ..] => {
            days[DAYS.iter().position(|name| *name == day)?] = true;
            at = 2;
            if words.get(at) == Some(&"feira") {
                at += 1;
            }
        }
        _ => {}
    }
    if at == 2 && words.get(2) == Some(&"util") {
        days = [false, true, true, true, true, true, false];
        at = 3;
    }
    if !matches!(words.get(at), Some(&("as" | "a" | "ao"))) {
        return None;
    }
    let (minute, used) = hour(&words[at + 1..])?;
    let what = tail(text, at + 1 + used);
    if what.is_empty() {
        return None;
    }
    if !doable(&what) {
        return None;
    }
    let when = if at > 0 {
        When::Days(days, minute)
    } else {
        // Today, or tomorrow when the hour is gone.
        let wait = (minute + 1_440 - clock.minute) % 1_440;
        When::Once(clock.now - clock.now % 60 + u64::from(if wait == 0 { 1_440 } else { wait }) * 60)
    };
    Some(Extra::Schedule(when, what))
}

/// What a page may ask that the person never tells to a program.
const SECRETS: [&str; 9] = ["senha", "codigo", "cartao", "cvv", "pin", "token", "password", "seguranca", "chave"];

pub fn parse(text: &str, clock: Clock) -> Option<Extra> {
    let text = local::light(text).trim_end_matches(['.', '!', '?']);
    let clean = normalize(text);
    let count = |start: &str| start.split(' ').count();
    let after = |starts: &[&str]| starts.iter().find(|start| clean.starts_with(&format!("{start} "))).map(|start| tail(text, count(start)));
    match clean.as_str() {
        "quais palavras voce conhece" | "mostre o vocabulario" | "qual e o vocabulario" => return Some(Extra::Words),
        "quais sao os horarios" | "mostre os horarios" | "quais sao os agendamentos" | "mostre os agendamentos" => return Some(Extra::Schedules),
        "quais sao os meus dados" | "mostre os meus dados" | "quais dados voce tem" => return Some(Extra::AllData),
        "gere o relatorio de falha" | "gerar relatorio de falha" | "relatorio de falha" | "gere um relatorio de falha" | "salve a conversa" | "exporte a conversa" => return Some(Extra::Report),
        "mostre o historico" | "abra o historico" | "o que voce fez hoje" => return Some(Extra::History),
        "apague o historico" | "limpe o historico" => return Some(Extra::NoHistory),
        "atualize o assistente" | "tem versao nova" | "procure atualizacao" | "instale a atualizacao" => return Some(Extra::Update),
        "conecte o celular" | "conectar o celular" | "conecte meu celular" => return Some(Extra::Phone),
        "desconecte o celular" | "desconectar o celular" | "desligue o celular" => return Some(Extra::NoPhone),
        "instale a extensao"
        | "instale a extensao do chrome"
        | "ligue a extensao"
        | "ative a extensao"
        | "ative a extensao do chrome"
        | "a extensao esta ligada"
        | "a extensao esta ativa"
        | "extensao" => {
            return Some(Extra::Extension);
        }
        "trabalhe sem ia" | "nao use a ia" | "nao use ia" | "desligue a ia" | "modo sem ia" | "use so comandos" | "economize a ia" => return Some(Extra::Alone(true)),
        "volte a usar a ia" | "use a ia" | "ligue a ia" | "pode usar a ia" | "modo com ia" => return Some(Extra::Alone(false)),
        "so responda quando eu chamar"
        | "so responda quando eu te chamar"
        | "so ouca quando eu chamar"
        | "so ouca quando eu te chamar"
        | "ouca so pelo nome"
        | "so atenda pelo nome"
        | "atenda so pelo nome" => {
            return Some(Extra::ByName(true));
        }
        "ouvir tudo" | "ouvir sempre" | "fique ouvindo sempre" | "ouca sempre" | "ouca tudo" | "pode ouvir sempre" => return Some(Extra::ByName(false)),
        "desligue a palavra de ativacao" | "tire a palavra de ativacao" | "pode ouvir tudo" => return Some(Extra::Wake(String::new())),
        _ => {}
    }
    if let Some(word) = after(&["adicione ao vocabulario", "coloque no vocabulario", "aprenda a palavra", "aprenda o nome", "guarde a palavra", "guarde o nome"]) {
        return Some(Extra::Word(word));
    }
    if let Some(word) = after(&["tire do vocabulario", "remova do vocabulario", "esqueca a palavra", "esqueca o nome"]) {
        return Some(Extra::NoWord(word));
    }
    if let Some(name) = after(&[
        "mude seu nome para",
        "mude o seu nome para",
        "troque seu nome para",
        "seu nome agora e",
        "seu novo nome e",
        "seu nome vai ser",
        "voce agora se chama",
        "agora voce se chama",
        "quero te chamar de",
        "vou te chamar de",
        "vou chamar voce de",
    ]) {
        let short = name.split(' ').count() <= 3 && (3..=24).contains(&name.chars().count()) && name.chars().all(|c| c.is_alphanumeric() || c == ' ');
        return Some(if short { Extra::Name(name) } else { Extra::Refused("escolha um nome de 3 a 24 letras") });
    }
    if let Some(word) = after(&["so obedeca quando eu disser", "so obedeca quando eu falar", "ligue a palavra de ativacao", "sua palavra de ativacao e"]) {
        return Some(if sound(&word).len() < 3 { Extra::Refused("escolha uma palavra com pelo menos 3 letras") } else { Extra::Wake(word) });
    }
    if let Some(name) = after(&["grave o que eu fizer como", "aprenda olhando a rotina", "grave a rotina olhando", "me observe e crie a rotina"]) {
        return Some(Extra::Watch(name));
    }
    if let Some(what) = after(&["cancele o horario", "apague o horario", "cancele o agendamento", "apague o agendamento"]) {
        return Some(Extra::NoSchedule(normalize(&what)));
    }
    if matches!(clean.as_str(), "cancele os horarios" | "apague os horarios" | "cancele os agendamentos" | "apague todos os agendamentos") {
        return Some(Extra::NoSchedule(String::new()));
    }
    if let Some(name) = after(&["esqueca meu", "esqueca minha", "apague meu dado", "apague o meu dado"]) {
        return Some(Extra::NoData(normalize(&name)));
    }
    if let Some(rest) = after(&["guarde meu", "guarde minha", "guarde o meu", "guarde a minha", "guarde que meu", "guarde que minha", "guarde que o meu", "guarde que a minha"]) {
        let (name, value) = rest.split_once(':').or(rest.split_once(" é "))?;
        let (name, value) = (normalize(name), value.trim().to_string());
        if name.is_empty() || value.is_empty() || name.split(' ').count() > 4 {
            return None;
        }
        let secret = name.split(' ').any(|word| SECRETS.contains(&word)) || crate::guard::has_card(&value);
        return Some(if secret { Extra::Refused("senha, código e cartão eu não guardo") } else { Extra::Data(name, value) });
    }
    if let Some(rest) = after(&["quando eu falar", "quando eu disser"]) {
        let marks = [" é ", " faça ", " quer dizer ", " significa "];
        let (at, mark) = marks.iter().filter_map(|mark| Some((rest.find(mark)?, *mark))).min()?;
        let (short, long) = (normalize(&rest[..at]), rest[at + mark.len()..].trim_start_matches("para ").trim().to_string());
        let fits = !short.is_empty() && short.split(' ').count() <= 4 && long.split(' ').count() <= 20 && normalize(&long) != short;
        return fits.then_some(Extra::Alias(short, long));
    }
    schedule(text, clock)
}

/// How a name sounds to a machine that writes it in many ways: "Max", "Macs" and "Maks".
fn loose(name: &str) -> String {
    sound(&normalize(name).replace('x', "ks"))
}

/// One letter of difference in a long name is the same name.
fn hears(said: &str, wanted: &str) -> bool {
    said == wanted || (wanted.len() >= 5 && said.len() >= 4 && crate::places::resembles(wanted, said) && said.split(' ').count() == wanted.split(' ').count())
}

/// Everything above, kept closed by Windows for the account of the person.
#[derive(Debug, Default)]
pub struct Kept {
    file: Option<PathBuf>,
    pub words: Vec<String>,
    pub wake: String,
    /// What the person calls the assistant. Empty is the one it was born with.
    pub name: String,
    pub aliases: Vec<(String, String)>,
    pub data: Vec<(String, String)>,
    pub errands: Vec<Errand>,
}

impl Kept {
    pub fn open(file: &Path) -> Self {
        let value = std::fs::read(file).ok().and_then(|data| seal::open(&data)).and_then(|text| serde_json::from_str::<Value>(&text).ok()).unwrap_or_default();
        let list = |name: &str| value[name].as_array().cloned().unwrap_or_default();
        let pairs = |name: &str| list(name).iter().filter_map(|pair| Some((pair[0].as_str()?.to_string(), pair[1].as_str()?.to_string()))).collect();
        let errand = |value: &Value| {
            let when = match value["tipo"].as_str()? {
                "dias" => {
                    let mut days = [false; 7];
                    value["dias"].as_array()?.iter().zip(&mut days).for_each(|(value, day)| *day = value.as_bool() == Some(true));
                    When::Days(days, value["minuto"].as_u64()? as u32)
                }
                "uma" => When::Once(value["hora"].as_u64()?),
                _ => When::Download,
            };
            Some(Errand { when, what: value["pedido"].as_str()?.into(), ran: value["rodou"].as_u64().unwrap_or(0) })
        };
        Self {
            file: Some(file.into()),
            words: list("palavras").iter().filter_map(|word| word.as_str().map(Into::into)).collect(),
            name: value["nome"].as_str().unwrap_or_default().into(),
            wake: value["ativacao"].as_str().unwrap_or_default().into(),
            aliases: pairs("apelidos"),
            data: pairs("dados"),
            errands: list("horarios").iter().filter_map(errand).collect(),
        }
    }

    pub fn save(&self) {
        let Some(file) = &self.file else { return };
        let errands: Vec<Value> = self
            .errands
            .iter()
            .map(|errand| match &errand.when {
                When::Days(days, minute) => json!({"tipo": "dias", "dias": days, "minuto": minute, "pedido": errand.what, "rodou": errand.ran}),
                When::Once(hour) => json!({"tipo": "uma", "hora": hour, "pedido": errand.what, "rodou": errand.ran}),
                When::Download => json!({"tipo": "baixou", "pedido": errand.what, "rodou": errand.ran}),
            })
            .collect();
        let value = json!({"palavras": self.words, "ativacao": self.wake, "nome": self.name, "apelidos": self.aliases, "dados": self.data, "horarios": errands});
        if let Some(data) = seal::close(&value.to_string()) {
            let _ = std::fs::write(file, data);
        }
    }

    /// Changes what is kept and tells it. What needs the window is left for it.
    pub fn apply(&mut self, extra: &Extra) -> Option<String> {
        let said = match extra {
            Extra::Refused(why) => format!("Não guardei: {why}."),
            Extra::Word(text) => {
                for word in text.split([',', ';']).flat_map(|part| part.split(" e ")).map(str::trim).filter(|word| word.chars().count() >= 3) {
                    self.words.retain(|old| sound(old) != sound(word));
                    self.words.push(word.into());
                }
                let extra = self.words.len().saturating_sub(200);
                self.words.drain(..extra);
                format!("Aprendi: {text}. Vou escrever assim quando ouvir algo com o mesmo som.")
            }
            Extra::NoWord(word) => {
                let size = self.words.len();
                self.words.retain(|old| sound(old) != sound(word));
                if self.words.len() < size { format!("Esqueci {word}.") } else { format!("{word} não está no vocabulário.") }
            }
            Extra::Words if self.words.is_empty() => "O vocabulário está vazio. Diga \"adicione ao vocabulário\" e o nome.".into(),
            Extra::Words => format!("Vocabulário: {}.", self.words.join(", ")),
            Extra::Wake(word) => {
                self.wake = word.clone();
                if word.is_empty() { "Voltei a ouvir tudo.".into() } else { format!("Combinado: por voz, só obedeço depois de \"{word}\". \"Para\" continua valendo sempre.") }
            }
            Extra::Name(name) => {
                let calls = !self.wake.is_empty();
                self.name = name.clone();
                if calls {
                    self.wake = name.clone();
                }
                if calls {
                    format!("Agora eu me chamo {name}. É só chamar.")
                } else {
                    format!("Agora eu me chamo {name}. Para eu só ouvir quando você chamar, diga \"só responda quando eu chamar\".")
                }
            }
            Extra::ByName(false) => {
                self.wake.clear();
                "Combinado: ouço tudo, sem precisar chamar.".into()
            }
            Extra::ByName(true) if self.name.is_empty() => "Primeiro me dê um nome: diga \"seu nome agora é\" e o nome.".into(),
            Extra::ByName(true) => {
                self.wake = self.name.clone();
                format!("Combinado: por voz, só obedeço depois de \"{}\". \"Para\" continua valendo sempre.", self.name)
            }
            Extra::Alias(short, long) => {
                self.aliases.retain(|(old, _)| old != short);
                self.aliases.push((short.clone(), long.clone()));
                format!("Combinado: \"{short}\" agora quer dizer \"{long}\".")
            }
            Extra::Data(name, value) => {
                self.data.retain(|(old, _)| old != name);
                self.data.push((name.clone(), value.clone()));
                format!("Guardei seu {name} neste computador. A IA só fica sabendo que ele existe.")
            }
            Extra::NoData(name) => {
                let size = self.data.len();
                self.data.retain(|(old, _)| old != name);
                if self.data.len() < size { format!("Esqueci seu {name}.") } else { format!("Não tenho seu {name}.") }
            }
            Extra::AllData if self.data.is_empty() => "Não guardei nenhum dado. Diga \"guarde meu telefone: \" e o número.".into(),
            Extra::AllData => format!("Tenho: {}.", self.data.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(", ")),
            Extra::Schedule(when, what) => {
                if self.errands.len() >= 50 {
                    return Some("Já há 50 horários. Cancele algum.".into());
                }
                self.errands.retain(|old| (&old.when, &old.what) != (when, what));
                self.errands.push(Errand { when: when.clone(), what: what.clone(), ran: 0 });
                format!("Combinado: {}: {what}. Vale enquanto o assistente estiver aberto.", told(when))
            }
            Extra::Schedules if self.errands.is_empty() => "Não há nada marcado.".into(),
            Extra::Schedules => self.errands.iter().map(|errand| format!("{}: {}", told(&errand.when), errand.what)).collect::<Vec<_>>().join("; "),
            Extra::NoSchedule(words) => {
                let size = self.errands.len();
                self.errands.retain(|errand| !words.is_empty() && !crate::places::resembles(words, &format!("{} {}", told(&errand.when), errand.what)));
                match size - self.errands.len() {
                    0 => "Não achei esse horário. Diga \"mostre os horários\".".into(),
                    1 => "Cancelei.".into(),
                    many => format!("Cancelei {many} horários."),
                }
            }
            _ => return None,
        };
        self.save();
        Some(said)
    }

    /// What the voice wrote, with the names as the person writes them.
    pub fn heard(&self, text: &str) -> String {
        if self.words.is_empty() {
            return text.into();
        }
        let mut words: Vec<String> = text.split(' ').map(Into::into).collect();
        for known in &self.words {
            let size = known.split(' ').count();
            let wanted = sound(known);
            let mut at = 0;
            while at + size <= words.len() {
                let part = words[at..at + size].join(" ");
                let core = part.trim_matches(|c: char| !c.is_alphanumeric());
                if !core.is_empty() && core != known && sound(core) == wanted {
                    let new = part.replacen(core, known, 1);
                    words.splice(at..at + size, [new]);
                }
                at += 1;
            }
        }
        words.join(" ")
    }

    /// The request without the name that calls. `None` when it was not for the assistant.
    pub fn called(&self, text: &str) -> Option<String> {
        if self.wake.is_empty() {
            return Some(text.into());
        }
        let (size, wanted) = (self.wake.split(' ').count(), loose(&self.wake));
        let words: Vec<&str> = text.split_whitespace().collect();
        let same = |at: usize| words.get(at..at + size).is_some_and(|part| hears(&loose(&part.join(" ")), &wanted));
        // "Ei, Jarvis, abra…": two words may come before. "Abra o UOL, Jarvis": or it comes last.
        if let Some(at) = (0..3).find(|at| same(*at)) {
            return Some(words[at + size..].join(" "));
        }
        let end = words.len().checked_sub(size).filter(|end| *end >= 2 && same(*end))?;
        Some(words[..end].join(" ").trim_end_matches([',', '.', ' ']).into())
    }

    pub fn meant(&self, text: &str) -> String {
        let clean = normalize(local::light(text));
        self.aliases.iter().find(|(short, _)| *short == clean).map_or(text.into(), |(_, long)| long.clone())
    }

    /// Puts the data of the person where the model left only its name: "{{telefone}}".
    pub fn filled(&self, text: &str) -> Result<String, String> {
        fill(&self.data, text)
    }

    /// What has to run now.
    pub fn due(&mut self, clock: Clock, downloaded: bool) -> Vec<String> {
        let stamp = clock.now / 60;
        let mut list = Vec::new();
        for errand in &mut self.errands {
            let time = match &errand.when {
                // A few minutes late, when the computer was asleep or busy.
                When::Days(days, minute) => days[clock.day % 7] && clock.minute >= *minute && clock.minute < minute + 5 && stamp > errand.ran + 5,
                When::Once(hour) => clock.now >= *hour && errand.ran == 0,
                When::Download => downloaded,
            };
            if time {
                errand.ran = stamp;
                list.push(errand.what.clone());
            }
        }
        if !list.is_empty() {
            self.errands.retain(|errand| !matches!(errand.when, When::Once(_)) || errand.ran == 0);
            self.save();
        }
        list
    }
}

pub fn fill(data: &[(String, String)], text: &str) -> Result<String, String> {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once("{{") {
        let Some((name, end)) = after.split_once("}}") else { break };
        let value = data.iter().find(|(known, _)| *known == normalize(name)).ok_or(format!("não tenho o dado \"{name}\"; peça à pessoa"))?;
        out.push_str(before);
        out.push_str(&value.1);
        rest = end;
    }
    out.push_str(rest);
    Ok(out)
}

fn told(when: &When) -> String {
    const DAYS: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];
    let hour = |minute: u32| if minute.is_multiple_of(60) { format!("{}h", minute / 60) } else { format!("{}h{:02}", minute / 60, minute % 60) };
    match when {
        When::Days([true, true, true, true, true, true, true], minute) => format!("todo dia às {}", hour(*minute)),
        When::Days([false, true, true, true, true, true, false], minute) => format!("dias úteis às {}", hour(*minute)),
        When::Days(days, minute) => format!("{} às {}", DAYS.iter().zip(days).filter(|(_, on)| **on).map(|(name, _)| *name).collect::<Vec<_>>().join(", "), hour(*minute)),
        When::Once(_) => "uma vez, na hora marcada".into(),
        When::Download => "quando baixar um arquivo".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Thursday, at 14:00.
    const CLOCK: Clock = Clock { now: 1_000_000 * 60, day: 4, minute: 840 };

    #[test]
    fn answers_by_the_name_the_person_chose() {
        let clock = Clock { now: 0, day: 0, minute: 0 };
        let mut kept = Kept::default();
        let say = |kept: &mut Kept, text: &str| kept.apply(&parse(text, clock).unwrap_or_else(|| panic!("{text}"))).unwrap();
        assert!(say(&mut kept, "só responda quando eu chamar").contains("Primeiro"));
        assert!(say(&mut kept, "Quero te chamar de Max").contains("me chamo Max") && kept.wake.is_empty());
        assert_eq!(kept.called("abra o UOL").as_deref(), Some("abra o UOL"));
        say(&mut kept, "só responda quando eu chamar.");
        for (text, rest) in [
            ("Max, abra o UOL", Some("abra o UOL")),
            ("Ei Macs abra o UOL", Some("abra o UOL")),
            ("abra o UOL, Max.", Some("abra o UOL")),
            ("Max", Some("")),
            ("mas abra o UOL", None),
            ("abra o UOL", None),
        ] {
            assert_eq!(kept.called(text).as_deref(), rest, "{text}");
        }
        say(&mut kept, "seu nome agora é Jarvis");
        assert_eq!(kept.called("Jarvas, que horas são").as_deref(), Some("que horas são"));
        say(&mut kept, "pode ouvir sempre");
        assert!(kept.wake.is_empty() && kept.name == "Jarvis");
        assert!(matches!(parse("seu nome agora é X", clock), Some(Extra::Refused(_))));
    }

    #[test]
    fn hours_and_days_as_people_say_them() {
        let is = |text: &str, when: When, what: &str| assert_eq!(parse(text, CLOCK), Some(Extra::Schedule(when, what.into())), "{text}");
        is("Todo dia às 8h, rode a rotina bom dia", When::Days([true; 7], 480), "rode a rotina bom dia");
        is("todo dia às 8:05 abra o Gmail", When::Days([true; 7], 485), "abra o Gmail");
        is("Toda segunda-feira às oito e meia abra a Agenda", When::Days([false, true, false, false, false, false, false], 510), "abra a Agenda");
        is("em dias úteis às 3 da tarde abra o WhatsApp", When::Days([false, true, true, true, true, true, false], 900), "abra o WhatsApp");
        is("às 15h30 abra o UOL", When::Once(CLOCK.now + 90 * 60), "abra o UOL");
        is("às 13 horas abra o UOL", When::Once(CLOCK.now + 1_380 * 60), "abra o UOL");
        is("Daqui a 10 minutos, tire um print", When::Once(CLOCK.now + 600), "tire um print");
        is("Quando eu baixar um arquivo, abra o arquivo que baixou", When::Download, "abra o arquivo que baixou");
        for text in [
            "às vezes ele abre",
            "todo dia eu trabalho",
            "às 25h abra",
            "abra o Chrome",
            "todo dia às 8h",
            "toda vez que abrir um site, feche os pop-ups",
            "às 15h tenho reunião",
            "às 3 a gente se fala",
        ] {
            assert_eq!(parse(text, CLOCK), None, "{text}");
        }
    }

    #[test]
    fn a_reminder_is_only_said() {
        assert_eq!(parse("daqui a 5 minutos me lembre de ligar para a Ana", CLOCK), Some(Extra::Schedule(When::Once(CLOCK.now + 300), "me lembre de ligar para a Ana".into())));
        assert_eq!((reminder("me lembre de ligar para a Ana"), reminder("abra o UOL")), (Some("ligar para a Ana".into()), None));
    }

    #[test]
    fn runs_once_at_the_hour_and_forgets_what_is_past() {
        let mut kept = Kept::default();
        for text in ["todo dia às 14h abra o UOL", "daqui a 1 minuto tire um print", "quando baixar um arquivo abra o arquivo que baixou"] {
            kept.apply(&parse(text, CLOCK).unwrap());
        }
        assert_eq!(kept.due(CLOCK, false), ["abra o UOL"]);
        assert!(kept.due(CLOCK, false).is_empty());
        assert_eq!(kept.due(Clock { now: CLOCK.now + 61, minute: 841, ..CLOCK }, false), ["tire um print"]);
        assert_eq!(kept.errands.len(), 2);
        assert_eq!(kept.due(Clock { now: CLOCK.now + 200, minute: 843, ..CLOCK }, true), ["abra o arquivo que baixou"]);
        assert_eq!(kept.due(Clock { now: CLOCK.now + 86_400, day: 5, ..CLOCK }, false), ["abra o UOL"]);
        assert!(kept.apply(&Extra::NoSchedule("uol".into())).unwrap().starts_with("Cancelei") && kept.errands.len() == 1);
    }

    #[test]
    fn names_are_written_as_the_person_writes_them() {
        let mut kept = Kept::default();
        kept.apply(&parse("Adicione ao vocabulário Hélio, Yasmin e Kauã Reis", CLOCK).unwrap());
        assert_eq!(kept.words, ["Hélio", "Yasmin", "Kauã Reis"]);
        assert_eq!(kept.heard("mande para o Élio, a Iasmim e o Cauã Reis."), "mande para o Hélio, a Iasmim e o Kauã Reis.");
        assert_eq!(kept.heard("abra a conversa com a Iasmin"), "abra a conversa com a Yasmin");
        assert_eq!(kept.heard("feche a aba"), "feche a aba");
    }

    #[test]
    fn a_name_calls_and_a_short_name_is_the_long_request() {
        let mut kept = Kept::default();
        assert_eq!(kept.called("abra o Chrome").as_deref(), Some("abra o Chrome"));
        kept.apply(&parse("Só obedeça quando eu disser Jarvis", CLOCK).unwrap());
        assert_eq!(
            (kept.called("Jarvis, abra o Chrome").as_deref(), kept.called("ei Jarvis abra o UOL").as_deref(), kept.called("ele abriu a porta")),
            (Some("abra o Chrome"), Some("abra o UOL"), None)
        );
        kept.apply(&parse("Quando eu falar próximo é próximo slide", CLOCK).unwrap());
        assert_eq!((kept.meant("Próximo."), kept.meant("o próximo mês")), ("próximo slide".into(), "o próximo mês".into()));
    }

    #[test]
    fn data_of_the_person_stays_here_and_a_secret_does_not_enter() {
        let mut kept = Kept::default();
        kept.apply(&parse("Guarde meu telefone: 77 99999-0000", CLOCK).unwrap());
        kept.apply(&parse("guarde que meu endereço é Rua Um, 10", CLOCK).unwrap());
        assert_eq!(kept.filled("Ligue {{Telefone}}, {{endereco}}").as_deref(), Ok("Ligue 77 99999-0000, Rua Um, 10"));
        assert!(kept.filled("{{email}}").unwrap_err().contains("email"));
        assert!(!kept.apply(&Extra::AllData).unwrap().contains("99999"));
        for text in ["guarde minha senha: abc", "guarde meu cartão: 123", "guarde meu número: 4111 1111 1111 1111"] {
            assert!(matches!(parse(text, CLOCK), Some(Extra::Refused(_))), "{text}");
        }
    }
}
