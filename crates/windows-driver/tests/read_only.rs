//! Proves that the crate has no way to inject input, write or use the network.
//!
//! Three barriers: the dependencies that enter the build, the list of functions
//! imported from Windows, and words that may not appear in the source.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

fn read(path: &str) -> String {
    // On Windows, git may check the files out with CRLF.
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

/// Source without comments: they may name what the crate does not do.
fn code(path: &str) -> String {
    read(path)
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

fn sources() -> Vec<String> {
    let mut found = Vec::new();
    for folder in ["src", "examples"] {
        for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)).unwrap() {
            let entry = entry.unwrap();
            assert!(
                entry.file_type().unwrap().is_file(),
                "new folder: include it here"
            );
            found.push(format!("{folder}/{}", entry.file_name().to_string_lossy()));
        }
    }
    assert!(found.iter().any(|f| f == "src/win32.rs"));
    found
}

#[test]
fn windows_modules_for_input_and_clipboard_are_not_compiled() {
    let manifest = read("Cargo.toml");
    let features = manifest
        .split("features = [")
        .nth(1)
        .unwrap()
        .split(']')
        .next()
        .unwrap();
    let features: Vec<_> = features.split('"').skip(1).step_by(2).collect();
    assert_eq!(
        features,
        [
            "std",
            "Win32_Foundation",
            "Win32_Graphics_Dwm",
            "Win32_System_Com",
            "Win32_System_Ole",
            "Win32_System_Threading",
            "Win32_UI_Accessibility",
            "Win32_UI_HiDpi",
            "Win32_UI_WindowsAndMessaging",
        ],
        "a new feature needs a security review"
    );
    assert!(manifest.contains("default-features = false"));
    assert_eq!(manifest.matches("features = [").count(), 1);
}

#[test]
fn only_known_crates_enter_the_build() {
    let lock = read("../../Cargo.lock");
    let mut graph: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for package in lock.split("[[package]]").skip(1) {
        let name = package
            .split("name = \"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        let depends = package
            .split("dependencies = [")
            .nth(1)
            .map(|list| {
                list.split(']')
                    .next()
                    .unwrap()
                    .split('"')
                    .skip(1)
                    .step_by(2)
                    .collect()
            })
            .unwrap_or_default();
        graph.insert(name, depends);
    }
    let mut reached = BTreeSet::new();
    let mut pending = vec!["windows-driver"];
    while let Some(name) = pending.pop() {
        let name = name.split(' ').next().unwrap();
        if reached.insert(name) {
            pending.extend(&graph[name]);
        }
    }
    for name in reached {
        assert!(
            name.starts_with("ossk-")
                || name.starts_with("windows")
                || ["proc-macro2", "quote", "syn", "unicode-ident"].contains(&name),
            "unexpected dependency: {name}"
        );
    }
}

/// Every name imported from Windows. A new one fails until someone reviews it.
#[test]
fn functions_imported_from_windows_are_the_reviewed_ones() {
    let code = code("src/win32.rs");
    let imports: String = code
        .split(';')
        .filter(|item| item.trim_start().starts_with("use windows::"))
        .collect::<Vec<_>>()
        .join(",");
    let found: BTreeSet<&str> = imports
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty() && *word != "use")
        .collect();
    let reviewed: BTreeSet<&str> = [
        "windows",
        "Win32",
        "core",
        "Foundation",
        "Graphics",
        "Dwm",
        "System",
        "Com",
        "Ole",
        "Threading",
        "UI",
        "Accessibility",
        "HiDpi",
        "WindowsAndMessaging",
        // Types and constants.
        "BOOL",
        "CLSCTX_INPROC_SERVER",
        "COINIT_MULTITHREADED",
        "CUIAutomation8",
        "DPI_AWARENESS_CONTEXT",
        "DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2",
        "DWMWA_CLOAKED",
        "FILETIME",
        "HWND",
        "IUIAutomation2",
        "IUIAutomationCacheRequest",
        "IUIAutomationElement",
        "IUIAutomationTreeWalker",
        "LPARAM",
        "PROCESS_NAME_WIN32",
        "PROCESS_QUERY_LIMITED_INFORMATION",
        "PWSTR",
        "RECT",
        "UIA_BoundingRectanglePropertyId",
        "UIA_ControlTypePropertyId",
        "UIA_IsOffscreenPropertyId",
        "UIA_IsPasswordPropertyId",
        "UIA_NamePropertyId",
        // Functions that read.
        "DwmGetWindowAttribute",
        "EnumWindows",
        "GetDpiForWindow",
        "GetForegroundWindow",
        "GetProcessTimes",
        "GetWindowRect",
        "GetWindowTextW",
        "GetWindowThreadProcessId",
        "IsHungAppWindow",
        "IsIconic",
        "IsWindowVisible",
        "QueryFullProcessImageNameW",
        // Functions that open or close what belongs to this process.
        "CloseHandle",
        "CoCreateInstance",
        "CoInitializeEx",
        "CoTaskMemFree",
        "CoUninitialize",
        "OpenProcess",
        "SafeArrayDestroy",
        "SetThreadDpiAwarenessContext",
    ]
    .into();
    assert_eq!(found, reviewed);
    // Full paths and globs would escape the list above.
    let body: String = code
        .split(';')
        .filter(|item| !item.trim_start().starts_with("use "))
        .collect::<Vec<_>>()
        .join(";");
    assert_eq!(
        body.matches("windows::").count(),
        body.matches("windows::core::Result").count()
    );
    assert!(!imports.contains('*') && !imports.contains(" as "));
}

/// The only methods with side effects are the settings of our own client.
#[test]
fn source_has_no_word_for_input_writing_or_network() {
    const FORBIDDEN: [&str; 45] = [
        "sendinput",
        "mouse_event",
        "keybd_event",
        "setcursorpos",
        "clipcursor",
        "blockinput",
        "clipboard",
        "postmessage",
        "sendmessage",
        "sendnotifymessage",
        "setforegroundwindow",
        "setactivewindow",
        "setwindowpos",
        "movewindow",
        "showwindow",
        "setwindowtext",
        "closewindow",
        "destroywindow",
        "setwindowshook",
        "attachthreadinput",
        "setfocus",
        "getcurrentpattern",
        "getcachedpattern",
        "invoke",
        "setvalue",
        "currentvalue",
        "cachedvalue",
        "valuepattern",
        "textpattern",
        "toggle(",
        "expand(",
        "collapse(",
        "scrollintoview",
        "dodefaultaction",
        "legacyiaccessible",
        "showcontextmenu",
        "writeprocessmemory",
        "createremotethread",
        "terminateprocess",
        "shellexecute",
        "std::net",
        "tcplistener",
        "tcpstream",
        "udpsocket",
        "command::new",
    ];
    // Nothing is logged or saved either. Only the example prints, when asked.
    const NO_LOG: [&str; 10] = [
        "println!",
        "eprintln!",
        "print!",
        "dbg!",
        "log::",
        "tracing",
        "outputdebugstring",
        "std::fs",
        "file::",
        "extern \"c\"",
    ];
    for file in sources() {
        let text = code(&file).to_lowercase();
        for word in FORBIDDEN {
            assert!(!text.contains(word), "{file}: {word}");
        }
        for word in NO_LOG.iter().filter(|_| file.starts_with("src/")) {
            assert!(!text.contains(word), "{file}: {word}");
        }
    }
}

#[test]
fn unsafe_code_stays_in_one_module() {
    for file in sources() {
        if file != "src/win32.rs" {
            assert!(!code(&file).contains("unsafe"), "{file}");
        }
    }
}
