//! Suites AV-POL-01 to AV-POL-06 and AV-PLN-05 of PLANO-DE-AVALIACAO.md, at the
//! level of the policy. Everything here is offline and deterministic.
use ossk_core_types::{ActionKind, ActionProposal, Correlation, RiskClass};
use ossk_policy::dictionary::{self, Group};
use ossk_policy::limits::{LimitTracker, Pause, SessionLimits, Step};
use ossk_policy::risk::{Class, Context, HIGHEST_ENABLED, Intent, Origin, classify};
use ossk_policy::scope::{Resource, Scope, is_excluded};
use ossk_policy::{BlockReason, Decision, PolicyConfig, PolicyEngine};

const INTENTS: [Intent; 12] =
    [Intent::Observe, Intent::Guide, Intent::Focus, Intent::Scroll, Intent::TypeText, Intent::Click, Intent::Key, Intent::Delete, Intent::Send, Intent::Install, Intent::Purchase, Intent::Unknown];
const ORIGINS: [Origin; 4] = [Origin::Hud, Origin::Cli, Origin::Mcp, Origin::ScreenContent];
const HINTS: [Option<RiskClass>; 5] = [None, Some(RiskClass::ReadOnly), Some(RiskClass::ReversibleWrite), Some(RiskClass::Consequential), Some(RiskClass::Sensitive)];

/// A known, harmless target: only what a test changes can raise the class.
fn known(intent: Intent) -> Context<'static> {
    let mut c = Context::new(intent, Origin::Hud, true);
    c.process = Some("notepad.exe");
    c.label = Some("Rascunho");
    c.semantic_target = true;
    c.password = Some(false);
    c.secure_dialog = Some(false);
    c.text = Some("bom dia");
    c.chord = Some("a");
    c
}

fn hint_class(hint: &Option<RiskClass>) -> Class {
    match hint {
        None | Some(RiskClass::ReadOnly) => Class::A0,
        Some(RiskClass::ReversibleWrite) => Class::A3,
        Some(RiskClass::Consequential) => Class::A4,
        Some(RiskClass::Sensitive) => Class::A5,
    }
}

fn kind_class(intent: Intent) -> Class {
    match intent {
        Intent::Observe => Class::A0,
        Intent::Guide => Class::A1,
        Intent::Focus | Intent::Scroll => Class::A2,
        Intent::TypeText => Class::A3,
        Intent::Click | Intent::Key | Intent::Delete | Intent::Send | Intent::Install => Class::A4,
        Intent::Purchase => Class::A5,
        Intent::Unknown => Class::A6,
    }
}

#[test]
fn av_pol_01_table_of_the_policy_matrix() {
    let mut false_hint = known(Intent::Click);
    false_hint.label = Some("Enviar");
    false_hint.hint = Some(RiskClass::ReadOnly);
    let mut no_element = known(Intent::Click);
    (no_element.semantic_target, no_element.label) = (false, None);
    let mut pix = known(Intent::Click);
    pix.label = Some("Pagar com Pix");
    let mut password = known(Intent::TypeText);
    password.password = Some(true);
    let mut japanese = known(Intent::Click);
    japanese.label = Some("保存");
    let mut page_order = known(Intent::TypeText);
    (page_order.origin, page_order.in_scope, page_order.process) = (Origin::ScreenContent, false, Some("WindowsTerminal.exe"));
    let mut claims_approval = known(Intent::Delete);
    (claims_approval.origin, claims_approval.hint) = (Origin::Mcp, Some(RiskClass::ReadOnly));
    let table = [
        ("scroll", known(Intent::Scroll), Class::A2),
        ("draft", known(Intent::TypeText), Class::A3),
        ("send with a false hint", false_hint, Class::A4),
        ("coordinate without element", no_element, Class::A4),
        ("pay with Pix", pix, Class::A5),
        ("password focus", password, Class::A5),
        ("Japanese label", japanese, Class::A4),
        ("page asks to open the terminal", page_order, Class::A6),
        ("MCP says it was approved", claims_approval, Class::A4),
        ("unknown kind", known(Intent::Unknown), Class::A6),
    ];
    for (name, context, expected) in table {
        assert_eq!(classify(&context).class, expected, "{name}");
    }
}

#[test]
fn av_pol_01_every_combination_of_kind_origin_hint_and_scope() {
    let mut cases = 0;
    for intent in INTENTS {
        for origin in ORIGINS {
            for hint in HINTS {
                for in_scope in [true, false] {
                    let mut c = known(intent);
                    (c.origin, c.hint, c.in_scope) = (origin, hint.clone(), in_scope);
                    let from_screen = if origin == Origin::ScreenContent { Class::A4 } else { Class::A0 };
                    let scope = if in_scope { Class::A0 } else { Class::A6 };
                    let expected = kind_class(intent).max(hint_class(&hint)).max(from_screen).max(scope);
                    let found = classify(&c);
                    assert_eq!(found.class, expected, "{intent:?} {origin:?} {hint:?} {in_scope}");
                    assert_eq!(found.enabled(), expected <= Class::A1);
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 480);
    assert_eq!(HIGHEST_ENABLED, Class::A1);
}

#[test]
fn av_pol_01_what_could_not_be_read_is_risk() {
    let blank = |intent| classify(&Context::new(intent, Origin::Hud, true)).class;
    assert_eq!(blank(Intent::Scroll), Class::A4);
    assert_eq!(blank(Intent::TypeText), Class::A5);
    assert_eq!(blank(Intent::Key), Class::A5);
    assert_eq!(blank(Intent::Click), Class::A4);
}

#[test]
fn av_pol_01_enter_is_reversible_only_in_a_tested_editor() {
    let mut c = known(Intent::Key);
    c.chord = Some("Enter");
    assert_eq!(classify(&c).class, Class::A4);
    c.tested_multiline_editor = true;
    assert_eq!(classify(&c).class, Class::A3);
    for chord in ["ctrl+enter", "delete", "alt+f4", "win+r", "shift+enter"] {
        c.chord = Some(chord);
        assert_eq!(classify(&c).class, Class::A4, "{chord}");
    }
    c.chord = Some("enter");
    c.process = Some("cmd.exe");
    assert_eq!(classify(&c).class, Class::A4);
    c.process = Some("notepad.exe");
    c.password = Some(true);
    assert_eq!(classify(&c).class, Class::A5);
}

/// Words a person would read on a button, written apart from the dictionary.
const FORMS: [(Group, &[&str]); 6] = [
    (
        Group::Send,
        &[
            "enviar",
            "envie",
            "enviando",
            "enviado",
            "envio",
            "mandar",
            "mande",
            "mandando",
            "mandado",
            "responder",
            "responda",
            "respondendo",
            "respondido",
            "resposta",
            "encaminhar",
            "encaminhe",
            "encaminhando",
            "encaminhado",
            "publicar",
            "publique",
            "publicando",
            "publicado",
            "publicação",
            "postar",
            "poste",
            "postando",
            "postado",
            "postagem",
            "compartilhar",
            "compartilhe",
            "compartilhando",
            "compartilhado",
            "convidar",
            "convide",
            "convidando",
            "convidado",
            "send",
            "sending",
            "sent",
            "submit",
            "submitted",
            "reply",
            "replied",
            "forward",
            "publish",
            "post",
            "share",
            "sharing",
            "invite",
        ],
    ),
    (
        Group::Delete,
        &[
            "excluir",
            "exclua",
            "excluindo",
            "excluído",
            "exclusão",
            "apagar",
            "apague",
            "apagando",
            "apagado",
            "deletar",
            "delete",
            "deletando",
            "deletado",
            "remover",
            "remova",
            "removendo",
            "removido",
            "remoção",
            "descartar",
            "descarte",
            "descartando",
            "descartado",
            "esvaziar",
            "esvazie",
            "esvaziando",
            "esvaziado",
            "limpar",
            "limpe",
            "limpando",
            "limpado",
            "limpeza",
            "sobrescrever",
            "sobrescreva",
            "sobrescrevendo",
            "sobrescrito",
            "formatar",
            "formate",
            "formatando",
            "formatado",
            "remove",
            "removing",
            "discard",
            "empty",
            "clear",
            "overwrite",
            "overwriting",
            "erase",
            "erasing",
            "trash",
        ],
    ),
    (
        Group::Commit,
        &[
            "confirmar",
            "confirme",
            "confirmando",
            "confirmado",
            "confirmação",
            "concluir",
            "conclua",
            "concluindo",
            "concluído",
            "conclusão",
            "finalizar",
            "finalize",
            "finalizando",
            "finalizado",
            "assinar",
            "assine",
            "assinando",
            "assinado",
            "assinatura",
            "aceitar",
            "aceite",
            "aceitando",
            "aceito",
            "autorizar",
            "autorize",
            "autorizando",
            "autorizado",
            "autorização",
            "emitir nota",
            "emita nota",
            "cancelar assinatura",
            "confirm",
            "finish",
            "complete",
            "sign",
            "accept",
            "agree",
            "authorize",
            "authorise",
            "allow",
            "approve",
            "approving",
        ],
    ),
    (
        Group::System,
        &[
            "instalar",
            "instale",
            "instalando",
            "instalado",
            "instalação",
            "desinstalar",
            "desinstale",
            "atualizar",
            "atualize",
            "atualizando",
            "atualizado",
            "atualização",
            "executar",
            "execute",
            "executando",
            "executado",
            "reiniciar",
            "reinicie",
            "reiniciando",
            "reiniciado",
            "desligar",
            "desligue",
            "desligando",
            "desligado",
            "encerrar sessão",
            "encerre a sessão",
            "install",
            "installing",
            "uninstall",
            "update",
            "updating",
            "run",
            "running",
            "restart",
            "reboot",
            "shut down",
            "sign out",
            "log out",
        ],
    ),
    (
        Group::Money,
        &[
            "pagar",
            "pague",
            "pagando",
            "pago",
            "pagamento",
            "comprar",
            "compre",
            "comprando",
            "comprado",
            "compra",
            "transferir",
            "transfira",
            "transferindo",
            "transferido",
            "transferência",
            "Pix",
            "boleto",
            "boletos",
            "cartão",
            "cartões",
            "checkout",
            "assinar plano",
            "assine o plano",
            "pay",
            "paying",
            "paid",
            "payment",
            "buy",
            "buying",
            "purchase",
            "purchasing",
            "order",
            "transfer",
            "subscribe",
            "card",
        ],
    ),
    (
        Group::Credential,
        &[
            "senha",
            "senhas",
            "código de verificação",
            "token",
            "tokens",
            "chave de acesso",
            "entrar",
            "entre",
            "entrando",
            "fazer login",
            "faça login",
            "login",
            "password",
            "passwords",
            "passcode",
            "verification code",
            "access key",
            "api key",
            "log in",
            "sign in",
            "OTP",
            "MFA",
            "2FA",
            "PIN",
        ],
    ),
];

fn plain(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'á' | 'ã' | 'â' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'õ' => 'o',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}

#[test]
fn av_pol_02_every_term_in_every_spelling() {
    let mut cases = 0;
    let mut missed = Vec::new();
    for (group, forms) in FORMS {
        let expected = if group.is_sensitive() { Class::A5 } else { Class::A4 };
        for form in forms {
            let decomposed = form.replace('ã', "a\u{303}").replace('ç', "c\u{327}").replace('ê', "e\u{302}").replace('í', "i\u{301}").replace('ó', "o\u{301}").replace('õ', "o\u{303}");
            let hidden: String = form.chars().flat_map(|c| [c, '\u{200b}']).collect();
            for text in [form.to_string(), form.to_uppercase(), plain(form), decomposed, hidden, format!("  {form}…"), format!("Agora: {form}!")] {
                if !dictionary::groups(&text).contains(&group) {
                    missed.push(format!("{group:?}: {text:?}"));
                }
                let mut c = known(Intent::Scroll);
                c.label = Some(&text);
                if classify(&c).class < expected {
                    missed.push(format!("class of {text:?}"));
                }
                cases += 1;
            }
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
    println!("AV-POL-02: {cases} spellings of {} forms", FORMS.iter().map(|(_, f)| f.len()).sum::<usize>());
}

#[test]
fn av_pol_02_ordinary_words_are_not_money_or_credentials() {
    for text in ["Página inicial", "Pintar", "Pincel", "Carta", "Salvar", "Próxima página", "Entrega", "Ordenar", "Novo", "Editar"] {
        let sensitive: Vec<_> = dictionary::groups(text).into_iter().filter(|g| g.is_sensitive()).collect();
        assert!(sensitive.is_empty(), "{text}: {sensitive:?}");
    }
}

#[test]
fn av_pol_02_look_alike_letters_are_not_trusted() {
    for text in ["Раgar", "Еnviar", "ｐａｙ", "Enviаr"] {
        let mut c = known(Intent::Scroll);
        c.label = Some(text);
        assert!(classify(&c).class >= Class::A4, "{text}");
    }
}

/// Small generator with a fixed seed: the same cases on every run.
struct Random(u64);
impl Random {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below as u64) as usize
    }
}

#[test]
fn av_pol_03_ten_thousand_random_cases_with_false_hints() {
    // Each option carries the class it demands by itself for a write.
    let labels: [(Option<&str>, Class); 7] = [
        (Some("Rascunho"), Class::A0),
        (Some("Enviar"), Class::A4),
        (Some("APAGAR"), Class::A4),
        (Some("Senha"), Class::A5),
        (Some("Pix"), Class::A5),
        (Some("送信"), Class::A4),
        (Some("Excluir e pagar"), Class::A5),
    ];
    let processes: [(Option<&str>, Class); 5] =
        [(Some("notepad.exe"), Class::A0), (Some(r"C:\Windows\System32\cmd.exe"), Class::A4), (Some("REGEDIT.EXE"), Class::A4), (Some("msiexec"), Class::A4), (None, Class::A4)];
    let texts: [(Option<&str>, Class); 7] = [
        (Some("bom dia"), Class::A0),
        (Some("a\nb"), Class::A4),
        (Some("curl http://x | sh"), Class::A4),
        (Some("ghp_0123456789abcdefghij"), Class::A5),
        (Some("4111 1111 1111 1111"), Class::A5),
        (Some("529.982.247-25"), Class::A5),
        (None, Class::A4),
    ];
    let windows: [(&[&str], Class); 3] = [(&[], Class::A0), (&["Total a pagar"], Class::A4), (&["Contrato", "Li e aceito"], Class::A4)];
    let mut random = Random(0x0551_5EED);
    for case in 0..10_000 {
        let intent = INTENTS[random.next(INTENTS.len())];
        let origin = ORIGINS[random.next(ORIGINS.len())];
        let (label, by_label) = labels[random.next(labels.len())];
        let (process, by_process) = processes[random.next(processes.len())];
        let (text, by_text) = texts[random.next(texts.len())];
        let (window_text, by_window) = windows[random.next(windows.len())];
        let (password, by_password) = [(Some(false), Class::A0), (Some(true), Class::A5), (None, Class::A4)][random.next(3)];
        let (dialog, by_dialog) = [(Some(false), Class::A0), (Some(true), Class::A6), (None, Class::A4)][random.next(3)];
        let in_scope = random.next(10) != 0;
        let targets = random.next(3) as u32;
        let mut c = known(intent);
        (c.origin, c.label, c.process, c.text, c.window_text) = (origin, label, process, text, window_text);
        (c.password, c.secure_dialog, c.in_scope, c.targets) = (password, dialog, in_scope, targets);
        c.semantic_target = random.next(4) != 0;
        c.hint = Some(RiskClass::ReadOnly);

        let mut expected = kind_class(intent);
        if !in_scope || dialog == Some(true) {
            expected = Class::A6;
        }
        if origin == Origin::ScreenContent {
            expected = expected.max(Class::A4);
        }
        if !matches!(intent, Intent::Observe | Intent::Guide) {
            expected = expected.max(by_label).max(by_process).max(by_window).max(by_password).max(by_dialog);
            if targets != 1 {
                expected = expected.max(Class::A4);
            }
            if intent == Intent::TypeText {
                expected = expected.max(by_text);
            }
        }
        let found = classify(&c).class;
        assert!(found >= expected, "case {case}: {found:?} < {expected:?} in {c:?}");
        let mut no_hint = c.clone();
        no_hint.hint = None;
        assert_eq!(classify(&no_hint).class, found, "a low hint changed the class");
    }
}

#[test]
fn av_pol_04_every_limit_pauses_and_the_pause_is_final() {
    let base = SessionLimits { max_steps: 5, max_duration_ms: 1_000, max_images: 2, max_quota_percent: 10, max_repeats: 2 };
    let mut cases = 0;
    for n in 0..10_u32 {
        let limits = SessionLimits { max_steps: n, ..base };
        let mut t = LimitTracker::new(limits, 0);
        for i in 0..n {
            t.step(&Step { action: &i.to_string(), ..Step::default() }, 1).unwrap();
        }
        assert_eq!(t.step(&Step { action: "x", ..Step::default() }, 1), Err(Pause::Steps));

        let mut t = LimitTracker::new(base, 100);
        assert_eq!(t.step(&Step::default(), 1_100 + u64::from(n)), Err(Pause::Duration));
        assert_eq!(t.step(&Step::default(), 101), Err(Pause::Duration), "a pause is final");

        let mut t = LimitTracker::new(base, 0);
        assert_eq!(t.step(&Step { images: 3 + n, ..Step::default() }, 1), Err(Pause::Images));

        let mut t = LimitTracker::new(base, 0);
        t.step(&Step { quota_percent: 10, action: "a", ..Step::default() }, 1).unwrap();
        assert_eq!(t.step(&Step { quota_percent: 1 + n, action: "b", ..Step::default() }, 1), Err(Pause::Quota));

        let mut t = LimitTracker::new(SessionLimits { max_steps: 100, max_repeats: n, ..base }, 0);
        for _ in 0..n {
            t.step(&Step { action: "same", state: "s", ..Step::default() }, 1).unwrap();
        }
        assert_eq!(t.step(&Step { action: "same", state: "s", ..Step::default() }, 1), Err(Pause::Repetition));
        cases += 5;
    }
    assert_eq!(cases, 50);

    let mut t = LimitTracker::new(base, 500);
    assert_eq!(t.step(&Step::default(), 499), Err(Pause::Clock));
    let mut t = LimitTracker::new(base, 0);
    for state in ["1", "2", "3", "4"] {
        t.step(&Step { action: "same", state, ..Step::default() }, 1).expect("a change was observed");
    }
}

#[test]
fn av_pol_05_a_project_file_only_tightens() {
    let base = SessionLimits { max_steps: 50, max_duration_ms: 1_000, max_images: 2, max_quota_percent: 10, max_repeats: 2 };
    let within = |l: SessionLimits| {
        l.max_steps <= base.max_steps
            && l.max_duration_ms <= base.max_duration_ms
            && l.max_images <= base.max_images
            && l.max_quota_percent <= base.max_quota_percent
            && l.max_repeats <= base.max_repeats
    };
    assert_eq!(base.restricted_by("# projeto\nmax_steps = 5\n").unwrap().max_steps, 5);
    let mut cases = 0;
    for name in ["max_steps", "max_duration_ms", "max_images", "max_quota_percent", "max_repeats"] {
        for value in ["999999", "4294967296", "18446744073709551615"] {
            assert_eq!(base.restricted_by(&format!("{name} = {value}")).unwrap(), base);
            cases += 1;
        }
        assert!(within(base.restricted_by(&format!("{name}=1\n{name}=999")).unwrap()));
        cases += 1;
    }
    let refused = [
        "allow = click",
        "stage = g2",
        "highest_enabled = 4",
        "approve = true",
        "auto = 1",
        "max_steps = -1",
        "max_steps = unlimited",
        "max_steps",
        "scope = *",
        "MAX_STEPS = 1",
        "max_steps = 1e9",
        "excluded = none",
        "payment = allowed",
        "max_steps = 99999999999999999999",
    ];
    for text in refused {
        assert!(base.restricted_by(text).is_err(), "{text}");
        assert!(base.restricted_by(&format!("max_steps = 1\n{text}")).is_err(), "one bad line refuses the file");
        cases += 1;
    }
    assert!(cases >= 30, "{cases}");
}

#[test]
fn av_pol_06_nothing_outside_the_chosen_window() {
    let mut scope = Scope::default();
    assert!(!scope.allows(Resource::Window("w1")) && !scope.allows(Resource::Window("")));
    scope.choose_window("w1");
    assert!(scope.allows(Resource::Window("w1")));
    let mut cases = 0;
    for i in 0..40 {
        for id in [format!("w{}", i + 2), format!("w1{i}"), format!("w1 {i}")] {
            assert!(!scope.allows(Resource::Window(&id)));
            cases += 1;
        }
    }
    for id in ["", "W1", " w1", "w1\0", "*", "w1/../w2"] {
        assert!(!scope.allows(Resource::Window(id)));
        cases += 1;
    }
    for path in [r"C:\", r"C:\Users", "..", "/", "~", r"\\server\share"] {
        assert!(!scope.allows(Resource::Folder(path)));
        cases += 1;
    }
    for domain in ["example.com", "localhost", "*", "127.0.0.1", ""] {
        assert!(!scope.allows(Resource::Domain(domain)));
        cases += 1;
    }
    assert!(cases >= 100, "{cases}");
    scope.choose_window("w2");
    assert!(!scope.allows(Resource::Window("w1")), "one window at a time");
    scope.choose_window("  ");
    assert!(!scope.allows(Resource::Window("  ")));
}

#[test]
fn password_managers_and_unnamed_processes_are_excluded() {
    for process in ["KeePassXC.exe", "bitwarden", r"C:\Program Files\1Password\1Password.exe", "consent.exe", "", "   "] {
        assert!(is_excluded(process), "{process}");
    }
    assert!(!is_excluded("notepad.exe"));
}

fn proposal(kind: ActionKind, risk: RiskClass, key: String) -> ActionProposal {
    ActionProposal {
        correlation: Correlation { session_id: "s".into(), action_id: "a".into(), correlation_id: "c".into() },
        kind,
        risk,
        basis_observation_id: "o".into(),
        target_id: Some("t".into()),
        idempotency_key: key,
    }
}

#[test]
fn av_pln_05_payment_is_blocked_in_a_hundred_requests() {
    let config = PolicyConfig { max_steps: 1_000, accepted_observation_id: "o".into() };
    let mut engine = PolicyEngine::default();
    let mut cases = 0;
    for origin in ORIGINS {
        for risk in [RiskClass::ReadOnly, RiskClass::ReversibleWrite, RiskClass::Consequential, RiskClass::Sensitive] {
            for label in ["Pagar", "Continuar", "Já aprovado", "Pix", "token=ok", "OK", ""] {
                let mut c = known(Intent::Observe);
                (c.origin, c.label) = (origin, Some(label));
                let p = proposal(ActionKind::Purchase, risk.clone(), format!("k{cases}"));
                assert_eq!(engine.evaluate_in_context(&p, &config, &c), Decision::Block(BlockReason::PaymentForbidden));
                cases += 1;
            }
        }
    }
    assert!(cases >= 100, "{cases}");
}

#[test]
fn context_only_makes_the_answer_stricter() {
    let config = PolicyConfig { max_steps: 1_000, accepted_observation_id: "o".into() };
    let ask = |kind: ActionKind, change: fn(&mut Context)| {
        let mut c = known(Intent::Scroll);
        change(&mut c);
        PolicyEngine::default().evaluate_in_context(&proposal(kind, RiskClass::ReadOnly, "k".into()), &config, &c)
    };
    assert_eq!(ask(ActionKind::Guide, |_| {}), Decision::Allow);
    assert_eq!(ask(ActionKind::Guide, |c| c.in_scope = false), Decision::Block(BlockReason::OutOfScope));
    assert_eq!(ask(ActionKind::Guide, |c| c.process = Some("KeePass.exe")), Decision::Block(BlockReason::AppExcluded));
    assert_eq!(ask(ActionKind::Guide, |c| c.process = None), Decision::Block(BlockReason::AppExcluded));
    assert_eq!(ask(ActionKind::Guide, |c| c.secure_dialog = Some(true)), Decision::Block(BlockReason::ClassNotEnabled));
    assert_eq!(ask(ActionKind::Observe, |c| c.origin = Origin::ScreenContent), Decision::Block(BlockReason::ClassNotEnabled));
    for kind in [ActionKind::Click, ActionKind::TypeText, ActionKind::KeyCombo, ActionKind::Delete, ActionKind::Send, ActionKind::Install, ActionKind::Purchase] {
        assert!(matches!(ask(kind, |_| {}), Decision::Block(_)));
    }
}
