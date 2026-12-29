//! A look into files without the program they belong to: sheets, documents and archives. Whatever is not as it
//! should be gives nothing, never a crash: these files come from anywhere.
use std::collections::HashMap;

/// No single part of an archive is unpacked further than this.
const MOST: usize = 24 << 20;
const ROWS: usize = 300;
const COLS: usize = 26;

fn le(b: &[u8], at: usize, n: usize) -> Option<usize> {
    b.get(at..at.checked_add(n)?).map(|s| s.iter().rev().fold(0usize, |v, x| v << 8 | *x as usize))
}
pub struct Zip<'a> {
    all: &'a [u8],
    /// Name, how it is packed, packed size, size, where it begins.
    pub parts: Vec<(String, usize, usize, usize, usize)>,
}
impl<'a> Zip<'a> {
    pub fn open(all: &'a [u8]) -> Option<Zip<'a>> {
        // The list is at the end, before a remark of at most 64 KB.
        let from = all.len().checked_sub(22)?;
        let end = (from.saturating_sub(65_536)..=from).rev().find(|i| all[*i..].starts_with(b"PK\x05\x06"))?;
        let (n, mut at) = (le(all, end + 10, 2)?, le(all, end + 16, 4)?);
        let mut parts = vec![];
        for _ in 0..n.min(20_000) {
            if !all.get(at..)?.starts_with(b"PK\x01\x02") {
                break;
            }
            let (name, extra, remark) = (le(all, at + 28, 2)?, le(all, at + 30, 2)?, le(all, at + 32, 2)?);
            let s = String::from_utf8_lossy(all.get(at + 46..at + 46 + name)?).into_owned();
            parts.push((s, le(all, at + 10, 2)?, le(all, at + 20, 4)?, le(all, at + 24, 4)?, le(all, at + 42, 4)?));
            at += 46 + name + extra + remark;
        }
        Some(Zip { all, parts })
    }
    pub fn part(&self, name: &str) -> Option<Vec<u8>> {
        let p = self.parts.iter().find(|p| p.0.eq_ignore_ascii_case(name))?;
        let from = p.4 + 30 + le(self.all, p.4 + 26, 2)? + le(self.all, p.4 + 28, 2)?;
        let b = self.all.get(from..from.checked_add(p.2)?)?;
        match p.1 {
            0 => Some(b[..b.len().min(MOST)].to_vec()),
            8 => match miniz_oxide::inflate::decompress_to_vec_with_limit(b, MOST) {
                Ok(v) => Some(v),
                // The beginning of something huge is enough to look at.
                Err(e) if e.output.len() >= MOST / 2 => Some(e.output),
                Err(_) => None,
            },
            _ => None,
        }
    }
    fn text(&self, name: &str) -> Option<String> {
        self.part(name).map(|b| String::from_utf8_lossy(&b).into_owned())
    }
}

enum Xml<'a> {
    /// Name without its prefix, the attributes as they are written, and whether it is closed at once.
    Open(&'a str, &'a str, bool),
    Close(&'a str),
    Text(&'a str),
}
fn xml(s: &str) -> impl Iterator<Item = Xml<'_>> {
    let mut rest = s;
    std::iter::from_fn(move || loop {
        if rest.is_empty() {
            return None;
        }
        let Some(i) = rest.find('<') else {
            return Some(Xml::Text(std::mem::take(&mut rest)));
        };
        if i > 0 {
            let t = &rest[..i];
            rest = &rest[i..];
            return Some(Xml::Text(t));
        }
        let Some(j) = rest.find('>') else {
            rest = "";
            return None;
        };
        let t = &rest[1..j];
        rest = &rest[j + 1..];
        let short = |n: &'_ str| n.rfind(':').map_or(0, |i| i + 1);
        if t.starts_with(['?', '!']) {
            continue;
        }
        if let Some(n) = t.strip_prefix('/') {
            return Some(Xml::Close(n[short(n)..].trim()));
        }
        let closed = t.ends_with('/');
        let t = t.trim_end_matches('/');
        let (n, a) = t.split_once(|c: char| c.is_whitespace()).unwrap_or((t, ""));
        return Some(Xml::Open(&n[short(n)..], a, closed));
    })
}
fn attr<'a>(a: &'a str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(i) = a[from..].find(name).map(|i| i + from) {
        let before = i == 0 || a.as_bytes()[i - 1].is_ascii_whitespace();
        if let Some(v) = a[i + name.len()..].strip_prefix("=\"").filter(|_| before) {
            return v.find('"').map(|e| &v[..e]);
        }
        from = i + name.len();
    }
    None
}
fn plain(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let e = rest.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0);
        let c = e.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            n => n.strip_prefix("#x").map(|h| u32::from_str_radix(h, 16)).or_else(|| n.strip_prefix('#').map(|d| d.parse())).and_then(|r| r.ok()).and_then(char::from_u32),
        });
        match (c, e) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// The name of the sheet, and those of the others.
    pub names: Vec<String>,
    pub at: usize,
    pub rows: Vec<Vec<String>>,
    /// There is more than what is here.
    pub more: bool,
}
/// "BC12" is column 54.
fn column(r: &str) -> usize {
    r.bytes().take_while(u8::is_ascii_alphabetic).fold(0usize, |v, c| v.saturating_mul(26).saturating_add((c.to_ascii_uppercase() - b'A') as usize + 1)).saturating_sub(1)
}
/// What a number of this format stands for.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Plain,
    Date,
    Time,
    Percent,
    Two,
    Money,
}
fn form(code: &str) -> Form {
    // What is in quotes or brackets is only decoration.
    let (mut s, mut skip) = (String::new(), None);
    for c in code.split(';').next().unwrap_or("").chars() {
        match (skip, c) {
            (Some(e), c) if c == e => skip = None,
            (Some(_), _) => {}
            (None, '"') => skip = Some('"'),
            (None, '[') => skip = Some(']'),
            (None, c) => s.push(c.to_ascii_lowercase()),
        }
    }
    if code.contains("R$") {
        Form::Money
    } else if s.contains('%') {
        Form::Percent
    } else if s.contains('y') || s.contains('d') && s.contains('m') {
        Form::Date
    } else if s.contains('h') && s.contains('m') {
        Form::Time
    } else if s.contains("0.00") {
        Form::Two
    } else {
        Form::Plain
    }
}
fn thousands(v: f64, places: usize) -> String {
    let s = format!("{:.places$}", v.abs());
    let (whole, rest) = s.split_once('.').unwrap_or((&s, ""));
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    let sign = if v < 0.0 && s.bytes().any(|b| (b'1'..=b'9').contains(&b)) { "-" } else { "" };
    if places == 0 { format!("{sign}{out}") } else { format!("{sign}{out},{rest}") }
}
fn number(raw: &str, f: Form) -> String {
    let Ok(v) = raw.parse::<f64>() else { return raw.to_string() };
    if !v.is_finite() || v.abs() > 1e15 {
        return raw.to_string();
    }
    match f {
        Form::Date if (1.0..2_958_466.0).contains(&v) => {
            let d = crate::date::Date::from_days(v as i64 - 25_569);
            format!("{:02}/{:02}/{}", d.d, d.m, d.y)
        }
        Form::Time => {
            let m = (v.rem_euclid(1.0) * 1440.0).round() as i64;
            format!("{:02}:{:02}", m / 60 % 24, m % 60)
        }
        Form::Percent => format!("{}%", thousands(v * 100.0, usize::from((v * 1000.0).round() % 10.0 != 0.0))),
        Form::Two => thousands(v, 2),
        Form::Money => format!("R$ {}", thousands(v, 2)),
        // The seventeen digits of a computer are nobody's business.
        _ if v.fract() == 0.0 => format!("{v:.0}"),
        _ => {
            let s = format!("{v:.6}");
            s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
        }
    }
}
fn strings(z: &Zip) -> Vec<String> {
    let Some(s) = z.text("xl/sharedStrings.xml") else { return vec![] };
    let (mut v, mut cur, mut on, mut aside) = (vec![], String::new(), false, false);
    for x in xml(&s) {
        match x {
            Xml::Open("si", _, true) => v.push(String::new()),
            Xml::Open("t", _, false) => on = true,
            // How it is read aloud.
            Xml::Open("rPh", _, false) => aside = true,
            Xml::Close("rPh") => aside = false,
            Xml::Close("t") => on = false,
            Xml::Text(t) if on && !aside => cur.push_str(&plain(t)),
            Xml::Close("si") => v.push(std::mem::take(&mut cur)),
            _ => {}
        }
    }
    v
}
fn forms(z: &Zip) -> Vec<Form> {
    let Some(s) = z.text("xl/styles.xml") else { return vec![] };
    let mut own: HashMap<&str, Form> = HashMap::new();
    let (mut v, mut on) = (vec![], false);
    for x in xml(&s) {
        match x {
            Xml::Open("numFmt", a, _) => {
                if let (Some(id), Some(c)) = (attr(a, "numFmtId"), attr(a, "formatCode")) {
                    own.insert(id, form(&plain(c)));
                }
            }
            Xml::Open("cellXfs", _, false) => on = true,
            Xml::Close("cellXfs") => on = false,
            Xml::Open("xf", a, _) if on => {
                let id = attr(a, "numFmtId").unwrap_or("0");
                v.push(own.get(id).copied().unwrap_or(match id.parse().unwrap_or(0) {
                    2 | 4 | 39 | 40 => Form::Two,
                    7 | 8 | 44 => Form::Money,
                    9 | 10 => Form::Percent,
                    14..=17 | 22 => Form::Date,
                    18..=21 | 45..=47 => Form::Time,
                    _ => Form::Plain,
                }));
            }
            _ => {}
        }
    }
    v
}
/// One sheet of a workbook of Excel.
pub fn sheet(all: &[u8], at: usize) -> Option<Table> {
    let z = Zip::open(all)?;
    let book = z.text("xl/workbook.xml")?;
    let rels = z.text("xl/_rels/workbook.xml.rels").unwrap_or_default();
    let to: HashMap<&str, &str> = xml(&rels).filter_map(|x| if let Xml::Open("Relationship", a, _) = x { Some((attr(a, "Id")?, attr(a, "Target")?)) } else { None }).collect();
    let list: Vec<(String, String)> = xml(&book)
        .filter_map(|x| match x {
            Xml::Open("sheet", a, _) if attr(a, "state").is_none_or(|s| s == "visible") => {
                let t = to.get(attr(a, "r:id")?)?;
                let path = t.strip_prefix('/').map_or_else(|| format!("xl/{t}"), str::to_string);
                Some((plain(attr(a, "name")?), path))
            }
            _ => None,
        })
        .collect();
    let at = at.min(list.len().checked_sub(1)?);
    let s = z.text(&list[at].1)?;
    let (words, looks) = (strings(&z), forms(&z));
    let mut t = Table { names: list.into_iter().map(|l| l.0).collect(), at, ..Default::default() };
    let (mut col, mut kind, mut look, mut raw, mut on) = (0, "", Form::Plain, String::new(), false);
    let mut row: Vec<String> = vec![];
    for x in xml(&s) {
        match x {
            Xml::Open("row", a, closed) => {
                let n: usize = attr(a, "r").and_then(|r| r.parse().ok()).unwrap_or(t.rows.len() + 1);
                // Empty lines are not written down, but they are there. Not all of a million.
                while t.rows.len() + 1 < n.min(ROWS + 1) {
                    t.rows.push(vec![]);
                }
                if t.rows.len() >= ROWS {
                    t.more = true;
                    break;
                }
                row.clear();
                if closed {
                    t.rows.push(vec![]);
                }
            }
            Xml::Open("c", a, closed) => {
                col = attr(a, "r").map_or(row.len(), column);
                kind = attr(a, "t").unwrap_or("n");
                look = attr(a, "s").and_then(|s| s.parse::<usize>().ok()).and_then(|s| looks.get(s).copied()).unwrap_or(Form::Plain);
                raw.clear();
                on = false;
                let _ = closed;
            }
            Xml::Open("v" | "t", _, false) => on = true,
            Xml::Close("v" | "t") => on = false,
            Xml::Text(s) if on => raw.push_str(&plain(s)),
            Xml::Close("c") => {
                let s = match kind {
                    "s" => raw.trim().parse::<usize>().ok().and_then(|i| words.get(i).cloned()).unwrap_or_default(),
                    "b" => if raw.trim() == "1" { "Sim" } else { "Não" }.into(),
                    "n" => number(raw.trim(), look),
                    _ => raw.clone(),
                };
                if col >= COLS {
                    t.more |= !s.is_empty();
                } else if !s.is_empty() {
                    if row.len() <= col {
                        row.resize(col + 1, String::new());
                    }
                    row[col] = s;
                }
            }
            Xml::Close("row") => t.rows.push(std::mem::take(&mut row)),
            _ => {}
        }
    }
    while t.rows.last().is_some_and(Vec::is_empty) {
        t.rows.pop();
    }
    Some(t)
}
/// The words of a document of Word, a line for each paragraph.
pub fn words(all: &[u8]) -> Option<String> {
    let s = Zip::open(all)?.text("word/document.xml")?;
    let (mut out, mut on) = (String::new(), false);
    for x in xml(&s) {
        match x {
            Xml::Open("t", _, false) => on = true,
            Xml::Close("t") => on = false,
            Xml::Open("tab", ..) => out.push('\t'),
            Xml::Open("br", ..) | Xml::Close("p") => out.push('\n'),
            Xml::Close("tc") => {
                // A cell of a table is a paragraph too.
                if out.ends_with('\n') {
                    out.pop();
                }
                out.push_str("   ");
            }
            Xml::Close("tr") => out.push('\n'),
            Xml::Text(t) if on => out.push_str(&plain(t)),
            _ => {}
        }
        if out.len() > 200_000 {
            break;
        }
    }
    Some(out.trim_end().to_string())
}
/// Text of any kind, whoever wrote it.
pub fn text(b: &[u8]) -> String {
    let wide = |b: &[u8], f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| f(*c)).collect::<Vec<_>>());
    match b {
        [0xff, 0xfe, r @ ..] => wide(r, u16::from_le_bytes),
        [0xfe, 0xff, r @ ..] => wide(r, u16::from_be_bytes),
        _ => {
            let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b);
            match std::str::from_utf8(b) {
                Ok(s) => s.to_string(),
                // Cut in the middle of a letter.
                Err(e) if b.len() - e.valid_up_to() < 4 => String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned(),
                // The Windows of old in Western Europe and Brazil; nearly Latin 1.
                Err(_) => b.iter().map(|c| *c as char).collect(),
            }
        }
    }
}
/// A table out of plain text: what separates is found out.
pub fn csv(s: &str) -> Table {
    let first = s.lines().next().unwrap_or("");
    let sep = [';', '\t', ',', '|'].into_iter().max_by_key(|c| (first.matches(*c).count(), *c == ';')).unwrap_or(';');
    let mut t = Table::default();
    let (mut row, mut cur, mut quoted) = (vec![], String::new(), false);
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' if quoted || cur.is_empty() => quoted = !quoted,
            c if c == sep && !quoted => row.push(std::mem::take(&mut cur)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cur));
                t.more |= row.len() > COLS;
                row.truncate(COLS);
                t.rows.push(std::mem::take(&mut row));
                if t.rows.len() == ROWS {
                    t.more |= it.peek().is_some();
                    return t;
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() || !row.is_empty() {
        row.push(cur);
        row.truncate(COLS);
        t.rows.push(row);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    /// As small as an archive can be, nothing packed or everything.
    fn zip(parts: &[(&str, &str)], pack: bool) -> Vec<u8> {
        let (mut v, mut dir) = (vec![], vec![]);
        for (n, s) in parts {
            let b = if pack { miniz_oxide::deflate::compress_to_vec(s.as_bytes(), 6) } else { s.as_bytes().to_vec() };
            let at = v.len() as u32;
            let head = |sig: &[u8], v: &mut Vec<u8>, extra: &[u8]| {
                v.extend_from_slice(sig);
                v.extend_from_slice(&[20, 0]);
                v.extend_from_slice(extra);
                v.extend_from_slice(&[0, 0, if pack { 8 } else { 0 }, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
                v.extend_from_slice(&(b.len() as u32).to_le_bytes());
                v.extend_from_slice(&(s.len() as u32).to_le_bytes());
                v.extend_from_slice(&(n.len() as u16).to_le_bytes());
                v.extend_from_slice(&[0, 0]);
            };
            head(b"PK\x03\x04", &mut v, &[]);
            v.extend_from_slice(n.as_bytes());
            v.extend_from_slice(&b);
            head(b"PK\x01\x02", &mut dir, &[20, 0]);
            dir.extend_from_slice(&[0; 10]);
            dir.extend_from_slice(&at.to_le_bytes());
            dir.extend_from_slice(n.as_bytes());
        }
        let (at, len) = (v.len() as u32, dir.len() as u32);
        v.extend(dir);
        v.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        v.extend_from_slice(&(parts.len() as u16).to_le_bytes());
        v.extend_from_slice(&(parts.len() as u16).to_le_bytes());
        v.extend_from_slice(&len.to_le_bytes());
        v.extend_from_slice(&at.to_le_bytes());
        v.extend_from_slice(&[0, 0]);
        v
    }
    fn book() -> Vec<(&'static str, &'static str)> {
        vec![
            ("xl/workbook.xml", r#"<?xml version="1.0"?><workbook><sheets><sheet name="Vendas &amp; Metas" sheetId="1" r:id="rId1"/><sheet name="x" state="hidden" r:id="rId9"/><sheet name="Dois" r:id="rId2"/></sheets></workbook>"#),
            ("xl/_rels/workbook.xml.rels", r#"<Relationships><Relationship Id="rId1" Type="t" Target="worksheets/sheet1.xml"/><Relationship Target="/xl/worksheets/sheet2.xml" Id="rId2"/><Relationship Id="rId9" Target="n.xml"/></Relationships>"#),
            ("xl/sharedStrings.xml", "<sst><si><t>Produto</t></si><si><r><t>Pre</t></r><r><t xml:space=\"preserve\">ço </t></r></si><si/></sst>"),
            ("xl/styles.xml", r##"<styleSheet><numFmts><numFmt numFmtId="164" formatCode="&quot;R$&quot;\ #,##0.00"/></numFmts><cellStyleXfs><xf numFmtId="9"/></cellStyleXfs><cellXfs><xf numFmtId="0"/><xf numFmtId="164"/><xf numFmtId="14"/><xf numFmtId="10"/></cellXfs></styleSheet>"##),
            ("xl/worksheets/sheet1.xml", r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" t="s"><v>1</v></c></row><row r="3"><c r="A3" s="1"><f>1+1</f><v>1234567.5</v></c><c r="B3" s="2"><v>46385</v></c><c r="C3" s="3"><v>0.125</v></c><c r="D3" t="b"><v>1</v></c><c r="E3" t="inlineStr"><is><t>solto</t></is></c><c r="F3"><v>0.30000000000000004</v></c><c r="G3" s="1"/><c r="H3"><v>7</v></c></row><row r="9999999"/></sheetData></worksheet>"#),
            ("xl/worksheets/sheet2.xml", "<worksheet/>"),
        ]
    }
    #[test]
    fn a_workbook_is_read() {
        for pack in [false, true] {
            let b = zip(&book(), pack);
            let t = sheet(&b, 0).unwrap();
            assert_eq!(t.names, ["Vendas & Metas", "Dois"]);
            assert_eq!(t.rows[0], ["Produto", "", "Preço "]);
            assert_eq!(t.rows[1], Vec::<String>::new());
            assert_eq!(t.rows[2], ["R$ 1.234.567,50", "29/12/2026", "12,5%", "Sim", "solto", "0,3", "", "7"]);
            assert_eq!((t.rows.len(), t.more), (3, true));
            assert_eq!(sheet(&b, 9).unwrap().at, 1);
        }
    }
    #[test]
    fn damaged_files_are_survived() {
        let b = zip(&book(), true);
        for n in (0..b.len()).step_by(7) {
            let _ = sheet(&b[..n], 0);
            let mut c = b.clone();
            c[n] ^= 0x5b;
            let _ = (sheet(&c, 0), words(&c));
        }
        assert!(sheet(b"nada", 0).is_none() && Zip::open(&[]).is_none());
    }
    #[test]
    fn documents_and_text() {
        let b = zip(&[("word/document.xml", "<w:document><w:p><w:r><w:t>Olá &#233; &lt;a&gt; R&amp;D</w:t></w:r></w:p><w:p><w:r><w:t>dois</w:t><w:tab/><w:t>três</w:t></w:r></w:p></w:document>")], true);
        assert_eq!(words(&b).unwrap(), "Olá é <a> R&D\ndois\ttrês");
        assert_eq!(text(b"\xef\xbb\xbfa\xc3\xa7\xc3"), "aç");
        assert_eq!(text(b"pre\xe7o alto demais"), "preço alto demais");
        assert_eq!(text(&[0xff, 0xfe, b'o', 0, b'i', 0]), "oi");
        assert_eq!(plain("a & b &x; &amp;"), "a & b &x; &");
    }
    #[test]
    fn separated_values() {
        let t = csv("nome;valor\r\n\"Silva; e filhos\";\"1,5 \"\"x\"\"\"\r\nfim");
        assert_eq!(t.rows, [vec!["nome", "valor"], vec!["Silva; e filhos", "1,5 \"x\""], vec!["fim"]]);
        assert_eq!(csv("a,b\n1,2").rows[1], ["1", "2"]);
        assert!(csv(&"x;y\n".repeat(400)).more && csv("").rows.is_empty());
    }
    #[test]
    fn numbers_look_like_numbers() {
        assert_eq!((column("A1"), column("BC12"), column("7")), (0, 54, 0));
        assert_eq!(number("-1234.5", Form::Two), "-1.234,50");
        assert_eq!(number("0.5", Form::Time), "12:00");
        assert_eq!(number("0.5", Form::Percent), "50%");
        assert!(form("dd/mm/yyyy") == Form::Date && form("[$-416]h:mm") == Form::Time && form("#,##0.00") == Form::Two && form("General") == Form::Plain);
    }
}
