//! Joins and divides PDF files of the person. Always a new file: the first ones stay.
use lopdf::{Document, Object, ObjectId, dictionary};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn open(path: &Path) -> Result<Document, String> {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("o PDF").to_string();
    if path.metadata().map_or(0, |data| data.len()) > 200_000_000 {
        return Err(format!("{name} é grande demais"));
    }
    let document = Document::load(path).map_err(|_| format!("não consegui ler {name}"))?;
    if document.is_encrypted() { Err(format!("{name} tem senha")) } else { Ok(document) }
}

/// A name that no file has.
pub fn free(folder: &Path, stem: &str, kind: &str) -> Result<PathBuf, String> {
    (1..200).map(|n| folder.join(if n == 1 { format!("{stem}.{kind}") } else { format!("{stem} {n}.{kind}") })).find(|path| !path.exists()).ok_or("já há muitos arquivos com esse nome".into())
}

/// What a page gets from the ones above it has to go with it.
fn inherited(document: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut at = page;
    for _ in 0..30 {
        let dictionary = document.get_dictionary(at).ok()?;
        if let Ok(value) = dictionary.get(key) {
            return Some(value.clone());
        }
        at = dictionary.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

/// The pages of each file, in this order. No list means every page.
fn gather(parts: &[(&Path, Option<Vec<u32>>)]) -> Result<Document, String> {
    let mut all = Document::with_version("1.7");
    let (mut objects, mut kids): (BTreeMap<ObjectId, Object>, Vec<Object>) = (BTreeMap::new(), Vec::new());
    let mut next = 1;
    for (path, wanted) in parts {
        let mut document = open(path)?;
        document.renumber_objects_with(next);
        next = document.max_id + 1;
        let pages = document.get_pages();
        let list = match wanted {
            Some(list) => list.clone(),
            None => pages.keys().copied().collect(),
        };
        for number in list {
            let page = *pages.get(&number).ok_or(format!("esse PDF tem {} páginas, e não {number}", pages.len()))?;
            let mut content = document.get_dictionary(page).map_err(|_| "o PDF está com defeito")?.clone();
            for key in [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"] {
                if !content.has(key) {
                    if let Some(value) = inherited(&document, page, key) {
                        content.set(key, value);
                    }
                }
            }
            kids.push(Object::Reference(page));
            objects.insert(page, Object::Dictionary(content));
        }
        for (id, object) in document.objects {
            objects.entry(id).or_insert(object);
        }
    }
    let count = kids.len() as i64;
    all.objects = objects;
    all.max_id = next;
    let tree = all.new_object_id();
    for kid in &kids {
        if let Some(Object::Dictionary(page)) = kid.as_reference().ok().and_then(|id| all.objects.get_mut(&id)) {
            page.set("Parent", tree);
        }
    }
    all.objects.insert(tree, Object::Dictionary(dictionary! {"Type" => "Pages", "Kids" => kids, "Count" => count}));
    let catalog = all.add_object(dictionary! {"Type" => "Catalog", "Pages" => tree});
    all.trailer.set("Root", catalog);
    // The pages that stayed out do not go in the file.
    all.prune_objects();
    all.renumber_objects();
    all.compress();
    Ok(all)
}

/// "1-3, 7" as numbers.
fn numbers(text: &str) -> Result<Vec<u32>, String> {
    let mut list = Vec::new();
    for part in text.split([',', ';']).map(str::trim).filter(|part| !part.is_empty()) {
        let (from, to) = part.split_once('-').unwrap_or((part, part));
        let (from, to): (u32, u32) = (from.trim().parse().map_err(|_| "páginas como 1-3, 7")?, to.trim().parse().map_err(|_| "páginas como 1-3, 7")?);
        if from == 0 || to < from || to - from > 5_000 {
            return Err("páginas como 1-3, 7".into());
        }
        list.extend(from..=to);
    }
    if list.is_empty() { Err("diga quais páginas".into()) } else { Ok(list) }
}

/// "juntar", "dividir" or "paginas=1-3,7". Gives the new files.
pub fn work(files: &[PathBuf], order: &str) -> Result<Vec<PathBuf>, String> {
    let first = files.first().ok_or("diga qual PDF")?;
    let folder = first.parent().ok_or("não achei a pasta")?;
    let stem = first.file_stem().and_then(|stem| stem.to_str()).unwrap_or("documento");
    let save = |mut document: Document, name: &str| {
        let path = free(folder, name, "pdf")?;
        document.save(&path).map_err(|_| "não consegui gravar o PDF")?;
        Ok::<_, String>(path)
    };
    let order = order.trim().to_lowercase().replace('á', "a");
    match order.as_str() {
        "juntar" if files.len() < 2 => Err("para juntar preciso de dois ou mais PDFs".into()),
        "juntar" => Ok(vec![save(gather(&files.iter().map(|path| (path.as_path(), None)).collect::<Vec<_>>())?, &format!("{stem} e outros"))?]),
        "dividir" => {
            let count = open(first)?.get_pages().len() as u32;
            if count < 2 {
                return Err("esse PDF tem só uma página".into());
            }
            if count > 200 {
                return Err("são mais de 200 páginas; diga quais quer separar".into());
            }
            (1..=count).map(|page| save(gather(&[(first, Some(vec![page]))])?, &format!("{stem} página {page:02}"))).collect()
        }
        other => {
            let list = numbers(other.strip_prefix("paginas=").ok_or("use juntar, dividir ou paginas=1-3")?)?;
            Ok(vec![save(gather(&[(first, Some(list))])?, &format!("{stem} separado"))?])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::Stream;

    fn pdf(path: &Path, words: &[&str]) {
        let mut document = Document::with_version("1.5");
        let tree = document.new_object_id();
        let font = document.add_object(dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding"});
        let kids: Vec<Object> = words
            .iter()
            .map(|word| {
                let text = document.add_object(Stream::new(dictionary! {}, format!("BT /F1 24 Tf 50 700 Td ({word}) Tj ET").into_bytes()));
                document.add_object(dictionary! {"Type" => "Page", "Parent" => tree, "Contents" => text}).into()
            })
            .collect();
        let count = kids.len() as i64;
        let pages = dictionary! {"Type" => "Pages", "Kids" => kids, "Count" => count, "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()], "Resources" => dictionary! {"Font" => dictionary! {"F1" => font}}};
        document.objects.insert(tree, Object::Dictionary(pages));
        let catalog = document.add_object(dictionary! {"Type" => "Catalog", "Pages" => tree});
        document.trailer.set("Root", catalog);
        document.save(path).unwrap();
    }

    #[test]
    fn joins_divides_and_picks_without_changing_the_first() {
        let folder = std::env::temp_dir().join(format!("ossk-paginas-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (a, b) = (folder.join("a.pdf"), folder.join("b.pdf"));
        pdf(&a, &["Primeira folha", "Segunda folha", "Terceira folha"]);
        pdf(&b, &["Outro contrato"]);
        let before = std::fs::read(&a).unwrap();
        let read = |path: &Path| pdf_extract::extract_text(path).unwrap().split_whitespace().collect::<String>();
        let joined = work(&[a.clone(), b.clone()], "juntar").unwrap();
        assert_eq!(read(&joined[0]), "PrimeirafolhaSegundafolhaTerceirafolhaOutrocontrato");
        let picked = work(std::slice::from_ref(&a), "páginas=3,1").unwrap();
        assert_eq!(read(&picked[0]), "TerceirafolhaPrimeirafolha");
        let parts = work(std::slice::from_ref(&a), "dividir").unwrap();
        assert_eq!((parts.len(), read(&parts[1]).as_str()), (3, "Segundafolha"));
        assert_eq!(std::fs::read(&a).unwrap(), before);
        assert!(work(std::slice::from_ref(&b), "juntar").is_err() && work(std::slice::from_ref(&b), "dividir").is_err());
        assert!(work(std::slice::from_ref(&a), "paginas=9").unwrap_err().contains("3 páginas"));
        assert!(work(&[folder.join("nada.pdf")], "dividir").is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
