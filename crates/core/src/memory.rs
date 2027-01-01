//! What takes up memory without being used, in the order in which it is worth doing something about it.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prog {
    pub exe: String,
    pub name: String,
    pub memory: u64,
    /// Of all processors together, 0–1.
    pub cpu: f32,
    pub pids: Vec<u32>,
    pub windows: usize,
    /// It does not answer any more.
    pub hung: bool,
    /// In front now, or playing something.
    pub busy: bool,
    /// How long ago it was last in front, in seconds.
    pub idle: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Hung,
    /// Open, but not used for a while.
    Idle,
    Open,
    /// Without any window.
    Back,
}
/// From when on something counts as not used.
pub const IDLE: i64 = 20 * 60;
/// Less than this is not worth a line.
pub const LEAST: u64 = 60 << 20;

impl Prog {
    pub fn group(&self) -> Group {
        match () {
            _ if self.hung => Group::Hung,
            _ if self.windows == 0 => Group::Back,
            _ if !self.busy && self.idle >= IDLE && self.cpu < 0.05 => Group::Idle,
            _ => Group::Open,
        }
    }
}
fn dir(exe: &str) -> String {
    exe.rsplit_once('\\').map_or(String::new(), |d| format!("{}\\", d.0.to_lowercase()))
}
/// Part of Windows, or of so many programs that nobody can say whose it is.
pub fn off_limits(exe: &str) -> bool {
    let e = exe.to_lowercase();
    !e.contains(":\\") || e[1..].starts_with(":\\windows\\") || ["\\msedgewebview2.exe", "\\msmpeng.exe", "\\charmillion.exe"].iter().any(|n| e.ends_with(n)) || e.contains("\\windows defender")
}
/// Helpers go with the program they belong to; what is left is sorted, the largest first, and the small ones go.
pub fn tidy(v: Vec<Prog>) -> Vec<Prog> {
    let (mut open, back): (Vec<Prog>, Vec<Prog>) = v.into_iter().partition(|p| p.windows > 0);
    let mut alone = vec![];
    for b in back {
        let d = dir(&b.exe);
        // `C:\Program Files\` itself is nobody's home.
        match open.iter_mut().find(|o| dir(&o.exe).matches('\\').count() > 2 && d.starts_with(&dir(&o.exe))) {
            Some(o) => {
                o.memory += b.memory;
                o.cpu += b.cpu;
            }
            None => alone.push(b),
        }
    }
    open.extend(alone);
    open.retain(|p| p.hung || p.memory >= LEAST);
    open.sort_by_key(|p| (p.group(), std::cmp::Reverse(p.memory)));
    open
}
/// `1,4 GB`, `320 MB`.
pub fn size(bytes: u64) -> String {
    let mb = bytes as f64 / (1u64 << 20) as f64;
    if mb >= 1000.0 { format!("{:.1} GB", mb / 1024.0).replace('.', ",") } else { format!("{mb:.0} MB") }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(exe: &str, mb: u64, windows: usize, idle: i64) -> Prog {
        Prog { exe: exe.into(), memory: mb << 20, windows, idle, ..Default::default() }
    }
    #[test]
    fn what_is_not_used_comes_first() {
        let v = tidy(vec![
            p(r"C:\Program Files\A\a.exe", 300, 2, 10),
            p(r"C:\Program Files\B\b.exe", 200, 1, IDLE),
            p(r"C:\Program Files\B\help\h.exe", 100, 0, 0),
            p(r"C:\Program Files\C\c.exe", 900, 0, 0),
            p(r"C:\Program Files\D\d.exe", 20, 0, 0),
            Prog { hung: true, ..p(r"C:\E\e.exe", 5, 1, 0) },
        ]);
        assert_eq!(v.iter().map(|x| (x.group(), x.memory >> 20)).collect::<Vec<_>>(), [(Group::Hung, 5), (Group::Idle, 300), (Group::Open, 300), (Group::Back, 900)]);
    }
    #[test]
    fn what_plays_or_works_is_not_idle() {
        assert_eq!(Prog { busy: true, ..p("x", 100, 1, 9999) }.group(), Group::Open);
        assert_eq!(Prog { cpu: 0.2, ..p("x", 100, 1, 9999) }.group(), Group::Open);
    }
    #[test]
    fn windows_itself_is_left_alone() {
        for e in [r"C:\Windows\explorer.exe", r"D:\WINDOWS\System32\svchost.exe", r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\1\msedgewebview2.exe", "Registry", "", r"C:\x\Charmillion.exe"] {
            assert!(off_limits(e), "{e}");
        }
        assert!(!off_limits(r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
    }
    #[test]
    fn sizes_are_short() {
        assert_eq!([size(320 << 20), size(1434 << 20), size(1010 << 20)], ["320 MB", "1,4 GB", "1,0 GB"]);
    }
}
