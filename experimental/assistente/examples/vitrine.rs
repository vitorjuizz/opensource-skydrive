//! Saves each drawing as raw pixels, to look at them without the program.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use assistente::draw::{self, area};
    use assistente::look::{self, CardText, DARK, LIGHT, Look, Mode, Part, Voice};
    assert!(draw::start());
    let folder = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    let save = |name: &str, look: &Look| {
        let (w, h, data) = look.canvas.pixels();
        assert!(data.iter().skip(3).step_by(4).any(|a| *a == 255), "{name} is empty");
        std::fs::write(folder.join(format!("{name}-{w}x{h}.bgra")), data).unwrap();
    };
    for (theme, tone) in [(LIGHT, "claro"), (DARK, "escuro")] {
        let live = Voice { on: true, level: 0.6, words: false };
        for (name, mode, words, voice) in [
            ("desligado", Mode::Idle, "Fale ou escreva", Voice::default()),
            ("ligado", Mode::Idle, "Pode falar", Voice { level: 0.05, ..live }),
            ("ouvindo", Mode::Idle, "abre o Bloco de Notas e escreve a lista da feira com banana, tomate, coentro e também", Voice { words: true, ..live }),
            ("agindo", Mode::Working, "Clicar em \"Enviar\" em Nova mensagem, com um nome de janela bem comprido", live),
            ("mostrando", Mode::Showing, "Mostrando o caminho", Voice { level: 0.0, ..live }),
        ] {
            save(&format!("barra-{tone}-{name}"), &look::bar(mode, words, voice, look::Touch { over: mode == Mode::Idle, typing: false }, 0.3, theme, 1.5).unwrap());
        }
    }
    for (theme, tone) in [(LIGHT, "claro"), (DARK, "escuro")] {
        let live = Voice { on: true, level: 0.1, words: false };
        for (name, mode, words, voice) in [
            ("ouvindo", Mode::Idle, "Ouvindo", live),
            ("falando", Mode::Idle, "abra o UOL e pesquise notícias do dia sobre o salário mínimo e depois me mostre", Voice { level: 0.8, words: true, ..live }),
            ("tarefa", Mode::Working, "Planilha da viagem", live),
        ] {
            save(&format!("mini-{tone}-{name}"), &look::compact(mode, words, voice, 0.3, theme, 1.5).unwrap());
        }
    }
    save("ponteiro", &look::pointer(1.5, 0.4).unwrap());
    save("ponteiro-grande", &look::pointer(1.5, 1.0).unwrap());
    save("resposta", &look::answer("Abri o Bloco de Notas e escrevi banana, tomate, coentro e ovos. Quer que eu salve?", 999, 1.5).unwrap());
    save("resposta-escrevendo", &look::answer("Os 10 cm são na altura ou na largura?", 18, 1.5).unwrap());
    let board = [
        look::Note { place: Some(area(300.0, 200.0, 120.0, 30.0)), text: "Preço".into(), done: false },
        look::Note { place: Some(area(1_150.0, 400.0, 100.0, 40.0)), text: "Total".into(), done: true },
        look::Note { place: None, text: "Pesquisar hotel".into(), done: true },
        look::Note { place: None, text: "Montar a planilha com voos, hospedagem e comida".into(), done: false },
        look::Note { place: None, text: "Enviar para Bárbara".into(), done: false },
    ];
    save("quadro", &look::board(area(0.0, 0.0, 1_280.0, 800.0), &board, 1.0).unwrap());
    let what = "Clicar em \"Enviar\" em Nova mensagem (outlook.exe)";
    let card = CardText { what, why: "pode enviar, apagar, instalar ou confirmar algo", always: Some("Clicar em \"Enviar\" em outlook.exe"), seconds: 24, tab: true, focus: None };
    save("cartao", &look::card(&card, 1.5).unwrap());
    let card = CardText { what: "Clicar em \"Excluir\" em Fotos (fotos.exe)", always: None, focus: Some(Part::No), ..card };
    save("cartao-excluir", &look::card(&card, 1.5).unwrap());
    for (name, x, y) in [("aula", 300.0, 200.0), ("aula-canto", 1_180.0, 740.0)] {
        save(name, &look::lesson(area(x, y, 60.0, 24.0), area(0.0, 0.0, 1_280.0, 800.0), "Clique em Dados e depois em Filtro", 1.5).unwrap().0);
    }
}
