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

/// What is done with folders and files without any model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    Open(String),
    /// Files of the folder that is open, to another folder.
    Move {
        what: String,
        to: String,
    },
    Create(String),
    /// Each file that is loose in Downloads, to the folder of its kind.
    Tidy,
    Undo,
}

const KINDS: [(&[&str], &[&str]); 8] = [
    (&["pdf", "pdfs"], &["pdf"]),
    (&["imagens", "imagem", "fotos", "foto", "prints"], &["png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "svg"]),
    (&["videos", "video"], &["mp4", "mov", "mkv", "avi", "webm", "wmv"]),
    (&["musicas", "audios", "audio"], &["mp3", "wav", "ogg", "opus", "m4a", "flac"]),
    (&["planilhas", "planilha", "excel"], &["xlsx", "xls", "xlsm", "csv", "ods"]),
    (&["documentos", "textos", "word"], &["docx", "doc", "txt", "odt", "rtf", "md"]),
    (&["instaladores", "instalador", "programas"], &["exe", "msi"]),
    (&["compactados", "zips", "zip"], &["zip", "rar", "7z"]),
];

/// Every word that was said is in the name. "Nota fiscal" is written "NF" in many files.
fn says(wanted: &str, name: &str) -> bool {
    let wanted = format!(" {} ", normalize(wanted)).replace(" nota fiscal ", " nf ").replace(" notas fiscais ", " nf ");
    let name = format!(" {} ", normalize(name)).replace(" nota fiscal ", " nf ").replace(" notas fiscais ", " nf ");
    let words: Vec<&str> = wanted.split(' ').filter(|word| !matches!(*word, "" | "de" | "do" | "da" | "dos" | "das" | "e" | "o" | "a")).collect();
    !words.is_empty() && words.iter().all(|word| crate::places::resembles(word, &name))
}

fn children(folder: &Path, folders: bool) -> Vec<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir() == folders))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !name.starts_with(['.', '$', '~']) && normalize(name) != "desktop ini")
        .collect();
    names.sort();
    names
}

/// The folder with this name: one of the person, inside the one that is open, or up to
/// two levels below the ones of the person.
pub fn find_folder(name: &str, here: Option<&Path>, known: &[(&str, PathBuf)]) -> Result<PathBuf, String> {
    let clean = normalize(name);
    if let Some((_, path)) = known.iter().find(|(known, _)| *known == clean) {
        return Ok(path.clone());
    }
    let level = |folders: &[PathBuf]| -> Vec<PathBuf> { folders.iter().flat_map(|folder| children(folder, true).into_iter().map(|name| folder.join(name))).collect() };
    let roots: Vec<PathBuf> = known.iter().map(|(_, path)| path.clone()).collect();
    let title = |path: &PathBuf| path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_string();
    let mut place = here.map(|here| level(&[here.into()])).unwrap_or_default();
    for turn in 0..3 {
        let mut fits: Vec<PathBuf> = place.iter().filter(|path| normalize(&title(path)) == clean).cloned().collect();
        if fits.is_empty() {
            fits = place.iter().filter(|path| says(name, &title(path))).cloned().collect();
        }
        fits.sort();
        fits.dedup();
        match &fits[..] {
            [] => place = level(if turn == 0 { &roots } else { &place }),
            [one] => return Ok(one.clone()),
            many => return Err(format!("achei mais de uma pasta: {}. Diga o nome mais completo", many.iter().take(4).map(title).collect::<Vec<_>>().join(", "))),
        }
    }
    Err(format!("não achei a pasta \"{name}\""))
}

/// `Ok(empty)` when nothing has this name.
fn pick(here: &Path, what: &str) -> Result<Vec<String>, String> {
    let files = children(here, false);
    let clean = normalize(what);
    if let Some(name) = clean.strip_prefix("pasta ") {
        let folders = children(here, true);
        let same: Vec<String> = folders.iter().filter(|folder| normalize(folder) == name).cloned().collect();
        let fits = if same.is_empty() { folders.into_iter().filter(|folder| says(name, folder)).collect() } else { same };
        return if fits.len() > 1 { Err(format!("achei {} pastas com esse nome. Diga o nome mais completo", fits.len())) } else { Ok(fits) };
    }
    let words: Vec<&str> = clean.split(' ').filter(|word| !matches!(*word, "o" | "a" | "os" | "as" | "arquivo" | "arquivos" | "todos" | "todas" | "esse" | "esses")).collect();
    if words.is_empty() || matches!(words[..], ["tudo"] | ["soltos"]) {
        return if clean.contains("todos") || clean.contains("tudo") || clean.contains("soltos") { Ok(files) } else { Ok(Vec::new()) };
    }
    if let [word] = words[..] {
        if let Some((_, ends)) = KINDS.iter().find(|(names, _)| names.contains(&word)) {
            let of = |name: &String| Path::new(name).extension().and_then(|end| end.to_str()).is_some_and(|end| ends.contains(&end.to_lowercase().as_str()));
            return Ok(files.into_iter().filter(of).collect());
        }
    }
    let what = words.join(" ");
    let fits: Vec<String> = files.into_iter().filter(|name| says(&what, name)).collect();
    if fits.len() > 1 {
        let same: Vec<String> = fits.iter().filter(|name| normalize(Path::new(name).file_stem().and_then(|stem| stem.to_str()).unwrap_or(name)) == what).cloned().collect();
        if same.len() == 1 {
            return Ok(same);
        }
        return Err(format!("achei {} arquivos com esse nome: {}. Diga o nome mais completo", fits.len(), fits.iter().take(4).cloned().collect::<Vec<_>>().join(", ")));
    }
    Ok(fits)
}

/// From where, and to where.
pub type Moves = Vec<(PathBuf, PathBuf)>;

/// Moves and tells what moved, so that it can be undone. `None`: no file has this name.
pub fn carry(here: &Path, what: &str, target: &Path) -> Result<Option<(Moves, String)>, String> {
    if here == target {
        return Err("os arquivos já estão nessa pasta".into());
    }
    let names = pick(here, what)?;
    if names.iter().any(|name| target.starts_with(here.join(name))) {
        return Err("uma pasta não cabe dentro dela mesma".into());
    }
    if names.is_empty() {
        return Ok(None);
    }
    let (mut moved, mut left) = (Vec::new(), Vec::new());
    for name in names {
        let (from, to) = (here.join(&name), target.join(&name));
        if to.exists() {
            left.push(format!("{name} (já existe lá)"));
        } else if std::fs::rename(&from, &to).is_err() {
            left.push(format!("{name} (em uso, sem permissão ou em outro disco)"));
        } else {
            moved.push((from, to));
        }
    }
    let rest = if left.is_empty() { String::new() } else { format!(" Ficaram: {}.", left.join(", ")) };
    let to = target.file_name().and_then(|name| name.to_str()).unwrap_or("destino");
    let said = match &moved[..] {
        [] => return Err(format!("nada foi movido.{rest}")),
        [(from, _)] => format!("Movi {} para {to}.{rest}", from.file_name().and_then(|name| name.to_str()).unwrap_or("o arquivo")),
        many => format!("Movi {} arquivos para {to}.{rest}", many.len()),
    };
    Ok(Some((moved, format!("{said} Para voltar, diga \"desfaça\"."))))
}

/// Each loose file goes to the folder of its kind, that is made when there is none. The
/// ones of no known kind, and the ones still being downloaded, stay.
pub fn tidy(here: &Path) -> Result<(Moves, String), String> {
    const PLACES: [&str; 8] = ["PDF", "Imagens", "Vídeos", "Áudios", "Planilhas", "Documentos", "Instaladores", "Compactados"];
    let folders = children(here, true);
    let (mut moved, mut left, mut told) = (Moves::new(), 0, Vec::new());
    for ((_, ends), place) in KINDS.iter().zip(PLACES) {
        let of = |name: &String| Path::new(name).extension().and_then(|end| end.to_str()).is_some_and(|end| ends.contains(&end.to_lowercase().as_str()));
        let files: Vec<String> = children(here, false).into_iter().filter(of).collect();
        if files.is_empty() {
            continue;
        }
        let target = here.join(folders.iter().find(|name| normalize(name) == normalize(place)).map_or(place, String::as_str));
        std::fs::create_dir_all(&target).map_err(|_| "não consegui criar as pastas")?;
        let before = moved.len();
        for name in files {
            let (from, to) = (here.join(&name), target.join(&name));
            if to.exists() || std::fs::rename(&from, &to).is_err() {
                left += 1;
            } else {
                moved.push((from, to));
            }
        }
        if moved.len() > before {
            told.push(format!("{} em {place}", moved.len() - before));
        }
    }
    if moved.is_empty() {
        return Err(if left > 0 { "os arquivos estão em uso ou já existem nas pastas" } else { "não há arquivos soltos para organizar" }.into());
    }
    let rest = if left > 0 { format!(" Ficaram {left}, em uso ou repetidos.") } else { String::new() };
    Ok((moved, format!("Organizei: {}.{rest} Para voltar, diga \"desfaça\".", told.join(", "))))
}

/// Another name in the same folder. The kind of the file stays.
pub fn rename(from: &Path, name: &str) -> Result<(PathBuf, PathBuf), String> {
    let kind = from.extension().and_then(|kind| kind.to_str()).unwrap_or_default();
    let name = name.trim();
    let end = format!(".{}", kind.to_lowercase());
    let stem = if !kind.is_empty() && name.to_lowercase().ends_with(&end) { &name[..name.len() - end.len()] } else { name };
    if !plain(stem.trim()) {
        return Err("esse nome não serve para um arquivo".into());
    }
    let to = from.with_file_name(if kind.is_empty() { stem.trim().to_string() } else { format!("{}.{kind}", stem.trim()) });
    if to.exists() {
        return Err("já existe um arquivo com esse nome".into());
    }
    std::fs::rename(from, &to).map_err(|_| "o arquivo está em uso ou sem permissão")?;
    Ok((from.into(), to))
}

pub fn undo(moves: Moves) -> String {
    let total = moves.len();
    let back = moves.into_iter().rev().filter(|(from, to)| !from.exists() && std::fs::rename(to, from).is_ok()).count();
    if back == total { format!("Desfiz: {back} de volta no lugar.") } else { format!("Voltei {back} de {total}. Os outros mudaram de lugar ou estão em uso.") }
}

pub fn create(here: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim().trim_matches(['"', '.', ' ']);
    if !plain(name) {
        return Err("esse nome de pasta não serve".into());
    }
    let path = here.join(name);
    if path.exists() {
        return Err(format!("já existe {name}"));
    }
    std::fs::create_dir(&path).map_err(|_| "não consegui criar a pasta")?;
    Ok(path)
}

/// Folders that every person has, by the names people say.
#[cfg(windows)]
pub fn known() -> Vec<(&'static str, PathBuf)> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};
    let list = [
        ("downloads", FOLDERID_Downloads),
        ("download", FOLDERID_Downloads),
        ("transferencias", FOLDERID_Downloads),
        ("documentos", FOLDERID_Documents),
        ("meus documentos", FOLDERID_Documents),
        ("area de trabalho", FOLDERID_Desktop),
        ("desktop", FOLDERID_Desktop),
        ("imagens", FOLDERID_Pictures),
        ("fotos", FOLDERID_Pictures),
        ("musicas", FOLDERID_Music),
        ("videos", FOLDERID_Videos),
    ];
    list.into_iter()
        .filter_map(|(name, id)| {
            // SAFETY: Windows gives the text, that is copied and freed once.
            unsafe {
                let text = SHGetKnownFolderPath(&id, KNOWN_FOLDER_FLAG(0), None).ok()?;
                let path = text.to_string().ok();
                CoTaskMemFree(Some(text.0.cast_const().cast()));
                Some((name, PathBuf::from(path?)))
            }
        })
        .collect()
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
    fn finds_folders_and_carries_files_by_the_names_people_say() {
        let home = std::env::temp_dir().join(format!("ossk-casa-{}", std::process::id()));
        let (downloads, documents) = (home.join("Downloads"), home.join("Documents"));
        for folder in ["Downloads/INSTALADORES", "Documents/01 - ARQUIVO UNICO - O/08 - NF DE TRANSFERENCIAS", "Documents/Clientes"] {
            std::fs::create_dir_all(home.join(folder)).unwrap();
        }
        for name in ["App-0.5.1.exe", "App-0.5.3.exe", "Recibo 0001-2026.pdf", "nota 3093.pdf", "foto.png", "desktop.ini"] {
            std::fs::write(downloads.join(name), name).unwrap();
        }
        let known = [("downloads", downloads.clone()), ("documentos", documents.clone())];
        let find = |name: &str| find_folder(name, Some(&downloads), &known).map(|path| path.file_name().unwrap().to_str().unwrap().to_string());
        assert_eq!(find("Documentos").as_deref(), Ok("Documents"));
        assert_eq!(find("arquivo único").as_deref(), Ok("01 - ARQUIVO UNICO - O"));
        assert_eq!(find("nota fiscal de transferência").as_deref(), Ok("08 - NF DE TRANSFERENCIAS"));
        assert!(find("fotos da praia").is_err());

        let (moves, said) = carry(&downloads, "os instaladores", &downloads.join("INSTALADORES")).unwrap().unwrap();
        assert!(moves.len() == 2 && said.starts_with("Movi 2 arquivos para INSTALADORES"), "{said}");
        assert!(undo(moves).contains("2 de volta") && downloads.join("App-0.5.1.exe").exists());
        let (moves, said) = carry(&downloads, "o recibo", &documents).unwrap().unwrap();
        assert!(moves.len() == 1 && said.contains("Recibo 0001-2026.pdf") && documents.join("Recibo 0001-2026.pdf").exists());
        assert!(carry(&downloads, "app", &documents).unwrap_err().contains("mais completo"));
        assert_eq!(carry(&downloads, "contrato", &documents), Ok(None));
        assert_eq!(pick(&downloads, "todos os arquivos").unwrap().len(), 4, "not the hidden file of Windows");
        let moved = rename(&downloads.join("foto.png"), "Praia 2026.png").unwrap();
        assert!(downloads.join("Praia 2026.png").exists() && rename(&downloads.join("nota 3093.pdf"), "../fora").is_err());
        assert!(rename(&downloads.join("nota 3093.pdf"), "Nota.exe").unwrap().1.ends_with("Nota.exe.pdf"));
        assert!(undo(vec![moved]).contains("1 de volta") && downloads.join("foto.png").exists());
        assert!(create(&downloads, "Notas 2027").is_ok() && create(&downloads, "Notas 2027").is_err() && create(&downloads, "../x").is_err());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn tidies_by_kind_and_moves_folders() {
        let here = std::env::temp_dir().join(format!("ossk-arrumar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&here);
        std::fs::create_dir_all(here.join("INSTALADORES")).unwrap();
        std::fs::create_dir_all(here.join("22.12.2026")).unwrap();
        for name in ["a.pdf", "b.PDF", "foto.jpg", "programa.exe", "baixando.crdownload", "sem fim"] {
            std::fs::write(here.join(name), "x").unwrap();
        }
        let (moves, said) = tidy(&here).unwrap();
        assert_eq!(moves.len(), 4, "{said}");
        assert!(here.join("PDF/b.PDF").exists() && here.join("INSTALADORES/programa.exe").exists() && !here.join("Instaladores (2)").exists());
        assert!(here.join("baixando.crdownload").exists() && here.join("sem fim").exists());
        undo(moves);
        assert!(here.join("a.pdf").exists());
        let (moves, _) = carry(&here, "pasta 22 12 2026", &here.join("INSTALADORES")).unwrap().unwrap();
        assert!(here.join("INSTALADORES/22.12.2026").is_dir());
        undo(moves);
        assert!(carry(&here, "pasta instaladores", &here.join("INSTALADORES")).is_err());
        std::fs::remove_dir_all(&here).unwrap();
    }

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
