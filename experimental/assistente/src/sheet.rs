//! Reads the rows of a CSV or of an Excel file of the person, finds what was asked, and
//! writes a new Excel file, tidy, beside the first. The file of the person never changes.
use crate::pages;
use crate::places::sound;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const KINDS: [&str; 4] = ["csv", "tsv", "xlsx", "xlsm"];
const LARGEST: u64 = 40_000_000;
const MOST_ROWS: usize = 200_000;

pub type Rows = Vec<Vec<String>>;

/// The names of the sheets of a file.
pub fn names(path: &Path) -> Vec<String> {
    std::fs::read(path).ok().filter(|data| data.starts_with(b"PK")).map(|data| sheets(&data).into_iter().map(|(name, _)| name).collect()).unwrap_or_default()
}

/// Without a name, the first sheet.
pub fn rows(path: &Path, sheet: Option<&str>) -> Result<Rows, String> {
    if path.metadata().map_err(|_| "não consegui abrir o arquivo")?.len() > LARGEST {
        return Err("o arquivo é grande demais".into());
    }
    let data = std::fs::read(path).map_err(|_| "não consegui abrir o arquivo")?;
    let mut rows = if data.starts_with(b"PK") { excel(&data, sheet)? } else { separated(&text(data)) };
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

/// The name of each sheet, and the file where it is.
fn sheets(data: &[u8]) -> Vec<(String, String)> {
    let (Some(book), Some(links)) = (part(data, "xl/workbook.xml"), part(data, "xl/_rels/workbook.xml.rels")) else { return Vec::new() };
    let tag = |piece: &str| format!(" {}", piece.split('>').next().unwrap_or_default());
    let links: Vec<String> = links.split("<Relationship ").skip(1).map(tag).collect();
    book.split("<sheet ")
        .skip(1)
        .map(tag)
        .filter_map(|sheet| {
            let id = attribute(&sheet, "r:id")?;
            let target = attribute(links.iter().find(|link| attribute(link, "Id") == Some(id))?, "Target")?;
            let place = target.strip_prefix('/').map_or(format!("xl/{target}"), Into::into);
            Some((plain(attribute(&sheet, "name")?), place))
        })
        .collect()
}

fn excel(data: &[u8], wanted: Option<&str>) -> Result<Rows, String> {
    let shared: Vec<String> = part(data, "xl/sharedStrings.xml").map(|xml| xml.split("<si>").skip(1).map(words).collect()).unwrap_or_default();
    let all = sheets(data);
    let place = match wanted {
        Some(name) => {
            let found = all.iter().find(|(other, _)| heard(other) == heard(name)).or_else(|| all.iter().find(|(other, _)| has(std::slice::from_ref(other), name)));
            found.map(|(_, place)| place.clone()).ok_or(format!("não achei a aba \"{name}\"; tenho: {}", all.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(", ")))?
        }
        None => all.first().map_or("xl/worksheets/sheet1.xml".into(), |(_, place)| place.clone()),
    };
    let sheet = part(data, &place).ok_or("não consegui ler essa planilha")?;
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
    sheet: Option<String>,
    /// One line for each different value of this column.
    group: Option<String>,
    /// What is added in each group. Without it, only how many.
    sum: Option<String>,
    chart: bool,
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
            "aba" => order.sheet = list().next(),
            "agrupar" => order.group = list().next(),
            "somar" => order.sum = list().next(),
            "grafico" | "gráfico" => order.chart = !value.trim().eq_ignore_ascii_case("nao") && !value.trim().eq_ignore_ascii_case("não"),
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
    let order = order(text)?;
    let all = rows(path, order.sheet.as_deref())?;
    let start = header(&all);
    let width = all.iter().map(Vec::len).max().unwrap_or(0);
    let mut names = all[start].clone();
    names.resize(width, String::new());
    let body = &all[start + 1..];
    let mut kept: Vec<&Vec<String>> = body.iter().filter(|row| order.only.iter().all(|word| has(row, word))).collect();
    if kept.is_empty() {
        return Err("nenhuma linha ficou com esse filtro".into());
    }
    let folder = path.parent().ok_or("não achei a pasta")?;
    let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("planilha");
    if let Some(name) = &order.group {
        let table = grouped(&names, &kept, name, order.sum.as_deref())?;
        let count = table.len() - 1;
        let target = pages::free(folder, &format!("{stem} resumo"), "xlsx")?;
        store(&target, &write(&table, &[], order.chart))?;
        return Ok((target, format!("{count} grupos{}", if order.chart { ", com gráfico" } else { "" })));
    }
    if let Some(name) = &order.sum {
        let by = find_column(&names, name)?;
        let total: f64 = kept.iter().filter_map(|row| number(row.get(by)?)).sum();
        return Ok((PathBuf::new(), format!("a soma de {} em {} linhas é {}", names[by], kept.len(), written(total))));
    }
    // Without a choice, only the columns that have something.
    let columns: Vec<usize> = if order.columns.is_empty() {
        (0..width).filter(|index| body.iter().any(|row| row.get(*index).is_some_and(|cell| !cell.is_empty()))).collect()
    } else {
        order.columns.iter().map(|name| find_column(&names, name)).collect::<Result<_, _>>()?
    };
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
    let cells = |row: &Vec<String>| columns.iter().map(|index| row.get(*index).cloned().unwrap_or_default()).collect::<Vec<_>>();
    let table: Rows = std::iter::once(cells(&names)).chain(kept.iter().map(|row| cells(row))).collect();
    // The mark looks at the whole row, also at the columns that stayed out.
    let marks: Vec<Option<usize>> = kept.iter().map(|row| order.marks.iter().find(|(word, _)| has(row, word)).map(|(_, color)| *color)).collect();
    let stem = stem.split(" organizada").next().unwrap_or(stem);
    let target = pages::free(folder, &format!("{stem} organizada"), "xlsx")?;
    store(&target, &write(&table, &marks, order.chart))?;
    let mut said = format!("{} e {}", many(kept.len(), "linha"), many(columns.len(), "coluna"));
    if !order.marks.is_empty() {
        said.push_str(&format!(", {} destacadas", marks.iter().flatten().count()));
    }
    Ok((target, said))
}

/// A new file with what was read somewhere else: lines, and columns divided by tabs.
pub fn create(folder: &Path, name: &str, text: &str, chart: bool) -> Result<(PathBuf, String), String> {
    let table: Rows =
        text.replace("\\t", "\t").replace("\\n", "\n").lines().filter(|line| !line.trim().is_empty()).map(|line| line.split('\t').map(|cell| cell.trim().to_string()).collect()).collect();
    if table.len() < 2 {
        return Err("a tabela precisa de cabeçalho e de pelo menos uma linha".into());
    }
    let stem: String = name.trim().trim_end_matches(".xlsx").chars().filter(|c| c.is_alphanumeric() || " -_().".contains(*c)).take(80).collect();
    let target = pages::free(folder, if stem.trim().is_empty() { "Planilha nova" } else { stem.trim() }, "xlsx")?;
    store(&target, &write(&table, &[], chart))?;
    Ok((target, format!("{} e {}", many(table.len() - 1, "linha"), many(table[0].len(), "coluna"))))
}

fn many(count: usize, name: &str) -> String {
    format!("{count} {name}{}", if count == 1 { "" } else { "s" })
}

fn written(number: f64) -> String {
    let text = format!("{number:.2}");
    let (whole, cents) = text.split_once('.').unwrap_or((&text, "00"));
    let (sign, whole) = whole.strip_prefix('-').map_or(("", whole), |rest| ("-", rest));
    let mut out = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            out.push('.');
        }
        out.push(digit);
    }
    if cents == "00" { format!("{sign}{out}") } else { format!("{sign}{out},{cents}") }
}

/// The largest group first.
fn grouped(names: &[String], rows: &[&Vec<String>], by: &str, sum: Option<&str>) -> Result<Rows, String> {
    let by = find_column(names, by)?;
    let sum = sum.map(|name| find_column(names, name)).transpose()?;
    let mut groups: Vec<(String, String, usize, f64)> = Vec::new();
    let mut known = std::collections::HashMap::new();
    for row in rows {
        let name = row.get(by).cloned().unwrap_or_default();
        let value = sum.and_then(|sum| number(row.get(sum)?)).unwrap_or(0.0);
        let at = *known.entry(sound(&name)).or_insert_with(|| {
            groups.push((sound(&name), if name.is_empty() { "(vazio)".into() } else { name.clone() }, 0, 0.0));
            groups.len() - 1
        });
        groups[at].2 += 1;
        groups[at].3 += value;
    }
    groups.sort_by(|a, b| if sum.is_some() { b.3.total_cmp(&a.3) } else { b.2.cmp(&a.2) });
    let round = |number: f64| format!("{}", (number * 100.0).round() / 100.0);
    let mut table = vec![vec![names[by].clone(), "Quantidade".to_string()]];
    if let Some(sum) = sum {
        // The number that the chart shows comes right after the name.
        table[0] = vec![names[by].clone(), format!("Soma de {}", names[sum]), "Quantidade".into()];
    }
    table.extend(groups.into_iter().map(|(_, name, count, total)| if sum.is_some() { vec![name, round(total), count.to_string()] } else { vec![name, count.to_string()] }));
    Ok(table)
}

fn store(target: &Path, files: &[(String, String)]) -> Result<(), String> {
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(target).map_err(|_| "não consegui gravar nessa pasta")?;
    file.write_all(&pack(files)?).map_err(|_| "não consegui gravar o arquivo".into())
}

/// The first line has the names. The colors are by line, without the first.
fn write(table: &Rows, marks: &[Option<usize>], chart: bool) -> Vec<(String, String)> {
    let width = table.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let mut sheet = String::new();
    let mut widths = vec![0; width];
    for (line, row) in table.iter().enumerate() {
        let style = if line == 0 { 1 } else { marks.get(line - 1).copied().flatten().map_or(0, |color| color + 2) };
        sheet.push_str(&format!("<row r=\"{}\">", line + 1));
        for (at, widest) in widths.iter_mut().enumerate() {
            let cell = row.get(at).map(String::as_str).unwrap_or_default();
            *widest = (*widest).max(cell.chars().count());
            let place = format!("{}{}", letters(at), line + 1);
            match number(cell).filter(|_| line > 0) {
                Some(number) => sheet.push_str(&format!("<c r=\"{place}\" s=\"{style}\"><v>{number}</v></c>")),
                None => sheet.push_str(&format!("<c r=\"{place}\" s=\"{style}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", escape(cell))),
            }
        }
        sheet.push_str("</row>");
    }
    // A chart needs a column of numbers.
    let numbers = (1..width).find(|at| table.iter().skip(1).all(|row| row.get(*at).is_some_and(|cell| number(cell).is_some())));
    let chart = numbers.filter(|_| chart && table.len() > 2);
    let cols: String = widths.iter().enumerate().map(|(at, width)| format!("<col min=\"{0}\" max=\"{0}\" width=\"{1}\" customWidth=\"1\"/>", at + 1, (width + 3).clamp(9, 60))).collect();
    let area = format!("A1:{}{}", letters(width - 1), table.len());
    let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let link = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let drawing = if chart.is_some() { "<drawing r:id=\"rId1\"/>" } else { "" };
    let sheet = format!(
        "{head}<worksheet xmlns=\"{main}\" xmlns:r=\"{link}\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews><cols>{cols}</cols><sheetData>{sheet}</sheetData><autoFilter ref=\"{area}\"/>{drawing}</worksheet>"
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
    let package = "http://schemas.openxmlformats.org/package/2006";
    let more = if chart.is_some() {
        "<Override PartName=\"/xl/drawings/drawing1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawing+xml\"/><Override PartName=\"/xl/charts/chart1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\"/>"
    } else {
        ""
    };
    let mut files = vec![
        (
            "[Content_Types].xml",
            format!(
                "{head}<Types xmlns=\"{package}/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"{office}.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"{office}.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"{office}.styles+xml\"/>{more}</Types>"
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
    if let Some(at) = chart {
        let relation =
            |kind: &str, target: &str| format!("{head}<Relationships xmlns=\"{package}/relationships\"><Relationship Id=\"rId1\" Type=\"{link}/{kind}\" Target=\"{target}\"/></Relationships>");
        files.push(("xl/worksheets/_rels/sheet1.xml.rels", relation("drawing", "../drawings/drawing1.xml")));
        files.push(("xl/drawings/_rels/drawing1.xml.rels", relation("chart", "../charts/chart1.xml")));
        files.push(("xl/drawings/drawing1.xml", drawn(head, link, width)));
        files.push(("xl/charts/chart1.xml", bars(head, table, at)));
    }
    files.into_iter().map(|(name, text)| (name.to_string(), text)).collect()
}

/// Where the chart is: at the right of the table.
fn drawn(head: &str, link: &str, width: usize) -> String {
    let draw = "http://schemas.openxmlformats.org/drawingml/2006";
    let corner = |name: &str, column: usize, row: usize| format!("<xdr:{name}><xdr:col>{column}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>{row}</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:{name}>");
    format!(
        "{head}<xdr:wsDr xmlns:xdr=\"{draw}/spreadsheetDrawing\" xmlns:a=\"{draw}/main\"><xdr:twoCellAnchor>{}{}<xdr:graphicFrame macro=\"\"><xdr:nvGraphicFramePr><xdr:cNvPr id=\"2\" name=\"Gráfico\"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/></xdr:xfrm><a:graphic><a:graphicData uri=\"{draw}/chart\"><c:chart xmlns:c=\"{draw}/chart\" xmlns:r=\"{link}\" r:id=\"rId1\"/></a:graphicData></a:graphic></xdr:graphicFrame><xdr:clientData/></xdr:twoCellAnchor></xdr:wsDr>",
        corner("from", width + 1, 1),
        corner("to", width + 11, 24)
    )
}

/// Bars of the first lines: more than twenty nobody reads.
fn bars(head: &str, table: &Rows, at: usize) -> String {
    let rows: Vec<&Vec<String>> = table.iter().skip(1).take(20).collect();
    let last = rows.len() + 1;
    let point = |index: usize, text: &str| format!("<c:pt idx=\"{index}\"><c:v>{text}</c:v></c:pt>");
    let names: String = rows.iter().enumerate().map(|(index, row)| point(index, &escape(row.first().map(String::as_str).unwrap_or_default()))).collect();
    let values: String = rows.iter().enumerate().filter_map(|(index, row)| Some(point(index, &number(row.get(at)?)?.to_string()))).collect();
    let (count, column) = (rows.len(), letters(at));
    let title = escape(table[0].get(at).map(String::as_str).unwrap_or_default());
    let draw = "http://schemas.openxmlformats.org/drawingml/2006";
    format!(
        "{head}<c:chartSpace xmlns:c=\"{draw}/chart\" xmlns:a=\"{draw}/main\"><c:chart><c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:rPr lang=\"pt-BR\" sz=\"1300\"/><a:t>{title}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val=\"0\"/></c:title><c:autoTitleDeleted val=\"0\"/><c:plotArea><c:layout/><c:barChart><c:barDir val=\"bar\"/><c:grouping val=\"clustered\"/><c:varyColors val=\"0\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/><c:spPr><a:solidFill><a:srgbClr val=\"2F6DB5\"/></a:solidFill></c:spPr><c:invertIfNegative val=\"0\"/><c:cat><c:strRef><c:f>Organizada!$A$2:$A${last}</c:f><c:strCache><c:ptCount val=\"{count}\"/>{names}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>Organizada!${column}$2:${column}${last}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val=\"{count}\"/>{values}</c:numCache></c:numRef></c:val></c:ser><c:gapWidth val=\"45\"/><c:axId val=\"1\"/><c:axId val=\"2\"/></c:barChart><c:catAx><c:axId val=\"1\"/><c:scaling><c:orientation val=\"maxMin\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"l\"/><c:numFmt formatCode=\"General\" sourceLinked=\"0\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"low\"/><c:crossAx val=\"2\"/><c:crosses val=\"autoZero\"/></c:catAx><c:valAx><c:axId val=\"2\"/><c:scaling><c:orientation val=\"minMax\"/><c:min val=\"0\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"b\"/><c:numFmt formatCode=\"General\" sourceLinked=\"0\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/><c:crossAx val=\"1\"/><c:crosses val=\"max\"/></c:valAx></c:plotArea><c:plotVisOnly val=\"1\"/></c:chart></c:chartSpace>"
    )
}

fn pack(files: &[(String, String)]) -> Result<Vec<u8>, String> {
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
        let back = rows(&new, None).unwrap();
        assert_eq!(back[0], ["Código do Imóvel", "Denominação do Imóvel Rural", "Titular", "Área Total"]);
        assert_eq!(back[1], ["0012345678903", "FAZENDA CURRAL DO MATO; GLEBA 2", "JOÃO *** LIMA", "3"]);
        assert_eq!(back[3], ["0012345678902", "SITIO BOA VISTA", "JOÃO *** & FILHOS", "1234.56"]);
        // The first stays as it was, and a second copy does not take the place of the other.
        assert_eq!(std::fs::read_to_string(&file).unwrap(), LAND);
        let (second, said) = organize(&new, "filtrar=marlene").unwrap();
        assert_eq!((second.file_name().unwrap().to_str().unwrap(), said.as_str()), ("Imoveis organizada 2.xlsx", "1 linha e 4 colunas"));
        // Without an order, the empty column goes away.
        let (third, _) = organize(&file, "").unwrap();
        assert_eq!(rows(&third, None).unwrap()[0].len(), 5);
        assert!(organize(&file, "colunas=preço").unwrap_err().contains("Município"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn groups_adds_and_draws() {
        let folder = folder("grupos");
        let file = folder.join("Terras.csv");
        std::fs::write(&file, LAND).unwrap();
        let (new, said) = organize(&file, "agrupar=titular\nsomar=area\ngrafico=sim\nfiltrar=mortugaba").unwrap();
        assert_eq!((new.file_name().unwrap().to_str().unwrap(), said.as_str()), ("Terras resumo.xlsx", "3 grupos, com gráfico"));
        let table = rows(&new, None).unwrap();
        assert_eq!((table[0].join("|").as_str(), table[1].join("|").as_str()), ("Titular|Soma de Área Total|Quantidade", "JOÃO *** & FILHOS|1234.56|1"));
        assert!(part(&std::fs::read(&new).unwrap(), "xl/charts/chart1.xml").unwrap().contains("1234.56"));
        let (none, said) = organize(&file, "somar=area").unwrap();
        assert_eq!((none.as_os_str().len(), said.as_str()), (0, "a soma de Área Total em 3 linhas é 1.250,06"));
        let (made, said) = create(&folder, "Preços: sabão/2026", "Loja\\tPreço\\nA\\t12,90\\nB\\t=1+1", true).unwrap();
        assert_eq!((made.file_name().unwrap().to_str().unwrap(), said.as_str(), names(&made)), ("Preços sabão2026.xlsx", "2 linhas e 2 colunas", vec!["Organizada".to_string()]));
        assert_eq!(rows(&made, Some("organizada")).unwrap()[2], ["B", "=1+1"]);
        assert!(rows(&made, Some("outra")).unwrap_err().contains("Organizada"));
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
            assert!(rows(&folder.join(name), None).is_err(), "{name}");
        }
        std::fs::write(folder.join("velho.csv"), b"Munic\xedpio;\xc1rea\nItu;2\n").unwrap();
        assert_eq!(rows(&folder.join("velho.csv"), None).unwrap()[0], ["Município", "Área"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
