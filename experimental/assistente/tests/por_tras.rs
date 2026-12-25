//! Several windows, monitors and profiles, with a person who goes on typing.
use assistente::agent::{Answer, Desktop, Doubt, Hand, Mind, Person, Question, StopSignal, Task};
use assistente::grants::Store;
use assistente::local::Reading;
use assistente::places::{Monitor, Profile, Window};
use assistente::routines::{Book, Routine};
use ossk_core_types::{AccessibleElement, Observation, Rect, WindowRef};
use std::sync::Mutex;

struct Room {
    windows: Vec<Window>,
    log: Vec<String>,
    /// The programs refuse accessibility.
    deaf: bool,
    fails: bool,
    typing: bool,
    fresh: Option<Window>,
    copied: Option<String>,
    chat: bool,
    draft: Option<String>,
    eyes: bool,
    tabs: Vec<(isize, &'static str)>,
}
fn window(handle: isize, process: &str, title: &str, profile: Option<&str>) -> Window {
    let bounds = Rect { x: 0, y: 0, width: 800, height: 600 };
    Window { handle, title: title.into(), process: process.into(), monitor: 1, minimized: false, maximized: false, covered: false, bounds, profile: profile.map(Into::into) }
}
fn room() -> Room {
    let windows =
        vec![window(1, "whatsapp.exe", "WhatsApp", None), window(2, "chrome.exe", "Notícias - Google Chrome", Some("Default")), window(3, "chrome.exe", "Planilha - Google Chrome", Some("Profile 1"))];
    Room { windows, log: vec![], deaf: false, fails: false, typing: true, fresh: None, copied: None, chat: false, draft: None, eyes: false, tabs: vec![] }
}
fn title(w: &Window) -> String {
    w.title.split(' ').next().unwrap().to_string()
}
impl Desktop for Room {
    fn front(&mut self) -> Option<WindowRef> {
        let front = self.windows[0].clone();
        self.enter(&front).ok()
    }
    fn enter(&mut self, w: &Window) -> Result<WindowRef, String> {
        self.windows.iter().find(|other| other.handle == w.handle).ok_or("a janela fechou")?;
        Ok(WindowRef { id: w.handle.to_string(), title: w.title.clone(), process: w.process.clone() })
    }
    fn observe(&mut self, window: &WindowRef) -> Result<Observation, String> {
        let elements = [
            ("Button", "Salvar"),
            ("Edit", if self.chat { "Digite uma mensagem" } else { "Nome do cliente" }),
            ("Button", "Enviar"),
            ("Button", "Voltar"),
            ("Button", "Pagar com Pix"),
            ("Button", "Entrar com gov.br"),
        ];
        let element =
            |(i, (role, name)): (usize, &(&str, &str))| AccessibleElement { id: i.to_string(), role: (*role).into(), name: (*name).into(), bounds: Rect { x: i as i32, y: 0, width: 9, height: 9 } };
        Ok(Observation { id: "o".into(), window: window.clone(), elements: elements.iter().enumerate().map(element).collect(), capabilities: vec![] })
    }
    fn locate(&mut self, o: &Observation, index: usize) -> Result<Rect, String> {
        Ok(o.elements[index].bounds.clone())
    }
    fn click(&mut self, w: &WindowRef, _: &Rect, _: bool) -> Result<(), String> {
        self.log.push(format!("MOUSE em {}", w.id));
        Ok(())
    }
    fn type_text(&mut self, w: &WindowRef, text: &str) -> Result<(), String> {
        self.log.push(format!("TECLADO em {}: {text}", w.id));
        Ok(())
    }
    fn key(&mut self, w: &WindowRef, keys: &str) -> Result<(), String> {
        self.log.push(format!("TECLA em {}: {keys}", w.id));
        Ok(())
    }
    fn scroll(&mut self, _: &WindowRef, _: bool, _: u32) -> Result<(), String> {
        self.log.push("RODA".into());
        Ok(())
    }
    fn open_app(&mut self, name: &str) -> Result<String, String> {
        self.log.push(format!("abrir {name}"));
        self.fresh = Some(window(9, "app.exe", name, None));
        self.windows.push(window(9, "app.exe", name, None));
        Ok(name.into())
    }
    fn open_site(&mut self, address: &str) -> Result<(), String> {
        self.log.push(format!("site {address}"));
        Ok(())
    }
    fn switch(&mut self, _: &str) -> Result<(), String> {
        Err("não usado".into())
    }
    fn show(&mut self, _: &Rect, _: &str) {}
    fn settle(&mut self, _: bool) {}
    fn shares(&self) -> bool {
        true
    }
    fn quietly(&mut self, o: &Observation, index: usize, text: Option<&str>) -> Result<(), Hand> {
        if self.deaf {
            return Err(Hand::Needed("não aceita".into()));
        }
        if self.fails {
            return Err(Hand::Failed("o programa recusou".into()));
        }
        self.log.push(format!("por trás em {}: {}{}", o.window.id, o.elements[index].name, text.map(|t| format!("={t}")).unwrap_or_default()));
        Ok(())
    }
    fn quiet_scroll(&mut self, w: &WindowRef, down: bool, _: u32) -> Result<(), Hand> {
        if self.deaf {
            return Err(Hand::Needed("não aceita".into()));
        }
        self.log.push(format!("rolar em {} {down}", w.id));
        Ok(())
    }
    fn windows(&mut self) -> Vec<Window> {
        self.windows.clone()
    }
    fn profiles(&mut self) -> Vec<Profile> {
        [("Default", "Trabalho"), ("Profile 1", "João Vitor"), ("Profile 2", "Loja")].map(|(folder, name)| Profile { folder: folder.into(), name: name.into(), also: vec![] }).into()
    }
    fn monitors(&mut self) -> Vec<Monitor> {
        [(1, 0), (2, 800)]
            .map(|(number, x)| {
                let r = Rect { x, y: 0, width: 800, height: 600 };
                Monitor { handle: number as isize, number, primary: x == 0, whole: r.clone(), work: r }
            })
            .into()
    }
    fn copied(&mut self) -> Result<Option<String>, String> {
        Ok(self.copied.clone())
    }
    fn copy_address(&mut self, w: &WindowRef) -> Result<(), String> {
        self.copied = Some(format!("https://exemplo.com.br/{}", w.id));
        Ok(())
    }
    fn written(&mut self, _: &Observation, _: usize) -> Option<String> {
        self.draft.clone()
    }
    fn close_tab(&mut self, w: &Window, name: &str) -> Result<Option<String>, String> {
        let found = self.tabs.iter().position(|(handle, title)| *handle == w.handle && assistente::places::resembles(name, title));
        Ok(found.map(|index| self.tabs.remove(index).1.into()))
    }
    fn sees(&self) -> bool {
        self.eyes
    }
    fn picture(&mut self, _: &WindowRef) -> Option<assistente::agent::Picture> {
        self.eyes.then(|| assistente::agent::Picture { file: "nada.jpg".into(), left: 0, top: 0, scale: 0.5, width: 700, height: 400 })
    }
    fn note(&mut self, place: Option<&Rect>, text: &str) {
        self.log.push(format!("nota {text} {}", place.map_or(-1, |r| r.x)));
    }
    fn check(&mut self, text: &str) {
        self.log.push(format!("feito {text}"));
    }
    fn table(&mut self, o: &Observation, cell: &str, text: &str) -> Result<(), String> {
        self.log.push(format!("tabela em {} {cell}: {text}", o.window.id));
        Ok(())
    }
    fn copy_text(&mut self, text: &str) -> Result<(), String> {
        self.copied = Some(text.into());
        Ok(())
    }
    fn knows_app(&mut self, name: &str) -> bool {
        name == "calculadora"
    }
    fn bring(&mut self, w: &Window) -> Result<(), String> {
        self.log.push(format!("FRENTE {}", title(w)));
        Ok(())
    }
    fn move_window(&mut self, w: &Window, m: &Monitor) -> Result<(), String> {
        self.log.push(format!("mover {} para {}", title(w), m.number));
        Ok(())
    }
    fn close_window(&mut self, w: &Window) -> Result<(), String> {
        self.log.push(format!("fechar {}", w.handle));
        Ok(())
    }
    fn minimize(&mut self, w: &Window) {
        self.log.push(format!("minimizar {}", title(w)));
    }
    fn open_profile(&mut self, p: &Profile, address: Option<&str>) -> Result<(), String> {
        self.log.push(format!("perfil {} {}", p.name, address.unwrap_or("-")));
        let new = window(7, "chrome.exe", "Nova - Google Chrome", Some(&p.folder));
        self.windows.push(new.clone());
        self.fresh = Some(new);
        Ok(())
    }
    fn opened(&mut self) -> Option<Window> {
        self.fresh.take()
    }
    fn present(&mut self, w: &Window) -> bool {
        if !self.typing {
            self.log.push(format!("FRENTE {}", title(w)));
        }
        !self.typing
    }
}

#[derive(Default)]
struct Someone {
    answers: Vec<Answer>,
    asked: Vec<String>,
    said: Vec<String>,
    read: Vec<(Reading, Option<isize>)>,
    news: Vec<Vec<String>>,
    /// How many looks the person goes on speaking.
    speaks: std::cell::Cell<u32>,
    free: bool,
    money: u32,
    titles: Vec<String>,
}
impl Person for Someone {
    fn status(&mut self, _: &str) {}
    fn say(&mut self, text: &str) {
        self.said.push(text.into());
    }
    fn allows(&mut self, question: &Question) -> Answer {
        if self.free && !question.money {
            return Answer::Once;
        }
        self.money += u32::from(question.money);
        assert!(!question.money || question.always.is_none());
        self.asked.push(question.what.into());
        if self.answers.is_empty() { Answer::No } else { self.answers.remove(0) }
    }
    fn title(&mut self, text: &str) {
        self.titles.push(text.into());
    }
    fn free(&self) -> bool {
        self.free
    }
    fn news(&mut self) -> Vec<String> {
        if self.news.is_empty() { vec![] } else { self.news.remove(0) }
    }
    fn speaking(&self) -> bool {
        self.speaks.replace(self.speaks.get().saturating_sub(1)) > 0
    }
    fn read(&mut self, reading: Reading, window: Option<&Window>) -> Result<(), String> {
        self.read.push((reading, window.map(|w| w.handle)));
        Ok(())
    }
}
struct Script(Vec<&'static str>, Vec<String>);
impl Mind for Script {
    fn ask(&mut self, prompt: &str, _: &dyn Fn() -> bool) -> Result<String, String> {
        self.1.push(prompt.into());
        Ok(self.0[(self.1.len() - 1).min(self.0.len() - 1)].into())
    }
}
/// Runs without a model: any need of one is an answer that says so.
fn ask(room: &mut Room, person: &mut Someone, text: &str, doubt: Option<Doubt>) -> Option<Doubt> {
    let stop = StopSignal::default();
    let mut task = Task::new(room, person, &stop, 0, false);
    task.doubt = doubt;
    task.run(text, None);
    assert_eq!(task.calls, 0);
    task.doubt
}
fn does(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut room, mut person) = (room(), Someone::default());
    ask(&mut room, &mut person, text, None);
    (room.log, person.said)
}

#[test]
fn a_profile_is_reused_opened_shown_or_left_behind() {
    assert_eq!(does("Abra o perfil João Vitor").0, ["FRENTE Planilha"]);
    assert_eq!(does("abra o João Victor").0, ["FRENTE Planilha"]);
    assert_eq!(does("Mostre o João Vitor").0, ["FRENTE Planilha"]);
    assert!(does("abra o perfil João Vitor em segundo plano").0.is_empty(), "nothing moves");
    let (log, said) = does("abra o perfil Loja");
    assert_eq!(log, ["perfil Loja -"], "the person is typing: it stays behind");
    assert!(said[0].contains("sem tirar seu foco"));
    assert_eq!(does("mostre o perfil Loja").0, Vec::<String>::new(), "showing does not open what is closed");
    assert!(does("mostre o perfil Loja").1[0].contains("está fechado"));
}

#[test]
fn acts_in_the_other_window_without_touching_the_one_in_use() {
    assert_eq!(does("clique em Salvar no perfil João Vitor").0, ["por trás em 3: Salvar"]);
    assert_eq!(does("escreva Ana Souza no campo Nome no perfil João Vitor").0, ["por trás em 3: Nome do cliente=Ana Souza"]);
    assert_eq!(does("role para baixo no João Vitor").0, ["rolar em 3 true"]);
    assert_eq!(does("pesquise bolo de fubá no perfil João Vitor").0, ["perfil João Vitor https://www.google.com/search?q=bolo+de+fub%C3%A1"]);
    assert_eq!(does("mova o Chrome perfil João Vitor para a tela 2").0, ["mover Planilha para 2"]);
    assert!(does("mova o WhatsApp para a tela 3").1[0].contains("não existe a tela 3"));
}

#[test]
fn two_plausible_places_bring_a_short_question() {
    let (mut room, mut person) = (room(), Someone::default());
    let doubt = ask(&mut room, &mut person, "mova o Chrome para a tela 2", None);
    assert!(room.log.is_empty() && person.said[0].contains("1: Trabalho (Notícias); 2: João Vitor (Planilha)"), "{:?}", person.said);
    ask(&mut room, &mut person, "o segundo", doubt.clone());
    ask(&mut room, &mut person, "Trabalho", doubt);
    assert_eq!(room.log, ["mover Planilha para 2", "mover Notícias para 2"]);
}

#[test]
fn the_mouse_and_the_keyboard_need_a_yes() {
    for (answer, done) in [(Answer::No, 0), (Answer::Once, 1)] {
        let (mut room, mut person) = (Room { deaf: true, ..room() }, Someone { answers: vec![answer], ..Someone::default() });
        ask(&mut room, &mut person, "clique em Salvar no perfil João Vitor", None);
        assert_eq!((person.asked.len(), room.log.len()), (1, done));
        assert!(person.asked[0].starts_with("Usar seu mouse e teclado"));
    }
    // What failed after being tried is not tried again by hand.
    let (mut room, mut person) = (Room { fails: true, ..room() }, Someone { answers: vec![Answer::Once], ..Someone::default() });
    ask(&mut room, &mut person, "clique em Salvar no perfil João Vitor", None);
    assert!(room.log.is_empty() && person.asked.is_empty());
}

#[test]
fn copies_a_link_and_pastes_it_with_one_card() {
    let mut room = Room { chat: true, ..room() };
    room.windows[0] = window(1, "gestao repassa.exe", "Gestao Repassa", None);
    room.windows[2].covered = true;
    let mut person = Someone::default();
    ask(&mut room, &mut person, "cole o link", None);
    assert!(person.said[0].contains("Não há texto copiado") && person.asked.is_empty());
    ask(&mut room, &mut person, "copie o link da página", None);
    assert_eq!(room.copied.as_deref(), Some("https://exemplo.com.br/2"), "the page that is seen");

    ask(&mut room, &mut person, "cole o link", None);
    assert!(room.log.is_empty() && person.asked.len() == 1, "a no is a no");
    assert!(person.asked[0].contains("https://exemplo.com.br/2") && person.asked[0].contains("Digite uma mensagem") && person.asked[0].contains("mouse e teclado"));
    person.answers = vec![Answer::Once];
    ask(&mut room, &mut person, "cole o link na Gestão WhatsApp", None);
    assert_eq!((room.log.join("|"), person.asked.len()), ("MOUSE em 1|TECLADO em 1: https://exemplo.com.br/2".into(), 2));
}

#[test]
fn the_model_pastes_without_seeing_what_was_copied() {
    let mut room = Room { chat: true, copied: Some("https://exemplo.com.br/segredo".into()), ..room() };
    room.windows[0] = window(1, "gestao repassa.exe", "Gestao Repassa", None);
    let mut person = Someone { answers: vec![Answer::Once], ..Someone::default() };
    let mut mind =
        Script(vec![r#"{"fala":"","acoes":[{"tipo":"janela","nome":"Gestão WhatsApp"},{"tipo":"esperar"}],"fim":false}"#, r#"{"fala":"","acoes":[{"tipo":"colar","alvo":"e2"}],"fim":true}"#], vec![]);
    let stop = StopSignal::default();
    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.run("cole no grupo Rascunho o link que eu copiei, por favor", Some(&mut mind));
    assert!(mind.1.iter().all(|prompt| prompt.contains("um link") && !prompt.contains("exemplo.com.br")));
    assert_eq!(room.log.join("|"), "MOUSE em 1|TECLADO em 1: https://exemplo.com.br/segredo");
}

#[test]
fn one_trip_to_the_model_is_enough_for_a_whole_request() {
    let mut room = Room { chat: true, ..room() };
    room.windows[0] = window(1, "gestao repassa.exe", "WhatsApp | Gestão", None);
    let mut person = Someone { answers: vec![Answer::Once], ..Someone::default() };
    let mut mind = Script(vec![r#"{"fala":"","acoes":[{"tipo":"janela","nome":"perfil Trabalho"},{"tipo":"copiar_link"},{"tipo":"janela","nome":"WhatsApp"},{"tipo":"colar"}],"fim":true}"#], vec![]);
    let stop = StopSignal::default();
    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.run("pegue o link da notícia do Chrome e deixe pronto no WhatsApp, por favor", Some(&mut mind));
    assert_eq!(task.calls, 1);
    assert_eq!(room.log.join("|"), "MOUSE em 1|TECLADO em 1: https://exemplo.com.br/2");
}

#[test]
fn a_step_that_fails_or_an_old_target_goes_back_to_the_model() {
    for (first, calls) in [
        (r#"{"fala":"","acoes":[{"tipo":"clicar","alvo":"e1"}],"fim":true}"#, 2),
        (r#"{"fala":"","acoes":[{"tipo":"janela","nome":"perfil Trabalho"},{"tipo":"clicar","alvo":"e1"}],"fim":true}"#, 2),
        (r#"{"fala":"","acoes":[{"tipo":"esperar"}],"fim":true}"#, 1),
    ] {
        let mut room = Room { fails: true, ..room() };
        let mut person = Someone::default();
        let mut mind = Script(vec![first, r#"{"fala":"Não deu.","acoes":[],"fim":true}"#], vec![]);
        let stop = StopSignal::default();
        let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
        task.run("resolva isso aqui para mim agora", Some(&mut mind));
        assert_eq!(task.calls, calls, "{first}");
    }
}

#[test]
fn the_next_request_knows_what_was_done_and_where() {
    let mut room = Room { chat: true, draft: Some("Fiquei sabendo".into()), ..room() };
    room.windows[0] = window(1, "chrome.exe", "Notícias - Google Chrome", Some("Default"));
    room.windows.push(window(5, "gestao repassa.exe", "WhatsApp | Gestão", None));
    let (stop, mut person) = (StopSignal::default(), Someone { answers: vec![Answer::Once], ..Someone::default() });
    let mut mind = Script(vec![r#"{"fala":"","acoes":[{"tipo":"digitar","alvo":"e2","texto":"Fiquei sabendo, não vi não"}],"fim":true}"#], vec![]);
    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.run("digite no WhatsApp para a Beatriz: fiquei sabendo, não vi não", Some(&mut mind));
    assert!(task.did[0].starts_with("feito: Escrever \"Fiquei sabendo, não vi não\""), "{:?}", task.did);
    assert_eq!(task.worked.as_ref().map(|w| w.handle), Some(5));
    let earlier = task.worked.take();
    assert!(mind.1[0].contains("\"rascunho\":\"Fiquei sabendo\""));
    assert_eq!(room.log.join("|"), "MOUSE em 5|TECLA em 5: ctrl+a|TECLADO em 5: Fiquei sabendo, não vi não", "the draft is replaced");

    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.earlier = earlier;
    task.run("pode enviar a mensagem para ela agora por favor", Some(&mut mind));
    assert!(mind.1[1].contains("WhatsApp | Gestão"), "it begins where she is");
}

#[test]
fn waits_for_the_rest_of_the_sentence_before_acting() {
    let mut room = room();
    let mut person = Someone { news: vec![vec![], vec!["eu já vou".into()]], speaks: 3.into(), ..Someone::default() };
    let mut mind = Script(vec![r#"{"fala":"","acoes":[{"tipo":"clicar","alvo":"e1"}],"fim":true}"#, r#"{"fala":"","acoes":[],"fim":true}"#], vec![]);
    let stop = StopSignal::default();
    Task::new(&mut room, &mut person, &stop, 0, false).run("escreva uma resposta para o Renan dizendo", Some(&mut mind));
    assert!(room.log.is_empty() && person.speaks.get() == 0);
    assert!(mind.1[1].contains("A pessoa disse depois: eu já vou"));
}

#[test]
fn closes_the_tab_and_not_the_window() {
    let mut room = Room { tabs: vec![(2, "Vértice - Agenda - Google Agenda"), (3, "Conheça o Skydive")], ..room() };
    let mut person = Someone::default();
    ask(&mut room, &mut person, "feche a aba do Google Agenda no Google Chrome", None);
    ask(&mut room, &mut person, "feche a aba Sky que está aberta também", None);
    assert!(room.tabs.is_empty() && room.log.is_empty() && person.asked.is_empty());
    ask(&mut room, &mut person, "feche a aba do banco", None);
    assert!(person.said.last().unwrap().contains("preciso do ChatGPT"));
}

#[test]
fn looks_at_the_window_instead_of_giving_up() {
    let mut room = Room { eyes: true, ..room() };
    let mut person = Someone { answers: vec![Answer::Once], ..Someone::default() };
    let answers = vec![
        r#"{"fala":"","acoes":[],"fim":false}"#,
        r#"{"fala":"Não consigo identificar a casinha.","acoes":[],"fim":true}"#,
        r#"{"fala":"","acoes":[{"tipo":"clicar","alvo":"@650,390"}],"fim":true}"#,
    ];
    let mut mind = Script(answers, vec![]);
    let stop = StopSignal::default();
    Task::new(&mut room, &mut person, &stop, 0, false).run("abra o protocolo que apareceu na busca", Some(&mut mind));
    assert_eq!(mind.1.len(), 3);
    assert!(!mind.1[1].contains(" @") && mind.1[2].contains("700x400") && mind.1[2].contains(" @"), "{}", mind.1[2]);
    assert!(!person.said.iter().any(|said| said.contains("casinha")), "it does not give up aloud");
    assert_eq!(room.log.len(), 1, "one click, on the place: {:?}", room.log);
}

#[test]
fn a_clear_request_never_ends_in_silence() {
    let mut mind = Script(vec![r#"{"fala":"","acoes":[],"fim":true}"#], vec![]);
    let (mut room, mut person, stop) = (room(), Someone::default(), StopSignal::default());
    Task::new(&mut room, &mut person, &stop, 0, false).run("abra a conversa com o Renan no módulo de sempre", Some(&mut mind));
    assert!(person.said.last().unwrap().starts_with("Não entendi"));
    let mut mind = Script(vec![r#"{"fala":"","acoes":[{"tipo":"copiar_texto","texto":"202612012380847"}],"fim":true}"#], vec![]);
    Task::new(&mut room, &mut person, &stop, 0, false).run("copie esse protocolo para mim agora", Some(&mut mind));
    assert_eq!(room.copied.as_deref(), Some("202612012380847"));
    assert!(person.said.last().unwrap().contains("202612012380847"));
}

#[test]
fn two_equal_windows_are_not_a_question() {
    let mut room = room();
    room.windows = vec![
        window(1, "explorer.exe", "Downloads", None),
        window(2, "explorer.exe", "Downloads", None),
        window(3, "foxitpdfreader.exe", "3093.pdf - Foxit PDF Reader", None),
        window(4, "chrome.exe", "nota - Pesquisa Google - Google Chrome", Some("Default")),
    ];
    room.tabs = vec![(4, "nota - Pesquisa Google")];
    let mut person = Someone::default();
    ask(&mut room, &mut person, "feche Downloads", None);
    ask(&mut room, &mut person, "clique em minimizar a tela do Foxit", None);
    assert!(person.asked.is_empty() && room.log[0] == "fechar 1" && room.log[1].contains("minimizar"), "{:?} {:?}", room.log, person.said);
    ask(&mut room, &mut person, "feche a aba de pesquisa", None);
    assert_eq!(room.tabs.len(), 1, "the Explorer is in front: that is not a tab of Chrome");
    ask(&mut room, &mut person, "feche o Chrome", None);
    assert_eq!((person.asked.len(), room.log.len()), (1, 2), "all the tabs of Chrome only with a card");
}

#[test]
fn the_texts_of_a_window_go_to_the_model_only_after_a_yes() {
    for (answer, sent) in [(Answer::No, false), (Answer::Always, true)] {
        let (mut room, mut person) = (room(), Someone { answers: vec![answer], ..Someone::default() });
        let (stop, grants) = (StopSignal::default(), Mutex::new(Store::default()));
        let mut mind = Script(vec![r#"{"fala":"ok","acoes":[],"fim":true}"#], vec![]);
        for _ in 0..2 {
            let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
            (task.consent, task.grants) = (true, Some(&grants));
            task.run("resuma o que está escrito aqui para mim", Some(&mut mind));
            assert_eq!(task.calls, 1);
        }
        assert_eq!(mind.1[0].contains("Nome do cliente"), sent);
        let asked: serde_json::Value = serde_json::from_str(&mind.1[0]).unwrap();
        assert!(!asked["janelas_abertas"].to_string().contains("Planilha"), "titles of other windows stay here");
        assert_eq!(person.asked.len(), if sent { 1 } else { 2 });
    }
}

#[test]
fn a_routine_runs_without_a_model_respects_the_cards_and_takes_a_correction() {
    let book = |steps: &[&str]| {
        let mut book = Book::default();
        book.keep(None, Routine { name: "Bom dia".into(), aliases: vec![], steps: steps.iter().map(|s| s.to_string()).collect() }).unwrap();
        Mutex::new(book)
    };
    let run = |book: &Mutex<Book>, person: &mut Someone| {
        let (mut room, stop) = (room(), StopSignal::default());
        let mut task = Task::new(&mut room, person, &stop, 0, false);
        task.book = Some(book);
        let mut mind = Script(vec!["nada"], vec![]);
        task.run("bom dia", Some(&mut mind));
        assert_eq!(task.calls, 0);
        room.log
    };
    let day = book(&["use o perfil João Vitor", "escreva Ana no campo Nome", "clique em Salvar", "role devagar"]);
    let mut person = Someone::default();
    assert_eq!(run(&day, &mut person), ["por trás em 3: Nome do cliente=Ana", "por trás em 3: Salvar"]);
    assert!(matches!(person.read[..], [(Reading::Start(_), Some(3))]));
    assert!(person.said.last().unwrap().contains("pronta"));

    let mut person = Someone { news: vec![vec![], vec!["não, no perfil Trabalho".into()]], ..Someone::default() };
    assert_eq!(run(&day, &mut person), ["por trás em 2: Nome do cliente=Ana", "por trás em 2: Salvar"], "corrected before the second step");

    let mut person = Someone::default();
    assert!(run(&book(&["clique em Enviar no perfil João Vitor", "clique em Salvar"]), &mut person).is_empty(), "sending still asks");
    assert!(person.asked[0].contains("Enviar") && person.said.last().unwrap().contains("passo 1"));
}

#[test]
fn opening_a_program_never_takes_the_keyboard_of_who_types() {
    assert_eq!(does("abra a calculadora").0, ["abrir calculadora"]);
    let (mut room, mut person) = (Room { typing: false, ..room() }, Someone::default());
    ask(&mut room, &mut person, "abra a calculadora", None);
    assert_eq!(room.log, ["abrir calculadora", "FRENTE calculadora"]);
}

/// Writes one letter at a time, as a model does, and tells what was done until each.
struct Slow(&'static str, Vec<usize>, *const Vec<String>);
impl Mind for Slow {
    fn ask(&mut self, _: &str, _: &dyn Fn() -> bool) -> Result<String, String> {
        Ok(self.0.into())
    }
    fn follow(&mut self, _: &str, _: &dyn Fn() -> bool, partial: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
        for (end, _) in self.0.char_indices() {
            let acted = partial(&self.0[..end]);
            // SAFETY: the room lives longer than this model, and nobody changes it now.
            let done = unsafe { &*self.2 }.len();
            assert_eq!(acted, done > 0);
            self.1.push(done);
        }
        Ok(self.0.into())
    }
}

#[test]
fn the_first_action_runs_while_the_model_still_writes_the_second() {
    let mut room = room();
    let mut person = Someone::default();
    let answer = r#"{"acoes":[{"tipo":"clicar","alvo":"e1"},{"tipo":"clicar","alvo":"e4"},{"tipo":"rolar","direcao":"baixo"}],"fala":"","fim":true}"#;
    let mut mind = Slow(answer, vec![], &raw const room.log);
    let stop = StopSignal::default();
    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.run("faça os três passos, por favor", Some(&mut mind));
    assert_eq!(task.calls, 1, "one trip for everything");
    for count in [1, 2, 3] {
        assert!(mind.1.iter().filter(|done| **done == count).count() > 5, "{count}: {:?}", mind.1);
    }
    assert_eq!(room.log, ["por trás em 1: Salvar", "por trás em 1: Voltar", "rolar em 1 true"], "and nothing twice");
}

#[test]
fn a_step_with_consequence_waits_for_the_new_screen() {
    let mut room = room();
    let mut person = Someone { answers: vec![Answer::Once], ..Someone::default() };
    let mut mind = Script(vec![r#"{"fala":"","acoes":[{"tipo":"clicar","alvo":"e1"},{"tipo":"clicar","alvo":"e3"}],"fim":false}"#, r#"{"fala":"fim","acoes":[],"fim":true}"#], vec![]);
    let stop = StopSignal::default();
    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.run("faça isso para mim, por favor", Some(&mut mind));
    assert_eq!((task.calls, room.log.len()), (2, 1), "Enviar is not pressed in a screen that was not seen");
}

#[test]
fn several_orders_in_one_sentence_need_no_model() {
    assert_eq!(does("role para baixo no João Vitor e mostre o João Vitor").0, ["rolar em 3 true", "FRENTE Planilha"]);
    assert_eq!(does("mostre o João Vitor, depois minimize o WhatsApp").0, ["FRENTE Planilha", "minimizar WhatsApp"]);
    // The model gets only a request whose first part is known to be done.
    let (mut room, mut person) = (room(), Someone::default());
    let mut mind = Script(vec![r#"{"fala":"pronto","acoes":[],"fim":true}"#], vec![]);
    let stop = StopSignal::default();
    Task::new(&mut room, &mut person, &stop, 0, false).run("abra o UOL e clique na notícia que fala do salário mínimo", Some(&mut mind));
    assert_eq!(room.log, ["site https://www.uol.com.br/"]);
    let prompt: serde_json::Value = serde_json::from_str(&mind.1[0]).unwrap();
    assert!(prompt["ja_feito"][0].as_str().unwrap().contains("uol.com.br"), "{}", prompt["ja_feito"]);
}

#[test]
fn both_is_an_answer_and_what_is_hidden_is_not_minimized_again() {
    let (mut room, mut person) = (room(), Someone::default());
    let doubt = ask(&mut room, &mut person, "minimize o Chrome", None);
    assert!(person.said[0].contains("Qual deles?"));
    ask(&mut room, &mut person, "os dois", doubt);
    assert_eq!(room.log, ["minimizar Notícias", "minimizar Planilha"]);
    room.log.clear();
    room.windows[1].minimized = true;
    ask(&mut room, &mut person, "minimize o Chrome", None);
    assert_eq!(room.log, ["minimizar Planilha"]);
}

#[test]
fn with_everything_allowed_only_a_payment_asks_every_time() {
    let click = |room: &mut Room, person: &mut Someone, name: &str| {
        ask(room, person, &format!("clique em {name}"), None);
    };
    let store = Mutex::new(Store::default());
    let (mut room, mut person) = (room(), Someone { free: true, ..Someone::default() });
    for name in ["Enviar", "Entrar com gov br"] {
        click(&mut room, &mut person, name);
    }
    assert_eq!((room.log.len(), person.asked.len()), (2, 0));
    let stop = StopSignal::default();
    for (answer, done) in [(Answer::No, 2), (Answer::Once, 3), (Answer::No, 3)] {
        person.answers = vec![answer];
        let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
        task.grants = Some(&store);
        task.run("clique em Pagar com Pix", None);
        assert_eq!(room.log.len(), done, "each payment has its own click");
    }
    assert_eq!((person.money, person.asked.len()), (3, 3));
    // Without it, a login and a payment stay with the person.
    let mut person = Someone { answers: vec![Answer::Once; 2], ..Someone::default() };
    for name in ["Entrar com gov br", "Pagar com Pix"] {
        click(&mut room, &mut person, name);
    }
    assert!(room.log.len() == 3 && person.asked.is_empty());
}

#[test]
fn notes_on_the_screen_and_a_whole_table_in_one_step() {
    let mut room = room();
    let mut person = Someone { answers: vec![Answer::Once; 2], ..Someone::default() };
    let answer = r#"{"titulo":"Planilha da viagem","fala":"","fim":true,"acoes":[{"tipo":"anotar","texto":"Montar a tabela"},{"tipo":"anotar","alvo":"e1","texto":"Aqui"},{"tipo":"tabela","nome":"A1","texto":"Item\tValor\nHotel\t2100"},{"tipo":"concluir","texto":"Montar a tabela"}]}"#;
    let mut mind = Script(vec![answer], vec![]);
    let stop = StopSignal::default();
    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.run("simule uma viagem nessa planilha, por favor", Some(&mut mind));
    assert_eq!(task.calls, 1);
    assert_eq!(room.log, ["nota Montar a tabela -1", "nota Aqui 0", "tabela em 3 A1: Item\tValor\nHotel\t2100", "feito Montar a tabela"]);
    assert!(person.asked[0].starts_with("Preencher a planilha a partir de A1") && person.asked.len() == 2, "{:?}", person.asked);
    assert_eq!(person.titles, ["Planilha da viagem"]);
}

#[test]
fn a_message_waits_for_the_word_that_sends_it() {
    let mut room = Room { chat: true, ..room() };
    let mut person = Someone { answers: vec![Answer::Once; 4], ..Someone::default() };
    let stop = StopSignal::default();
    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.run("escreva oi, tudo bem? no campo Digite uma mensagem", None);
    let draft = task.draft.take();
    assert_eq!(draft.as_ref().map(|(window, field)| (window.handle, field.as_str())), Some((1, "Digite uma mensagem")));
    assert!(!room.log.iter().any(|line| line.contains("enter")), "{:?}", room.log);
    // The field is empty now: someone sent it or erased it.
    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.draft = draft.clone();
    task.run("envie", None);
    assert!(!room.log.iter().any(|line| line.contains("enter")), "{:?}", room.log);
    room.draft = Some("oi, tudo bem?".into());
    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.draft = draft;
    task.run("pode enviar", None);
    assert_eq!((task.calls, task.draft.is_none()), (0, true));
    assert_eq!(room.log.iter().filter(|line| line.contains("enter")).count(), 1, "{:?}", room.log);
    assert_eq!(person.said.last().map(String::as_str), Some("Enviei."));
}

#[test]
fn a_program_is_not_the_page_with_the_same_name() {
    let (mut room, mut person) = (room(), Someone::default());
    room.windows = vec![window(2, "chrome.exe", "Loja · Gestão - Google Chrome", Some("Default")), window(7, "Gestao Azul.exe", "Visão Geral | Gestão", None)];
    for said in ["Abra o sistema gestão.", "Traga o programa de gestão para frente.", "Abra o sistema de gestão no meu PC."] {
        room.log.clear();
        ask(&mut room, &mut person, said, None);
        assert_eq!(room.log, ["FRENTE Visão"], "{said}");
    }
}

#[test]
fn a_short_question_that_is_not_enough_becomes_the_whole_one() {
    let (mut room, mut person) = (room(), Someone::default());
    let (stop, mut mind) = (StopSignal::default(), Script(vec![r#"{"fala":"","acoes":[],"fim":false}"#, r#"{"fala":"","acoes":[{"tipo":"clicar","alvo":"e4"}],"fim":true}"#], vec![]));
    let mut task = Task::new(&mut room, &mut person, &stop, 0, false);
    task.run("clique naquilo que eu falei", Some(&mut mind));
    assert!(task.calls >= 2);
    assert!(mind.1[0].starts_with("{\"antes\"") && mind.1[0].len() < 1_500 && !mind.1[1].starts_with("{\"antes\""));
}

#[test]
fn a_misheard_window_is_found_or_asked_and_never_a_dead_end() {
    let (mut room, mut person) = (room(), Someone::default());
    room.windows.push(window(4, "claude.exe", "Projeto novo — Claude", None));
    ask(&mut room, &mut person, "minimize o Claudio", None);
    assert_eq!(room.log.len(), 1, "{:?}", room.log);
    room.log.clear();
    let doubt = ask(&mut room, &mut person, "minimize a especialidade", None);
    assert!(person.said.last().unwrap().contains("Não achei \"especialidade\". Qual deles?") && room.log.is_empty(), "{:?}", person.said);
    ask(&mut room, &mut person, "4", doubt);
    assert_eq!(room.log.len(), 1);
}
