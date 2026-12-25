//! The program on a real Windows: a person types in one window without stopping
//! while the assistant works in Chrome, in other windows and profiles. It runs after
//! `testes/windows.ps1`, on the same disposable machine. Needs OSSK_APP, the program.
#![cfg(windows)]
use assistente::desk;
use assistente::places::Window;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

const LOG: i32 = 104;
const STATUS: i32 = 105;
const INPUT_FIELD: i32 = 103;

fn wait(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
fn until<T>(seconds: u64, mut test: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_secs(seconds);
    loop {
        if let Some(found) = test() {
            return Some(found);
        }
        if Instant::now() > end {
            return None;
        }
        wait(30);
    }
}
fn open(title: &str) -> Option<Window> {
    desk::windows().into_iter().find(|w| w.title.contains(title))
}
fn now(window: &Window) -> Window {
    desk::windows().into_iter().find(|w| w.handle == window.handle).expect("window closed")
}
fn shows(window: &Window, text: &str) -> bool {
    until(5, || Some(()).filter(|()| now(window).title.contains(text))).is_some()
}
fn handle(window: &Window) -> HWND {
    HWND(window.handle as *mut _)
}
fn put_at(window: &Window, x: i32, y: i32, width: i32, height: i32) {
    let _ = unsafe { SetWindowPos(handle(window), None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE) };
}

struct App {
    child: Child,
    panel: HWND,
}
impl App {
    fn start() -> Self {
        let child = Command::new(std::env::var_os("OSSK_APP").unwrap()).spawn().unwrap();
        let panel = until(30, || unsafe { FindWindowW(w!("OsskJanela"), PCWSTR::null()) }.ok()).expect("panel");
        wait(3_000);
        Self { child, panel }
    }
    fn item(&self, id: i32) -> HWND {
        unsafe { GetDlgItem(Some(self.panel), id) }.unwrap()
    }
    fn text(&self, id: i32) -> String {
        let mut text = vec![0_u16; 30_000];
        let size = unsafe { SendMessageW(self.item(id), WM_GETTEXT, Some(WPARAM(text.len())), Some(LPARAM(text.as_mut_ptr() as isize))) }.0;
        String::from_utf16_lossy(&text[..size as usize])
    }
    fn put(&self, id: i32, text: &str) {
        let text = HSTRING::from(text);
        unsafe { SendMessageW(self.item(id), WM_SETTEXT, None, Some(LPARAM(text.as_ptr() as isize))) };
    }
    fn press(&self, id: i32) {
        unsafe { SendMessageW(self.panel, WM_COMMAND, Some(WPARAM(id as usize)), Some(LPARAM(self.item(id).0 as isize))) };
    }
    fn say(&self, text: &str) {
        self.put(LOG, "");
        self.put(INPUT_FIELD, text);
        self.press(1);
    }
    /// Asks and waits for the end. Gives what it answered.
    fn ask(&self, text: &str) -> String {
        self.put(STATUS, "");
        self.say(text);
        let done = until(25, || Some(self.text(STATUS)).filter(|status| status.contains("Começou em") || status.starts_with("Pronto") || status.starts_with("Parado")));
        wait(250);
        let answer = self.text(LOG).lines().filter_map(|line| line.strip_prefix("Assistente: ")).collect::<Vec<_>>().join(" / ");
        println!("  \"{text}\" -> {answer} [{}]", done.unwrap_or("SEM FIM".into()));
        answer
    }
    fn bar(&self) -> String {
        let mut text = [0_u16; 300];
        let size = unsafe { FindWindowW(w!("OsskBarra"), PCWSTR::null()).map_or(0, |bar| GetWindowTextW(bar, &mut text)) };
        String::from_utf16_lossy(&text[..size as usize])
    }
    fn routine(&self, name: &str, steps: &str) -> String {
        self.press(177);
        self.put(171, name);
        self.put(172, "");
        self.put(173, steps);
        self.press(178);
        wait(300);
        self.text(STATUS)
    }
    fn card() -> bool {
        until(8, || unsafe { FindWindowW(w!("OsskCartao"), PCWSTR::null()) }.ok()).is_some()
    }
}
impl Drop for App {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Someone who writes without stopping in another program.
struct Typist {
    window: Window,
    on: Arc<AtomicBool>,
    sent: Arc<AtomicUsize>,
    lost: Arc<AtomicUsize>,
    file: PathBuf,
    child: Child,
}
fn cursor() -> (i32, i32) {
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&raw mut at) };
    (at.x, at.y)
}
fn letter(n: usize) -> u8 {
    if n % 7 == 6 { b' ' } else { b'a' + (n % 26) as u8 }
}
impl Typist {
    fn start(folder: &Path) -> Self {
        let file = folder.join("conversa.txt");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.Text='Conversa'; $f.StartPosition='Manual'; $f.Left=0; $f.Top=0; $f.Width=380; $f.Height=700; $t=New-Object Windows.Forms.TextBox; $t.Multiline=$true; $t.MaxLength=0; $t.Dock='Fill'; $f.Controls.Add($t); $t.Add_TextChanged({{[IO.File]::WriteAllText('{}',$t.Text)}}); [void]$f.ShowDialog()",
            file.display()
        );
        let child = Command::new("powershell").args(["-NoProfile", "-STA", "-Command", &script]).spawn().unwrap();
        let window = until(40, || open("Conversa")).expect("conversation");
        let press = |flags| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, ..Default::default() } } };
        unsafe {
            let _ = SetCursorPos(190, 400);
            SendInput(&[press(MOUSEEVENTF_LEFTDOWN), press(MOUSEEVENTF_LEFTUP)], size_of::<INPUT>() as i32);
        }
        wait(700);
        assert_eq!(desk::front(), window.handle, "the conversation has the keyboard");
        let typist = Self { window, on: Arc::new(AtomicBool::new(true)), sent: Arc::default(), lost: Arc::default(), file, child };
        let (on, sent, lost, mine) = (typist.on.clone(), typist.sent.clone(), typist.lost.clone(), typist.window.handle);
        std::thread::spawn(move || {
            while on.load(Ordering::Relaxed) {
                let n = sent.load(Ordering::Relaxed);
                let key = |up| {
                    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
                    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(letter(n).to_ascii_uppercase().into()), dwFlags: flags, ..Default::default() } } }
                };
                unsafe { SendInput(&[key(false), key(true)], size_of::<INPUT>() as i32) };
                sent.store(n + 1, Ordering::Relaxed);
                if desk::front() != mine {
                    lost.fetch_add(1, Ordering::Relaxed);
                }
                wait(35);
            }
        });
        typist
    }
    /// Every key arrived, in order, in this window; the mouse and the focus stayed.
    fn check(&self, name: &str) -> bool {
        let sent = self.sent.load(Ordering::Relaxed);
        let whole = || {
            let got = std::fs::read_to_string(&self.file).unwrap_or_default().to_lowercase();
            (got.len() >= sent && got.bytes().enumerate().all(|(n, byte)| byte == letter(n))).then_some(())
        };
        let ok = until(3, whole).is_some();
        let (lost, still) = (self.lost.swap(0, Ordering::Relaxed), cursor() == (190, 400));
        println!("  digitação [{name}]: {sent} teclas, sequência {}, foco perdido {lost} vezes, cursor {}", if ok { "intacta" } else { "ERRADA" }, if still { "parado" } else { "MOVIDO" });
        ok && lost == 0 && still
    }
}
impl Drop for Typist {
    fn drop(&mut self) {
        self.on.store(false, Ordering::Relaxed);
        let _ = self.child.kill();
    }
}

fn pdf(path: &Path, words: &str) {
    let stream = format!("BT /F1 12 Tf 50 700 Td ({words}) Tj ET");
    let parts = [
        "<</Type/Catalog/Pages 2 0 R>>".to_string(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".into(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>".into(),
        format!("<</Length {}>>stream\n{stream}\nendstream", stream.len()),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".into(),
    ];
    let (mut out, mut places) = (String::from("%PDF-1.4\n"), Vec::new());
    for (index, part) in parts.iter().enumerate() {
        places.push(out.len());
        out.push_str(&format!("{} 0 obj\n{part}\nendobj\n", index + 1));
    }
    let start = out.len();
    out.push_str("xref\n0 6\n0000000000 65535 f \n");
    places.iter().for_each(|place| out.push_str(&format!("{place:010} 00000 n \n")));
    out.push_str(&format!("trailer<</Size 6/Root 1 0 R>>\nstartxref\n{start}\n%%EOF"));
    std::fs::write(path, out).unwrap();
}

struct Report(Vec<String>);
impl Report {
    fn check(&mut self, name: &str, ok: bool, detail: impl std::fmt::Display) {
        println!("{} {name}{}", if ok { "ok    " } else { "FALHOU" }, if ok { String::new() } else { format!("  {detail}") });
        if !ok {
            self.0.push(name.into());
        }
    }
}

fn arrow() -> Option<(i32, i32)> {
    let (mut found, mut r) = (HWND::default(), RECT::default());
    while let Ok(next) = unsafe { FindWindowExW(None, Some(found), w!("OsskMarca"), PCWSTR::null()) } {
        found = next;
        if unsafe { IsWindowVisible(found) }.as_bool() && unsafe { GetWindowRect(found, &raw mut r) }.is_ok() && r.right - r.left < 80 {
            return Some(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
        }
    }
    None
}

#[test]
#[ignore = "clicks and types on this computer"]
#[allow(clippy::zombie_processes)]
fn works_while_the_person_types() {
    let _ = unsafe { windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    let mut report = Report(Vec::new());
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
    let work = std::env::temp_dir().join("ossk-cenarios");
    std::fs::create_dir_all(&work).unwrap();
    // The stand-in of the model writes here each time it is called.
    let model = PathBuf::from(std::env::var_os("USERPROFILE").unwrap()).join(".local").join("bin").join("perguntas.txt");
    let _ = std::fs::remove_file(&model);

    let chrome_data = local.join("Google").join("Chrome").join("User Data");
    std::fs::create_dir_all(&chrome_data).unwrap();
    let names = r#"{"profile":{"info_cache":{"Default":{"name":"Trabalho","is_using_default_name":false},"Profile 1":{"name":"João Vitor","is_using_default_name":false},"Profile 2":{"name":"Loja","is_using_default_name":false}},"last_used":"Default"}}"#;
    std::fs::write(chrome_data.join("Local State"), names).unwrap();
    let page = std::env::current_dir().unwrap().join("testes").join("leitura.html").to_string_lossy().replace('\\', "/");
    let chrome = |folder: &str, who: &str| {
        let args = [format!("--profile-directory={folder}"), "--no-first-run".into(), "--no-default-browser-check".into(), format!("file:///{page}?p={who}")];
        Command::new(desk::chrome().expect("Chrome")).args(args).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()
    };
    // The first Chrome of a machine may take long, or give up.
    let start = |folder: &str, who: &str| {
        (0..4).find_map(|_| {
            chrome(folder, who);
            until(45, || open(&format!("OSSK {who}")))
        })
    };
    let office = start("Default", "Trabalho").expect("first profile");
    let joao = start("Profile 1", "JV").expect("second profile");
    wait(3_000);
    put_at(&office, 380, 0, 640, 700);
    put_at(&joao, 380, 0, 640, 700);
    let app = App::start();
    let typist = Typist::start(&work);

    println!("\n1. Chrome ao lado, enquanto a pessoa digita");
    let before = now(&office).title;
    app.ask("clique em Marcar no perfil João Vitor");
    report.check("clica no perfil certo, sem mouse", shows(&joao, "cliques 1") && now(&office).title == before, now(&joao).title);
    app.ask("escreva bolo de fubá no campo Busca no perfil João Victor");
    report.check("escreve no campo, sem teclado", shows(&joao, "bolo de fubá"), now(&joao).title);
    report.check("a pessoa não sentiu", typist.check("ao lado"), "");

    println!("\n2. Janela encoberta e minimizada");
    put_at(&typist.window, 0, 0, 1_024, 720);
    wait(800);
    let state = now(&joao);
    report.check("sabe que está encoberta", state.covered && !state.minimized, format!("{state:?}"));
    report.check("diz onde está", app.ask("onde está o perfil João Vitor").contains("atrás de outra janela"), "");
    app.ask("clique em Marcar no perfil João Vitor");
    report.check("age na janela encoberta", shows(&joao, "cliques 2"), now(&joao).title);
    desk::minimize(&joao);
    wait(900);
    report.check("sabe que está minimizada", now(&joao).minimized, "");
    app.ask("clique em Marcar no perfil João Vitor");
    let acted = shows(&joao, "cliques 3");
    let state = now(&joao);
    report.check("abre a minimizada por trás e age", acted && !state.minimized && state.covered, format!("{state:?}"));
    report.check("a pessoa não sentiu", typist.check("encoberta e minimizada"), "");

    println!("\n3. Perfis: aberto, fechado, em segundo plano");
    let count = desk::windows().len();
    app.ask("abra o perfil João Vitor em segundo plano");
    report.check("reutiliza a janela aberta", desk::windows().len() == count, "");
    app.ask("abra o perfil Loja em segundo plano");
    let shop = until(15, || desk::windows().into_iter().find(|w| w.profile.as_deref() == Some("Profile 2")));
    report.check("abre o perfil fechado, atrás", shop.as_ref().is_some_and(|w| w.handle != desk::front()), format!("{shop:?}"));
    let answer = app.ask("mova o Chrome para a tela 2");
    report.check("pergunta quando há mais de um", answer.starts_with("Qual deles?") && answer.contains("João Vitor") && answer.contains("Trabalho"), &answer);
    report.check("a pessoa não sentiu", typist.check("abrir perfil fechado"), "");

    println!("\n4. Entre telas ({} aqui)", desk::monitors().len());
    let answer = app.ask("mova o Chrome perfil João Vitor para a tela 2");
    let moved = if desk::monitors().len() > 1 { now(&joao).monitor == 2 } else { answer.contains("só encontrei uma tela") };
    report.check("move, ou explica que há uma tela só", moved, &answer);

    println!("\n5. Leitura");
    put_at(&typist.window, 0, 0, 380, 700);
    put_at(&joao, 380, 0, 640, 700);
    let _ = unsafe { SetWindowPos(handle(&joao), Some(handle(&typist.window)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    wait(1_000);
    let at = || {
        wait(350);
        now(&joao).title.split(" em ").nth(1).and_then(|rest| rest.split(' ').next()?.parse::<f64>().ok()).unwrap_or(-1.0)
    };
    let started = Instant::now();
    app.say("role devagar no João Vitor");
    let begun = until(6, || app.bar().contains("Rolando").then(|| started.elapsed()));
    wait(3_000);
    app.say("pausa");
    wait(1_200);
    let first = at();
    wait(1_200);
    let second = at();
    report.check("rola, e a pausa segura o lugar", begun.is_some() && first > 20.0 && (first - second).abs() < 1.5, format!("{first} {second} {}", app.bar()));
    println!("  começou em {begun:?}; parou em {first} px");
    app.say("mais lento");
    app.say("continue");
    wait(2_500);
    app.say("pausa");
    wait(1_200);
    let third = at();
    report.check("continua do mesmo ponto, mais lento", third > second + 10.0 && third < second + 80.0, format!("{second} -> {third} {}", app.text(LOG)));
    report.check("a pessoa não sentiu", typist.check("rolagem"), "");
    app.say("acompanhe a leitura no perfil João Vitor");
    let one = until(8, arrow);
    // Slow machines take longer to answer: what counts is where it goes.
    let after = |before: Option<(i32, i32)>, seconds| until(seconds, || arrow().filter(|now| Some(*now) != before)).or(before);
    app.say("próxima linha");
    let two = after(one, 5);
    app.say("volte uma linha");
    let three = after(two, 5);
    let step = one.zip(two).map(|(a, b)| b.1 - a.1);
    let down_and_up = step.is_some_and(|step| (12..=70).contains(&step)) && one.zip(three).is_some_and(|(a, c)| (a.1 - c.1).abs() < 8);
    report.check("a seta desce e sobe uma linha", down_and_up, format!("{one:?} {two:?} {three:?} {}", app.text(LOG)));
    let later = after(three, 20);
    report.check("a seta avança sozinha", later.zip(three).is_some_and(|(now, before)| now != before), format!("{:?}", arrow()));
    app.say("sair da leitura");
    wait(700);
    report.check("sair esconde a seta", arrow().is_none(), "");
    app.say("role devagar no João Vitor");
    wait(1_500);
    app.say("para");
    wait(1_200);
    let first = at();
    wait(900);
    report.check("\"para\" encerra a rolagem", (at() - first).abs() < 1.5 && !app.bar().contains("Rolando"), app.bar());
    app.say("role devagar no João Vitor");
    wait(1_200);
    app.say("pausa");
    wait(300);
    chrome("Profile 1", "OutraPagina");
    wait(3_000);
    app.say("continue");
    wait(900);
    report.check("não continua em outra página", app.text(LOG).contains("A página mudou") || app.text(LOG).contains("aba da leitura"), app.text(LOG));
    app.say("para");
    report.check("a pessoa não sentiu", typist.check("leitura"), "");

    println!("\n6. Rotina: ensinar, reiniciar e executar");
    app.routine("Começar o dia", "use o perfil Trabalho\r\nescreva Ana no campo Busca\r\nclique em Marcar");
    report.check("salva a rotina", local.join("OSSK Assistente").join("rotinas.dat").is_file(), "");
    drop(app);
    let app = App::start();
    let answer = app.ask("começar o dia");
    report.check("executa depois de reiniciar", answer.contains("pronta") && shows(&office, "cliques 1"), format!("{answer} {}", now(&office).title));

    println!("\n7. Permissão, correção e parada dentro de uma rotina");
    app.routine("Mandar tudo", "use o perfil Trabalho\r\nclique em Enviar");
    app.say("mandar tudo");
    let card = App::card();
    app.say("para");
    wait(600);
    report.check("a rotina ainda pede permissão", card && !now(&office).title.contains("ENVIOU"), now(&office).title);
    let home = open("OutraPagina").expect("the page of João Vitor");
    app.routine("Tarefa longa", "use o perfil Trabalho\r\nespere 3 segundos\r\nclique em Marcar\r\nespere 9 segundos\r\nclique em Marcar");
    let before = now(&office).title;
    app.say("tarefa longa");
    wait(1_200);
    app.say("não, no perfil João Vitor");
    report.check("a correção chega ao executor", shows(&home, "cliques 1") && now(&office).title == before, format!("{} | {}", now(&home).title, now(&office).title));
    let asked = Instant::now();
    app.say("para");
    let stopped = until(4, || app.text(STATUS).starts_with("Parado").then(|| asked.elapsed()));
    wait(8_000);
    report.check("\"para\" chega ao executor", stopped.is_some() && now(&home).title.contains("cliques 1"), format!("{stopped:?} {}", now(&home).title));
    println!("  parou em {stopped:?}");
    report.check("a pessoa não sentiu", typist.check("rotinas"), "");
    report.check("zero chamadas ao modelo até aqui", !model.exists(), std::fs::read_to_string(&model).unwrap_or_default());

    println!("\n8. Copiar e colar um link");
    // The page by http, as a site has.
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let link = format!("http://127.0.0.1:{}/?p=Copia", server.local_addr().unwrap().port());
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        let page = std::fs::read("testes/leitura.html").unwrap();
        for mut stream in server.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
            let _ = stream.read(&mut [0; 4_000]);
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", page.len()).and_then(|()| stream.write_all(&page));
        }
    });
    let args = ["--profile-directory=Default", &link];
    let _ = Command::new(desk::chrome().unwrap()).args(args).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    until(15, || open("OSSK Copia")).expect("the page to copy");
    wait(1_500);
    assistente::clip::write("antes").unwrap();
    let answer = app.ask("copie o link da página no perfil Trabalho");
    let copied = assistente::clip::read();
    report.check("copia o link da página", copied == Ok(Some(link.clone())), format!("{copied:?} {answer}"));
    app.say("cole o link no campo Busca no perfil Trabalho");
    report.check("pede antes de colar, e não cola sozinho", App::card() && open("texto http").is_none(), app.text(LOG));
    app.say("para");
    wait(500);
    assistente::clip::write("4111 1111 1111 1111").unwrap();
    let answer = app.ask("cole o texto no campo Busca no perfil Trabalho");
    report.check("não cola cartão", answer.contains("Não faço isso") && open("4111").is_none(), &answer);
    report.check("zero chamadas ao modelo ao copiar e colar", !model.exists(), "");

    app.ask("feche a aba Copia no perfil Trabalho");
    report.check("fecha só a aba", shows(&office, "OSSK Trabalho") && open("OSSK Copia").is_none(), now(&office).title);
    let answer = app.ask("feche essa aba no perfil Trabalho");
    report.check("não fecha o navegador", answer.contains("única aba") && now(&office).title.contains("OSSK Trabalho"), &answer);
    report.check("guarda a memória", local.join("OSSK Assistente").join("memoria.dat").is_file(), "");

    println!("\n8b. Imagem e fechar janela");
    assistente::draw::start();
    let file = std::env::temp_dir().join("ossk-imagem.jpg");
    let started = Instant::now();
    let picture = assistente::sight::take(HWND(office.handle as *mut _), &file);
    let (size, colors) = (std::fs::metadata(&file).map_or(0, |data| data.len()), picture.as_ref().map(|p| (p.width, p.height)));
    // A window that did not draw itself is one color, and very small.
    report.check("a imagem da janela não sai vazia", size > 15_000, format!("{size} bytes {colors:?} em {:?}", started.elapsed()));
    println!("   imagem: {size} bytes, {colors:?}, {:?}", started.elapsed());
    app.say("feche o perfil João Vitor");
    report.check("fechar o Chrome inteiro pede antes", App::card() && now(&joao).handle == joao.handle, app.text(LOG));
    app.say("para");
    wait(500);

    let folder = std::env::temp_dir().join("Pasta de teste OSSK");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("nota.pdf"), "nota").unwrap();
    let _ = Command::new("explorer.exe").arg(&folder).spawn();
    let explorer = until(20, || open("Pasta de teste OSSK"));
    let shown = explorer.as_ref().and_then(|window| until(10, || assistente::files::explorer_folder(window.handle)));
    report.check("sabe a pasta aberta no Explorador", shown.as_ref().is_some_and(|path| path.ends_with("Pasta de teste OSSK")), format!("{shown:?}"));
    let moved = shown.map(|path| assistente::files::organize(&path, &["nota".into()], "Documentos"));
    report.check("move para uma subpasta", folder.join("Documentos/nota.pdf").is_file(), format!("{moved:?}"));
    let closed = explorer.map(|window| desk::close(&window));
    report.check("fecha a janela do Explorador", closed == Some(Ok(())), format!("{closed:?}"));

    println!("\n9. Pedido que precisa do modelo");
    app.say("teste: clicar=Marcar");
    report.check("pede antes de enviar os textos da janela", App::card() && !model.exists(), app.text(LOG));
    app.say("para");
    wait(500);
    report.check("a pessoa não sentiu", typist.check("cartão"), "");

    println!("\n10. Pastas, arquivos e abas sem IA");
    // A folder that is asked for comes to the front, so nobody types here.
    typist.on.store(false, Ordering::Relaxed);
    let calls = || std::fs::metadata(&model).map_or(0, |file| file.len());
    let before = calls();
    let documents = assistente::files::known().into_iter().find(|(name, _)| *name == "documentos").unwrap().1;
    let vault = documents.join("Cofre OSSK");
    std::fs::create_dir_all(vault.join("Arquivo Morto")).unwrap();
    std::fs::write(vault.join("recibo 0042.pdf"), "recibo").unwrap();
    let answer = app.ask("abra a pasta Cofre OSSK");
    let explorer = until(20, || open("Cofre OSSK"));
    report.check("abre uma pasta pelo nome", explorer.is_some(), &answer);
    wait(1_500);
    let answer = app.ask("arraste o recibo para a pasta Arquivo Morto");
    report.check("move um arquivo", vault.join("Arquivo Morto/recibo 0042.pdf").is_file(), &answer);
    let answer = app.ask("desfaça");
    report.check("desfaz", vault.join("recibo 0042.pdf").is_file(), &answer);
    let answer = app.ask("crie uma pasta chamada Notas de Março");
    report.check("cria uma pasta", vault.join("Notas de Março").is_dir(), &answer);
    let answer = app.ask("feche a pasta Cofre OSSK");
    report.check("fecha a pasta", until(5, || open("Cofre OSSK").is_none().then_some(())).is_some(), &answer);
    let _ = std::fs::remove_dir_all(&vault);
    let args = ["--profile-directory=Default", &link];
    let _ = Command::new(desk::chrome().unwrap()).args(args).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    until(15, || open("OSSK Copia")).expect("two tabs");
    wait(1_000);
    let answer = app.ask("vá para a aba Trabalho no perfil Trabalho");
    report.check("vai para uma aba pelo nome", until(5, || open("OSSK Copia").is_none().then_some(())).is_some(), &answer);
    let answer = app.ask("próxima aba no perfil Trabalho");
    report.check("próxima aba", until(5, || open("OSSK Copia")).is_some(), &answer);
    app.ask("feche a aba Copia no perfil Trabalho");
    report.check("zero chamadas ao modelo nas pastas e abas", calls() == before, "");

    println!("\n11. A ilha");
    let island = unsafe { FindWindowW(w!("OsskBarra"), PCWSTR::null()) }.unwrap();
    let seen = || unsafe { IsWindowVisible(island) }.as_bool();
    let mut r = RECT::default();
    unsafe { GetWindowRect(island, &raw mut r) }.unwrap();
    let middle = unsafe { GetSystemMetrics(SM_CXSCREEN) } / 2;
    report.check("fica no topo, no meio", seen() && r.top < 40 && ((r.left + r.right) / 2 - middle).abs() < 4, format!("{r:?}"));
    unsafe { SendMessageW(island, WM_CLOSE, None, None) };
    report.check("o X tira da tela", !seen(), app.text(LOG));
    unsafe { SendMessageW(app.panel, WM_COMMAND, Some(WPARAM(110)), None) };
    report.check("volta pelo ícone", seen(), "");

    println!("\n12. Teclado e mouse próprios");
    let office = now(&office);
    let page = std::env::current_dir().unwrap().join("testes").join("conversa.html").to_string_lossy().replace('\\', "/");
    let _ = Command::new(desk::chrome().unwrap()).args(["--profile-directory=Default", &format!("file:///{page}")]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    until(15, || open("OSSK Conversa web")).expect("the chat");
    wait(1_500);
    put_at(&office, 380, 0, 640, 700);
    put_at(&typist.window, 0, 0, 380, 700);
    let rest = || {
        // The person is in the other window, with the mouse there.
        desk::bring(&typist.window).unwrap();
        let _ = unsafe { SetCursorPos(190, 400) };
        wait(500);
    };
    let kept = || (desk::front() == typist.window.handle, cursor());
    rest();
    let mine = typist.window.handle;
    let watch = Arc::new(AtomicBool::new(true));
    let (on, away) = (watch.clone(), Arc::new(AtomicUsize::new(0)));
    let count = away.clone();
    std::thread::spawn(move || {
        while on.load(Ordering::Relaxed) {
            count.fetch_add(usize::from(desk::front() != mine), Ordering::Relaxed);
            wait(1);
        }
    });
    let started = Instant::now();
    let answer = app.ask("escreva bom dia, João no campo Digite uma mensagem no perfil Trabalho");
    watch.store(false, Ordering::Relaxed);
    println!("  mensagem em {:?}; frente e mouse {:?}; janela da pessoa fora da frente por {} ms", started.elapsed(), kept(), away.load(Ordering::Relaxed));
    report.check("escreve na conversa sem o teclado da pessoa", open("RASCUNHO bom dia, João").is_some(), format!("{answer} {}", now(&office).title));
    report.check("sem tirar a janela nem o mouse da pessoa", kept() == (true, (190, 400)), format!("{:?}", kept()));

    println!("\n13. Permitir tudo");
    drop(app);
    let prefs = local.join("OSSK Assistente").join("preferencias.txt");
    let old = std::fs::read_to_string(&prefs).unwrap();
    std::fs::write(&prefs, old.lines().filter(|line| !line.starts_with("tudo=")).chain(["tudo=1"]).collect::<Vec<_>>().join("\n")).unwrap();
    let app = App::start();
    rest();
    let answer = app.ask("aperte enter no perfil Trabalho");
    report.check("envia uma vez, sem cartão", until(4, || open("ENVIADA 1 bom dia, João").or(open("ENVIADA 1 "))).is_some(), format!("{answer} {}", now(&office).title));
    report.check("devolve a janela e o mouse", until(3, || (kept() == (true, (190, 400))).then_some(())).is_some(), format!("{:?}", kept()));
    app.ask("aperte control a no perfil Trabalho");
    report.check("usa atalho com ctrl e devolve", until(3, || (kept() == (true, (190, 400))).then_some(())).is_some(), format!("{:?} {}", kept(), app.text(LOG)));
    app.say("clique em Pagar com Pix no perfil Trabalho");
    report.check("pagamento pergunta mesmo com tudo permitido", App::card() && open("OSSK PAGOU").is_none(), app.text(LOG));
    app.say("para");
    wait(600);
    let pictures = assistente::files::known().into_iter().find(|(name, _)| *name == "imagens").unwrap().1;
    let started = Instant::now();
    let answer = app.ask("tira print dessa tela");
    let prints: Vec<u64> = ["Capturas de tela", "Screenshots"]
        .iter()
        .flat_map(|name| std::fs::read_dir(pictures.join(name)).into_iter().flatten().flatten())
        .filter_map(|file| Some(file.metadata().ok()?.len()))
        .collect();
    println!("  print em {:?}: {prints:?} bytes", started.elapsed());
    report.check("tira e guarda o print", prints.iter().any(|size| *size > 15_000), &answer);
    let desktop = assistente::files::known().into_iter().find(|(name, _)| *name == "area de trabalho").unwrap().1;
    std::fs::create_dir_all(&desktop).unwrap();
    std::fs::write(desktop.join("Hibernar teste.txt"), "x").unwrap();
    let answer = app.ask("na área de trabalho, clique em Hibernar teste");
    report.check("abre um ícone da área de trabalho", until(15, || open("Hibernar teste")).is_some(), &answer);
    if let Some(window) = open("Hibernar teste") {
        let _ = desk::close(&window);
    }
    let _ = std::fs::remove_file(desktop.join("Hibernar teste.txt"));
    let quiet = assistente::quiet::Quiet::new().unwrap();
    let text = quiet.whole_text(handle(&joao)).unwrap_or_default();
    report.check("lê a página inteira, até o que não aparece", text.contains("Parágrafo 1.") && text.contains("Parágrafo 120."), text.len());
    rest();
    let started = Instant::now();
    app.ask("role para baixo no perfil João Vitor e minimize o perfil João Vitor");
    report.check("dois pedidos em uma frase", until(3, || now(&joao).minimized.then_some(())).is_some(), app.text(LOG));
    println!("  dois pedidos em {:?}", started.elapsed());
    let answer = app.ask("quais abas estão abertas");
    report.check("diz as abas", answer.contains("Trabalho") && answer.contains("OSSK"), &answer);

    println!("\n14. Anotações, mensagem combinada e demonstração");
    let board = || {
        let (mut found, mut r) = (HWND::default(), RECT::default());
        while let Ok(next) = unsafe { FindWindowExW(None, Some(found), w!("OsskMarca"), PCWSTR::null()) } {
            found = next;
            if unsafe { IsWindowVisible(found) }.as_bool() && unsafe { GetWindowRect(found, &raw mut r) }.is_ok() && r.right - r.left > 900 {
                return true;
            }
        }
        false
    };
    app.ask("teste: anotar=Pesquisar hotel; concluir=Pesquisar hotel");
    report.check("anota na tela", until(5, || board().then_some(())).is_some(), app.text(LOG));
    app.say("limpe a tela");
    report.check("limpa a tela", until(5, || (!board()).then_some(())).is_some(), app.text(LOG));
    rest();
    app.ask("escreva chego já no campo Digite uma mensagem no perfil Trabalho");
    report.check("escreve e espera", open("RASCUNHO chego já").is_some(), now(&office).title);
    let answer = app.ask("envie");
    report.check("envia quando a pessoa manda", until(4, || open("OSSK ENVIADA 2")).is_some() && answer.contains("Enviei"), format!("{answer} {}", now(&office).title));
    app.say("mostre como funciona");
    report.check("demonstração", until(5, || app.text(LOG).contains("Eu fico aqui em cima").then_some(())).is_some(), app.text(LOG));

    println!("\n15. Listas, caixas, pop-ups, regras e planilhas");
    let page = std::env::current_dir().unwrap().join("testes").join("lista.html").to_string_lossy().replace('\\', "/");
    let _ = Command::new(desk::chrome().unwrap()).args(["--profile-directory=Default", &format!("file:///{page}")]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    until(15, || open("OSSK Lista")).expect("the list");
    wait(1_500);
    rest();
    let title = |text: &str| until(6, || now(&office).title.contains(text).then_some(())).is_some();
    let answer = app.ask("clique em Conversa RASCUNHO no perfil Trabalho");
    report.check("abre a conversa que só ouve o mouse", title("ABERTA RASCUNHO"), format!("{answer} {}", now(&office).title));
    app.ask("use o perfil Trabalho");
    let answer = app.ask("teste: marcar=Perfume; desmarcar=Sabão");
    report.check("não inverte a caixa que já está certa", !now(&office).title.contains("CAIXAS"), format!("{answer} {}", now(&office).title));
    let answer = app.ask("teste: desmarcar=Perfume; marcar=Sabão");
    report.check("troca as caixas", title("CAIXAS -S"), format!("{answer} {}", now(&office).title));
    let started = Instant::now();
    let answer = app.ask("teste: repetir=Excluir");
    println!("  nove itens em {:?}", started.elapsed());
    report.check("exclui todos de uma vez", title("RESTAM 0"), format!("{answer} {}", now(&office).title));
    app.say("Toda vez que você abrir um site e tiver pop-up, pode fechar os pop-ups");
    wait(400);
    let rules = std::fs::read_to_string(local.join("OSSK Assistente").join("minhas-instrucoes.txt")).unwrap_or_default();
    report.check("guarda a regra", rules.contains("pode fechar os pop-ups"), format!("{rules} {}", app.text(LOG)));
    app.say("recarregue a página no perfil Trabalho");
    wait(3_000);
    report.check("não fecha a janela junto", open("OSSK Lista").is_some(), app.text(LOG));
    report.check("fecha o pop-up sozinho", title("POPUP FECHADO"), format!("{} {}", app.text(LOG), now(&office).title));
    wait(6_000);
    app.say("esqueça a regra dos pop-ups");
    wait(400);
    let rules = std::fs::read_to_string(local.join("OSSK Assistente").join("minhas-instrucoes.txt")).unwrap_or_default();
    report.check("esquece a regra", !rules.contains("pop-up") && rules.contains("cookies"), rules);
    let downloads = assistente::files::known().into_iter().find(|(name, _)| *name == "downloads").unwrap().1;
    std::fs::create_dir_all(&downloads).unwrap();
    std::fs::write(downloads.join("Imoveis_teste.csv"), "Código;Denominação;Titular;Vazia\n001;FAZENDA CURRAL DO MATO;MARLENE ***;\n002;SITIO BOA VISTA;JOÃO ***;\n").unwrap();
    let answer = app.ask("teste: buscar_planilha=Imoveis teste=curral do mato|marlene");
    report.check("acha a linha na planilha", answer.contains("1 de 2 linhas"), &answer);
    let answer = app.ask("teste: organizar_planilha=Imoveis teste=destacar=marlene:vermelho");
    let copy = downloads.join("Imoveis_teste organizada.xlsx");
    report.check("cria a cópia organizada", copy.is_file() && answer.contains("2 linhas e 3 colunas, 1 destacadas"), &answer);
    let _ = Command::new("taskkill").args(["/F", "/IM", "OpenWith.exe"]).stdout(Stdio::null()).stderr(Stdio::null()).status();

    let page = page.replace("lista.html", "mensagens.html");
    let _ = Command::new(desk::chrome().unwrap()).args(["--profile-directory=Default", &format!("file:///{page}")]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    until(15, || open("WhatsApp OSSK")).expect("the conversation");
    wait(1_500);
    rest();
    app.ask("use o perfil Trabalho");
    let before = std::fs::read_to_string(&model).unwrap_or_default().lines().count();
    let started = Instant::now();
    let answer = app.ask("apague as últimas 5 mensagens");
    println!("  cinco mensagens em {:?}", started.elapsed());
    report.check("apaga as últimas de uma vez", title("RESTAM 1234") && answer.contains("5 mensagens para todos"), format!("{answer} {}", now(&office).title));
    report.check("sem chamar a IA", std::fs::read_to_string(&model).unwrap_or_default().lines().count() == before, &answer);
    let answer = app.ask("teste: digitar=Digite uma mensagem para o grupo Teste=Primeira linha do resumo\\nSegunda linha do resumo\\nTerceira linha");
    report.check("várias linhas ficam em uma mensagem só, sem enviar", title("RASCUNHO 3 ENVIADAS 0"), format!("{answer} {}", now(&office).title));
    let answer = app.ask("envie");
    report.check("envia uma vez", title("ENVIADAS 1"), format!("{answer} {}", now(&office).title));
    let answer = app.ask("apague a mensagem que você mandou sobre o resumo");
    report.check("apaga o que ele mandou", title("RESTAM 1234") && answer.contains("1 mensagem para todos"), format!("{answer} {}", now(&office).title));

    println!("\n16. Atalhos aprendidos, dados, horários, PDF, histórico e relatório");
    let calls = || std::fs::read_to_string(&model).unwrap_or_default().lines().count();
    app.ask("use o perfil Trabalho");
    app.ask("teste: rolar=cima");
    let before = calls();
    let answer = app.ask("teste: rolar=cima");
    report.check("repete sem chamar a IA", calls() == before, format!("{answer} {} chamadas", calls() - before));
    app.say("guarde meu telefone: 77 90000-1234");
    app.say("quando eu falar sobe tudo é role para cima");
    wait(400);
    report.check("guarda dado e apelido", app.text(LOG).contains("role para cima"), app.text(LOG));
    let before = calls();
    let answer = app.ask("sobe tudo");
    report.check("o apelido vale sem IA", calls() == before && answer.contains("Pronto"), &answer);
    app.say("daqui a 1 minuto me lembre de beber água");
    for (name, words) in [("ossk um.pdf", "um"), ("ossk dois.pdf", "dois")] {
        pdf(&downloads.join(name), words);
    }
    let answer = app.ask("teste: pdf=ossk um.pdf|ossk dois.pdf=juntar");
    report.check("junta PDFs", downloads.join("ossk um e outros.pdf").is_file(), &answer);
    let answer = app.ask("teste: criar_planilha=Precos teste=Loja\\tPreco\\nA\\t10");
    let documents = assistente::files::known().into_iter().find(|(name, _)| *name == "documentos").unwrap().1;
    report.check("cria planilha nova", documents.join("Precos teste.xlsx").is_file(), &answer);
    let _ = Command::new("taskkill").args(["/F", "/IM", "OpenWith.exe"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let history = local.join("OSSK Assistente").join("historico");
    let kept = std::fs::read_dir(&history).map(|list| list.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>()).unwrap_or_default();
    let text = kept.iter().find(|name| name.ends_with(".txt")).map(|name| std::fs::read_to_string(history.join(name)).unwrap()).unwrap_or_default();
    report.check("guarda o histórico com imagem", kept.iter().any(|name| name.ends_with(".jpg")) && text.contains("role para cima"), format!("{kept:?}"));
    app.say("gere o relatório de falha");
    let found =
        || std::fs::read_dir(&downloads).unwrap().flatten().find(|entry| entry.file_name().to_string_lossy().starts_with("Relatorio-OSSK")).map(|entry| std::fs::read_to_string(entry.path()).unwrap());
    let text = until(4, found).unwrap_or_default();
    report.check("gera o relatório", text.contains("Assistente OSSK 1.") && text.contains("CONVERSA"), &text);
    app.say("só obedeça quando eu disser jarvis");
    wait(300);
    report.check("palavra de ativação", app.text(LOG).contains("só obedeço"), app.text(LOG));
    app.say("desligue a palavra de ativação");
    report.check("lembra na hora", until(75, || app.text(LOG).contains("Lembrete: beber água").then_some(())).is_some(), app.text(LOG));

    println!("\nmedidas:\n{}", std::fs::read_to_string(local.join("OSSK Assistente").join("medidas.csv")).unwrap_or_default());
    drop((app, typist));
    let _ = Command::new("taskkill").args(["/F", "/IM", "chrome.exe"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    assert!(report.0.is_empty(), "falharam: {:#?}", report.0);
}
