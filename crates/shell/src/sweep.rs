//! Order in the folder of downloads. Files are moved, never deleted; copies go to the recycle bin, and only when asked to.
use crate::app::{file, App};
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_core::store;
use smooth_core::tidy::{free, plan, twins, Item, Log};
use smooth_platform::util;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hasher};
use std::io::Read;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Files in the cloud that are not on this computer: reading them would bring them all here.
const ELSEWHERE: u32 = 0x1000 | 0x40_0000 | 0x4_0000;
const HIDDEN: u32 = 2 | 4;

fn items(dir: &Path) -> Vec<(Item, bool)> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    all.filter_map(|e| {
        let m = e.metadata().ok()?;
        let a = m.file_attributes();
        // When it came here, even if it was written long ago.
        let time = (m.creation_time().max(m.last_write_time()) / 10_000_000) as i64 - 11_644_473_600;
        (m.is_file() && a & HIDDEN == 0).then(|| (Item { name: e.file_name().to_string_lossy().into_owned(), size: m.len(), time }, a & ELSEWHERE == 0))
    })
    .collect()
}
/// What is in a file, as one number.
fn mark(p: &Path) -> Option<u128> {
    let mut f = std::fs::File::open(p).ok()?;
    let (mut a, mut b) = (DefaultHasher::new(), DefaultHasher::new());
    b.write_u64(0x5bd1_e995);
    let mut buf = vec![0u8; 1 << 18];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            return Some((a.finish() as u128) << 64 | b.finish() as u128);
        }
        a.write(&buf[..n]);
        b.write(&buf[..n]);
    }
}
pub fn look(dir: &str) -> Swept {
    let d = Path::new(dir);
    let all = items(d);
    let list: Vec<Item> = all.iter().map(|i| i.0.clone()).collect();
    let mut sizes: HashMap<u64, usize> = HashMap::new();
    all.iter().filter(|i| i.1 && i.0.size > 0).for_each(|i| *sizes.entry(i.0.size).or_default() += 1);
    // Only what has the size of another one can be the same.
    let marked: Vec<(Item, u128)> = all.iter().filter(|i| i.1 && sizes.get(&i.0.size).is_some_and(|n| *n > 1)).filter_map(|i| Some((i.0.clone(), mark(&d.join(&i.0.name))?))).collect();
    let kinds = plan(&list, util::now(), 0).into_iter().map(|(g, v)| (g, v.len(), list.iter().filter(|i| v.contains(&i.name)).map(|i| i.size).sum())).collect();
    Swept { looked: true, busy: false, kinds, twins: twins(&marked), log: store::load(&file("faxina.json")) }
}
/// Each to the folder of its kind. Returns what was moved.
fn sort(dir: &str, age: i64) -> Vec<(String, String)> {
    let d = Path::new(dir);
    let list: Vec<Item> = items(d).into_iter().map(|i| i.0).collect();
    let mut moved = vec![];
    for (kind, names) in plan(&list, util::now(), age) {
        let to = d.join(kind);
        if std::fs::create_dir_all(&to).is_err() {
            continue;
        }
        for n in names {
            let (from, new) = (d.join(&n), to.join(free(&n, |x| to.join(x).exists())));
            // One that is open stays where it is.
            if std::fs::rename(&from, &new).is_ok() {
                moved.push((from.to_string_lossy().into_owned(), new.to_string_lossy().into_owned()));
            }
        }
    }
    moved
}

impl App {
    fn downloads(&mut self) -> Option<String> {
        self.places().into_iter().find(|p| p.0 == Place::Downloads).map(|p| p.1)
    }
    pub fn sweep_look(&mut self) {
        let Some(dir) = self.downloads() else { return };
        self.st.swept.busy = true;
        self.dirty |= topic::VIEW;
        let link = self.link.clone();
        util::thread("sweep", move || link.send(Msg::Swept(look(&dir), None)));
    }
    /// `age`: only what has been there for so many seconds.
    pub fn sweep_sort(&mut self, age: i64, quiet: bool) {
        let Some(dir) = self.downloads() else { return };
        self.st.swept.busy = true;
        self.dirty |= topic::VIEW;
        let link = self.link.clone();
        util::thread("sweep", move || {
            let moved = sort(&dir, age);
            let n = moved.len();
            if n > 0 {
                let _ = store::save(&file("faxina.json"), &Log { at: util::local_now(), moved });
            }
            let said = match n {
                0 if quiet => None,
                0 => Some(("Downloads já está em ordem".to_string(), String::new())),
                1 => Some(("1 arquivo organizado".to_string(), "Dá para desfazer em Faxina".to_string())),
                n => Some((format!("{n} arquivos organizados"), "Dá para desfazer em Faxina".to_string())),
            };
            link.send(Msg::Swept(look(&dir), said));
        });
    }
    /// Everything back to where it was, unless somebody has moved it on.
    pub fn sweep_undo(&mut self) {
        let Some(dir) = self.downloads() else { return };
        let log = std::mem::take(&mut self.st.swept.log);
        let link = self.link.clone();
        util::thread("sweep", move || {
            let (mut n, mut left) = (0, vec![]);
            for (from, to) in log.moved {
                let back = PathBuf::from(&from);
                let done = back.parent().is_some_and(|d| {
                    let name = back.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    Path::new(&to).exists() && std::fs::rename(&to, d.join(free(&name, |x| d.join(x).exists()))).is_ok()
                });
                if done {
                    n += 1;
                    // The folder goes too if nothing else is in it.
                    if let Some(d) = Path::new(&to).parent() {
                        let _ = std::fs::remove_dir(d);
                    }
                } else if Path::new(&to).exists() {
                    left.push((from, to));
                }
            }
            let _ = store::save(&file("faxina.json"), &Log { at: util::local_now(), moved: left });
            link.send(Msg::Swept(look(&dir), Some((format!("{n} arquivos de volta"), "Estão onde estavam antes".into()))));
        });
    }
    /// Copies go to the recycle bin; the first of each group stays.
    pub fn sweep_twins(&mut self) {
        let Some(dir) = self.downloads() else { return };
        let v = std::mem::take(&mut self.st.swept.twins);
        self.st.swept.busy = true;
        self.dirty |= topic::VIEW;
        let link = self.link.clone();
        util::thread("sweep", move || {
            let d = Path::new(&dir);
            let mut gone = vec![];
            for g in v {
                // Looked at once more: meanwhile one of them may have been changed.
                let Some(keep) = mark(&d.join(&g[0].name)) else { continue };
                gone.extend(g[1..].iter().filter(|i| mark(&d.join(&i.name)) == Some(keep)).map(|i| d.join(&i.name).to_string_lossy().into_owned()));
            }
            let n = gone.len();
            if n > 0 {
                crate::files::to_bin(&gone);
            }
            link.send(Msg::Swept(look(&dir), Some((format!("{n} {} na Lixeira", if n == 1 { "cópia" } else { "cópias" }), "O original de cada um continua em Downloads".into()))));
        });
    }
    pub fn swept(&mut self, s: Swept, said: Option<(String, String)>) {
        self.st.swept = s;
        self.dirty |= topic::VIEW;
        if let Some((a, b)) = said {
            self.say_to(&a, &b, To::Sweep);
        }
    }
    /// Once an hour: sort what has been there for a day. Once a day: tell of copies.
    pub fn sweep_clock(&mut self) {
        let hour = self.st.now.div_euclid(3600);
        if self.swept_at.0 == hour || self.run.hands_off || self.game {
            return;
        }
        let first = self.swept_at.0 == 0;
        self.swept_at.0 = hour;
        if first {
            // Not in the middle of starting.
            return;
        }
        if self.st.cfg.general.sweep {
            self.sweep_sort(86_400, true);
        }
        let day = self.st.today().days();
        if self.st.cfg.general.twins && self.swept_at.1 != day {
            self.swept_at.1 = day;
            let Some(dir) = self.downloads() else { return };
            let link = self.link.clone();
            util::thread("sweep", move || {
                let s = look(&dir);
                let n: usize = s.twins.iter().map(|g| g.len() - 1).sum();
                // One or two are not worth a word.
                let said = (n > 2).then(|| (format!("{n} arquivos repetidos em Downloads"), "Clique para ver quais são".to_string()));
                link.send(Msg::Swept(s, said));
            });
        }
    }
}
