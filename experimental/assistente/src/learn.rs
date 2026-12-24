//! Requests that already worked once run again without the model. Only steps that need no
//! card are kept, and each one is judged again when it runs.
use crate::grants::seal;
use ossk_policy::dictionary::normalize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Role and name of the control, and the program where it was.
    Click(String, String, String),
    Site(String),
    Tab(String),
    Window(String),
    App(String),
    Key(String),
    Scroll(bool, u32),
}

#[derive(Debug, Default)]
pub struct Habits {
    file: Option<PathBuf>,
    list: Vec<(String, Vec<Step>)>,
    /// What just worked. The next words of the person tell whether it was right.
    fresh: Option<(String, Vec<Step>)>,
    /// What just ran from here.
    used: Option<String>,
}

const MOST: usize = 200;

/// The same words mean the same thing on another day.
pub fn steady(text: &str) -> bool {
    let clean = normalize(text);
    let words: Vec<&str> = clean.split(' ').collect();
    const MOVES: [&str; 34] = [
        "esse",
        "essa",
        "este",
        "esta",
        "isso",
        "isto",
        "aqui",
        "ai",
        "ele",
        "ela",
        "dele",
        "dela",
        "nele",
        "nela",
        "primeiro",
        "primeira",
        "segundo",
        "segunda",
        "ultimo",
        "ultima",
        "outro",
        "outra",
        "mais",
        "hoje",
        "ontem",
        "agora",
        "novo",
        "nova",
        "tambem",
        "novamente",
        "anterior",
        "disse",
        "mesmo",
        "mesma",
    ];
    (2..=14).contains(&words.len()) && !text.contains('\n') && !words.iter().any(|word| MOVES.contains(word) || (word.len() > 3 && word.bytes().all(|b| b.is_ascii_digit())))
}

/// "Não é isso", "você não clicou", "errado".
pub fn complains(text: &str) -> bool {
    let clean = normalize(text);
    ["nao", "errado", "errou"].iter().any(|start| clean == *start || clean.starts_with(&format!("{start} ")))
        || clean.contains("voce nao")
        || clean.contains("ta errado")
        || clean.contains("esta errado")
}

fn write(step: &Step) -> Value {
    match step {
        Step::Click(role, name, program) => json!(["clicar", role, name, program]),
        Step::Site(address) => json!(["site", address]),
        Step::Tab(name) => json!(["aba", name]),
        Step::Window(name) => json!(["janela", name]),
        Step::App(name) => json!(["abrir", name]),
        Step::Key(keys) => json!(["tecla", keys]),
        Step::Scroll(down, amount) => json!(["rolar", down, amount]),
    }
}

fn read(value: &Value) -> Option<Step> {
    let text = |index: usize| value[index].as_str().map(String::from);
    Some(match value[0].as_str()? {
        "clicar" => Step::Click(text(1)?, text(2)?, text(3)?),
        "site" => Step::Site(text(1)?),
        "aba" => Step::Tab(text(1)?),
        "janela" => Step::Window(text(1)?),
        "abrir" => Step::App(text(1)?),
        "tecla" => Step::Key(text(1)?),
        "rolar" => Step::Scroll(value[1].as_bool()?, value[2].as_u64()? as u32),
        _ => return None,
    })
}

impl Habits {
    pub fn open(file: &Path) -> Self {
        let value = std::fs::read(file).ok().and_then(|data| seal::open(&data)).and_then(|text| serde_json::from_str::<Value>(&text).ok()).unwrap_or_default();
        let one = |value: &Value| Some((value["pedido"].as_str()?.to_string(), value["passos"].as_array()?.iter().map(read).collect::<Option<Vec<_>>>()?));
        Self { file: Some(file.into()), list: value.as_array().map(|list| list.iter().filter_map(one).collect()).unwrap_or_default(), ..Self::default() }
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let list: Vec<Value> = self.list.iter().map(|(text, steps)| json!({"pedido": text, "passos": steps.iter().map(write).collect::<Vec<_>>()})).collect();
        if let Some(data) = seal::close(&Value::from(list).to_string()) {
            let _ = std::fs::write(file, data);
        }
    }

    /// The person spoke again: what came before was right, unless this is a complaint.
    pub fn next(&mut self, text: &str) {
        let (fresh, used) = (self.fresh.take(), self.used.take());
        if complains(text) {
            if let Some(used) = used {
                self.list.retain(|(old, _)| *old != used);
                self.save();
            }
            return;
        }
        if let Some((said, steps)) = fresh {
            self.list.retain(|(old, _)| *old != said);
            self.list.push((said, steps));
            let extra = self.list.len().saturating_sub(MOST);
            self.list.drain(..extra);
            self.save();
        }
    }

    pub fn steps(&mut self, text: &str) -> Option<Vec<Step>> {
        let clean = normalize(text);
        let found = self.list.iter().find(|(old, _)| *old == clean).map(|(_, steps)| steps.clone())?;
        self.used = Some(clean);
        Some(found)
    }

    /// It did not work this time: the model does it, and may teach it again.
    pub fn drop_used(&mut self) {
        if let Some(used) = self.used.take() {
            self.list.retain(|(old, _)| *old != used);
            self.save();
        }
    }

    pub fn learned(&mut self, text: &str, steps: Vec<Step>) {
        if steady(text) && (1..=8).contains(&steps.len()) {
            self.fresh = Some((normalize(text), steps));
        }
    }

    pub fn clear(&mut self) {
        self.list.clear();
        (self.fresh, self.used) = (None, None);
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_what_worked_and_forgets_what_was_wrong() {
        let file = std::env::temp_dir().join(format!("ossk-habitos-{}", std::process::id()));
        let mut habits = Habits::open(&file);
        let steps = vec![Step::Window("chrome".into()), Step::Click("Button".into(), "Próximo".into(), "chrome.exe".into())];
        habits.learned("Próximo slide!", steps.clone());
        assert_eq!(habits.steps("próximo slide"), None, "not before the person goes on");
        habits.next("próximo slide");
        assert_eq!(Habits::open(&file).steps("proximo slide."), Some(steps.clone()));
        assert!(habits.steps("próximo slide").is_some());
        habits.next("Não, você não avançou");
        assert_eq!(habits.steps("próximo slide"), None);
        habits.learned("próximo slide", steps);
        habits.next("você não clicou");
        assert_eq!(habits.steps("próximo slide"), None);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn only_words_that_mean_the_same_tomorrow() {
        assert!(steady("clique em Viva Bem") && steady("vá em Full Super"));
        for text in ["clique nessa notícia aí", "abra o primeiro", "abra o pedido 29218", "ok", "clique em ok\nA pessoa disse depois: não"] {
            assert!(!steady(text), "{text}");
        }
    }
}
