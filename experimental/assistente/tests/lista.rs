//! Boxes, long lists, rules and pop-ups, with an invented page.
use assistente::agent::{Answer, Desktop, Hand, Mind, Person, Question, StopSignal, Task};
use assistente::easy::Today;
use assistente::learn::Step;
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
    typed: Vec<String>,
    /// What shows up only with the mouse over a message.
    hidden: Vec<(u32, &'static str, &'static str)>,
}
fn window(handle: isize, process: &str) -> Window {
    let bounds = Rect { x: 0, y: 0, width: 800, height: 600 };
    Window {
        handle,
        title: if process == "chat.exe" { "WhatsApp".into() } else { format!("Loja - {process}") },
        process: process.into(),
        monitor: 1,
        minimized: false,
        maximized: false,
        covered: false,
        bounds,
        profile: None,
    }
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
        vec![window(1, "claude.exe"), window(2, "chrome.exe"), window(3, "chat.exe")]
    }
    fn observe(&mut self, window: &WindowRef) -> Result<Observation, String> {
        let element = |(at, (id, role, name)): (usize, &(u32, &str, &str))| AccessibleElement {
            id: id.to_string(),
            role: (*role).into(),
            name: (*name).into(),
            bounds: if *role == "Document" { Rect { x: 0, y: 0, width: 800, height: 600 } } else { Rect { x: 0, y: if *id == 50 { 35 } else { at as i32 * 30 }, width: 90, height: 20 } },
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
    fn hover(&mut self, _: &Observation, _: usize) -> Result<(), String> {
        let new: Vec<_> = self.hidden.iter().filter(|new| new.0 < 60 && !self.list.contains(new)).copied().collect();
        self.list.extend(new);
        Ok(())
    }
    fn restore(&mut self, w: &Window) -> Result<(), String> {
        self.sheets.push(format!("voltar {}", w.process));
        Ok(())
    }
    fn write_behind(&mut self, _: &Observation, _: usize, text: &str) -> Result<(), Hand> {
        self.typed.push(text.into());
        Ok(())
    }
    fn written(&mut self, _: &Observation, _: usize) -> Option<String> {
        self.typed.last().cloned()
    }
    fn quietly(&mut self, o: &Observation, index: usize, text: Option<&str>) -> Result<(), Hand> {
        if let Some(text) = text {
            self.typed.push(text.into());
            // A search shows who has the name.
            let new: Vec<_> = self.hidden.iter().filter(|new| new.0 >= 70 && !self.list.contains(new)).copied().collect();
            self.list.extend(new);
            return Ok(());
        }
        let id: u32 = o.elements[index].id.parse().unwrap();
        self.clicked.push(id);
        if self.frozen {
            return Ok(());
        }
        match o.elements[index].role.as_str() {
            "CheckBox" if self.chosen.contains(&id) => self.chosen.retain(|other| *other != id),
            "CheckBox" => self.chosen.push(id),
            // A conversation opens, and the field says whose it is.
            "ListItem" => self.list.iter_mut().filter(|(.., name)| name.starts_with("Digite")).for_each(|(.., name)| *name = "Digite uma mensagem para Marina"),
            "Button" if o.elements[index].name == "Reagir" => {
                let new: Vec<_> = self.hidden.iter().filter(|new| new.0 >= 60).copied().collect();
                self.list.extend(new);
            }
            "Hyperlink" => {}
            _ => self.list.retain(|(other, ..)| *other != id),
        }
        Ok(())
    }
    fn links(&mut self, o: &Observation) -> Vec<(usize, String)> {
        o.elements.iter().enumerate().filter(|(_, e)| e.name.starts_with("https")).map(|(index, e)| (index, e.name.clone())).collect()
    }
    fn address(&mut self, _: &WindowRef) -> Option<String> {
        Some("https://www.youtube.com/results?search_query=x".into())
    }
    fn today(&mut self) -> Option<Today> {
        Some(Today { year: 2026, month: 12, day: 24, hour: 9, minute: 5 })
    }
    fn open_tab_of(&mut self, host: &str) -> bool {
        self.sheets.push(format!("aba {host}"));
        host == "uol.com.br"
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

#[test]
fn what_worked_once_runs_without_the_model_and_falls_back() {
    let list = vec![(1, "Document", "Site"), (2, "Hyperlink", "SiteVB"), (3, "Button", "Enviar"), (4, "Edit", "Nome")];
    let mut page = Page { list: list.clone(), ..Page::default() };
    let (mut person, stop) = (Someone::default(), StopSignal::default());
    let mut mind = Script(vec![plan(r#"{"tipo":"clicar","alvo":"e2"},{"tipo":"rolar","direcao":"baixo","quantidade":2}"#, true)], vec![]);
    let mut task = Task::new(&mut page, &mut person, &stop, 0, false);
    task.run("vá na parte de saúde do portal", Some(&mut mind));
    let steps = task.learned.take().unwrap();
    assert_eq!(steps, [Step::Click("Hyperlink".into(), "SiteVB".into(), "chrome.exe".into()), Step::Scroll(true, 2)]);
    let mut again = Task::new(&mut page, &mut person, &stop, 0, false);
    again.known = Some(steps.clone());
    again.run("vá na parte de saúde do portal", None);
    assert!(!again.unlearned && again.calls == 0);
    assert_eq!((page.clicked.len(), person.said.last().unwrap().as_str()), (2, "Rolei para baixo."));
    // The page changed: the model does it, and what was learned goes away.
    page.list.remove(1);
    let mut mind = Script(vec![plan("", true)], vec![]);
    let mut other = Task::new(&mut page, &mut person, &stop, 0, false);
    other.known = Some(steps);
    other.run("vá na parte de saúde do portal", Some(&mut mind));
    assert!(other.unlearned && !mind.1.is_empty());
    // Sending and writing are never repeated by themselves.
    for step in [r#"{"tipo":"clicar","alvo":"e3"}"#, r#"{"tipo":"digitar","alvo":"e4","texto":"oi"}"#] {
        let mut page = Page { list: list.clone(), ..Page::default() };
        let mut task = Task::new(&mut page, &mut person, &stop, 0, false);
        task.run("faça o que falta nessa tela do portal", Some(&mut Script(vec![plan(step, true), plan("", true)], vec![])));
        assert!(task.learned.is_none(), "{step}");
    }
}

#[test]
fn opens_a_conversation_by_name_and_does_not_write_in_another() {
    let list = vec![(1, "ListItem", "Marina 13:40 Oi, tudo bem?"), (2, "ListItem", "Vitrine Azul 12:00"), (3, "Edit", "Digite uma mensagem para Caio")];
    let mut page = Page { list: list.clone(), ..Page::default() };
    let (person, prompts) = run(&mut page, "abra a conversa com a Marina", "", &[plan("", true)]);
    assert_eq!((page.clicked, prompts.len(), person.said.last().unwrap().as_str()), (vec![1], 0, "Abri a conversa: marina."));
    let mut page = Page { list, ..Page::default() };
    let step = plan(r#"{"tipo":"digitar","alvo":"e3","texto":"chego já"}"#, true);
    let (_, prompts) = run(&mut page, "escreva que chego já na conversa com a Marina", "", &[step, plan("", true)]);
    assert!(page.typed.is_empty() && prompts[1].contains("a conversa aberta é de caio"), "{prompts:?}");
}

#[test]
fn reacts_to_the_message_that_was_meant() {
    let list = vec![(1, "Text", "Conversa"), (2, "ListItem", "Marina: já cheguei 13:48"), (3, "Edit", "Digite uma mensagem")];
    let hidden = vec![(50, "Button", "Reagir"), (60, "Button", "👍"), (61, "Button", "❤\u{fe0f}")];
    let mut page = Page { list: list.clone(), hidden, ..Page::default() };
    let step = plan(r#"{"tipo":"mensagem","alvo":"e2","texto":"reagir:❤️"}"#, true);
    run(&mut page, "reaja com coração na mensagem dela", "", std::slice::from_ref(&step));
    assert_eq!(page.clicked, [50, 61]);
    let mut page = Page { list, ..Page::default() };
    let (_, prompts) = run(&mut page, "reaja com coração na mensagem dela", "", &[step, plan("", true)]);
    assert!(page.clicked.is_empty() && prompts[1].contains("não apareceram"));
}

#[test]
fn data_of_the_person_never_goes_to_the_model() {
    let mut page = Page { list: vec![(1, "Edit", "Telefone")], ..Page::default() };
    let (mut person, stop) = (Someone::default(), StopSignal::default());
    let step = |field: &str| plan(&format!(r#"{{"tipo":"digitar","alvo":"e1","texto":"{{{{{field}}}}}"}}"#), false);
    let mut mind = Script(vec![step("telefone"), step("email"), plan("", true)], vec![]);
    let mut task = Task::new(&mut page, &mut person, &stop, 0, false);
    task.data = vec![("telefone".into(), "77 98888-1234".into())];
    task.run("preencha o formulário com os meus dados", Some(&mut mind));
    assert!(task.did.iter().all(|line| !line.contains("98888")));
    assert_eq!(page.typed, ["77 98888-1234"]);
    assert!(mind.1.iter().all(|prompt| !prompt.contains("98888")) && mind.1[1].contains("{{telefone}}") && mind.1[2].contains("não tenho o dado"));
}

#[test]
fn goes_back_from_the_last_thing() {
    let mut page = Page { list: vec![(1, "Edit", "Nome")], typed: vec!["Ana".into()], ..Page::default() };
    let (mut person, stop) = (Someone::default(), StopSignal::default());
    let mut task = Task::new(&mut page, &mut person, &stop, 0, false);
    task.run("minimize o chrome", None);
    task.run("faça a troca do nome da ficha", Some(&mut Script(vec![plan(r#"{"tipo":"digitar","alvo":"e1","texto":"Bia"}"#, true)], vec![])));
    task.target = None;
    task.run("desfaça", None);
    task.run("desfaça", None);
    assert!(task.reverse.is_empty());
    assert_eq!((page.typed, page.sheets), (vec!["Ana".to_string(), "Bia".into(), "Ana".into()], vec!["voltar chrome.exe".to_string()]));
}

#[test]
fn finds_who_is_not_in_the_list_by_the_search() {
    let list = vec![(3, "Edit", "Pesquisar ou começar uma nova conversa"), (4, "Edit", "Digite uma mensagem para Caio")];
    let mut page = Page { list: list.clone(), hidden: vec![(70, "ListItem", "Marina 13:40 Oi, tudo bem?")], ..Page::default() };
    let (person, prompts) = run(&mut page, "procure pelo contato Marina", "", &[plan("", true)]);
    assert_eq!((page.typed, page.clicked, prompts.len(), person.said.last().unwrap().as_str()), (vec!["marina".to_string()], vec![70], 0, "Abri a conversa: marina."));
    // Two with the same name: the model asks.
    let mut page = Page { list, hidden: vec![(70, "ListItem", "Marina Alves"), (71, "ListItem", "Marina Costa")], ..Page::default() };
    let (_, prompts) = run(&mut page, "procure pelo contato Marina", "", &[plan("", true)]);
    assert!(page.clicked.is_empty() && !prompts.is_empty());
}

#[test]
fn answers_and_chooses_without_the_model() {
    let videos = || {
        vec![
            (1, "Document", "Site"),
            (2, "Hyperlink", "https://www.youtube.com/watch?v=aaa"),
            (3, "Hyperlink", "https://www.youtube.com/watch?v=aaa"),
            (4, "Hyperlink", "https://www.youtube.com/watch?v=bbb"),
        ]
    };
    for (text, clicked, said) in
        [("quanto é 15% de 300?", vec![], "Dá 45."), ("que horas são?", vec![], "São 09:05."), ("abra o segundo vídeo", vec![4], "Pronto."), ("clique no primeiro resultado", vec![2], "Pronto.")]
    {
        let mut page = Page { list: videos(), ..Page::default() };
        let (person, prompts) = run(&mut page, text, "", &[plan("", true)]);
        assert_eq!((page.clicked, prompts.len(), person.said.last().unwrap().as_str()), (clicked, 0, said), "{text}");
    }
}

#[test]
fn cookies_follow_the_order_and_the_rule() {
    let list = || vec![(1, "Document", "Site"), (2, "Button", "Aceitar todos"), (3, "Button", "Rejeitar todos")];
    for (text, clicked) in [("aceite os cookies", 2), ("recuse os cookies", 3)] {
        let mut page = Page { list: list(), ..Page::default() };
        let (_, prompts) = run(&mut page, text, "", &[plan("", true)]);
        assert_eq!((page.clicked, prompts.len()), (vec![clicked], 0), "{text}");
    }
    let mut page = Page { list: list(), ..Page::default() };
    run(&mut page, "abra o site exemplo.com.br", "Recusar cookies opcionais ao abrir um site", &[plan("", true)]);
    assert_eq!(page.clicked, [3]);
}

#[test]
fn a_site_that_is_open_is_only_shown() {
    let rule = "Usar a aba que já está aberta em vez de abrir outra";
    let mut page = Page::default();
    let (person, _) = run(&mut page, "abra o site do UOL", rule, &[plan("", true)]);
    assert_eq!((page.sheets, person.said.last().unwrap().as_str()), (vec!["aba uol.com.br".to_string()], "Já estava aberto: fui para a aba."));
    let mut page = Page::default();
    run(&mut page, "pesquise bolo no YouTube", rule, &[plan("", true)]);
    assert!(page.sheets.is_empty());
}

#[test]
fn alone_it_says_so_and_never_calls_the_model() {
    let mut page = Page::default();
    let (mut person, mut mind, stop) = (Someone::default(), Script(vec![plan("", true)], vec![]), StopSignal::default());
    let mut task = Task::new(&mut page, &mut person, &stop, 0, false);
    task.alone = true;
    task.run("compare os preços dessa página e me diga o melhor", Some(&mut mind));
    assert_eq!((task.calls, mind.1.len()), (0, 0));
    assert!(person.said.last().unwrap().contains("sem IA"));
}
