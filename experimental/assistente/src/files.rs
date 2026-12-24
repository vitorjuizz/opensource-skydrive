//! Moves files between a folder and its own subfolders. Never outside it, never over
//! another file, and never deletes.
use ossk_policy::dictionary::normalize;
use std::path::{Path, PathBuf};

/// "file:///C:/Users/Ana/Meus%20Dados" as a path of Windows.
pub fn from_url(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file:///")?;
    let (mut out, mut bytes) = (Vec::new(), rest.bytes());
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'%' => u8::from_str_radix(std::str::from_utf8(&[bytes.next()?, bytes.next()?]).ok()?, 16).ok()?,
            other => other,
        });
    }
    Some(PathBuf::from(String::from_utf8(out).ok()?.replace('/', std::path::MAIN_SEPARATOR_STR)))
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
}

/// The Explorer hides the end of the names, so "nota" finds "nota.pdf" when it is the only one.
pub fn organize(here: &Path, names: &[String], folder: &str) -> Result<String, String> {
    let entries: Vec<(String, bool)> =
        std::fs::read_dir(here).map_err(|_| "não consegui abrir essa pasta")?.flatten().filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.file_type().ok()?.is_dir()))).collect();
    let same = |a: &str, b: &str| normalize(a) == normalize(b);
    let folder = folder.trim();
    let target = match entries.iter().find(|(name, is_dir)| *is_dir && same(name, folder)) {
        Some((name, _)) => here.join(name),
        None if plain(folder) => here.join(folder),
        None => return Err("esse nome de pasta não serve".into()),
    };
    let (mut moved, mut left) = (0, Vec::new());
    for wanted in names {
        let files = || entries.iter().filter(|(_, is_dir)| !is_dir).map(|(name, _)| name);
        let exact: Vec<&String> = files().filter(|name| *name == wanted).collect();
        let found: Vec<&String> =
            if exact.is_empty() { files().filter(|name| same(Path::new(name).file_stem().and_then(|stem| stem.to_str()).unwrap_or(name), wanted) || same(name, wanted)).collect() } else { exact };
        let [name] = found[..] else {
            left.push(format!("{wanted} ({})", if found.is_empty() { "não achei" } else { "há mais de um" }));
            continue;
        };
        let to = target.join(name);
        if to.exists() {
            left.push(format!("{name} (já existe lá)"));
        } else if std::fs::create_dir_all(&target).and_then(|()| std::fs::rename(here.join(name), &to)).is_err() {
            left.push(format!("{name} (está em uso ou sem permissão)"));
        } else {
            moved += 1;
        }
    }
    let rest = if left.is_empty() { String::new() } else { format!(". Ficaram: {}", left.join(", ")) };
    if moved == 0 { Err(format!("nada foi movido{rest}")) } else { Ok(format!("Movi {moved} para {}{rest}", target.file_name().and_then(|name| name.to_str()).unwrap_or(folder))) }
}

#[cfg(windows)]
pub fn explorer_folder(window: isize) -> Option<PathBuf> {
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::Win32::UI::Shell::{IShellWindows, IWebBrowser2, ShellWindows};
    use windows::core::Interface;
    // SAFETY: only reads which folder each window of the Explorer shows.
    unsafe {
        let list: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        (0..list.Count().ok()?).find_map(|index| {
            let mut place = windows::Win32::System::Variant::VARIANT::default();
            let inner = &mut place.Anonymous.Anonymous;
            inner.vt = windows::Win32::System::Variant::VT_I4;
            inner.Anonymous.lVal = index;
            let view: IWebBrowser2 = list.Item(&place).ok()?.cast().ok()?;
            (view.HWND().ok()?.0 == window).then(|| from_url(&String::from_utf16_lossy(&view.LocationURL().ok()?))).flatten()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_only_inside_and_never_over_another() {
        let here = std::env::temp_dir().join(format!("ossk-pasta-{}", std::process::id()));
        std::fs::create_dir_all(here.join("INSTALADORES")).unwrap();
        for name in ["App-0.5.1.exe", "App-0.5.3.exe", "recibo.pdf", "foto.png", "foto.jpg", "INSTALADORES/App-0.5.3.exe"] {
            std::fs::write(here.join(name), name).unwrap();
        }
        let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let said = organize(&here, &names(&["App-0.5.1", "App-0.5.3.exe", "foto"]), "Instaladores").unwrap();
        assert!(said.starts_with("Movi 1 para INSTALADORES") && said.contains("já existe lá") && said.contains("há mais de um"), "{said}");
        assert!(here.join("INSTALADORES/App-0.5.1.exe").exists() && here.join("App-0.5.3.exe").exists());
        assert!(organize(&here, &names(&["recibo"]), "Documentos").is_ok() && here.join("Documentos/recibo.pdf").exists());
        for folder in ["../fora", "C:\\Windows", "..", ""] {
            assert!(organize(&here, &names(&["foto.png"]), folder).is_err(), "{folder}");
        }
        assert!(organize(&here, &names(&["../segredo"]), "Documentos").is_err());
        std::fs::remove_dir_all(&here).unwrap();
        assert_eq!(from_url("file:///C:/Meus%20Dados/%C3%81gua").unwrap().to_str().unwrap().replace('\\', "/"), "C:/Meus Dados/Água");
        assert_eq!(from_url("https://a.com"), None);
    }
}
