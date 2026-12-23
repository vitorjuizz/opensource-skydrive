//! Conversion of a UI Automation tree into the contracts of the project.
//!
//! Pure code: it runs and is tested on any system, without a real window.
use ossk_core_types::{AccessibleElement, Rect};
use std::collections::HashSet;

/// Longest name returned for a control, in characters.
pub const MAX_NAME_CHARS: usize = 200;

/// Name used in place of the real one for a password field.
pub const PROTECTED_NAME: &str = "[campo protegido]";

/// What was read from one UI Automation element. `None` means that the property
/// could not be read, and is always taken as the less permissive answer.
///
/// There is no field for the value of a control: this crate never asks for it.
/// There is no `Debug` either, so that content does not reach a log by accident.
#[derive(Clone, Default)]
pub struct RawNode {
    pub runtime_id: Vec<i32>,
    pub control_type: i32,
    pub name: Option<String>,
    /// left, top, right, bottom, in physical pixels of the screen.
    pub bounds: Option<[i32; 4]>,
    pub is_password: Option<bool>,
    pub is_offscreen: Option<bool>,
    pub children: Vec<RawNode>,
}

/// Counts only, never content.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConversionReport {
    /// Password fields, or fields whose protection could not be read.
    pub protected: usize,
    /// Off the screen, or not known to be on it.
    pub offscreen: usize,
    /// Without a usable rectangle.
    pub without_bounds: usize,
    /// Containers without a name: their children are still read.
    pub structural: usize,
    /// Repeated identifiers. None of the copies is returned.
    pub ambiguous: usize,
}

/// Name of the UI Automation control type, or `Unknown`.
pub fn role_name(control_type: i32) -> &'static str {
    const ROLES: [&str; 41] = [
        "Button",
        "Calendar",
        "CheckBox",
        "ComboBox",
        "Edit",
        "Hyperlink",
        "Image",
        "ListItem",
        "List",
        "Menu",
        "MenuBar",
        "MenuItem",
        "ProgressBar",
        "RadioButton",
        "ScrollBar",
        "Slider",
        "Spinner",
        "StatusBar",
        "Tab",
        "TabItem",
        "Text",
        "ToolBar",
        "ToolTip",
        "Tree",
        "TreeItem",
        "Custom",
        "Group",
        "Thumb",
        "DataGrid",
        "DataItem",
        "Document",
        "SplitButton",
        "Window",
        "Pane",
        "Header",
        "HeaderItem",
        "Table",
        "TitleBar",
        "Separator",
        "SemanticZoom",
        "AppBar",
    ];
    control_type
        .checked_sub(50_000)
        .and_then(|index| usize::try_from(index).ok())
        .and_then(|index| ROLES.get(index).copied())
        .unwrap_or("Unknown")
}

/// One line, without control or text-direction characters, and of limited size.
/// The text comes from another application and is not to be trusted.
pub fn clean_name(name: &str) -> String {
    let visible: String = name
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| {
            !c.is_control()
                && !matches!(*c,
                    '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
        })
        .collect();
    let line = visible.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MAX_NAME_CHARS {
        return line;
    }
    let mut short: String = line.chars().take(MAX_NAME_CHARS - 1).collect();
    short.push('…');
    short
}

fn rect(bounds: Option<[i32; 4]>) -> Option<Rect> {
    let [left, top, right, bottom] = bounds?;
    let width = u32::try_from(i64::from(right) - i64::from(left)).ok()?;
    let height = u32::try_from(i64::from(bottom) - i64::from(top)).ok()?;
    (width > 0 && height > 0).then_some(Rect {
        x: left,
        y: top,
        width,
        height,
    })
}

fn element_id(node: &RawNode, path: &str) -> String {
    if node.runtime_id.is_empty() {
        return format!("path{path}");
    }
    let parts: Vec<String> = node
        .runtime_id
        .iter()
        .map(|part| format!("{part:x}"))
        .collect();
    format!("uia-{}", parts.join("."))
}

/// Turns the tree below `root` into elements a guide can point at. The root is
/// the window itself and is not returned.
pub fn convert(root: &RawNode) -> (Vec<AccessibleElement>, ConversionReport) {
    let mut elements = Vec::new();
    let mut report = ConversionReport::default();
    // An explicit stack: a hostile or broken tree must not overflow the real one.
    let mut pending: Vec<(&RawNode, String)> = Vec::new();
    for (index, child) in root.children.iter().enumerate().rev() {
        pending.push((child, format!("-{index}")));
    }
    while let Some((node, path)) = pending.pop() {
        // Unknown counts as protected. What is inside is not even visited.
        let protected = node.is_password != Some(false);
        if !protected {
            for (index, child) in node.children.iter().enumerate().rev() {
                pending.push((child, format!("{path}-{index}")));
            }
        } else {
            report.protected += 1;
        }
        if node.is_offscreen != Some(false) {
            report.offscreen += 1;
            continue;
        }
        let Some(bounds) = rect(node.bounds) else {
            report.without_bounds += 1;
            continue;
        };
        let role = role_name(node.control_type);
        let name = if protected {
            PROTECTED_NAME.to_owned()
        } else {
            clean_name(node.name.as_deref().unwrap_or_default())
        };
        if name.is_empty() && matches!(role, "Pane" | "Group" | "Custom" | "Window" | "Unknown") {
            report.structural += 1;
            continue;
        }
        elements.push(AccessibleElement {
            id: element_id(node, &path),
            role: role.to_owned(),
            name,
            bounds,
        });
    }
    let mut seen = HashSet::new();
    let repeated: HashSet<String> = elements
        .iter()
        .filter(|e| !seen.insert(e.id.clone()))
        .map(|e| e.id.clone())
        .collect();
    let before = elements.len();
    elements.retain(|e| !repeated.contains(&e.id));
    report.ambiguous = before - elements.len();
    (elements, report)
}
