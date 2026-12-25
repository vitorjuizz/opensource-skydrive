//! What the person asked and what was done, so that "ela", "essa conversa" and "de
//! novo" have a meaning in the next request. It stays on this computer, closed by
//! Windows for the account of the person; the last lines go with each request.
use crate::grants::seal;
use ossk_policy::dictionary::normalize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const KEPT: usize = 40;
const SHOWN: usize = 6;
const HOURS: u64 = 12;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Turn {
    pub at: u64,
    pub asked: String,
    pub did: Vec<String>,
    pub said: String,
}

#[derive(Debug, Default)]
pub struct Memory {
    file: Option<PathBuf>,
    list: Vec<Turn>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

fn cut(text: &str, max: usize) -> String {
    if crate::guard::secret(text) {
        return "[possível segredo ocultado]".into();
    }
    text.chars().take(max).collect()
}

/// "Esqueça a conversa".
pub fn forgets(text: &str) -> bool {
    let clean = normalize(text);
    matches!(clean.as_str(), "esqueca tudo" | "esqueca a conversa" | "esquece tudo" | "esquece a conversa" | "apague a memoria" | "limpe a memoria" | "apague sua memoria" | "limpe sua memoria")
}

impl Memory {
    pub fn open(file: &Path) -> Self {
        let read = |value: &Value| {
            Some(Turn {
                at: value["quando"].as_u64()?,
                asked: value["pedido"].as_str()?.into(),
                did: value["feito"].as_array()?.iter().filter_map(|step| step.as_str().map(Into::into)).collect(),
                said: value["resposta"].as_str()?.into(),
            })
        };
        let list =
            std::fs::read(file).ok().and_then(|data| seal::open(&data)).and_then(|text| serde_json::from_str::<Value>(&text).ok()).and_then(|value| value.as_array()?.iter().map(read).collect());
        Self { file: Some(file.into()), list: list.unwrap_or_default() }
    }

    /// A request that carries a password is not kept.
    pub fn add(&mut self, asked: &str, did: &[String], said: &str) {
        let plain = format!(" {} ", normalize(asked));
        if ["senha", "codigo", "token", "cartao", "cpf", " pin "].iter().any(|word| plain.contains(word)) || (did.is_empty() && said.is_empty() && plain.split_whitespace().count() < 2) {
            return;
        }
        let steps = did.iter().skip(did.len().saturating_sub(12)).map(|step| cut(step, 260)).collect();
        self.list.push(Turn { at: now(), asked: cut(&crate::local::masked(asked), 400), did: steps, said: cut(said, 300) });
        self.list.retain(|turn| now().saturating_sub(turn.at) < HOURS * 3_600);
        let extra = self.list.len().saturating_sub(KEPT);
        self.list.drain(..extra);
        self.save();
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.save();
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let list: Vec<Value> = self.list.iter().map(|turn| json!({"quando": turn.at, "pedido": turn.asked, "feito": turn.did, "resposta": turn.said})).collect();
        if let Some(data) = seal::close(&Value::from(list).to_string()) {
            let _ = std::fs::write(file, data);
        }
    }

    /// The oldest first.
    pub fn lines(&self) -> Vec<Value> {
        let list = &self.list[self.list.len().saturating_sub(SHOWN)..];
        let last = list.len().saturating_sub(1);
        list.iter()
            .enumerate()
            .filter(|(_, turn)| now().saturating_sub(turn.at) < HOURS * 3_600)
            .map(|(index, turn)| {
                let minutes = now().saturating_sub(turn.at) / 60;
                // The last one may be corrected; of the others it is enough to know what they were.
                let (most, size) = if index == last { (8, 200) } else { (3, 110) };
                let did: Vec<String> = turn.did.iter().skip(turn.did.len().saturating_sub(most)).map(|step| cut(step, size)).collect();
                json!({"ha_minutos": minutes, "pedido": turn.asked, "voce_fez": if did.is_empty() { json!("nada") } else { json!(did) }, "voce_disse": turn.said})
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_after_a_restart_and_forgets_when_asked() {
        let file = std::env::temp_dir().join(format!("ossk-memoria-{}", std::process::id()));
        let mut memory = Memory::open(&file);
        memory.add("abra a conversa com a Beatriz", &["feito: Clicar em \"Beatriz\" em WhatsApp".into()], "");
        memory.add("minha senha é abacaxi", &[], "ok");
        memory.add("digite 4111 1111 1111 1111", &[], "não");
        let lines = Memory::open(&file).lines();
        assert_eq!(lines.len(), 2);
        assert!(lines[0]["voce_fez"][0].as_str().unwrap().contains("Beatriz"));
        assert!(!lines[1].to_string().contains("4111"));
        for n in 0..60 {
            memory.add(&format!("pedido número {n}"), &[], "");
        }
        assert_eq!((memory.list.len(), memory.lines().len()), (KEPT, SHOWN));
        assert!(forgets("Esqueça a conversa.") && !forgets("esqueça o que eu disse sobre a Ana"));
        memory.clear();
        assert!(Memory::open(&file).lines().is_empty());
        std::fs::remove_file(&file).unwrap();
    }
}
