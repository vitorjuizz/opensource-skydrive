//! Invented trees. No real window, person, account or document.
use windows_driver::tree::RawNode;

pub const BUTTON: i32 = 50_000;
pub const EDIT: i32 = 50_004;
pub const TEXT: i32 = 50_020;
pub const GROUP: i32 = 50_026;
pub const WINDOW: i32 = 50_032;
pub const PANE: i32 = 50_033;

pub fn node(id: i32, control_type: i32, name: &str, bounds: [i32; 4]) -> RawNode {
    RawNode {
        runtime_id: vec![42, id],
        control_type,
        name: Some(name.into()),
        bounds: Some(bounds),
        is_password: Some(false),
        is_offscreen: Some(false),
        children: vec![],
    }
}

pub fn window(children: Vec<RawNode>) -> RawNode {
    RawNode {
        children,
        ..node(1, WINDOW, "Cadastro", [0, 0, 800, 600])
    }
}

/// A form with a nameless container, a password field and a hidden button.
pub fn sign_up_form() -> RawNode {
    let password = RawNode {
        is_password: Some(true),
        name: Some("segredo-isca".into()),
        children: vec![node(5, TEXT, "segredo-isca-filho", [10, 80, 200, 100])],
        ..node(4, EDIT, "", [10, 80, 200, 100])
    };
    let hidden = RawNode {
        is_offscreen: Some(true),
        ..node(7, BUTTON, "Oculto", [10, 900, 90, 924])
    };
    window(vec![RawNode {
        children: vec![
            node(3, EDIT, "Nome", [10, 40, 200, 60]),
            password,
            node(6, BUTTON, "Salvar", [10, 120, 90, 144]),
            hidden,
        ],
        ..node(2, PANE, "", [0, 30, 800, 600])
    }])
}
