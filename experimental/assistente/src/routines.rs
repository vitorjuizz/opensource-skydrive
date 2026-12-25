//! Tasks that the person teaches: a name, other names and steps in plain Portuguese.
//! Each step is a request of `local`, so a routine never calls a model.
use crate::grants::seal;
use crate::local::{self, Command};
use crate::places::sound;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const MAX_STEPS: usize = 30;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Routine {
    pub name: String,
    pub aliases: Vec<String>,
    pub steps: Vec<String>,
}

/// Why this text cannot be a step.
pub fn check_step(text: &str) -> Result<(), String> {
    match local::request(text).map(|request| request.command) {
        None => Err(format!("não sei fazer \"{text}\" sem IA. Diga um passo só, como: abra o perfil João Vitor; pesquise bolo de fubá; clique em Salvar; escreva Oi no campo Nome; espere 2 segundos")),
        Some(Command::Stop) => Err("parar não é um passo".into()),
        Some(_) => Ok(()),
    }
}

impl Routine {
    pub fn check(&self) -> Result<(), String> {
        let names = || std::iter::once(&self.name).chain(&self.aliases);
        if names().any(|name| sound(name).len() < 3) {
            return Err("dê um nome com pelo menos 3 letras".into());
        }
        if let Some(name) = names().find(|name| local::request(name).is_some()) {
            return Err(format!("\"{name}\" já é um comando do assistente. Escolha outro nome"));
        }
        if self.steps.is_empty() {
            return Err("falta pelo menos um passo".into());
        }
        if self.steps.len() > MAX_STEPS {
            return Err(format!("o limite é de {MAX_STEPS} passos"));
        }
        self.steps.iter().enumerate().try_for_each(|(index, step)| check_step(step).map_err(|why| format!("passo {}: {why}", index + 1)))
    }
}

#[derive(Debug, Default)]
pub struct Book {
    file: Option<PathBuf>,
    list: Vec<Routine>,
}

impl Book {
    pub fn open(file: &Path) -> Self {
        let list = std::fs::read(file).ok().and_then(|data| seal::open(&data)).and_then(|text| parse(&text)).unwrap_or_default();
        Self { file: Some(file.into()), list }
    }

    pub fn list(&self) -> &[Routine] {
        &self.list
    }

    /// "rode a rotina bom dia", or only the name.
    pub fn find(&self, text: &str) -> Option<&Routine> {
        let said = sound(text);
        let mut name = said.as_str();
        for word in ["por favor", "rode", "roda", "rodar", "execute", "executa", "executar", "faca", "faz", "fazer", "inicie", "a", "minha", "rotina", "tarefa"] {
            name = name.strip_prefix(&format!("{} ", sound(word))).unwrap_or(name);
        }
        self.list.iter().find(|routine| std::iter::once(&routine.name).chain(&routine.aliases).any(|other| [name, said.as_str()].contains(&sound(other).as_str())))
    }

    /// Replaces the one called `before`, or adds.
    pub fn keep(&mut self, before: Option<&str>, routine: Routine) -> Result<(), String> {
        routine.check()?;
        let mine = before.and_then(|name| self.list.iter().position(|other| other.name == name));
        let taken =
            |name: &String| self.list.iter().enumerate().any(|(index, other)| Some(index) != mine && std::iter::once(&other.name).chain(&other.aliases).any(|other| sound(other) == sound(name)));
        if let Some(name) = std::iter::once(&routine.name).chain(&routine.aliases).find(|name| taken(name)) {
            return Err(format!("já existe uma rotina chamada \"{name}\""));
        }
        let old = self.list.clone();
        match mine {
            Some(index) => self.list[index] = routine,
            None => self.list.push(routine),
        }
        self.save().inspect_err(|_| self.list = old)
    }

    pub fn remove(&mut self, name: &str) -> Result<(), String> {
        self.list.retain(|routine| routine.name != name);
        self.save()
    }

    fn save(&self) -> Result<(), String> {
        let Some(file) = &self.file else { return Ok(()) };
        let list: Vec<Value> = self.list.iter().map(|r| json!({"nome": r.name, "apelidos": r.aliases, "passos": r.steps})).collect();
        let data = seal::close(&json!({"versao": 1, "rotinas": list}).to_string()).ok_or("o Windows não protegeu as rotinas")?;
        let part = file.with_extension("novo");
        std::fs::write(&part, data).and_then(|()| std::fs::rename(&part, file)).map_err(|_| "não consegui gravar as rotinas".into())
    }
}

fn parse(text: &str) -> Option<Vec<Routine>> {
    let value: Value = serde_json::from_str(text).ok()?;
    let texts = |value: &Value| Some(value.as_array()?.iter().filter_map(|text| text.as_str().map(String::from)).collect::<Vec<_>>());
    let list = value["rotinas"].as_array().filter(|_| value["versao"] == 1)?;
    list.iter().map(|r| Some(Routine { name: r["nome"].as_str()?.into(), aliases: texts(&r["apelidos"])?, steps: texts(&r["passos"])? })).collect()
}

/// "ensinar a rotina bom dia" opens the lesson, with the name if it was said.
pub fn lesson(text: &str) -> Option<String> {
    let clean = ossk_policy::dictionary::normalize(text);
    let rest = ["ensinar", "ensine", "ensina", "aprenda", "aprende", "criar", "crie", "cria", "gravar", "grave", "nova"].iter().find_map(|verb| clean.strip_prefix(verb))?;
    let rest = rest.trim().trim_start_matches("uma ").trim_start_matches("a ").trim_start_matches("nova ");
    let name = rest.strip_prefix("rotina").or(rest.strip_prefix("tarefa"))?.trim();
    let name = name.trim_start_matches("chamada ").trim_start_matches("com o nome ").trim_start_matches("de nome ");
    Some(name.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn routine(name: &str, steps: &[&str]) -> Routine {
        Routine { name: name.into(), aliases: vec!["começar o dia".into()], steps: steps.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn is_kept_found_by_voice_edited_and_removed() {
        let file = std::env::temp_dir().join(format!("rotinas-{}.dat", std::process::id()));
        let mut book = Book::open(&file);
        book.keep(None, routine("Bom dia", &["abra o perfil João Vitor", "pesquise previsão do tempo"])).unwrap();
        let mut book = Book::open(&file);
        for said in ["bom dia", "Bom dia.", "rode a rotina bom dia", "execute bom dia", "Começar o dia", "faça a minha rotina bom dia"] {
            assert_eq!(book.find(said).map(|r| r.name.as_str()), Some("Bom dia"), "{said}");
        }
        assert!(book.find("boa noite").is_none() && book.find("rode").is_none());
        assert!(book.keep(None, routine("bom dia", &["role devagar"])).is_err(), "name taken");
        book.keep(Some("Bom dia"), routine("Bom dia", &["role devagar"])).unwrap();
        assert_eq!(Book::open(&file).list()[0].steps, ["role devagar"]);
        book.remove("Bom dia").unwrap();
        assert!(Book::open(&file).list().is_empty());
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn only_steps_without_a_model_and_names_that_are_not_commands() {
        assert!(routine("Bom dia", &["resuma meus e-mails"]).check().unwrap_err().contains("passo 1"));
        for (name, steps) in [("pausa", vec!["role devagar"]), ("x", vec!["role devagar"]), ("Vazia", vec![]), ("Parar tudo isso", vec!["para"])] {
            assert!(routine(name, &steps).check().is_err(), "{name}");
        }
        assert_eq!(lesson("Ensinar uma rotina chamada bom dia"), Some("bom dia".into()));
        assert_eq!(lesson("ensine a rotina"), Some(String::new()));
        assert_eq!(lesson("ensine matemática"), None);
    }
}
