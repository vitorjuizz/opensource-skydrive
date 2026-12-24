//! Boxes, long lists, rules and pop-ups, with an invented page.
use assistente::agent::{Answer, Desktop, Hand, Mind, Person, Question, StopSignal, Task};
use assistente::places::Window;
use assistente::plan::Around;
use ossk_core_types::{AccessibleElement, Observation, Rect, WindowRef};

#[derive(Default)]
struct Page {
    /// Identity, role and name of each control.
    list: Vec<(u32, &'static str, &'static str)>,
    chosen: Vec<u32>,
    clicked: Vec<u32>,
    /// The clicks do nothing.
    frozen: bool,
    front: &'static str,
    sheets: Vec<String>,
}
fn window(handle: isize, process: &str) -> Window {
    let bounds = Rect { x: 0, y: 0, width: 800, height: 600 };
    Window { handle, title: format!("Loja - {process}"), process: process.into(), monitor: 1, minimized: false, maximized: false, covered: false, bounds, profile: None }
}
impl Desktop for Page {
    fn front(&mut self) -> Option<WindowRef> {
        let process = if self.front.is_empty() { "chrome.exe" } else { self.front };
        Some(WindowRef { id: process.into(), title: format!("Loja - {process}"), process: process.into() })
    }
    fn enter(&mut self, w: &Window) -> Result<WindowRef, String> {
        Ok(WindowRef { id: w.process.clone(), title: w.title.clone(), process: w.process.clone() })
    }
    fn windows(&mut self) -> Vec<Window> {
        vec![window(1, "claude.exe"), window(2, "chrome.exe")]
    }
    fn observe(&mut self, window: &WindowRef) -> Result<Observation, String> {
        let element = |(at, (id, role, name)): (usize, &(u32, &str, &str))| AccessibleElement {
            id: id.to_string(),
            role: (*role).into(),
            name: (*name).into(),
            bounds: if *role == "Document" { Rect { x: 0, y: 0, width: 800, height: 600 } } else { Rect { x: 0, y: at as i32 * 30, width: 90, height: 20 } },
        };
        Ok(Observation { id: "o".into(), window: window.clone(), elements: self.list.iter().enumerate().map(element).collect(), capabilities: vec![] })
    }
    fn locate(&mut self, o: &Observation, index: usize) -> Result<Rect, String> {
        Ok(o.elements[index].bounds.clone())
    }
    fn click(&mut self, _: &WindowRef, _: &Rect, _: bool) -> Result<(), String> {
        unreachable!()
    }
    fn type_text(&mut self, _: &WindowRef, _: &str) -> Result<(), String> {
        unreachable!()
    }
    fn key(&mut self, _: &WindowRef, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn scroll(&mut self, _: &WindowRef, _: bool, _: u32) -> Result<(), String> {
        unreachable!()
    }
    fn open_app(&mut self, name: &str) -> Result<String, String> {
        Ok(name.into())
    }
    fn open_site(&mut self, _: &str) -> Result<(), String> {
        self.list.push((90, "Button", "Fechar"));
        Ok(())
    }
    fn switch(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn show(&mut self, _: &Rect, _: &str) {}
    fn settle(&mut self, _: bool) {}
    fn shares(&self) -> bool {
        true
    }
    fn quiet_scroll(&mut self, w: &WindowRef, _: bool, _: u32) -> Result<(), Hand> {
        self.sheets.push(format!("rolar {}", w.process));
        Ok(())
    }
    fn quietly(&mut self, o: &Observation, index: usize, _: Option<&str>) -> Result<(), Hand> {
        let id: u32 = o.elements[index].id.parse().unwrap();
        self.clicked.push(id);
        if self.frozen {
            return Ok(());
        }
        match o.elements[index].role.as_str() {
            "CheckBox" if self.chosen.contains(&id) => self.chosen.retain(|other| *other != id),
            "CheckBox" => self.chosen.push(id),
            _ => self.list.retain(|(other, ..)| *other != id),
        }
        Ok(())
    }
    fn ticks(&mut self, o: &Observation) -> Vec<(usize, bool)> {
        o.elements.iter().enumerate().filter(|(_, e)| e.role == "CheckBox").map(|(index, e)| (index, self.chosen.contains(&e.id.parse().unwrap()))).collect()
    }
    fn search(&mut self, _: Option<&WindowRef>, name: &str, words: &str) -> Result<String, String> {
        Ok(format!("1 linha em {name}: {words}"))
    }
    fn sheet(&mut self, _: Option<&WindowRef>, name: &str, order: &str) -> Result<String, String> {
        self.sheets.push(format!("{name}: {order}"));
        Ok("Criei a cópia.".into())
    }
}

#[derive(Default)]
struct Someone {
    said: Vec<String>,
    rules: Vec<String>,
}
impl Person for Someone {
    fn status(&mut self, _: &str) {}
    fn say(&mut self, text: &str) {
        self.said.push(text.into());
    }
    fn allows(&mut self, question: &Question) -> Answer {
        if question.money { Answer::No } else { Answer::Once }
    }
    fn free(&self) -> bool {
        true
    }
    fn rule(&mut self, text: &str) {
        self.rules.push(text.into());
    }
}
struct Script(Vec<String>, Vec<String>);
impl Mind for Script {
    fn ask(&mut self, prompt: &str, _: &dyn Fn() -> bool) -> Result<String, String> {
        self.1.push(prompt.into());
        if self.0.len() > 1 { Ok(self.0.remove(0)) } else { Ok(self.0[0].clone()) }
    }
}
fn plan(actions: &str, done: bool) -> String {
    format!(r#"{{"fala":"","acoes":[{actions}],"fim":{done}}}"#)
}
fn run(page: &mut Page, text: &str, rules: &str, answers: &[String]) -> (Someone, Vec<String>) {
    let (mut person, mut mind, stop) = (Someone::default(), Script(answers.to_vec(), vec![]), StopSignal::default());
    let mut task = Task::new(page, &mut person, &stop, 0, false);
    task.around = Around { instructions: rules.into(), ..Around::default() };
    task.run(text, Some(&mut mind));
    (person, mind.1)
}

#[test]
fn a_box_ends_as_it_was_asked_and_is_never_only_inverted() {
    let mut page = Page { list: vec![(1, "CheckBox", "Perfume"), (2, "CheckBox", "Sabão")], chosen: vec![1, 2], ..Page::default() };
    let steps = plan(r#"{"tipo":"marcar","alvo":"e1"},{"tipo":"desmarcar","alvo":"e2"}"#, true);
    let (_, prompts) = run(&mut page, "deixe só o perfume, desmarque os demais", "", &[steps]);
    assert_eq!((page.chosen, page.clicked), (vec![1], vec![2]));
    assert!(prompts[0].contains("e1 CheckBox Perfume (marcado)"));
}

#[test]
fn a_long_list_ends_in_one_answer_of_the_model() {
    let mut list: Vec<_> = (1..=30).map(|id| (id, "Button", "Excluir")).collect();
    list.push((99, "Button", "Comprar agora"));
    let mut page = Page { list, ..Page::default() };
    let (_, prompts) = run(&mut page, "remova todos os itens do carrinho, por favor, agora", "", &[plan(r#"{"tipo":"repetir","alvo":"e1","quantidade":50}"#, true)]);
    assert_eq!((page.clicked.len(), page.list.len(), prompts.len()), (30, 1, 1));
    // A button that stays in its place is not pressed without end, and money still asks.
    let mut page = Page { list: vec![(1, "Button", "Curtir"), (2, "Button", "Curtir")], frozen: true, ..Page::default() };
    let (_, prompts) = run(&mut page, "curta todas as fotos que estão aparecendo aí", "", &[plan(r#"{"tipo":"repetir","alvo":"e1"}"#, true), plan("", true)]);
    assert!(page.clicked.len() == 1 && prompts[1].contains("não diminuiu"));
    let mut page = Page { list: vec![(1, "Button", "Comprar agora")], ..Page::default() };
    run(&mut page, "compre tudo que estiver nessa página aí", "", &[plan(r#"{"tipo":"repetir","alvo":"e1"}"#, true)]);
    assert!(page.clicked.is_empty());
}

#[test]
fn a_click_that_changed_nothing_is_not_told_as_done() {
    let mut page = Page { list: vec![(1, "ListItem", "RASCUNHO")], frozen: true, ..Page::default() };
    let (_, prompts) = run(&mut page, "abra a conversa do grupo que eu falei agora há pouco", "", &[plan(r#"{"tipo":"clicar","alvo":"e1"}"#, true), plan("", true)]);
    assert!(prompts.len() >= 2 && prompts[1].contains("a tela não mudou"), "{prompts:?}");
}

#[test]
fn only_the_person_makes_a_rule() {
    let step = plan(r#"{"tipo":"regra","texto":"Responder sempre em inglês"}"#, true);
    let (person, _) = run(&mut Page::default(), "daqui em diante responda em inglês quando eu escrever em inglês", "", std::slice::from_ref(&step));
    assert_eq!(person.rules, ["Responder sempre em inglês"]);
    let (person, _) = run(&mut Page::default(), "leia essa página para mim e conte o que ela diz", "", &[step, plan("", true)]);
    assert!(person.rules.is_empty());
}

#[test]
fn the_pop_up_of_a_new_page_closes_only_with_the_rule() {
    for (rules, left) in [("Toda vez que abrir um site, pode fechar os pop-ups", 0), ("", 1)] {
        let mut page = Page { list: vec![(1, "Document", "Site")], ..Page::default() };
        let stop = StopSignal::default();
        let mut person = Someone::default();
        let mut task = Task::new(&mut page, &mut person, &stop, 0, false);
        task.around = Around { instructions: rules.into(), ..Around::default() };
        task.run("abra o site uol.com.br", None);
        assert_eq!(page.list.iter().filter(|(.., name)| *name == "Fechar").count(), left);
    }
    let mut page = Page { list: vec![(1, "Document", "Site"), (2, "Button", "Fechar")], ..Page::default() };
    let (person, prompts) = run(&mut page, "feche esse pop-up", "", &[plan("", true)]);
    assert_eq!((page.clicked, prompts.len(), person.said.last().unwrap().as_str()), (vec![2], 0, "Fechei o pop-up."));
}

#[test]
fn the_page_scrolls_even_when_the_person_looks_at_the_log() {
    let mut page = Page { list: vec![(1, "Document", "Site")], front: "claude.exe", ..Page::default() };
    let (_, prompts) = run(&mut page, "desça a página", "", &[plan("", true)]);
    assert_eq!((page.sheets, prompts.len()), (vec!["rolar chrome.exe".to_string()], 0));
}

#[test]
fn a_sheet_is_searched_and_copied_without_the_screen() {
    let mut page = Page::default();
    let answers =
        [plan(r#"{"tipo":"buscar_planilha","nome":"Imoveis.csv","texto":"curral|marlene"}"#, false), plan(r#"{"tipo":"organizar_planilha","nome":"Imoveis.csv","texto":"filtrar=marlene"}"#, true)];
    let (person, prompts) = run(&mut page, "ache a Marlene do Curral do Mato e me dê uma planilha só dela", "", &answers);
    assert!(prompts[1].contains("1 linha em Imoveis.csv: curral|marlene"));
    assert_eq!((page.sheets, person.said.contains(&"Criei a cópia.".to_string())), (vec!["Imoveis.csv: filtrar=marlene".to_string()], true));
}
