//! What of the desktop is out of sight because it is in a folder of ours. Nothing is moved: this only
//! decides what is to be hidden and what comes back.
use crate::voice::plain;
use std::collections::BTreeSet;

fn name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}
/// The name without its ending, and the ending in lower case.
fn split(path: &str) -> (&str, String) {
    let n = name(path);
    n.rsplit_once('.').map_or((n, String::new()), |(a, b)| (a, b.to_lowercase()))
}
pub fn is_link(path: &str) -> bool {
    matches!(split(path).1.as_str(), "lnk" | "url")
}
/// Whether one of these windows is about this file: programs put its name into their title.
pub fn is_open<'a>(path: &str, mut titles: impl Iterator<Item = &'a str>) -> bool {
    let stem = split(path).0.to_lowercase();
    !stem.is_empty() && titles.any(|t| t.to_lowercase().contains(&stem))
}

/// Of what lies on the desktop, that which is in a folder: by its path, or as the shortcut of an app in one.
pub fn wanted(desktop: &[String], files: &[String], apps: &[String]) -> BTreeSet<String> {
    let files: BTreeSet<String> = files.iter().map(|f| f.to_lowercase()).collect();
    let apps: BTreeSet<String> = apps.iter().map(|a| plain(a.trim())).collect();
    let is = |p: &&String| {
        let (stem, _) = split(p);
        // "Chrome – Atalho" is what Windows calls a shortcut made by hand.
        let stem = plain(stem);
        let stem = stem.trim_end_matches(" - atalho").trim_end_matches(" - shortcut");
        files.contains(&p.to_lowercase()) || is_link(p) && apps.contains(stem)
    };
    desktop.iter().filter(|p| name(p) != "desktop.ini").filter(is).cloned().collect()
}
/// A line of the list: the path, and where its icon was. No name of a file has a `|` in it.
pub fn line(path: &str, at: Option<(i32, i32)>) -> String {
    at.map_or(path.to_string(), |(x, y)| format!("{path}|{x}|{y}"))
}
pub fn read(l: &str) -> Option<(String, Option<(i32, i32)>)> {
    let mut p = l.trim_end().split('|');
    let path = p.next().filter(|p| !p.is_empty())?;
    let mut n = || p.next()?.parse().ok();
    Some((path.into(), n().zip(n())))
}
/// What comes back into sight: what we have hidden, and nothing that somebody else has.
pub fn returning<'a>(ours: impl IntoIterator<Item = &'a String>, wanted: &BTreeSet<String>) -> Vec<String> {
    ours.into_iter().filter(|p| !wanted.contains(*p)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(x: &[&str]) -> Vec<String> {
        x.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn only_what_is_in_a_folder_goes() {
        let desk = v(&["C:\\U\\Desktop\\PLANILHA PV.xlsx", "C:\\U\\Desktop\\Outra.xlsx", "C:\\U\\Desktop\\Grok Bot.lnk", "C:\\U\\Desktop\\Grok Bot.txt", "C:\\U\\Desktop\\Notas - Atalho.lnk", "C:\\U\\Desktop\\desktop.ini"]);
        let w = wanted(&desk, &v(&["c:\\u\\desktop\\planilha pv.XLSX", "D:\\longe.pdf", "C:\\U\\Desktop\\desktop.ini"]), &v(&["Grok Bot", "Notas"]));
        assert_eq!(w.into_iter().collect::<Vec<_>>(), v(&["C:\\U\\Desktop\\Grok Bot.lnk", "C:\\U\\Desktop\\Notas - Atalho.lnk", "C:\\U\\Desktop\\PLANILHA PV.xlsx"]));
        assert!(wanted(&desk, &[], &[]).is_empty());
    }
    #[test]
    fn a_line_keeps_the_place() {
        for (p, at) in [("C:\\a b.txt", Some((10, -1900))), ("C:\\x", None)] {
            assert_eq!(read(&line(p, at)), Some((p.to_string(), at)));
        }
        assert_eq!(read("C:\\x|3|q"), Some(("C:\\x".into(), None)));
        assert_eq!(read(""), None);
    }
    #[test]
    fn what_left_the_folder_comes_back() {
        let ours: BTreeSet<_> = v(&["a", "b"]).into_iter().collect();
        assert_eq!(returning(&ours, &v(&["b", "c"]).into_iter().collect()), v(&["a"]));
        assert_eq!(returning(&ours, &BTreeSet::new()), v(&["a", "b"]));
    }
    #[test]
    fn a_document_in_a_window_is_open() {
        let t = ["PLANILHA PV.xlsx - Excel", "Chrome"];
        assert!(is_open("C:\\x\\planilha pv.xlsx", t.into_iter()));
        assert!(!is_open("C:\\x\\contrato.docx", t.into_iter()));
    }
}
