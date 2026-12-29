//! Order in a folder that things only ever fall into: each kind to its own place, and what is there twice.
use crate::files::{group, OTHER};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub name: String,
    pub size: u64,
    /// Last changed, in seconds.
    pub time: i64,
}
/// What was moved from where to where.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Log {
    pub at: i64,
    pub moved: Vec<(String, String)>,
}

/// Still on its way, or not meant to be seen.
fn busy(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with(['.', '~']) || n == "desktop.ini" || n == "thumbs.db" || [".crdownload", ".part", ".partial", ".tmp", ".download", ".opdownload", ".!ut"].iter().any(|e| n.ends_with(e))
}
/// Which files go into the folder of which kind. Nothing younger than `age` seconds: somebody may be about to use it.
pub fn plan(items: &[Item], now: i64, age: i64) -> Vec<(&'static str, Vec<String>)> {
    let mut v: Vec<(&'static str, Vec<String>)> = vec![];
    for i in items.iter().filter(|i| !busy(&i.name) && now - i.time >= age) {
        let g = group(&i.name, false);
        if g == OTHER {
            continue;
        }
        match v.iter_mut().find(|x| x.0 == g) {
            Some(x) => x.1.push(i.name.clone()),
            None => v.push((g, vec![i.name.clone()])),
        }
    }
    v.sort_by_key(|x| crate::files::rank(x.0));
    v
}

/// Whether the name says that it is a copy: "x (1).pdf", "x - Cópia.pdf".
fn copied(name: &str) -> bool {
    let stem = crate::voice::plain(name.rsplit_once('.').map_or(name, |s| s.0));
    let stem = stem.trim_end();
    let number = stem.strip_suffix(')').and_then(|s| s.rsplit_once('(')).is_some_and(|(b, n)| !b.trim().is_empty() && !n.is_empty() && n.len() < 4 && n.bytes().all(|b| b.is_ascii_digit()));
    number || stem.ends_with("copia") || stem.ends_with("copy")
}
/// Files that are the same, by what is in them (`mark`): the one to keep first, then its copies.
pub fn twins(items: &[(Item, u128)]) -> Vec<Vec<Item>> {
    let mut by: std::collections::BTreeMap<(u64, u128), Vec<Item>> = Default::default();
    for (i, mark) in items.iter().filter(|i| i.0.size > 0 && !busy(&i.0.name)) {
        by.entry((i.size, *mark)).or_default().push(i.clone());
    }
    let mut v: Vec<Vec<Item>> = by.into_values().filter(|v| v.len() > 1).collect();
    for g in &mut v {
        g.sort_by(|a, b| (copied(&a.name), a.time, a.name.len(), &a.name).cmp(&(copied(&b.name), b.time, b.name.len(), &b.name)));
    }
    // What takes the most room first.
    v.sort_by_key(|g| std::cmp::Reverse(g[0].size * (g.len() as u64 - 1)));
    v
}
/// A name that is still free: "x (2).pdf".
pub fn free(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let (stem, end) = name.rsplit_once('.').map_or((name, String::new()), |s| (s.0, format!(".{}", s.1)));
    (2..10_000).map(|n| format!("{stem} ({n}){end}")).find(|n| !taken(n)).unwrap_or_else(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn i(name: &str, size: u64, time: i64) -> Item {
        Item { name: name.into(), size, time }
    }
    #[test]
    fn every_kind_has_its_place() {
        let v = [i("a.pdf", 1, 0), i("b.XLSX", 1, 0), i("c.pdf", 1, 0), i("filme.mp4.crdownload", 9, 0), i("novo.pdf", 1, 95), i("x.zzz", 1, 0), i("~$b.xlsx", 1, 0), i("desktop.ini", 1, 0)];
        assert_eq!(plan(&v, 100, 10), [("Planilhas", vec!["b.XLSX".to_string()]), ("PDFs", vec!["a.pdf".into(), "c.pdf".into()])]);
        assert_eq!(plan(&v, 100, 0)[1].1.len(), 3);
    }
    #[test]
    fn the_original_is_kept() {
        let v = [(i("nota (1).pdf", 10, 5), 1), (i("nota.pdf", 10, 9), 1), (i("outra.pdf", 10, 9), 2), (i("foto - Cópia.png", 99, 1), 3), (i("foto.png", 99, 2), 3), (i("vazio", 0, 0), 4), (i("vazio 2", 0, 0), 4)];
        let t = twins(&v);
        assert_eq!(t.iter().map(|g| g.iter().map(|i| i.name.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec!["foto.png", "foto - Cópia.png"], vec!["nota.pdf", "nota (1).pdf"]]);
        assert!(copied("Boleto (12).pdf") && !copied("(1).pdf") && !copied("Lei (2024).pdf") && !copied("a (b).pdf"));
    }
    #[test]
    fn nothing_is_written_over() {
        let there = ["a.pdf", "a (2).pdf", "b"];
        assert_eq!(free("a.pdf", |n| there.contains(&n)), "a (3).pdf");
        assert_eq!(free("b", |n| there.contains(&n)), "b (2)");
        assert_eq!(free("c.pdf", |n| there.contains(&n)), "c.pdf");
    }
}
