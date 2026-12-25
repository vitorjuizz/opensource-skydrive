//! The text of a file of the person, for the question about it. Nothing is changed.
use ossk_policy::dictionary::normalize;
use std::path::{Path, PathBuf};
use std::time::Duration;

const KINDS: [&str; 6] = ["pdf", "txt", "csv", "md", "json", "log"];
const LARGEST: u64 = 60_000_000;

/// What a person opens to read or write. Nothing here runs.
const DOCUMENTS: [&str; 30] = [
    "pdf", "txt", "csv", "tsv", "md", "json", "log", "xlsx", "xls", "ods", "docx", "doc", "odt", "rtf", "pptx", "ppt", "png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "mp3", "wav", "m4a", "mp4",
    "mov", "mkv", "zip",
];

fn kind(path: &Path) -> String {
    path.extension().and_then(|kind| kind.to_str()).unwrap_or_default().to_lowercase()
}

pub fn is_document(path: &Path) -> bool {
    DOCUMENTS.contains(&kind(path).as_str())
}

/// The newest file that has the words of the name.
pub fn find(name: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    find_among(name, folders, &KINDS)
}

pub fn find_any(name: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    find_among(name, folders, &DOCUMENTS)
}

/// The last document that arrived in the folder.
pub fn newest(folder: &Path) -> Option<PathBuf> {
    newest_among(folder, &DOCUMENTS)
}

pub fn newest_among(folder: &Path, kinds: &[&str]) -> Option<PathBuf> {
    let time = |path: &PathBuf| path.metadata().and_then(|data| data.modified().map(|changed| data.created().map_or(changed, |made| made.max(changed)))).ok();
    std::fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path()).filter(|path| path.is_file() && kinds.contains(&kind(path).as_str())).max_by_key(time)
}

pub fn find_among(name: &str, folders: &[PathBuf], kinds: &[&str]) -> Option<PathBuf> {
    // "Imóveis 2921807" has no kind; "nota 1.2" is not one either.
    let path = Path::new(name);
    let known = DOCUMENTS.contains(&kind(path).as_str());
    let wanted = normalize(if known { path.file_stem()?.to_str()? } else { name });
    let mut best: Option<(bool, std::time::SystemTime, PathBuf)> = None;
    let mut left = 20_000;
    for folder in folders {
        walk(folder, 3, &mut left, &mut |path| {
            let stem = normalize(path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default());
            if wanted.is_empty() || !kinds.contains(&kind(path).as_str()) || !format!(" {stem} ").contains(&format!(" {wanted} ")) {
                return;
            }
            let time = path.metadata().and_then(|data| data.modified()).unwrap_or(std::time::UNIX_EPOCH);
            if best.as_ref().is_none_or(|(same, old, _)| (stem == wanted, time) > (*same, *old)) {
                best = Some((stem == wanted, time, path.into()));
            }
        });
    }
    best.map(|(_, _, path)| path)
}

fn walk(folder: &Path, depth: u32, left: &mut u32, see: &mut impl FnMut(&Path)) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if *left == 0 {
            return;
        }
        *left -= 1;
        match entry.file_type() {
            Ok(kind) if kind.is_file() => see(&entry.path()),
            Ok(kind) if kind.is_dir() && depth > 0 => walk(&entry.path(), depth - 1, left, see),
            _ => {}
        }
    }
}

pub fn read(path: &Path) -> Result<String, String> {
    if path.metadata().map_err(|_| "não consegui abrir o arquivo")?.len() > LARGEST {
        return Err("o arquivo é grande demais".into());
    }
    let data = std::fs::read(path).map_err(|_| "não consegui abrir o arquivo")?;
    if !data.starts_with(b"%PDF") {
        return Ok(String::from_utf8_lossy(&data).into_owned());
    }
    // A damaged file may break the reader, or keep it busy: it runs apart.
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let text = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&data).ok()).ok().flatten();
        let _ = send.send(text);
    });
    let text = receive.recv_timeout(Duration::from_secs(20)).ok().flatten().ok_or("não consegui ler esse PDF; pode ter senha")?;
    if text.split_whitespace().count() < 5 { Err("esse PDF é uma imagem, sem texto; use olhar para ver a página".into()) } else { Ok(text) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pdf(words: &str) -> Vec<u8> {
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
        out.into_bytes()
    }

    #[test]
    fn finds_and_reads_a_pdf_by_the_name_that_is_said() {
        let folder = std::env::temp_dir().join(format!("ossk-papeis-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("Clientes")).unwrap();
        std::fs::write(folder.join("Clientes/Contrato Guincho.pdf"), pdf("Contrato de guincho valor mensal de 350 reais")).unwrap();
        std::fs::write(folder.join("vazio.pdf"), pdf("")).unwrap();
        std::fs::write(folder.join("ruim.pdf"), "%PDF-1.4 nada").unwrap();
        let found = find("contrato guincho.pdf", std::slice::from_ref(&folder)).unwrap();
        let text = read(&found).unwrap();
        assert!(text.contains("350 reais"), "{text}");
        assert_eq!(find("guincho", std::slice::from_ref(&folder)), Some(found));
        assert!(find("outro", std::slice::from_ref(&folder)).is_none());
        // The last document, never a program.
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(folder.join("Imoveis_2921807.csv"), "a;b").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(folder.join("jogo.exe"), "MZ").unwrap();
        assert!(newest(&folder).unwrap().ends_with("Imoveis_2921807.csv"));
        assert!(find_any("imoveis 2921807", std::slice::from_ref(&folder)).is_some() && find_any("jogo", std::slice::from_ref(&folder)).is_none());
        assert!(read(&folder.join("vazio.pdf")).unwrap_err().contains("imagem"));
        assert!(read(&folder.join("ruim.pdf")).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
