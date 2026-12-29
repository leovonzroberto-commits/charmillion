//! What kind of thing a file is, and how long ago it was changed, in words to sort by.
use crate::date::{Date, DAY};

/// The kinds, in the order they are shown: the name of the group, of one of them, and the endings.
const KINDS: [(&str, &str, &[&str]); 9] = [
    ("Planilhas", "Planilha", &["xlsx", "xls", "xlsm", "csv", "ods", "et", "tsv"]),
    ("Documentos", "Documento", &["docx", "doc", "odt", "rtf", "txt", "wps", "md", "pages"]),
    ("PDFs", "PDF", &["pdf"]),
    ("Apresentações", "Apresentação", &["pptx", "ppt", "odp", "dps"]),
    ("Imagens", "Imagem", &["png", "jpg", "jpeg", "webp", "gif", "bmp", "heic", "svg", "tif", "tiff", "psd", "ai", "cdr"]),
    ("Vídeos", "Vídeo", &["mp4", "mov", "mkv", "avi", "webm", "wmv"]),
    ("Áudios", "Áudio", &["mp3", "wav", "ogg", "m4a", "flac", "opus"]),
    ("Compactados", "Compactado", &["zip", "rar", "7z", "gz", "tar"]),
    ("Aplicativos", "Aplicativo", &["lnk", "url", "exe", "msi", "apk", "bat"]),
];
pub const FOLDERS: &str = "Pastas";
pub const OTHER: &str = "Outros";

fn ending(name: &str) -> String {
    name.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase())
}
/// The group a file belongs to.
pub fn group(name: &str, folder: bool) -> &'static str {
    let e = ending(name);
    match folder {
        true => FOLDERS,
        false => KINDS.iter().find(|k| k.2.contains(&e.as_str())).map_or(OTHER, |k| k.0),
    }
}
/// What one file is called.
pub fn kind(name: &str, folder: bool) -> &'static str {
    let e = ending(name);
    match folder {
        true => "Pasta",
        false => KINDS.iter().find(|k| k.2.contains(&e.as_str())).map_or("Arquivo", |k| k.1),
    }
}
/// Where a group comes among the others.
pub fn rank(group: &str) -> usize {
    match group {
        FOLDERS => 0,
        g => KINDS.iter().position(|k| k.0 == g).map_or(KINDS.len() + 1, |n| n + 1),
    }
}
/// How many side by side and how many lines a folder needs for `n` things, at most `most` of each: as little empty room as
/// can be, then as square as can be. Never narrower than two, for its name.
pub fn grid(n: usize, most: usize) -> (usize, usize) {
    if n == 0 {
        return (2, 2);
    }
    let n = n.min(most * most);
    (2..=most.max(2)).map(|c| (c, n.div_ceil(c))).filter(|g| g.1 <= most.max(2)).min_by_key(|g| (g.0 * g.1 - n, g.0.abs_diff(g.1), g.1)).unwrap_or((most, most))
}
/// What a folder holds, by kind: only kinds there is more than one of. The rest had better stay where it is.
pub fn split(items: &[String]) -> Vec<(&'static str, Vec<String>)> {
    let mut by: std::collections::BTreeMap<(usize, &'static str), Vec<String>> = Default::default();
    for i in items {
        let path = i.contains(":\\") || i.starts_with("\\\\");
        let name = i.rsplit('\\').next().unwrap_or(i);
        // Without an ending it is a folder, or nobody knows.
        let g = if path { group(name, !name.contains('.')) } else { "Aplicativos" };
        if g != OTHER {
            by.entry((rank(g), g)).or_default().push(i.clone());
        }
    }
    by.into_iter().filter(|(_, v)| v.len() > 1).map(|(k, v)| (k.1, v)).collect()
}
/// How long ago, in words, and the place of that among the others. Both in local seconds.
pub fn when(now: i64, at: i64) -> (usize, &'static str) {
    match Date::of(now).days() - at.div_euclid(DAY) {
        ..=0 => (0, "Hoje"),
        1 => (1, "Ontem"),
        2..=6 => (2, "Últimos 7 dias"),
        7..=29 => (3, "Últimos 30 dias"),
        30..=364 => (4, "Este ano"),
        _ => (5, "Mais antigos"),
    }
}

/// Whether every word of a search is somewhere in a name, whatever the case and the accents.
pub fn fits(name: &str, query: &str) -> bool {
    let n = crate::voice::plain(name);
    let mut words = query.split_whitespace().map(crate::voice::plain).peekable();
    words.peek().is_some() && words.all(|w| n.contains(&w))
}
/// The words in the names of files that somebody might say, each once: no numbers, nothing short.
pub fn words<'a>(names: impl Iterator<Item = &'a str>, max: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut v = vec![];
    for n in names {
        let stem = n.rsplit_once('.').map_or(n, |x| x.0);
        for w in stem.split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().count() > 3) {
            if v.len() < max && seen.insert(crate::voice::plain(w)) {
                v.push(w.to_lowercase());
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_are_as_large_as_they_need() {
        let g = |most| (0..=10).map(|n| grid(n, most)).collect::<Vec<_>>();
        assert_eq!(g(3), [(2, 2), (2, 1), (2, 1), (3, 1), (2, 2), (3, 2), (3, 2), (3, 3), (3, 3), (3, 3), (3, 3)]);
        assert_eq!((grid(7, 4), grid(12, 4), grid(99, 4), grid(9, 2)), ((4, 2), (4, 3), (4, 4), (2, 2)));
        for most in 2..5 {
            assert!((1..50).all(|n| { let (c, r) = grid(n, most); c * r >= n.min(most * most) && c <= most && r <= most }));
        }
    }
    #[test]
    fn a_mixed_folder_comes_apart() {
        let v: Vec<String> = ["C:\\a\\1.xlsx", "C:\\a\\2.csv", "C:\\a\\x.pdf", "C:\\a\\App.lnk", "Chrome", "C:\\a\\estranho.zzz"].map(String::from).to_vec();
        let s = split(&v);
        assert_eq!(s.iter().map(|x| (x.0, x.1.len())).collect::<Vec<_>>(), [("Planilhas", 2), ("Aplicativos", 2)]);
        assert!(split(&v[2..3]).is_empty());
    }
    #[test]
    fn files_have_a_kind() {
        assert_eq!(group("PLANILHA PV.XLSX", false), "Planilhas");
        assert_eq!(group("a.b.pdf", false), "PDFs");
        assert_eq!(group("sem ponto", false), OTHER);
        assert_eq!(group("x.pdf", true), FOLDERS);
        assert_eq!(kind("Grok.lnk", false), "Aplicativo");
        assert!(rank(FOLDERS) < rank("Planilhas") && rank("Aplicativos") < rank(OTHER));
    }
    #[test]
    fn names_are_found_by_their_words() {
        assert!(fits("PLANILHA PV OUTUBRO 2026.xlsx", "planilha outubro"));
        assert!(fits("Orçamento.docx", "orcamento"));
        assert!(!fits("Orçamento.docx", "orçamento março") && !fits("a", "  "));
        assert_eq!(words(["Pizzaria do Carlão - Cardápio.pdf", "pizzaria 2.pdf", "x1.txt"].into_iter(), 9), ["pizzaria", "carlão", "cardápio"]);
        assert_eq!(words(["alfa beta gama"].into_iter(), 1).len(), 1);
    }
    #[test]
    fn days_count_from_midnight() {
        let now = 100 * DAY + 60;
        for (at, w) in [(now, "Hoje"), (now - 120, "Ontem"), (now + 5, "Hoje"), (now - 5 * DAY, "Últimos 7 dias"), (now - 20 * DAY, "Últimos 30 dias"), (now - 60 * DAY, "Este ano"), (0, "Este ano"), (-400 * DAY, "Mais antigos")] {
            assert_eq!(when(now, at).1, w, "{at}");
        }
    }
}
