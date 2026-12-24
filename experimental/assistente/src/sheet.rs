//! Reads the rows of a CSV or of an Excel file of the person, finds what was asked, and
//! writes a new Excel file, tidy, beside the first. The file of the person never changes.
use crate::places::sound;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const KINDS: [&str; 4] = ["csv", "tsv", "xlsx", "xlsm"];
const LARGEST: u64 = 40_000_000;
const MOST_ROWS: usize = 200_000;

pub type Rows = Vec<Vec<String>>;

pub fn rows(path: &Path) -> Result<Rows, String> {
    if path.metadata().map_err(|_| "não consegui abrir o arquivo")?.len() > LARGEST {
        return Err("o arquivo é grande demais".into());
    }
    let data = std::fs::read(path).map_err(|_| "não consegui abrir o arquivo")?;
    let mut rows = if data.starts_with(b"PK") { excel(&data)? } else { separated(&text(data)) };
    rows.retain(|row| row.iter().any(|cell| !cell.trim().is_empty()));
    rows.truncate(MOST_ROWS);
    if rows.is_empty() { Err("a planilha está vazia".into()) } else { Ok(rows) }
}

/// Many files of the government are still in the old encoding of Windows.
fn text(data: Vec<u8>) -> String {
    match String::from_utf8(data) {
        Ok(text) => text.trim_start_matches('\u{feff}').into(),
        Err(error) => error.into_bytes().into_iter().map(char::from).collect(),
    }
}

fn separated(text: &str) -> Rows {
    let sample: Vec<&str> = text.lines().take(20).collect();
    let count = |mark: char| sample.iter().map(|line| line.matches(mark).count()).sum::<usize>();
    let mark = [';', '\t', ','].into_iter().max_by_key(|mark| (count(*mark), *mark == ';')).unwrap_or(';');
    let (mut rows, mut row, mut cell, mut quoted) = (Rows::new(), Vec::new(), String::new(), false);
    let mut letters = text.chars().peekable();
    while let Some(c) = letters.next() {
        match c {
            '"' if quoted && letters.peek() == Some(&'"') => {
                letters.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell).trim().to_string());
                rows.push(std::mem::take(&mut row));
            }
            c if c == mark && !quoted => row.push(std::mem::take(&mut cell).trim().to_string()),
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell.trim().to_string());
        rows.push(row);
    }
    rows
}

/// One file inside the package, by its name.
fn part(data: &[u8], wanted: &str) -> Option<String> {
    let word = |at: usize| Some(usize::from(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?)));
    let long = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
    let end = data.windows(4).rposition(|four| four == b"PK\x05\x06")?;
    let (count, mut at) = (word(end + 10)?, long(end + 16)?);
    for _ in 0..count {
        let (method, size, name, extra, note, start) = (word(at + 10)?, long(at + 20)?, word(at + 28)?, word(at + 30)?, word(at + 32)?, long(at + 42)?);
        if data.get(at + 46..at + 46 + name)? == wanted.as_bytes() {
            let from = start + 30 + word(start + 26)? + word(start + 28)?;
            let packed = data.get(from..from.checked_add(size)?)?;
            let mut out = Vec::new();
            // A small package may open into something without end.
            let most = LARGEST * 6;
            if method == 0 {
                out.extend_from_slice(packed);
            } else {
                flate2::read::DeflateDecoder::new(packed).take(most).read_to_end(&mut out).ok()?;
            }
            return Some(String::from_utf8_lossy(&out).into_owned());
        }
        at += 46 + name + extra + note;
    }
    None
}

fn plain(xml: &str) -> String {
    xml.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#10;", "\n").replace("&amp;", "&")
}

/// The words of every `<t>`.
fn words(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(at) = rest.find("<t") {
        rest = &rest[at + 2..];
        if !rest.starts_with(['>', ' ', '/']) {
            continue;
        }
        let Some(open) = rest.find('>') else { break };
        if rest[..open].ends_with('/') {
            continue;
        }
        let Some(close) = rest.find("</t>").filter(|close| *close > open) else { break };
        out.push_str(&plain(&rest[open + 1..close]));
        rest = &rest[close..];
    }
    out
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[at..].split('"').next()
}

fn column(place: &str) -> usize {
    place.bytes().take_while(u8::is_ascii_uppercase).fold(0_usize, |n, letter| (n * 26 + usize::from(letter - b'A') + 1).min(20_000))
}

fn excel(data: &[u8]) -> Result<Rows, String> {
    let shared: Vec<String> = part(data, "xl/sharedStrings.xml").map(|xml| xml.split("<si>").skip(1).map(words).collect()).unwrap_or_default();
    let sheet = part(data, "xl/worksheets/sheet1.xml").ok_or("não consegui ler essa planilha")?;
    let mut rows = Rows::new();
    for line in sheet.split("<row").skip(1).take(MOST_ROWS) {
        let mut row: Vec<String> = Vec::new();
        for cell in line.split("<c ").skip(1) {
            let Some(open) = cell.find('>') else { continue };
            let tag = format!(" {}", &cell[..open]);
            let at = attribute(&tag, "r").map_or(row.len(), |place| column(place).saturating_sub(1)).min(2_000);
            let value = || cell.split_once("<v>").and_then(|(_, rest)| rest.split_once("</v>")).map(|(value, _)| plain(value)).unwrap_or_default();
            let text = match attribute(&tag, "t") {
                _ if tag.ends_with('/') => String::new(),
                Some("s") => value().parse::<usize>().ok().and_then(|index| shared.get(index).cloned()).unwrap_or_default(),
                Some("inlineStr") => words(cell),
                _ => value(),
            };
            if row.len() <= at {
                row.resize(at + 1, String::new());
            }
            row[at] = text;
        }
        rows.push(row);
    }
    Ok(rows)
}

/// Titles come before the names of the columns in many files.
fn header(rows: &Rows) -> usize {
    let filled = |row: &Vec<String>| row.iter().filter(|cell| !cell.is_empty()).count();
    let most = rows.iter().take(200).map(filled).max().unwrap_or(0);
    rows.iter().take(20).position(|row| filled(row) * 10 >= most * 7).unwrap_or(0)
}

fn heard(text: &str) -> String {
    sound(&text.replace(['_', '-', '.', '/'], " "))
}

/// Every word that was said is in the row.
fn has(row: &[String], wanted: &str) -> bool {
    let row = format!(" {} ", heard(&row.join(" ")));
    let wanted = heard(wanted);
    !wanted.is_empty() && wanted.split(' ').filter(|word| !matches!(*word, "de" | "do" | "da" | "dos" | "das" | "e")).all(|word| row.contains(&format!(" {word}")))
}

/// "curral do mato e marlene" with "|" between what must be together in the row.
pub fn search(rows: &Rows, wanted: &str) -> String {
    let start = header(rows);
    let wanted: Vec<&str> = wanted.split('|').map(str::trim).filter(|word| !word.is_empty()).collect();
    let found: Vec<(usize, &Vec<String>)> = rows.iter().enumerate().skip(start + 1).filter(|(_, row)| wanted.iter().all(|word| has(row, word))).collect();
    let mut out = format!("{} de {} linhas têm: {}\n{}\n", found.len(), rows.len() - start - 1, wanted.join(" + "), rows[start].join(" | "));
    for (index, row) in found.iter().take(80) {
        out.push_str(&format!("linha {}: {}\n", index + 1, row.join(" | ")));
    }
    if found.len() > 80 {
        out.push_str("[há mais linhas; peça algo mais específico]\n");
    }
    if found.is_empty() && wanted.len() > 1 {
        for word in wanted {
            out.push_str(&format!("só \"{word}\": {} linhas\n", rows.iter().skip(start + 1).filter(|row| has(row, word)).count()));
        }
    }
    out
}

const COLORS: [(&str, &str, &str); 6] = [
    ("vermelho", "FFFFC7CE", "FF9C0006"),
    ("amarelo", "FFFFEB9C", "FF7F6000"),
    ("verde", "FFC6EFCE", "FF006100"),
    ("azul", "FFBDD7EE", "FF1F4E78"),
    ("laranja", "FFFCD5B4", "FF974706"),
    ("roxo", "FFE4DFEC", "FF403151"),
];

/// What the new sheet has.
#[derive(Debug, Default, PartialEq, Eq)]
struct Order {
    columns: Vec<String>,
    only: Vec<String>,
    marks: Vec<(String, usize)>,
    sort: Option<String>,
}

fn order(text: &str) -> Result<Order, String> {
    let mut order = Order::default();
    for line in text.replace("\\n", "\n").lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (name, value) = line.split_once('=').ok_or("use colunas=, filtrar=, destacar= ou ordenar=")?;
        let list = || value.split('|').map(str::trim).filter(|part| !part.is_empty()).map(String::from);
        match name.trim().to_lowercase().as_str() {
            "colunas" => order.columns = list().collect(),
            "filtrar" => order.only = list().collect(),
            "ordenar" => order.sort = list().next(),
            "destacar" => {
                for mark in list() {
                    let (what, color) = mark.rsplit_once(':').unwrap_or((&mark, "vermelho"));
                    let color = COLORS.iter().position(|(name, ..)| sound(color) == sound(name)).ok_or(format!("não tenho a cor {color}"))?;
                    order.marks.push((what.trim().into(), color));
                }
            }
            other => return Err(format!("não conheço \"{other}\"")),
        }
    }
    Ok(order)
}

fn find_column(names: &[String], wanted: &str) -> Result<usize, String> {
    let wanted_words = heard(wanted);
    names
        .iter()
        .position(|name| heard(name) == wanted_words)
        .or_else(|| names.iter().position(|name| has(std::slice::from_ref(name), wanted)))
        .ok_or(format!("não achei a coluna \"{wanted}\"; tenho: {}", names.iter().filter(|name| !name.is_empty()).cloned().collect::<Vec<_>>().join(", ")))
}

/// Only what is surely a number: a code keeps its zeros.
fn number(text: &str) -> Option<f64> {
    let digits = text.bytes().filter(u8::is_ascii_digit).count();
    let whole = text.trim_start_matches('-').split(['.', ',']).next()?;
    let plain = text.bytes().all(|b| b.is_ascii_digit() || b".,-".contains(&b)) && !text.contains("..") && !text.contains(",,") && text.rfind('-').unwrap_or(0) == 0;
    if !plain || digits == 0 || digits > 11 || (whole.len() > 1 && whole.starts_with('0')) {
        return None;
    }
    let number = match (text.contains(','), text.matches('.').count()) {
        (true, _) => text.replace('.', "").replace(',', "."),
        (false, 0 | 1) => text.into(),
        _ => text.replace('.', ""),
    };
    number.parse().ok()
}

fn escape(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn letters(mut index: usize) -> String {
    let mut out = String::new();
    index += 1;
    while index > 0 {
        out.insert(0, char::from(b'A' + ((index - 1) % 26) as u8));
        index = (index - 1) / 26;
    }
    out
}

/// Writes the new file and tells what it has.
pub fn organize(path: &Path, text: &str) -> Result<(PathBuf, String), String> {
    let (all, order) = (rows(path)?, order(text)?);
    let start = header(&all);
    let width = all.iter().map(Vec::len).max().unwrap_or(0);
    let mut names = all[start].clone();
    names.resize(width, String::new());
    let body = &all[start + 1..];
    // Without a choice, only the columns that have something.
    let columns: Vec<usize> = if order.columns.is_empty() {
        (0..width).filter(|index| body.iter().any(|row| row.get(*index).is_some_and(|cell| !cell.is_empty()))).collect()
    } else {
        order.columns.iter().map(|name| find_column(&names, name)).collect::<Result<_, _>>()?
    };
    let mut kept: Vec<&Vec<String>> = body.iter().filter(|row| order.only.iter().all(|word| has(row, word))).collect();
    if kept.is_empty() {
        return Err("nenhuma linha ficou com esse filtro".into());
    }
    if let Some(name) = &order.sort {
        let by = find_column(&names, name)?;
        let cell = |row: &Vec<String>| row.get(by).cloned().unwrap_or_default();
        kept.sort_by(|a, b| {
            let (a, b) = (cell(a), cell(b));
            match (number(&a), number(&b)) {
                (Some(a), Some(b)) => a.total_cmp(&b),
                _ => sound(&a).cmp(&sound(&b)),
            }
        });
    }
    let (mut sheet, mut marked) = (String::new(), 0);
    let mut widths: Vec<usize> = columns.iter().map(|index| names[*index].chars().count()).collect();
    let mut write = |line: usize, row: &[String], style: usize, plain: bool| {
        sheet.push_str(&format!("<row r=\"{line}\">"));
        for (at, index) in columns.iter().enumerate() {
            let cell = row.get(*index).map(String::as_str).unwrap_or_default();
            widths[at] = widths[at].max(cell.chars().count());
            let place = format!("{}{line}", letters(at));
            match number(cell).filter(|_| !plain) {
                Some(number) => sheet.push_str(&format!("<c r=\"{place}\" s=\"{style}\"><v>{number}</v></c>")),
                None => sheet.push_str(&format!("<c r=\"{place}\" s=\"{style}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", escape(cell))),
            }
        }
        sheet.push_str("</row>");
    };
    write(1, &names, 1, true);
    for (line, row) in kept.iter().enumerate() {
        let color = order.marks.iter().find(|(word, _)| has(row, word)).map(|(_, color)| *color);
        marked += usize::from(color.is_some());
        write(line + 2, row, color.map_or(0, |color| color + 2), false);
    }
    let cols: String = widths.iter().enumerate().map(|(at, width)| format!("<col min=\"{0}\" max=\"{0}\" width=\"{1}\" customWidth=\"1\"/>", at + 1, (width + 3).clamp(9, 60))).collect();
    let area = format!("A1:{}{}", letters(columns.len().saturating_sub(1)), kept.len() + 1);
    let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let sheet = format!(
        "{head}<worksheet xmlns=\"{main}\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews><cols>{cols}</cols><sheetData>{sheet}</sheetData><autoFilter ref=\"{area}\"/></worksheet>"
    );
    let fills: String = COLORS.iter().map(|(_, fill, _)| format!("<fill><patternFill patternType=\"solid\"><fgColor rgb=\"{fill}\"/></patternFill></fill>")).collect();
    let fonts: String = COLORS.iter().map(|(.., ink)| format!("<font><sz val=\"11\"/><color rgb=\"{ink}\"/><name val=\"Calibri\"/></font>")).collect();
    let styles: String = (0..COLORS.len()).map(|n| format!("<xf numFmtId=\"0\" fontId=\"{0}\" fillId=\"{1}\" borderId=\"0\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\"/>", n + 2, n + 3)).collect();
    let styles = format!(
        "{head}<styleSheet xmlns=\"{main}\"><fonts count=\"{0}\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><color rgb=\"FFFFFFFF\"/><name val=\"Calibri\"/></font>{fonts}</fonts><fills count=\"{1}\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill><fill><patternFill patternType=\"solid\"><fgColor rgb=\"FF1F3A5F\"/></patternFill></fill>{fills}</fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"{0}\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"2\" borderId=\"0\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\"/>{styles}</cellXfs></styleSheet>",
        COLORS.len() + 2,
        COLORS.len() + 3
    );
    let office = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let link = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let package = "http://schemas.openxmlformats.org/package/2006";
    let files = [
        (
            "[Content_Types].xml",
            format!(
                "{head}<Types xmlns=\"{package}/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"{office}.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"{office}.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"{office}.styles+xml\"/></Types>"
            ),
        ),
        ("_rels/.rels", format!("{head}<Relationships xmlns=\"{package}/relationships\"><Relationship Id=\"rId1\" Type=\"{link}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
        ("xl/workbook.xml", format!("{head}<workbook xmlns=\"{main}\" xmlns:r=\"{link}\"><sheets><sheet name=\"Organizada\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>")),
        (
            "xl/_rels/workbook.xml.rels",
            format!(
                "{head}<Relationships xmlns=\"{package}/relationships\"><Relationship Id=\"rId1\" Type=\"{link}/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"{link}/styles\" Target=\"styles.xml\"/></Relationships>"
            ),
        ),
        ("xl/styles.xml", styles),
        ("xl/worksheets/sheet1.xml", sheet),
    ];
    let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("planilha");
    let stem = stem.split(" organizada").next().unwrap_or(stem);
    let folder = path.parent().ok_or("não achei a pasta")?;
    let free = (1..100).map(|n| folder.join(if n == 1 { format!("{stem} organizada.xlsx") } else { format!("{stem} organizada {n}.xlsx") })).find(|path| !path.exists());
    let target = free.ok_or("já há muitas cópias dessa planilha")?;
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&target).map_err(|_| "não consegui gravar nessa pasta")?;
    file.write_all(&pack(&files)?).map_err(|_| "não consegui gravar o arquivo")?;
    let mut said = format!("{} linhas e {} colunas", kept.len(), columns.len());
    if !order.marks.is_empty() {
        said.push_str(&format!(", {marked} destacadas"));
    }
    Ok((target, said))
}

fn pack(files: &[(&str, String)]) -> Result<Vec<u8>, String> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, text) in files {
        let mut packer = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        let data = packer.write_all(text.as_bytes()).and_then(|()| packer.finish()).map_err(|_| "não consegui montar o arquivo")?;
        let mut crc = flate2::Crc::new();
        crc.update(text.as_bytes());
        let start = out.len() as u32;
        let mut common = Vec::new();
        // Version, flags, method, a fixed date, and the sizes.
        for word in [20_u16, 0x800, 8, 0, 0x5B98] {
            common.extend(word.to_le_bytes());
        }
        for long in [crc.sum(), data.len() as u32, text.len() as u32] {
            common.extend(long.to_le_bytes());
        }
        common.extend((name.len() as u16).to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend([0, 0]);
        out.extend(name.as_bytes());
        out.extend(&data);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&common);
        list.extend([0; 12]);
        list.extend(start.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let start = out.len() as u32;
    out.extend(&list);
    out.extend(b"PK\x05\x06\x00\x00\x00\x00");
    out.extend([(files.len() as u16).to_le_bytes(); 2].concat());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0, 0]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAND: &str = "Relatório de imóveis;;;;;\r\nCódigo do Imóvel;Denominação do Imóvel Rural;Município;Área Total;Titular;Vazia\r\n0012345678901;FAZENDA CURRAL DO MATO;MORTUGABA;12,5;MARLENE *** SOUZA;\r\n0012345678902;SITIO BOA VISTA;MORTUGABA;1.234,56;JOÃO *** & FILHOS;\r\n0012345678903;\"FAZENDA CURRAL DO MATO; GLEBA 2\";MORTUGABA;3;JOÃO *** LIMA;\r\n";

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ossk-planilha-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn finds_the_rows_that_have_everything_that_was_said() {
        let rows = separated(LAND);
        let found = search(&rows, "Curral do Mato|Marlene");
        assert!(found.starts_with("1 de 3 linhas") && found.contains("0012345678901") && !found.contains("BOA VISTA"), "{found}");
        assert!(search(&rows, "fazenda curral do mato").starts_with("2 de 3"));
        let none = search(&rows, "boa vista|marlene");
        assert!(none.contains("só \"boa vista\": 1") && none.contains("só \"marlene\": 1"), "{none}");
    }

    #[test]
    fn writes_a_tidy_copy_and_reads_it_back() {
        let folder = folder("copia");
        let file = folder.join("Imoveis.csv");
        std::fs::write(&file, LAND).unwrap();
        let (new, said) = organize(&file, "colunas=codigo|denominacao|titular|area total\\ndestacar=curral do mato:vermelho\nordenar=area").unwrap();
        assert_eq!((new.file_name().unwrap().to_str().unwrap(), said.as_str()), ("Imoveis organizada.xlsx", "3 linhas e 4 colunas, 2 destacadas"));
        let back = rows(&new).unwrap();
        assert_eq!(back[0], ["Código do Imóvel", "Denominação do Imóvel Rural", "Titular", "Área Total"]);
        assert_eq!(back[1], ["0012345678903", "FAZENDA CURRAL DO MATO; GLEBA 2", "JOÃO *** LIMA", "3"]);
        assert_eq!(back[3], ["0012345678902", "SITIO BOA VISTA", "JOÃO *** & FILHOS", "1234.56"]);
        // The first stays as it was, and a second copy does not take the place of the other.
        assert_eq!(std::fs::read_to_string(&file).unwrap(), LAND);
        let (second, said) = organize(&new, "filtrar=marlene").unwrap();
        assert_eq!((second.file_name().unwrap().to_str().unwrap(), said.as_str()), ("Imoveis organizada 2.xlsx", "1 linhas e 4 colunas"));
        // Without an order, the empty column goes away.
        let (third, _) = organize(&file, "").unwrap();
        assert_eq!(rows(&third).unwrap()[0].len(), 5);
        assert!(organize(&file, "colunas=preço").unwrap_err().contains("Município"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_code_is_not_a_number_and_a_broken_file_is_only_an_error() {
        assert_eq!([number("12,5"), number("1.234,56"), number("3.5"), number("-7")], [Some(12.5), Some(1234.56), Some(3.5), Some(-7.0)]);
        assert!(["0012", "2921807000123", "12/10", "A1", "", "1-2", "=1+1"].iter().all(|text| number(text).is_none()));
        assert_eq!((letters(0), letters(25), letters(26), column("AB12")), ("A".into(), "Z".into(), "AA".into(), 28));
        let folder = folder("ruim");
        for (name, data) in [("a.xlsx", &b"PK\x05\x06"[..]), ("b.xlsx", b"PK\x03\x04 nada"), ("c.csv", b"")] {
            std::fs::write(folder.join(name), data).unwrap();
            assert!(rows(&folder.join(name)).is_err(), "{name}");
        }
        std::fs::write(folder.join("velho.csv"), b"Munic\xedpio;\xc1rea\nItu;2\n").unwrap();
        assert_eq!(rows(&folder.join("velho.csv")).unwrap()[0], ["Município", "Área"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
