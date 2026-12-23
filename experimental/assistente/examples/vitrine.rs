//! Saves each drawing as raw pixels, to look at them without the program.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use assistente::draw::{self, area};
    use assistente::look::{self, CardText, DARK, LIGHT, Look, Mode, Part};
    assert!(draw::start());
    let folder = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    let save = |name: &str, look: &Look| {
        let (w, h, data) = look.canvas.pixels();
        assert!(data.iter().skip(3).step_by(4).any(|a| *a == 255), "{name} is empty");
        std::fs::write(folder.join(format!("{name}-{w}x{h}.bgra")), data).unwrap();
    };
    for (theme, tone) in [(LIGHT, "claro"), (DARK, "escuro")] {
        for (mode, words) in [
            (Mode::Idle, "Fale ou escreva"),
            (Mode::Listening, "Ouvindo você"),
            (Mode::Working, "Clicar em \"Enviar\" em Nova mensagem, com um nome de janela bem comprido"),
            (Mode::Waiting, "Esperando você"),
            (Mode::Showing, "Mostrando o caminho"),
        ] {
            save(&format!("barra-{tone}-{mode:?}"), &look::bar(mode, words, 0.7, 0.3, theme, 1.5).unwrap());
        }
    }
    save("ponteiro", &look::pointer(1.5, 0.4).unwrap());
    save("resposta", &look::answer("Abri o Bloco de Notas e escrevi banana, tomate, coentro e ovos. Quer que eu salve?", 1.5).unwrap());
    let what = "Clicar em \"Enviar\" em Nova mensagem (outlook.exe)";
    let card = CardText { what, why: "pode enviar, apagar, instalar ou confirmar algo", always: Some("Clicar em \"Enviar\" em outlook.exe"), seconds: 24, focus: None };
    save("cartao", &look::card(&card, 1.5).unwrap());
    let card = CardText { what: "Clicar em \"Excluir\" em Fotos (fotos.exe)", always: None, focus: Some(Part::No), ..card };
    save("cartao-excluir", &look::card(&card, 1.5).unwrap());
    for (name, x, y) in [("aula", 300.0, 200.0), ("aula-canto", 1_180.0, 740.0)] {
        save(name, &look::lesson(area(x, y, 60.0, 24.0), area(0.0, 0.0, 1_280.0, 800.0), "Clique em Dados e depois em Filtro", 1.5).unwrap().0);
    }
}
