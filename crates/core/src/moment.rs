//! What was open, to go on there: which programs, which documents, and where on the screen.
use crate::voice::plain;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    /// The app as the bar knows it, and its name for people.
    pub app: String,
    pub name: String,
    pub title: String,
    /// The file or the folder it showed, if that could be found out.
    pub doc: Option<String>,
    /// Left, top, right, bottom while it is not maximised.
    pub place: [i32; 4],
    pub large: bool,
    pub away: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Moment {
    pub name: String,
    /// Local seconds.
    pub at: i64,
    /// When this Windows was started, in UTC seconds.
    pub boot: i64,
    pub seen: Vec<Seen>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Moments {
    /// How it is now, and how it was before Windows was started this time.
    pub now: Moment,
    pub before: Moment,
    pub kept: Vec<Moment>,
}
impl Moments {
    /// The program has started. After a new start of Windows what was there last is worth going back to.
    pub fn wake(&mut self, boot: i64) -> bool {
        // The clock is set right now and then, so it is never exactly the same.
        let again = (self.now.boot - boot).abs() > 120;
        if again && !self.now.seen.is_empty() {
            self.before = std::mem::take(&mut self.now);
            return true;
        }
        false
    }
    pub fn keep(&mut self, m: Moment) {
        self.kept.retain(|k| k.name != m.name);
        self.kept.insert(0, m);
        self.kept.truncate(12);
    }
}

/// The name of the document in the title of a window: "PEDIDOS.xlsx - Excel".
pub fn document(title: &str) -> &str {
    let cut = [" - ", " — ", " – "].iter().filter_map(|s| title.rfind(s)).max().map_or(title, |i| &title[..i]);
    // "[Somente leitura]", "[Modo de Compatibilidade]" and the like, and a star for what is not saved.
    let cut = cut.split("  [").next().unwrap_or(cut);
    let cut = cut.split(" [").next().unwrap_or(cut);
    cut.trim().trim_matches('*').trim_start_matches('●').trim()
}
/// Which of the files used lately it is. Endings may be hidden.
pub fn found<'a>(title: &str, recent: &'a [(String, String)]) -> Option<&'a str> {
    let d = plain(document(title));
    if d.chars().count() < 2 {
        return None;
    }
    let whole = recent.iter().find(|r| plain(&r.0) == d);
    whole.or_else(|| recent.iter().find(|r| r.0.rsplit_once('.').is_some_and(|s| plain(s.0) == d))).map(|r| r.1.as_str())
}

/// What has to be opened so that all of `m` is there again. `open`: app and title of what is there already.
pub fn missing<'a>(m: &'a Moment, open: &[(String, String)]) -> Vec<&'a Seen> {
    let mut left: Vec<&(String, String)> = open.iter().collect();
    let mut out: Vec<&Seen> = vec![];
    for s in &m.seen {
        // A document has to be that one; without one any window of the app will do.
        let same = |o: &&(String, String)| o.0 == s.app && (s.doc.is_none() || plain(document(&o.1)) == plain(document(&s.title)));
        if let Some(i) = left.iter().position(same) {
            left.remove(i);
        } else if s.doc.is_some() && !out.iter().any(|o| o.doc == s.doc) || s.doc.is_none() && !out.iter().any(|o| o.app == s.app) {
            out.push(s);
        }
    }
    out
}
/// "Excel, WhatsApp e mais 2"
pub fn summary(m: &Moment) -> String {
    let mut v: Vec<&str> = vec![];
    for s in &m.seen {
        if !v.contains(&s.name.as_str()) {
            v.push(&s.name);
        }
    }
    match v.len() {
        0 => "nada aberto".into(),
        1..=3 => v.join(", "),
        n => format!("{} e mais {}", v[..3].join(", "), n - 3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seen(app: &str, title: &str, doc: Option<&str>) -> Seen {
        Seen { app: app.into(), name: app.into(), title: title.into(), doc: doc.map(str::to_string), ..Default::default() }
    }
    #[test]
    fn documents_are_found_by_the_title() {
        let r = vec![("Pedidos 2026.xlsx".to_string(), "C:\\a\\Pedidos 2026.xlsx".to_string()), ("contrato.docx".into(), "D:\\contrato.docx".into())];
        assert_eq!(found("PEDIDOS 2026.xlsx - Excel", &r), Some("C:\\a\\Pedidos 2026.xlsx"));
        assert_eq!(found("Contrato  [Modo de Compatibilidade] - Word", &r), Some("D:\\contrato.docx"));
        assert_eq!(found("*contrato - Word", &r), Some("D:\\contrato.docx"));
        assert_eq!(found("WhatsApp", &r), None);
        assert_eq!(found("", &r), None);
    }
    #[test]
    fn only_what_is_not_there_is_opened() {
        let m = Moment { seen: vec![seen("excel", "a.xlsx - Excel", Some("C:\\a.xlsx")), seen("excel", "b.xlsx - Excel", Some("C:\\b.xlsx")), seen("zap", "WhatsApp", None), seen("chrome", "x", None), seen("chrome", "y", None)], ..Default::default() };
        let open = vec![("excel".to_string(), "A.xlsx - Excel".to_string()), ("zap".into(), "(3) WhatsApp".into())];
        let v: Vec<_> = missing(&m, &open).into_iter().map(|s| s.title.as_str()).collect();
        assert_eq!(v, ["b.xlsx - Excel", "x"]);
        assert_eq!(missing(&m, &[]).len(), 4);
        assert_eq!(summary(&m), "excel, zap, chrome");
    }
    #[test]
    fn a_new_start_of_windows_is_noticed() {
        let mut m = Moments { now: Moment { boot: 1000, seen: vec![seen("a", "b", None)], ..Default::default() }, ..Default::default() };
        assert!(!m.wake(1030));
        assert!(m.wake(90_000));
        assert_eq!((m.before.seen.len(), m.now.seen.len()), (1, 0));
        assert!(!m.wake(500_000) && m.before.seen.len() == 1);
        for n in 0..20 {
            m.keep(Moment { name: format!("{}", n % 15), ..Default::default() });
        }
        assert_eq!((m.kept.len(), m.kept[0].name.as_str()), (12, "4"));
    }
}
