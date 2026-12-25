//! Pages of Chrome by the extension: what is seen, and what is done in it, without the
//! accessibility of Windows, the mouse or the keyboard. Where there is no extension, or it
//! does not answer, the other way does the work.
use crate::agent::Hand;
use crate::bridge::{self, Link};
use crate::guard::PROTECTED;
use crate::mail;
use ossk_core_types::{AccessibleElement, Observation, Rect, WindowRef};
use serde_json::{Value, json};
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, GetWindowTextW};

/// What the last reading told of each control, beyond its name.
struct Known {
    id: String,
    value: Option<String>,
    link: Option<String>,
    on: Option<bool>,
}

struct Page {
    root: isize,
    line: Arc<Link>,
    tab: i64,
    url: String,
    list: Vec<Known>,
}

#[derive(Default)]
pub struct Web {
    page: Option<Page>,
    /// The last act already waited for the page: nobody has to wait again.
    pub settled: bool,
}

pub fn mine(id: &str) -> bool {
    id.starts_with("web-")
}

/// "web-0.123.7" is the seventh control of a document, in a frame.
fn parts(id: &str) -> Option<(i64, i64, i64)> {
    let mut parts = id.strip_prefix("web-")?.splitn(3, '.').map(|part| part.parse().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

impl Web {
    pub fn has(root: HWND) -> bool {
        bridge::count() > 0 && bridge::window(root).is_some()
    }

    /// The page as it is now. `None` leaves it for the accessibility of Windows.
    pub fn observe(&mut self, root: HWND, window: &WindowRef) -> Option<Observation> {
        if bridge::count() == 0 {
            return None;
        }
        let (line, id) = bridge::window(root)?;
        let answer = line.ask("ler", json!({"window": id}), 3_500).ok()?;
        let mut origin = RECT::default();
        // SAFETY: writes to a local value.
        unsafe { GetWindowRect(mail::page(root)?, &raw mut origin) }.ok()?;
        let title = answer["title"].as_str().unwrap_or_default();
        let (mut elements, mut list) = (Vec::new(), Vec::new());
        for page in answer["pages"].as_array()? {
            let (frame, doc) = (page["frame"].as_i64()?, page["doc"].as_i64()?);
            let scale = answer["pages"][0]["dpr"].as_f64().unwrap_or(1.0);
            if frame == 0 {
                let size = |name: &str| (page[name].as_f64().unwrap_or(0.0) * scale) as u32;
                let bounds = Rect { x: origin.left, y: origin.top, width: size("w"), height: size("h") };
                elements.push(AccessibleElement { id: "web-page".into(), role: "Document".into(), name: windows_driver::tree::clean_name(title), bounds });
                list.push(Known { id: "web-page".into(), value: None, link: None, on: None });
            }
            let at = |index: usize| if frame == 0 { Some(0.0) } else { page["at"][index].as_f64() };
            for one in page["list"].as_array()? {
                let part = |index: usize| one["b"][index].as_f64().unwrap_or(0.0);
                let bounds = match (at(0), at(1)) {
                    (Some(x), Some(y)) => {
                        Rect { x: origin.left + ((x + part(0)) * scale) as i32, y: origin.top + ((y + part(1)) * scale) as i32, width: (part(2) * scale) as u32, height: (part(3) * scale) as u32 }
                    }
                    _ => Rect { x: 0, y: 0, width: 0, height: 0 },
                };
                let id = format!("web-{frame}.{doc}.{}", one["n"].as_i64()?);
                let name = if one["s"] == 1 { PROTECTED.into() } else { windows_driver::tree::clean_name(one["t"].as_str().unwrap_or_default()) };
                elements.push(AccessibleElement { id: id.clone(), role: one["r"].as_str()?.into(), name, bounds });
                let text = |name: &str| one[name].as_str().map(Into::into);
                list.push(Known { id, value: text("v"), link: text("h"), on: one["c"].as_bool() });
            }
        }
        let url = answer["url"].as_str().unwrap_or_default().to_string();
        self.page = Some(Page { root: root.0 as isize, line, tab: answer["tab"].as_i64()?, url, list });
        // The title of now: a rule about banks looks at it.
        let mut now = [0_u16; 400];
        // SAFETY: writes to a local value.
        let size = unsafe { GetWindowTextW(root, &mut now) }.max(0) as usize;
        let window = WindowRef { title: if size > 0 { String::from_utf16_lossy(&now[..size]) } else { format!("{title} - Google Chrome") }, ..window.clone() };
        Some(Observation { id: format!("web-{doc}", doc = answer["pages"][0]["doc"]), window, elements, capabilities: Vec::new() })
    }

    fn known(&self, id: &str) -> Option<&Known> {
        self.page.as_ref()?.list.iter().find(|known| known.id == id)
    }

    pub fn written(&self, id: &str) -> Option<String> {
        self.known(id)?.value.clone()
    }

    pub fn link(&self, id: &str) -> Option<String> {
        self.known(id)?.link.clone()
    }

    pub fn ticks(&self, observation: &Observation) -> Vec<(usize, bool)> {
        observation.elements.iter().enumerate().filter_map(|(index, e)| Some((index, self.known(&e.id)?.on?))).collect()
    }

    fn act(&mut self, id: &str, op: &str, more: Value) -> Result<Value, Hand> {
        let failed = |why: String| Hand::Failed(why);
        let page = self.page.as_ref().ok_or_else(|| failed("a tela mudou".into()))?;
        let (frame, doc, number) = parts(id).ok_or_else(|| failed("alvo sem identidade".into()))?;
        let mut act = more;
        (act["op"], act["doc"], act["n"]) = (op.into(), doc.into(), number.into());
        let answer = page.line.ask("agir", json!({"tab": page.tab, "frame": frame, "act": act}), 2_600);
        self.settled = true;
        answer.map_err(|why| if why == "precisa do mouse" { Hand::Needed(why) } else { failed(why) })
    }

    /// `false` when nothing changed in the page.
    pub fn press(&mut self, id: &str) -> Result<bool, Hand> {
        self.act(id, "clicar", json!({})).map(|answer| answer["changed"] == true)
    }

    /// The field keeps what was written. `true` when it is one where Enter needs a real key.
    pub fn write(&mut self, id: &str, text: &str, whole: bool) -> Result<bool, Hand> {
        let answer = self.act(id, "escrever", json!({"text": text, "whole": whole}))?;
        if answer["same"] == true {
            return Ok(answer["rich"] == true);
        }
        Err(Hand::Failed("o campo ficou com outro texto".into()))
    }

    /// Enter in the field that has the cursor. `false` when it needs a real key.
    pub fn enter(&mut self) -> Result<bool, Hand> {
        let page = self.page.as_ref().ok_or(Hand::Needed("a tela mudou".into()))?;
        let answer = page.line.ask("agir", json!({"tab": page.tab, "frame": 0, "act": {"op": "enter"}}), 2_600);
        self.settled = true;
        answer.map(|answer| answer["rich"] != true).map_err(Hand::Needed)
    }

    pub fn place(&mut self, id: &str) -> Option<()> {
        self.act(id, "onde", json!({})).ok().map(|_| ())
    }

    pub fn scroll(&mut self, root: HWND, down: bool, amount: u32) -> Result<(), Hand> {
        let needed = |why: String| Hand::Needed(why);
        let (line, window) = bridge::window(root).ok_or_else(|| needed("sem extensão".into()))?;
        let tab = self.tabs(root).ok().and_then(|tabs| tabs.into_iter().find(|tab| tab.active)).ok_or_else(|| needed("sem aba".into()))?;
        let act = if amount == u32::MAX { json!({"op": "rolar", "end": down}) } else { json!({"op": "rolar", "pixels": i64::from(amount) * if down { 100 } else { -100 }}) };
        let answer = line.ask("agir", json!({"window": window, "tab": tab.id, "frame": 0, "act": act}), 2_600);
        self.settled = true;
        answer.map(|_| ()).map_err(|why| if why == "nada para rolar" { Hand::Failed("essa página não tem mais nada para rolar".into()) } else { needed(why) })
    }

    pub fn tabs(&self, root: HWND) -> Result<Vec<Tab>, String> {
        let (line, window) = bridge::window(root).ok_or("sem extensão")?;
        let answer = line.ask("abas", json!({"window": window}), 1_200)?;
        let tab = |one: &Value| Some(Tab { id: one["id"].as_i64()?, title: one["title"].as_str()?.into(), url: one["url"].as_str().unwrap_or_default().into(), active: one["active"] == true });
        Ok(answer["tabs"].as_array().into_iter().flatten().filter_map(tab).collect())
    }

    pub fn choose(&mut self, root: HWND, tab: i64) -> Result<(), String> {
        self.browser(root, "ativar", json!({"tab": tab}))
    }

    pub fn close(&mut self, root: HWND, tabs: &[i64]) -> Result<(), String> {
        self.browser(root, "fechar", json!({"tabs": tabs}))
    }

    pub fn open(&mut self, root: HWND, address: &str) -> Result<(), String> {
        self.browser(root, "abrir", json!({"url": address}))
    }

    /// "recarregar", "voltar", "avancar" or "reabrir".
    pub fn go(&mut self, root: HWND, place: &str) -> Result<(), String> {
        self.browser(root, "ir", json!({"where": place}))
    }

    fn browser(&mut self, root: HWND, op: &str, mut more: Value) -> Result<(), String> {
        let (line, window) = bridge::window(root).ok_or("sem extensão")?;
        more["window"] = window.into();
        line.ask(op, more, 2_000)?;
        self.settled = true;
        Ok(())
    }

    /// All the text of the page, seen or not.
    pub fn text(&self, root: HWND) -> Result<(String, String), String> {
        let (line, window) = bridge::window(root).ok_or("sem extensão")?;
        let answer = line.ask("texto", json!({"window": window}), 5_000)?;
        let part = |name: &str| answer[name].as_str().unwrap_or_default().to_string();
        Ok((part("url"), part("text")))
    }

    pub fn url(&self, root: HWND) -> Option<String> {
        let page = self.page.as_ref().filter(|page| page.root == root.0 as isize);
        self.tabs(root).ok().and_then(|tabs| tabs.into_iter().find(|tab| tab.active)).map(|tab| tab.url).or(page.map(|page| page.url.clone()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub active: bool,
}

/// The tab that a name means, as `Quiet::close_tab` chooses.
pub fn pick(tabs: &[Tab], name: &str) -> Result<Option<i64>, String> {
    use crate::places::{parts, resembles, same_site, sound};
    if name.is_empty() {
        return Ok(tabs.iter().find(|tab| tab.active).map(|tab| tab.id));
    }
    let fits: Vec<&Tab> = tabs.iter().filter(|tab| resembles(name, &tab.title)).collect();
    let exact: Vec<&&Tab> = fits.iter().filter(|tab| sound(&parts(&tab.title).first().cloned().unwrap_or_default()) == sound(name)).collect();
    match (&fits[..], &exact[..]) {
        ([], _) => Ok(tabs.iter().find(|tab| same_site(name, &tab.url)).map(|tab| tab.id)),
        ([one], _) => Ok(Some(one.id)),
        (_, [one]) => Ok(Some(one.id)),
        (many, _) => match many.iter().find(|tab| tab.active) {
            Some(tab) => Ok(Some(tab.id)),
            None => Err(format!("há mais de uma aba assim: {}. Diga outra parte do título", many.iter().take(5).map(|tab| crate::guard::clean(&tab.title)).collect::<Vec<_>>().join("; "))),
        },
    }
}
