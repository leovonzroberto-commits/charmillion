//! New versions: what GitHub says about the newest one, and what is remembered from one run to the next.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Where releases come from.
pub const REPO: &str = "leovonzroberto-commits/charmillion";
/// The file of a release that is the program.
const FILE: &str = "charmillion.exe";
/// Nothing this program has a reason to be bigger than.
pub const LARGEST: u64 = 64 << 20;

/// The number of the program as people see it. In `Cargo.toml` a version that is only tried out is `1.6.0+1`, because
/// Cargo knows no fourth number; here it is `1.6.0.1`.
pub const VERSION: &str = {
    const FROM: &[u8] = env!("CARGO_PKG_VERSION").as_bytes();
    const TO: [u8; FROM.len()] = {
        let mut v = [0; FROM.len()];
        let mut i = 0;
        while i < v.len() {
            v[i] = if FROM[i] == b'+' { b'.' } else { FROM[i] };
            i += 1;
        }
        v
    };
    match std::str::from_utf8(&TO) {
        Ok(s) => s,
        Err(_) => "",
    }
};

/// The last number is for small changes. Up to 1.5.0 the program knew only three and asked for the latest release, so one
/// with four is never marked as that on GitHub: the old ones go on finding the last one they understand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32, pub u32);
impl Version {
    /// `0.2.0`, also with a `v` in front. A beta has more after that and is not for everybody, so it is none.
    pub fn parse(s: &str) -> Option<Version> {
        let mut n = s.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u32>().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit())));
        let v = Version(n.next()??, n.next()??, n.next()??, n.next().unwrap_or(Some(0))?);
        n.next().is_none().then_some(v)
    }
    /// The one that is running.
    pub fn own() -> Version {
        Version::parse(VERSION).unwrap_or_default()
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)?;
        if self.3 > 0 { write!(f, ".{}", self.3) } else { Ok(()) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Head(String),
    Item(String),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub notes: Vec<Note>,
    /// Where the program can be fetched, and the same for somebody who has signed in.
    pub url: String,
    pub api: String,
    pub size: u64,
    /// SHA-256 in small hexadecimal letters.
    pub sum: String,
    pub page: String,
}

/// The answer of `/repos/…/releases`: the newest version in it, wherever it is in the list.
pub fn newest(json: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(json).ok()?;
    v.as_array()?.iter().filter_map(one).max_by_key(|r| r.version)
}
/// The answer of `/repos/…/releases/latest`.
pub fn read(json: &str) -> Option<Release> {
    one(&serde_json::from_str(json).ok()?)
}
/// A release that lacks anything needed to check the file is none.
fn one(v: &Value) -> Option<Release> {
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    if ["draft", "prerelease"].iter().any(|k| v.get(k).and_then(Value::as_bool).unwrap_or(false)) {
        return None;
    }
    let file = v.get("assets")?.as_array()?.iter().find(|a| text(a, "name") == FILE)?;
    let digest = text(file, "digest").to_lowercase();
    let r = Release {
        version: Version::parse(&text(v, "tag_name"))?,
        notes: notes(&text(v, "body")),
        url: text(file, "browser_download_url"),
        api: text(file, "url"),
        size: file.get("size")?.as_u64()?,
        sum: digest.strip_prefix("sha256:")?.into(),
        page: text(v, "html_url"),
    };
    let ours = r.url.starts_with(&format!("https://github.com/{REPO}/releases/download/"))
        && r.api.starts_with(&format!("https://api.github.com/repos/{REPO}/releases/assets/"))
        && r.page.starts_with(&format!("https://github.com/{REPO}/releases/"));
    let whole = r.sum.len() == 64 && r.sum.bytes().all(|b| b.is_ascii_hexdigit()) && (1..=LARGEST).contains(&r.size);
    (ours && whole).then_some(r)
}

/// One version in the history of this program.
#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    pub version: Version,
    pub date: String,
    pub notes: Vec<Note>,
}
/// All versions, the newest first, as told in `notas.md`.
pub fn history() -> Vec<Past> {
    let text = include_str!("notas.md").replace('\r', "");
    text.split("\n## ").skip(1).filter_map(|p| {
        let (head, body) = p.split_once('\n')?;
        let (v, date) = head.split_once('|')?;
        Some(Past { version: Version::parse(v)?, date: date.trim().into(), notes: notes(body) })
    }).collect()
}
impl Release {
    /// The version that is running, with nothing to fetch.
    pub fn here() -> Option<Release> {
        let p = history().into_iter().next()?;
        Some(Release { version: Version::own(), notes: p.notes, url: String::new(), api: String::new(), size: 0, sum: String::new(), page: String::new() })
    }
}

/// The Markdown of a release as plain lines.
fn notes(md: &str) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    // Whether the next line still belongs to the last one.
    let mut on = false;
    for l in md.lines().map(str::trim) {
        if l.is_empty() || l.starts_with("<!--") {
            on = false;
        } else if l.starts_with('#') {
            v.push(Note::Head(plain(l.trim_start_matches('#'))));
            on = false;
        } else if let Some(t) = l.strip_prefix("- ").or(l.strip_prefix("* ")) {
            v.push(Note::Item(plain(t)));
            on = true;
        } else if let (true, Some(Note::Item(t) | Note::Text(t))) = (on, v.last_mut()) {
            *t = format!("{t} {}", plain(l));
        } else {
            v.push(Note::Text(plain(l)));
            on = true;
        }
    }
    v.retain(|n| !matches!(n, Note::Head(t) | Note::Item(t) | Note::Text(t) if t.is_empty()));
    v.truncate(60);
    v
}
/// Without the signs that make words bold, and with links reduced to their words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('[') {
        let Some((b, c)) = rest[a..].find("](").and_then(|b| Some((a + b, a + b + rest[a + b..].find(')')?))) else { break };
        out += &rest[..a];
        out += &rest[a + 1..b];
        rest = &rest[c + 1..];
    }
    out += rest;
    out.replace("**", "").replace('`', "").trim().chars().take(400).collect()
}

/// Kept in `update.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The version that ran last.
    pub ran: String,
    /// The newest one the user was told about.
    pub told: String,
    /// One that did not start and was taken back.
    pub failed: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Updated,
    Failed(String),
}
impl Memory {
    /// Called once at every start: is there something to say about the version now running?
    pub fn begin(&mut self, own: Version) -> Option<News> {
        let was = Version::parse(&std::mem::replace(&mut self.ran, own.to_string()));
        match std::mem::take(&mut self.failed) {
            f if !f.is_empty() => Some(News::Failed(f)),
            _ => was.filter(|w| *w < own).map(|_| News::Updated),
        }
    }
    /// Whether this version is still news. It is only once.
    pub fn tell(&mut self, v: Version) -> bool {
        let new = Version::parse(&self.told).is_none_or(|t| t < v);
        if new {
            self.told = v.to_string();
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(change: impl Fn(&mut Value)) -> Option<Release> {
        let mut v = serde_json::json!({
            "tag_name": "v0.3.0", "draft": false, "prerelease": false, "html_url": "https://github.com/leovonzroberto-commits/charmillion/releases/tag/v0.3.0",
            "body": "## New\r\n\r\n- **Updates** from the [program](https://x.y/z) itself,\r\n  with `notes`\r\n* Second\r\n\r\nThanks!\r\n",
            "assets": [{
                "name": "charmillion.exe", "size": 3000000, "digest": "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD",
                "url": "https://api.github.com/repos/leovonzroberto-commits/charmillion/releases/assets/1",
                "browser_download_url": "https://github.com/leovonzroberto-commits/charmillion/releases/download/v0.3.0/charmillion.exe",
            }],
        });
        change(&mut v);
        read(&v.to_string())
    }

    #[test]
    fn versions() {
        let v = |s| Version::parse(s);
        assert_eq!(v("v0.2.10"), Some(Version(0, 2, 10, 0)));
        assert!(v("0.2.10") > v("0.2.9") && v("1.0.0") > v("0.99.99"));
        for bad in ["", "v", "1.2", "1.2.3.4.5", "1.2.3.", "0.3.0-beta", "1.+2.3", "1.2.99999999999"] {
            assert_eq!(v(bad), None, "{bad}");
        }
        assert_eq!(v("1.6.0.1").map(|v| v.to_string()).as_deref(), Some("1.6.0.1"));
        assert!(v("1.6.0") < v("1.6.0.1") && v("1.6.0.1") < v("1.6.0.2") && v("1.6.0.9") < v("1.6.1"));
        assert_eq!(Version::own().to_string(), VERSION);
    }
    /// No version leaves without its number and its notes.
    #[test]
    fn every_version_has_notes() {
        let all = history();
        assert_eq!(all[0].version, Version::own());
        assert_eq!(all.len(), include_str!("notas.md").matches("\n## ").count());
        assert!(all.windows(2).all(|w| w[0].version > w[1].version));
        assert!(all.iter().all(|p| !p.date.is_empty() && p.notes.iter().any(|n| matches!(n, Note::Item(_)))));
        assert_eq!(Release::here().unwrap().notes, all[0].notes);
    }
    #[test]
    fn a_release() {
        let r = answer(|_| {}).unwrap();
        assert_eq!((r.version, r.size), (Version(0, 3, 0, 0), 3_000_000));
        assert!(r.sum.starts_with("ba7816bf"));
        assert_eq!(r.notes, [Note::Head("New".into()), Note::Item("Updates from the program itself, with notes".into()), Note::Item("Second".into()), Note::Text("Thanks!".into())]);
    }
    #[test]
    fn the_newest_of_all() {
        let one = |tag: &str, beta: bool| {
            serde_json::json!({
                "tag_name": tag, "draft": false, "prerelease": beta, "html_url": format!("https://github.com/{REPO}/releases/tag/{tag}"), "body": "- x",
                "assets": [{"name": "charmillion.exe", "size": 3, "digest": format!("sha256:{}", "a".repeat(64)),
                    "url": format!("https://api.github.com/repos/{REPO}/releases/assets/1"), "browser_download_url": format!("https://github.com/{REPO}/releases/download/{tag}/charmillion.exe")}],
            })
        };
        let of = |v: &[Value]| newest(&Value::from(v.to_vec()).to_string()).map(|r| r.version.to_string());
        assert_eq!(of(&[one("v1.6.1", false), one("v1.6.1.2", false), one("v1.6.1.1", false), one("v1.5.0", false)]).as_deref(), Some("1.6.1.2"));
        assert_eq!(of(&[one("v1.6.1.2", false), one("v1.6.2", false), one("v2.0.0", true)]).as_deref(), Some("1.6.2"));
        assert_eq!(of(&[]), None);
        assert_eq!(newest(r#"{"message": "Not Found"}"#), None);
    }
    /// Whatever cannot be checked, or comes from somewhere else, is not offered.
    #[test]
    fn not_a_release() {
        assert_eq!(answer(|v| v["prerelease"] = true.into()), None);
        assert_eq!(answer(|v| v["assets"][0]["name"] = "smooth-arm64.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = Value::Null), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = "sha256:12".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["size"] = (1u64 << 40).into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "https://github.com/leovonzroberto-commits/charmillion-shell/releases/download/v0.3.0/charmillion.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "http://github.com/leovonzroberto-commits/charmillion/releases/download/v0.3.0/charmillion.exe".into()), None);
        assert_eq!(read(r#"{"message": "Not Found"}"#), None);
    }
    #[test]
    fn told_once() {
        let mut m = Memory::default();
        assert!(m.tell(Version(0, 3, 0, 0)) && !m.tell(Version(0, 3, 0, 0)) && !m.tell(Version(0, 2, 9, 0)) && m.tell(Version(0, 3, 1, 0)));
    }
    #[test]
    fn after_an_update() {
        let mut m = Memory::default();
        // The very first start is no update.
        assert_eq!(m.begin(Version(0, 2, 0, 0)), None);
        assert_eq!(m.begin(Version(0, 3, 0, 0)), Some(News::Updated));
        assert_eq!(m.begin(Version(0, 3, 0, 0)), None);
        // Back to an old one by hand.
        assert_eq!(m.begin(Version(0, 2, 0, 0)), None);
        m.failed = "0.3.1".into();
        assert_eq!(m.begin(Version(0, 2, 0, 0)), Some(News::Failed("0.3.1".into())));
        assert_eq!(m.begin(Version(0, 2, 0, 0)), None);
    }
}
