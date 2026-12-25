//! The extension in a real Chrome on Windows: the program reads and moves the page through
//! it, while another window is in front. Needs OSSK_APP, OSSK_CHROME (the Chrome for
//! tests, that takes extensions by the command line) and OSSK_EXTENSAO.
#![cfg(windows)]
#![allow(dead_code)]
use assistente::desk;
use assistente::places::Window;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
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

fn serve() -> u16 {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let home = std::fs::read("testes/web.html").unwrap();
    std::thread::spawn(move || {
        for stream in server.incoming().flatten() {
            let home = home.clone();
            std::thread::spawn(move || {
                let mut stream = stream;
                let mut head = [0; 4_000];
                let size = stream.read(&mut head).unwrap_or(0);
                let other = String::from_utf8_lossy(&head[..size]).contains("GET /outra");
                let body = if other { b"<title>OSSK Outra</title><button>Voltar aqui</button>".to_vec() } else { home };
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(&body);
            });
        }
    });
    port
}

#[test]
#[ignore = "opens a Chrome on this computer"]
#[allow(clippy::zombie_processes)]
fn moves_the_page_by_the_extension() {
    let _ = unsafe { windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mut fails: Vec<String> = Vec::new();
    let mut check = |name: &str, good: bool, detail: String| {
        println!("{} {name}{}", if good { "ok    " } else { "FALHOU" }, if good { String::new() } else { format!("  {detail}") });
        if !good {
            fails.push(name.into());
        }
    };
    let prefs = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("OSSK Assistente").join("preferencias.txt");
    let old = std::fs::read_to_string(&prefs).unwrap_or("aceito=1".into());
    std::fs::write(&prefs, old.lines().filter(|line| !line.starts_with("tudo=")).chain(["tudo=1"]).collect::<Vec<_>>().join("\n")).unwrap();
    let app = App::start();
    let port = serve();
    let data = std::env::temp_dir().join("ossk-extensao");
    let folder = std::env::var("OSSK_EXTENSAO").unwrap();
    let args = [
        format!("--user-data-dir={}", data.display()),
        format!("--load-extension={folder}"),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--window-size=1000,700".into(),
        "--window-position=0,0".into(),
        format!("http://127.0.0.1:{port}/"),
    ];
    let mut chrome = Command::new(std::env::var_os("OSSK_CHROME").unwrap()).args(&args).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let page = until(60, || open("OSSK Web")).expect("the page");
    wait(1_500);
    let active = until(45, || {
        app.say("a extensão está ligada?");
        wait(700);
        app.text(LOG).contains("ativa em 1 perfil").then_some(())
    });
    check("a extensão conversa com o programa", active.is_some(), app.text(LOG));
    // Another window in front: the page works behind.
    let mut notes = Command::new("notepad").spawn().unwrap();
    let front = until(15, || desk::windows().into_iter().find(|w| w.process == "notepad.exe")).expect("notepad");
    let _ = desk::bring(&front);
    wait(500);
    let kept = |name: &str| (desk::front() == front.handle).then_some(()).ok_or(name.to_string());
    app.ask("use o chrome");
    let mut lost = Vec::new();
    for (ask, title) in [
        ("clique em Continuar", "CONTINUOU"),
        ("escreva sabão em pó no campo Buscar produtos", ""),
        ("escreva Bahia no campo Estado", "ESTADO Bahia"),
        ("clique em Marina 13:40 Oi", "CONVERSA Marina"),
        ("clique em Dentro do quadro", "QUADRO"),
        ("clique em Na sombra", "SOMBRA"),
        ("clique em Ir para outra", "OSSK Outra"),
        ("volte", "OSSK Web"),
        ("role para baixo", ""),
        ("recarregue a página", "OSSK Web"),
        ("clique em Abrir oferta", "OSSK Outra"),
        ("feche a aba", "OSSK Web"),
    ] {
        app.put(STATUS, "");
        let started = Instant::now();
        app.say(ask);
        let good = title.is_empty() || until(6, || now(&page).title.contains(title).then_some(())).is_some();
        println!("  {:>5} ms  {ask}", started.elapsed().as_millis());
        until(8, || app.text(STATUS).contains("Começou em").then_some(()));
        wait(150);
        check(ask, good, format!("{} | {}", now(&page).title, app.text(LOG)));
        lost.extend(kept(ask).err());
    }
    // Without a model: there is none in this machine.
    for (ask, answer) in [
        ("que horas são?", "São "),
        ("quanto é 15% de 300?", "Dá 45."),
        ("o que você faz sem IA?", "Sem IA eu faço"),
        ("quais são as regras", "Recusar cookies"),
        ("trabalhe sem IA", "só uso os comandos sem IA"),
        ("volte a usar a IA", "Voltei"),
    ] {
        app.say(ask);
        let good = until(8, || app.text(LOG).contains(answer).then_some(())).is_some();
        check(ask, good, app.text(LOG));
        wait(200);
    }
    check("rotinas prontas", prefs.with_file_name("rotinas.dat").is_file(), String::new());
    app.say("abra as configurações de som");
    let panel = until(15, || desk::windows().into_iter().find(|w| w.title.contains("Settings") || w.title.contains("Configura")));
    check("abre as configurações do Windows", panel.is_some(), app.text(LOG));
    check("a janela da pessoa ficou na frente", lost.is_empty(), format!("{lost:?}"));
    if let Some(installer) = std::env::var_os("OSSK_INSTALADOR") {
        // An update while Chrome still runs the program as a relay.
        let program = std::path::PathBuf::from(std::env::var_os("OSSK_APP").unwrap());
        let old = std::fs::metadata(&program).unwrap().len();
        std::fs::OpenOptions::new().write(true).open(&program).map(drop).expect_err("Chrome should be using the program");
        let done = Command::new(installer).arg("/S").status().unwrap();
        let aside = std::fs::read_dir(program.parent().unwrap()).unwrap().flatten().any(|entry| entry.file_name().to_string_lossy().starts_with("assistente-antigo-"));
        check("instala por cima com o Chrome aberto", done.success() && aside && std::fs::metadata(&program).is_ok_and(|new| new.len() == old), format!("{done} {aside}"));
        let app = App::start();
        let back = until(45, || {
            app.say("a extensão está ligada?");
            wait(700);
            app.text(LOG).contains("ativa em 1 perfil").then_some(())
        });
        check("a extensão volta depois da atualização", back.is_some(), app.text(LOG));
    }
    println!("medidas:\n{}", std::fs::read_to_string(prefs.with_file_name("medidas.csv")).unwrap_or_default().lines().rev().take(12).collect::<Vec<_>>().join("\n"));
    drop(app);
    let _ = (chrome.kill(), notes.kill());
    let _ = Command::new("taskkill").args(["/F", "/IM", "chrome.exe"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    assert!(fails.is_empty(), "falharam: {fails:#?}");
}
