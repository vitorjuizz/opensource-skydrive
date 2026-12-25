//! Acts on a control through Windows accessibility: no mouse, no keyboard and no
//! change of the window in use. The person goes on typing somewhere else.
use crate::agent::Hand;
use ossk_core_types::Rect;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, SAFEARRAY};
use windows::Win32::System::Ole::{SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayUnaccessData};
use windows::Win32::System::Variant::{VARIANT, VT_ARRAY, VT_BOOL, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::core::BSTR;

pub struct Quiet {
    client: IUIAutomation2,
}

fn variant(kind: u16, fill: impl FnOnce(&mut windows::Win32::System::Variant::VARIANT_0_0_0)) -> VARIANT {
    let mut value = VARIANT::default();
    // SAFETY: the kind says which field of the union is the valid one.
    unsafe {
        let inner = &mut value.Anonymous.Anonymous;
        inner.vt = windows::Win32::System::Variant::VARENUM(kind);
        fill(&mut inner.Anonymous);
    }
    value
}

/// Numbers of an array that Windows gave to us, which is freed here.
fn numbers(array: *mut SAFEARRAY) -> Vec<f64> {
    if array.is_null() {
        return Vec::new();
    }
    // SAFETY: the array has numbers of 8 bytes, is only read while locked, and is
    // freed once.
    unsafe {
        let (mut data, mut out) = (std::ptr::null_mut(), Vec::new());
        if let (Ok(low), Ok(high)) = (SafeArrayGetLBound(array, 1), SafeArrayGetUBound(array, 1)) {
            if high >= low && SafeArrayAccessData(array, &raw mut data).is_ok() {
                out = std::slice::from_raw_parts(data.cast::<f64>(), (high - low + 1) as usize).to_vec();
                let _ = SafeArrayUnaccessData(array);
            }
        }
        let _ = SafeArrayDestroy(array);
        out
    }
}

/// The same for numbers of 4 bytes.
fn whole_numbers(array: *mut SAFEARRAY) -> Vec<i32> {
    if array.is_null() {
        return Vec::new();
    }
    // SAFETY: as in `numbers`.
    unsafe {
        let (mut data, mut out) = (std::ptr::null_mut(), Vec::new());
        if let (Ok(low), Ok(high)) = (SafeArrayGetLBound(array, 1), SafeArrayGetUBound(array, 1)) {
            if high >= low && SafeArrayAccessData(array, &raw mut data).is_ok() {
                out = std::slice::from_raw_parts(data.cast::<i32>(), (high - low + 1) as usize).to_vec();
                let _ = SafeArrayUnaccessData(array);
            }
        }
        let _ = SafeArrayDestroy(array);
        out
    }
}

/// The program may take long because it opened a question: that is not a failure,
/// and doing it again would do it twice.
fn done(result: windows::core::Result<()>) -> Result<(), Hand> {
    const TIMEOUT: i32 = 0x8013_1505_u32 as i32;
    match result {
        Err(error) if error.code().0 != TIMEOUT => Err(Hand::Failed("o programa recusou o clique".into())),
        _ => Ok(()),
    }
}

/// Something that scrolls, and where it is.
pub struct Scroller {
    pub element: IUIAutomationElement,
    pattern: IUIAutomationScrollPattern,
    pub bounds: Rect,
}

impl Scroller {
    /// 0 to 100, and how much of the content is seen, also in percent.
    pub fn position(&self) -> Option<(f64, f64)> {
        // SAFETY: only reads.
        unsafe { Some((self.pattern.CurrentVerticalScrollPercent().ok().filter(|p| *p >= 0.0)?, self.pattern.CurrentVerticalViewSize().ok()?)) }
    }

    pub fn go(&self, percent: f64) -> Result<(), String> {
        // SAFETY: scrolls the content, without input. -1 keeps the other direction.
        unsafe { self.pattern.SetScrollPercent(-1.0, percent.clamp(0.0, 100.0)) }.map_err(|_| "a página não deixou rolar".into())
    }

    pub fn refresh(&mut self) {
        if let Some(bounds) = Quiet::bounds(&self.element) {
            self.bounds = bounds;
        }
    }

    /// Pixels of content above and below what is seen.
    pub fn hidden(&self) -> Option<f64> {
        let (_, view) = self.position()?;
        (view > 0.0 && view < 100.0).then(|| f64::from(self.bounds.height) * (100.0 - view) / view)
    }
}

impl Quiet {
    /// On the thread that will use it, with COM ready.
    pub fn new() -> Result<Self, String> {
        // SAFETY: prepares our own client.
        unsafe {
            let client: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).map_err(|_| "a acessibilidade do Windows não abriu")?;
            let _ = client.SetConnectionTimeout(1_500);
            let _ = client.SetTransactionTimeout(1_500);
            // Our requests never move the focus.
            let _ = client.SetAutoSetFocus(false);
            Ok(Self { client })
        }
    }

    /// The name of what is in a point, or of what has it inside. Never of a password.
    pub fn name_at(&self, x: i32, y: i32) -> Option<String> {
        // SAFETY: only reads.
        unsafe {
            let mut at = self.client.ElementFromPoint(POINT { x, y }).ok();
            let walker = self.client.ControlViewWalker().ok()?;
            for _ in 0..4 {
                let element = at.take()?;
                if element.CurrentIsPassword().is_ok_and(|yes| yes.as_bool()) {
                    return None;
                }
                let name = String::from_utf16_lossy(&element.CurrentName().ok()?);
                let kind = element.CurrentControlType().ok()?;
                if kind == UIA_WindowControlTypeId || kind == UIA_DocumentControlTypeId || kind == UIA_PaneControlTypeId {
                    return None;
                }
                if (1..=60).contains(&name.trim().chars().count()) {
                    return Some(name.trim().into());
                }
                at = walker.GetParentElement(&element).ok();
            }
            None
        }
    }

    fn root(&self, window: HWND) -> Result<IUIAutomationElement, String> {
        // SAFETY: a handle that is no longer a window makes the call fail.
        unsafe { self.client.ElementFromHandle(window) }.map_err(|_| "a janela fechou".into())
    }

    /// The live control behind an identifier of the driver ("uia-2a.1f").
    pub fn find(&self, window: HWND, id: &str) -> Result<IUIAutomationElement, String> {
        let parts: Vec<i32> = id
            .strip_prefix("uia-")
            .ok_or("alvo sem identidade")?
            .split('.')
            .map(|part| u32::from_str_radix(part, 16).map(|n| n as i32))
            .collect::<Result<_, _>>()
            .map_err(|_| "alvo sem identidade")?;
        // SAFETY: the array belongs to us until the condition is made, and is freed once.
        unsafe {
            let array = self.client.IntNativeArrayToSafeArray(&parts).map_err(|_| "alvo sem identidade")?;
            let value = variant(VT_ARRAY.0 | VT_I4.0, |inner| inner.parray = array);
            let condition = self.client.CreatePropertyCondition(UIA_RuntimeIdPropertyId, &value);
            std::mem::forget(value);
            let _ = SafeArrayDestroy(array);
            self.root(window)?.FindFirst(TreeScope_Descendants, &condition.map_err(|_| "alvo sem identidade")?).map_err(|_| "a tela mudou".into())
        }
    }

    pub fn bounds(element: &IUIAutomationElement) -> Option<Rect> {
        // SAFETY: only reads.
        let RECT { left, top, right, bottom } = unsafe { element.CurrentBoundingRectangle() }.ok()?;
        (right > left && bottom > top).then(|| Rect { x: left, y: top, width: (right - left) as u32, height: (bottom - top) as u32 })
    }

    /// What a click would do.
    pub fn press(&self, element: &IUIAutomationElement) -> Result<(), Hand> {
        // SAFETY: asks the program to do the action of its own control.
        unsafe {
            if !element.CurrentIsEnabled().is_ok_and(|enabled| enabled.as_bool()) {
                return Err(Hand::Failed("o botão está desativado".into()));
            }
            if let Ok(pattern) = element.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
                return done(pattern.Select());
            }
            if let Ok(pattern) = element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                return done(pattern.Invoke());
            }
            if let Ok(pattern) = element.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
                return done(pattern.Toggle());
            }
            if let Ok(pattern) = element.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) {
                let open = pattern.CurrentExpandCollapseState().is_ok_and(|state| state == ExpandCollapseState_Expanded);
                return done(if open { pattern.Collapse() } else { pattern.Expand() });
            }
        }
        Err(Hand::Needed("esse controle não aceita clique sem o mouse".into()))
    }

    /// Writes in a field and reads back. What was there stays, unless `replace`.
    pub fn write(&self, element: &IUIAutomationElement, text: &str, replace: bool) -> Result<(), Hand> {
        let needed = || Hand::Needed("esse campo não aceita texto sem o teclado".into());
        // SAFETY: as in `press`.
        unsafe {
            let pattern = element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).map_err(|_| needed())?;
            if pattern.CurrentIsReadOnly().map_or(true, |only| only.as_bool()) || !element.CurrentIsEnabled().is_ok_and(|enabled| enabled.as_bool()) {
                return Err(needed());
            }
            let read = || pattern.CurrentValue().map(|value| String::from_utf16_lossy(&value)).unwrap_or_default();
            let before = read();
            let whole = if replace || before.trim().is_empty() { text.to_string() } else { format!("{before}{text}") };
            pattern.SetValue(&BSTR::from(whole.as_str())).map_err(|_| needed())?;
            let plain = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
            for _ in 0..15 {
                if plain(&read()) == plain(&whole) {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            // Nothing changed: the program ignored it, so nothing was done.
            if read() == before { Err(needed()) } else { Err(Hand::Failed("o campo ficou com outro texto".into())) }
        }
    }

    /// The next tab of the strip, or the one before.
    pub fn step_tab(&self, window: HWND, forward: bool) -> Result<String, String> {
        let kind = variant(VT_I4.0, |inner| inner.lVal = UIA_TabItemControlTypeId.0);
        // SAFETY: as in `tabs`.
        unsafe {
            let condition = self.client.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind).map_err(|_| "a acessibilidade falhou")?;
            let list = self.root(window)?.FindAll(TreeScope_Descendants, &condition).map_err(|_| "não achei as abas")?;
            let text = |value: windows::core::Result<BSTR>| value.map(|value| String::from_utf16_lossy(&value)).unwrap_or_default();
            let tabs: Vec<_> = (0..list.Length().unwrap_or(0)).filter_map(|index| list.GetElement(index).ok()).filter(|tab| text(tab.CurrentClassName()) == "Tab").collect();
            let seen = |tab: &IUIAutomationElement| {
                tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|pattern| pattern.CurrentIsSelected()).is_ok_and(|yes| yes.as_bool())
            };
            let at = tabs.iter().position(seen).ok_or("não achei a aba atual")?;
            let next = &tabs[(at + if forward { 1 } else { tabs.len() - 1 }) % tabs.len()];
            self.press(next).map_err(|_| "não consegui trocar de aba")?;
            Ok(text(next.CurrentName()))
        }
    }

    /// Names of the tabs of the browser, and which one is seen. A name chooses it.
    pub fn tabs(&self, window: HWND, choose: Option<&str>) -> Result<Vec<String>, String> {
        let kind = variant(VT_I4.0, |inner| inner.lVal = UIA_TabItemControlTypeId.0);
        // SAFETY: only reads; the press is the one of the tab itself.
        unsafe {
            let condition = self.client.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind).map_err(|_| "a acessibilidade falhou")?;
            let list = self.root(window)?.FindAll(TreeScope_Descendants, &condition).map_err(|_| "não achei as abas")?;
            let text = |value: windows::core::Result<BSTR>| value.map(|value| String::from_utf16_lossy(&value)).unwrap_or_default();
            let tabs: Vec<_> = (0..list.Length().unwrap_or(0)).filter_map(|index| list.GetElement(index).ok()).filter(|tab| text(tab.CurrentClassName()) == "Tab").collect();
            // Chrome adds how much memory the tab uses.
            let plain = |name: String| [" - Memory usage", " - Uso de memória", " - Uso da memória"].iter().find_map(|mark| name.split_once(mark).map(|(title, _)| title.to_string())).unwrap_or(name);
            let names: Vec<String> = tabs.iter().map(|tab| plain(text(tab.CurrentName()))).collect();
            if let Some(wanted) = choose {
                let fits: Vec<usize> = names.iter().enumerate().filter(|(_, name)| crate::places::resembles(wanted, name)).map(|(index, _)| index).collect();
                let index = *fits.first().ok_or("não achei essa aba")?;
                self.press(&tabs[index]).map_err(|_| "não consegui ir para essa aba")?;
            }
            Ok(names)
        }
    }

    /// Closes one tab of the strip of Chrome. `Ok(None)` when no tab has this name.
    /// With `any`, a doubt between tabs closes the first one.
    pub fn close_tab(&self, window: HWND, name: &str, any: bool) -> Result<Option<String>, String> {
        let kind = |id: i32| variant(VT_I4.0, |inner| inner.lVal = id);
        let all = |root: &IUIAutomationElement, id: i32| -> Vec<IUIAutomationElement> {
            // SAFETY: only reads.
            unsafe {
                let Ok(condition) = self.client.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind(id)) else { return Vec::new() };
                let Ok(list) = root.FindAll(TreeScope_Descendants, &condition) else { return Vec::new() };
                (0..list.Length().unwrap_or(0)).filter_map(|index| list.GetElement(index).ok()).collect()
            }
        };
        // SAFETY: only reads the name that the program gives to its own class.
        let class = |element: &IUIAutomationElement| unsafe { element.CurrentClassName() }.map(|name| String::from_utf16_lossy(&name)).unwrap_or_default();
        let called = |element: &IUIAutomationElement| unsafe { element.CurrentName() }.map(|name| String::from_utf16_lossy(&name)).unwrap_or_default();
        let root = self.root(window)?;
        // The tabs that a page draws are not of the browser.
        let tabs: Vec<_> = all(&root, UIA_TabItemControlTypeId.0).into_iter().filter(|tab| class(tab) == "Tab").collect();
        // SAFETY: only reads.
        let seen = |tab: &IUIAutomationElement| {
            unsafe { tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|pattern| pattern.CurrentIsSelected()) }.is_ok_and(|yes| yes.as_bool())
        };
        let fits: Vec<_> = tabs.iter().filter(|tab| if name.is_empty() { seen(tab) } else { crate::places::resembles(name, &called(tab)) }).collect();
        // "A aba Google" is the one called only so, before the ones that also have the word.
        let exact: Vec<_> =
            fits.iter().filter(|tab| !name.is_empty() && crate::places::sound(&crate::places::parts(&called(tab)).first().cloned().unwrap_or_default()) == crate::places::sound(name)).collect();
        // The page in sight may be known by its address, that the title does not have.
        let here = || self.page(window).and_then(|(_, address)| address).is_some_and(|address| crate::places::same_site(name, &address));
        let tab = match fits[..] {
            [] if !name.is_empty() && here() => tabs.iter().find(|tab| seen(tab)).ok_or("não achei a aba atual")?,
            [] => return Ok(None),
            [one] => one,
            [first, ..] if any => first,
            _ if exact.len() == 1 => exact[0],
            _ => fits
                .iter()
                .find(|tab| seen(tab))
                .ok_or_else(|| format!("há mais de uma aba assim: {}. Diga outra parte do título", fits.iter().map(|tab| crate::guard::clean(&called(tab))).collect::<Vec<_>>().join("; ")))?,
        };
        if tabs.len() == 1 {
            return Err("é a única aba, e fechá-la fecharia o navegador".into());
        }
        let title = called(tab);
        let button =
            || all(tab, UIA_ButtonControlTypeId.0).into_iter().find(|button| class(button).contains("Close") || matches!(called(button).to_lowercase().split(' ').next(), Some("fechar" | "close")));
        let close = match button() {
            Some(close) => close,
            None => {
                // A narrow tab shows its button only when it is the one in use.
                self.press(tab).map_err(|_| "não consegui escolher a aba")?;
                std::thread::sleep(std::time::Duration::from_millis(250));
                button().ok_or("não achei o botão que fecha essa aba")?
            }
        };
        self.press(&close).map_err(|_| "a aba não fechou")?;
        for _ in 0..25 {
            std::thread::sleep(std::time::Duration::from_millis(60));
            if all(&root, UIA_TabItemControlTypeId.0).iter().filter(|tab| class(tab) == "Tab").count() < tabs.len() {
                return Ok(Some(title));
            }
        }
        Err("a aba não fechou; talvez ela esteja perguntando se pode sair".into())
    }

    /// The document of the page and its address, that Chrome gives as the value. The
    /// address is missing while the page is still telling itself.
    pub fn page(&self, window: HWND) -> Option<(IUIAutomationElement, Option<String>)> {
        let document = variant(VT_I4.0, |inner| inner.lVal = UIA_DocumentControlTypeId.0);
        // SAFETY: only reads.
        let element = unsafe {
            let condition = self.client.CreatePropertyCondition(UIA_ControlTypePropertyId, &document).ok()?;
            self.root(window).ok()?.FindFirst(TreeScope_Descendants, &condition).ok()?
        };
        let address = self.value(&element).filter(|text| !text.is_empty());
        Some((element, address))
    }

    /// All the text of the page or of the document, seen or not.
    pub fn whole_text(&self, window: HWND) -> Option<String> {
        const MOST: i32 = 60_000;
        let read = |element: &IUIAutomationElement| {
            // SAFETY: only reads.
            unsafe {
                let text = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).ok()?.DocumentRange().ok()?.GetText(MOST).ok()?;
                Some(String::from_utf16_lossy(&text)).filter(|text| !text.trim().is_empty())
            }
        };
        let mut best = String::new();
        for id in [UIA_DocumentControlTypeId, UIA_EditControlTypeId] {
            let kind = variant(VT_I4.0, |inner| inner.lVal = id.0);
            // SAFETY: only reads.
            let list = unsafe {
                let condition = self.client.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind).ok()?;
                self.root(window).ok()?.FindAll(TreeScope_Subtree, &condition).ok()?
            };
            // SAFETY: only reads.
            let texts = unsafe { (0..list.Length().unwrap_or(0).min(20)).filter_map(|index| list.GetElement(index).ok()) }.filter_map(|element| read(&element));
            best = texts.fold(best, |best, text| if text.len() > best.len() { text } else { best });
            if best.len() > 200 {
                break;
            }
        }
        (!best.is_empty()).then_some(best)
    }

    /// The boxes of a window, by the identity that the driver gives, and their state.
    pub fn ticks(&self, window: HWND) -> Vec<(String, bool)> {
        let mut found = Vec::new();
        for kind in [UIA_CheckBoxControlTypeId, UIA_RadioButtonControlTypeId] {
            let value = variant(VT_I4.0, |inner| inner.lVal = kind.0);
            // SAFETY: only reads; the array of the identity is ours and is freed once.
            unsafe {
                let Ok(condition) = self.client.CreatePropertyCondition(UIA_ControlTypePropertyId, &value) else { continue };
                let Ok(list) = self.root(window).and_then(|root| root.FindAll(TreeScope_Descendants, &condition).map_err(|_| String::new())) else { continue };
                for index in 0..list.Length().unwrap_or(0).min(80) {
                    let Ok(element) = list.GetElement(index) else { continue };
                    let on = match element.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
                        Ok(pattern) => pattern.CurrentToggleState().ok().map(|state| state == ToggleState_On),
                        Err(_) => element
                            .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
                            .ok()
                            .and_then(|pattern| pattern.CurrentIsSelected().ok())
                            .map(|on| on.as_bool()),
                    };
                    let (Some(on), Ok(array)) = (on, element.GetRuntimeId()) else { continue };
                    let id = whole_numbers(array).into_iter().map(|part| format!("{:x}", part as u32)).collect::<Vec<_>>().join(".");
                    found.push((format!("uia-{id}"), on));
                }
            }
        }
        found
    }

    pub fn value(&self, element: &IUIAutomationElement) -> Option<String> {
        // SAFETY: only reads.
        unsafe { Some(String::from_utf16_lossy(&element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok()?.CurrentValue().ok()?)) }
    }

    /// What scrolls down in this window, the largest first.
    pub fn scrollers(&self, window: HWND) -> Result<Vec<Scroller>, String> {
        let yes = variant(VT_BOOL.0, |inner| inner.boolVal = windows::Win32::Foundation::VARIANT_TRUE);
        // SAFETY: only reads.
        unsafe {
            let condition = self.client.CreatePropertyCondition(UIA_ScrollVerticallyScrollablePropertyId, &yes).map_err(|_| "a acessibilidade falhou")?;
            let list = self.root(window)?.FindAll(TreeScope_Subtree, &condition).map_err(|_| "não achei nada que role nessa janela")?;
            let mut found: Vec<Scroller> = (0..list.Length().unwrap_or(0))
                .filter_map(|index| {
                    let element = list.GetElement(index).ok()?;
                    let pattern = element.GetCurrentPatternAs(UIA_ScrollPatternId).ok()?;
                    let bounds = Self::bounds(&element)?;
                    Some(Scroller { element, pattern, bounds })
                })
                .collect();
            found.sort_by_key(|scroller| std::cmp::Reverse(u64::from(scroller.bounds.width) * u64::from(scroller.bounds.height)));
            // A box over the page is what the person reads: it is what is at the middle.
            if let Some(middle) = found.first().map(|largest| POINT { x: largest.bounds.x + largest.bounds.width as i32 / 2, y: largest.bounds.y + largest.bounds.height as i32 / 2 }) {
                let mut at = self.client.ElementFromPoint(middle).ok();
                let walker = self.client.ControlViewWalker().ok();
                for _ in 0..30 {
                    let Some(element) = at.take() else { break };
                    if let Some(index) = found.iter().position(|scroller| self.client.CompareElements(&scroller.element, &element).is_ok_and(|same| same.as_bool())) {
                        let first = found.remove(index);
                        found.insert(0, first);
                        break;
                    }
                    at = walker.as_ref().and_then(|walker| walker.GetParentElement(&element).ok());
                }
            }
            Ok(found)
        }
    }

    /// Lines of text seen inside a place, from top to bottom.
    pub fn lines(&self, window: HWND, area: &Rect) -> Result<Vec<Rect>, String> {
        let (document, _) = self.page(window).ok_or("essa janela não tem um artigo")?;
        // SAFETY: only reads.
        unsafe {
            let text = document.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).map_err(|_| "essa página não informa as linhas")?;
            let ranges = text.GetVisibleRanges().map_err(|_| "essa página não informa as linhas")?;
            let mut lines: Vec<Rect> = Vec::new();
            for index in 0..ranges.Length().unwrap_or(0) {
                let Ok(range) = ranges.GetElement(index) else { continue };
                for part in numbers(range.GetBoundingRectangles().unwrap_or(std::ptr::null_mut())).chunks_exact(4) {
                    lines.push(Rect { x: part[0] as i32, y: part[1] as i32, width: part[2].max(0.0) as u32, height: part[3].max(0.0) as u32 });
                }
            }
            Ok(crate::places::join_lines(lines, area))
        }
    }
}
