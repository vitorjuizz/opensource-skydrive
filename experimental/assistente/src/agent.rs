//! The loop: look, plan, judge, ask, act, look again.
use crate::grants::{Scope, Store, scope};
use crate::guard::{self, Verdict};
use crate::local::{self, Command};
use crate::plan::{self, Action};
use ossk_core_types::{Observation, Rect, WindowRef};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

pub const MAX_TURNS: usize = 25;

/// Raised by the person. A task holds the number it started with: any raise after
/// that ends it, even if another task starts later.
#[derive(Debug, Default)]
pub struct StopSignal(AtomicU64);
impl StopSignal {
    pub const fn new() -> Self {
        Self(AtomicU64::new(0))
    }
    pub fn raise(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    pub fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// The computer. Errors are short sentences for the person and the model.
pub trait Desktop {
    fn front(&mut self) -> Option<WindowRef>;
    fn observe(&mut self, window: &WindowRef) -> Result<Observation, String>;
    /// Where the control is now. Fails if it changed, moved or is covered.
    fn locate(&mut self, observation: &Observation, index: usize) -> Result<Rect, String>;
    fn click(&mut self, window: &WindowRef, place: &Rect, double: bool) -> Result<(), String>;
    fn type_text(&mut self, window: &WindowRef, text: &str) -> Result<(), String>;
    fn key(&mut self, window: &WindowRef, keys: &str) -> Result<(), String>;
    fn scroll(&mut self, window: &WindowRef, down: bool, amount: u32) -> Result<(), String>;
    fn open_app(&mut self, name: &str) -> Result<String, String>;
    fn open_site(&mut self, address: &str) -> Result<(), String>;
    fn switch(&mut self, name: &str) -> Result<(), String>;
    /// Draws on the screen around a place, without touching it.
    fn show(&mut self, place: &Rect, text: &str);
    /// The person used the mouse or the keyboard during the last step. Waits until
    /// they finish. `None` when they did not touch, `Some(false)` when they go on.
    fn yielded(&mut self) -> Option<bool> {
        None
    }
    /// Waits for the screen to settle.
    fn settle(&mut self, opened: bool);
}

pub trait Person {
    fn status(&mut self, text: &str);
    fn say(&mut self, text: &str);
    /// Anything but `No` only after a physical click on the card.
    fn allows(&mut self, question: &Question) -> Answer;
    /// What the person said since the last time, while the task runs.
    fn news(&mut self) -> Vec<String> {
        Vec::new()
    }
}

/// What the card shows.
pub struct Question<'a> {
    pub what: &'a str,
    pub why: &'a str,
    /// How far "Permitir sempre" would go, when it is offered.
    pub always: Option<&'a str>,
    /// Control that would be touched.
    pub place: Option<Rect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    No,
    Once,
    Always,
}

pub trait Mind {
    fn ask(&mut self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String>;
}
impl Mind for crate::brain::Brain {
    fn ask(&mut self, prompt: &str, stopped: &dyn Fn() -> bool) -> Result<String, String> {
        Self::ask(self, prompt, stopped)
    }
}

pub struct Task<'a> {
    pub desktop: &'a mut dyn Desktop,
    pub person: &'a mut dyn Person,
    pub stop: &'a StopSignal,
    pub started: u64,
    /// A card before every step.
    pub careful: bool,
    /// Releases of the person. `None` asks everything.
    pub grants: Option<&'a Mutex<Store>>,
    pub around: plan::Around,
    typed_in: Option<String>,
    /// Steps released in this task that may run without another card: the ones that
    /// failed before acting, and plain menus, which close when a card is clicked.
    spare: Vec<String>,
}

enum Outcome {
    Done,
    /// The screen may be different: plan again.
    Changed,
    Failed(String),
    Refused(String),
}

impl<'a> Task<'a> {
    pub fn new(desktop: &'a mut dyn Desktop, person: &'a mut dyn Person, stop: &'a StopSignal, started: u64, careful: bool) -> Self {
        Self { desktop, person, stop, started, careful, grants: None, around: plan::Around::default(), typed_in: None, spare: Vec::new() }
    }

    fn stopped(&self) -> bool {
        self.stop.now() != self.started
    }

    fn look(&mut self) -> (Option<Observation>, String) {
        let Some(window) = self.desktop.front() else { return (None, "nenhuma janela aberta na frente".into()) };
        if guard::private_window(&window) {
            return (None, "a janela da frente é de banco, pagamento ou senhas: não leio nem mexo nela".into());
        }
        match self.desktop.observe(&window) {
            Ok(observation) => (Some(observation), String::new()),
            Err(error) => (None, format!("não consegui ler a janela da frente: {error}")),
        }
    }

    pub fn run(&mut self, text: &str, mind: Option<&mut dyn Mind>) {
        match local::parse(text) {
            Some(Command::Stop) => return self.person.say("Parado."),
            Some(command) => {
                if let Some(answer) = self.run_local(&command) {
                    return self.person.say(&answer);
                }
            }
            None => {}
        }
        let Some(mind) = mind else { return self.person.say("Para esse pedido preciso do Claude Code ou do Codex instalado e com o login do seu plano.") };
        self.run_with(text, mind);
    }

    /// `None` when the model should handle it instead.
    fn run_local(&mut self, command: &Command) -> Option<String> {
        let (action, observation) = match command {
            Command::Stop => return None,
            Command::Open(name) => (Action::OpenApp(name.clone()), None),
            Command::Key(keys) => (Action::Key((*keys).into()), self.look().0),
            Command::Scroll { down, amount } => (Action::Scroll { down: *down, amount: *amount }, self.look().0),
            Command::Click(name) => {
                let observation = self.look().0?;
                let index = local::find(&observation, name)?;
                (Action::Click { target: format!("e{}", index + 1), double: false }, Some(observation))
            }
        };
        match self.step(&action, observation.as_ref()) {
            Outcome::Done | Outcome::Changed => Some("Pronto.".into()),
            Outcome::Refused(why) => Some(why),
            Outcome::Failed(_) if self.stopped() => Some("Parado.".into()),
            Outcome::Failed(_) => None,
        }
    }

    fn run_with(&mut self, text: &str, mind: &mut dyn Mind) {
        let mut history: Vec<String> = Vec::new();
        let mut text = text.to_string();
        let mut errors = 0;
        let mut repeated = (String::new(), 0);
        for turn in 0..MAX_TURNS {
            if self.stopped() {
                return self.person.say("Parado.");
            }
            self.hear(&mut text);
            self.person.status(if turn == 0 { "Lendo a janela…" } else { "Conferindo o resultado…" });
            let (observation, note) = self.look();
            self.person.status("Pensando…");
            let (stop, started) = (self.stop, self.started);
            let answer = mind.ask(&plan::prompt(&text, &self.around, &history, observation.as_ref(), &note), &|| stop.now() != started);
            if self.stopped() {
                return self.person.say("Parado.");
            }
            // Something new was said while the model was thinking: this plan is old.
            if self.hear(&mut text) {
                history.push("a pessoa falou de novo antes deste passo".into());
                continue;
            }
            let plan = match answer.and_then(|answer| plan::parse(&answer).map_err(|error| format!("formato: {error}"))) {
                Ok(plan) => plan,
                Err(error) if error.starts_with("formato: ") && errors < 2 => {
                    errors += 1;
                    history.push(format!("sua resposta foi recusada ({error})"));
                    continue;
                }
                Err(error) => return self.person.say(&format!("Não consegui continuar: {error}.")),
            };
            if !plan.say.is_empty() {
                self.person.say(&plan.say);
            }
            // The same plan on the same screen is a loop.
            let state = format!("{:?}{:?}", plan.actions, observation.as_ref().map(|o| &o.elements));
            repeated = if repeated.0 == state { (state, repeated.1 + 1) } else { (state, 1) };
            if repeated.1 >= 3 {
                return self.person.say("Parei: estou repetindo o mesmo passo e a tela não muda.");
            }
            let mut changed = false;
            for action in &plan.actions {
                if self.stopped() {
                    return self.person.say("Parado.");
                }
                if self.hear(&mut text) {
                    changed = true;
                    break;
                }
                let element = self.element(action, observation.as_ref());
                let what = guard::describe(action, element.and_then(|i| observation.as_ref().map(|o| &o.elements[i])), None);
                match self.step(action, observation.as_ref()) {
                    Outcome::Done => history.push(format!("feito: {what}")),
                    Outcome::Changed => {
                        history.push(format!("feito: {what}"));
                        break;
                    }
                    Outcome::Failed(why) => {
                        match self.desktop.yielded() {
                            None => history.push(format!("falhou: {what} ({why})")),
                            Some(true) => {
                                changed = true;
                                history.push(format!("interrompido no meio: {what} (a pessoa usou o mouse ou o teclado; confira o que já ficou pronto antes de continuar)"));
                            }
                            Some(false) => return self.person.say("Parei: você está usando o computador. É só falar para eu continuar."),
                        }
                        break;
                    }
                    Outcome::Refused(why) => return self.person.say(&why),
                }
            }
            if plan.done && !changed && !self.hear(&mut text) {
                return self.person.status("Pronto.");
            }
        }
        self.person.say("Parei: esse pedido passou do limite de passos.");
    }

    /// Adds what the person said to the request.
    fn hear(&mut self, text: &mut String) -> bool {
        let news = self.person.news();
        for more in &news {
            text.push_str("\nA pessoa disse depois: ");
            text.push_str(more);
        }
        !news.is_empty()
    }

    fn element(&self, action: &Action, observation: Option<&Observation>) -> Option<usize> {
        match action {
            Action::Click { target, .. } | Action::Type { target, .. } | Action::Show { target, .. } => plan::index_of(target, observation?.elements.len()),
            _ => None,
        }
    }

    fn step(&mut self, action: &Action, observation: Option<&Observation>) -> Outcome {
        let index = self.element(action, observation);
        let element = index.and_then(|i| observation.and_then(|o| o.elements.get(i)));
        let window = observation.map(|o| &o.window);
        let what = guard::describe(action, element, window);
        let verdict = guard::judge(action, element, window, self.typed_in.as_deref());
        let why = match &verdict {
            Verdict::Never(why) => return Outcome::Refused(format!("Não faço isso: {why}.")),
            Verdict::Ask(why) => Some(*why),
            Verdict::Go if self.careful && !matches!(action, Action::Wait | Action::Show { .. }) => Some("modo cuidadoso ligado"),
            Verdict::Go => None,
        };
        let mut asked = false;
        if let Some(why) = why {
            let scope = self.grants.and_then(|_| scope(action, element, window, self.typed_in.as_deref()));
            let menu = element.is_some_and(|e| e.role == "MenuItem") && verdict == Verdict::Go;
            let spare = self.spare.iter().position(|step| *step == what);
            if let Some(spare) = spare.filter(|_| !menu) {
                self.spare.remove(spare);
            }
            asked = true;
            if spare.is_none() && !self.released(scope.as_ref()) {
                self.person.status("Esperando sua permissão…");
                let question = Question { what: &what, why, always: scope.as_ref().map(|scope| scope.label.as_str()), place: element.map(|e| e.bounds.clone()) };
                match (self.person.allows(&question), &scope) {
                    (Answer::No, _) => return Outcome::Refused(if self.stopped() { "Parado.".into() } else { "Tudo bem, não fiz.".into() }),
                    (Answer::Always, Some(scope)) => self.keep(scope),
                    (Answer::Always, None) | (Answer::Once, _) => {}
                }
            }
        }
        if self.stopped() {
            return Outcome::Failed("parado".into());
        }
        self.person.status(&what);
        let result = self.act(action, observation, index);
        let menu = element.is_some_and(|e| e.role == "MenuItem") && verdict == Verdict::Go;
        if asked && (result.is_err() || menu) && !self.spare.contains(&what) {
            self.spare.push(what);
        }
        if self.stopped() {
            return Outcome::Failed("parado".into());
        }
        match result {
            Ok(changed) => {
                self.desktop.settle(matches!(action, Action::OpenApp(_) | Action::OpenSite(_)));
                if changed { Outcome::Changed } else { Outcome::Done }
            }
            Err(error) => Outcome::Failed(error),
        }
    }

    fn released(&mut self, scope: Option<&Scope>) -> bool {
        let (Some(scope), Some(grants)) = (scope, self.grants) else { return false };
        let Ok(mut grants) = grants.lock() else { return false };
        let released = grants.allows(scope);
        if released {
            grants.used(scope);
        }
        released
    }

    /// The step was allowed either way. The person hears if it was not registered.
    fn keep(&mut self, scope: &Scope) {
        let kept = self.grants.map_or(Err("registro indisponível".to_string()), |grants| grants.lock().map_err(|_| "registro indisponível".to_string())?.keep(scope));
        self.person.say(&match kept {
            Ok(()) => format!("Registrado, não pergunto mais: {}.", scope.label),
            Err(error) => format!("Vou fazer só desta vez: {error}."),
        });
    }

    /// `Ok(true)` when the list of controls is certainly old.
    fn act(&mut self, action: &Action, observation: Option<&Observation>, index: Option<usize>) -> Result<bool, String> {
        let seen = || observation.ok_or("nenhuma janela na frente");
        match action {
            Action::Wait => {}
            Action::Show { text, .. } => {
                let place = self.desktop.locate(seen()?, index.ok_or("alvo desconhecido")?)?;
                self.desktop.show(&place, text);
            }
            Action::OpenApp(name) => {
                self.desktop.open_app(name)?;
                return Ok(true);
            }
            Action::OpenSite(address) => {
                self.desktop.open_site(address)?;
                return Ok(true);
            }
            Action::SwitchWindow(name) => {
                self.desktop.switch(name)?;
                return Ok(true);
            }
            Action::Scroll { down, amount } => {
                self.desktop.scroll(&seen()?.window, *down, *amount)?;
                return Ok(true);
            }
            Action::Key(keys) => {
                self.desktop.key(&seen()?.window, keys)?;
                self.typed_in = None;
                return Ok(keys != "tab");
            }
            Action::Click { double, .. } => {
                let (seen, index) = (seen()?, index.ok_or("alvo desconhecido")?);
                let place = self.desktop.locate(seen, index)?;
                self.desktop.click(&seen.window, &place, *double)?;
                self.typed_in = None;
                return Ok(seen.elements[index].role != "Edit");
            }
            Action::Type { text, .. } => {
                let (seen, index) = (seen()?, index.ok_or("alvo desconhecido")?);
                let place = self.desktop.locate(seen, index)?;
                self.desktop.click(&seen.window, &place, false)?;
                self.desktop.type_text(&seen.window, text)?;
                self.typed_in = Some(seen.elements[index].name.clone());
            }
        }
        Ok(false)
    }
}
