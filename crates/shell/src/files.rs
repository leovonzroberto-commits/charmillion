//! What the file manager does with the disk. Everything slow happens on threads of its own, and whatever
//! could lose something is left to Windows, with its questions, its recycle bin and its undo.
use crate::app::App;
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_platform::{clipboard, stats, util};
use windows::core::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::UI::Shell::*;

fn known() -> Vec<(Place, String)> {
    let ids = [
        (Place::Desktop, FOLDERID_Desktop),
        (Place::Documents, FOLDERID_Documents),
        (Place::Downloads, FOLDERID_Downloads),
        (Place::Pictures, FOLDERID_Pictures),
        (Place::Videos, FOLDERID_Videos),
        (Place::Music, FOLDERID_Music),
    ];
    ids.into_iter().filter_map(|(p, id)| Some((p, unsafe { SHGetKnownFolderPath(&id, KNOWN_FOLDER_FLAG(0), None) }.map(util::take).ok()?))).collect()
}
fn read(dir: &str) -> std::result::Result<Vec<Entry>, String> {
    let mut v = vec![];
    for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        use std::os::windows::fs::MetadataExt;
        let Ok(m) = e.metadata() else { continue };
        let path = e.path().to_string_lossy().into_owned();
        let secret = m.file_attributes() & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0;
        // What is in one of our folders is only out of sight on the desktop, not here.
        if secret && !crate::tuck::is_ours(&path) {
            continue;
        }
        v.push(Entry { name: e.file_name().to_string_lossy().into_owned(), folder: m.is_dir() || std::path::Path::new(&path).is_dir(), size: m.len(), time: m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| util::to_local(d.as_secs() as i64)), path });
    }
    v.sort_by_cached_key(|e| (!e.folder, smooth_core::voice::plain(&e.name)));
    Ok(v)
}
/// Look through the folders of the user ourselves: the index of Windows leaves out what is hidden, and much else.
/// Stops after `max` of them or a while.
pub fn walk(max: usize, mut want: impl FnMut(&str) -> bool) -> Vec<smooth_platform::files::Hit> {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(2500);
    let mut todo: std::collections::VecDeque<(String, u8)> = known().into_iter().map(|p| (p.1, 0)).collect();
    let mut out: Vec<smooth_platform::files::Hit> = vec![];
    while let Some((dir, deep)) = todo.pop_front() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if out.len() >= max || std::time::Instant::now() > end {
                return out;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            let folder = e.file_type().is_ok_and(|t| t.is_dir());
            let path = e.path().to_string_lossy().into_owned();
            if name.starts_with(['.', '~', '$']) || name == "desktop.ini" || name == "node_modules" {
                continue;
            }
            if want(&name) {
                out.push(smooth_platform::files::Hit { name, path: path.clone(), folder });
            }
            if folder && deep < 5 {
                todo.push_back((path, deep + 1));
            }
        }
    }
    out
}
/// Copy or put in the recycle bin the way Explorer does it.
fn operate(what: u32, from: &[String], to: Option<&str>) {
    let list = |v: &[String]| -> Vec<u16> { v.iter().flat_map(|s| s.encode_utf16().chain([0])).chain([0]).collect() };
    let (from, to) = (list(from), to.map(|t| list(&[t.to_string()])));
    let mut op = SHFILEOPSTRUCTW { wFunc: what, pFrom: PCWSTR(from.as_ptr()), pTo: to.as_ref().map_or(PCWSTR::null(), |t| PCWSTR(t.as_ptr())), ..Default::default() };
    op.fFlags = (FOF_ALLOWUNDO.0 | FOF_RENAMEONCOLLISION.0) as u16;
    unsafe {
        let _ = SHFileOperationW(&mut op);
    }
}

/// A name nobody has yet: `x.zip`, `x (2).zip`.
pub fn unused(dir: &std::path::Path, stem: &str, ending: &str) -> std::path::PathBuf {
    (1..1000).map(|n| dir.join(if n == 1 { format!("{stem}{ending}") } else { format!("{stem} ({n}){ending}") })).find(|p| !p.exists()).unwrap_or_else(|| dir.join(format!("{stem}{ending}")))
}
/// Into the recycle bin with them.
pub fn to_bin(v: &[String]) {
    operate(FO_DELETE, v, None);
}

impl App {
    pub fn places(&mut self) -> Vec<(Place, String)> {
        if self.st.files.places.is_empty() {
            self.st.files.places = known();
        }
        self.st.files.places.clone()
    }
    /// The folder this leads to, if ours is to show it.
    pub fn folder_of(&self, to: &str) -> Option<String> {
        if !self.st.cfg.desk.files {
            return None;
        }
        let place = match to.strip_prefix("shell:") {
            Some("Desktop") => Place::Desktop,
            Some("Personal") => Place::Documents,
            Some("Downloads") => Place::Downloads,
            Some("My Pictures") => Place::Pictures,
            Some("My Video") => Place::Videos,
            Some("My Music") => Place::Music,
            _ => return (to.contains(":\\") && std::path::Path::new(to).is_dir()).then(|| to.to_string()),
        };
        known().into_iter().find(|p| p.0 == place).map(|p| p.1)
    }
    /// Open the file manager at a folder, or go there if it is open.
    pub fn files_at(&mut self, dir: Option<String>, back: bool) {
        if self.st.files.places.is_empty() {
            self.st.files.places = known();
        }
        let home = || self.st.files.places.first().map_or("C:\\".to_string(), |p| p.1.clone());
        let dir = dir.or(Some(self.st.files.dir.clone()).filter(|d| !d.is_empty())).unwrap_or_else(home);
        let f = &mut self.st.files;
        if !back && !f.dir.is_empty() && f.dir != dir {
            f.back.push(f.dir.clone());
        }
        if f.dir != dir {
            f.list.clear();
        }
        (f.dir, f.loading, f.error) = (dir, true, None);
        self.st.drafts.remove(&Field::Find);
        self.st.files.renaming = None;
        self.look_into();
        if self.panel() != Some(&What::Files) {
            self.open(What::Files, None, None);
        }
        self.dirty |= topic::VIEW;
    }
    /// Folders for everything that lies on the desktop, by kind. Nothing is moved. Returns how many things that were.
    pub fn tidy_desktop(&mut self) -> usize {
        use smooth_core::files::{group, rank, OTHER};
        let kept: Vec<String> = self.st.cfg.desk.folders.iter().flat_map(|f| &f.items).map(|i| i.to_lowercase()).collect();
        let mut by: std::collections::BTreeMap<(usize, &str), Vec<String>> = Default::default();
        for p in crate::tuck::desktop() {
            let name = p.rsplit('\\').next().unwrap_or(&p).to_string();
            if crate::tuck::hidden(&p) || kept.contains(&p.to_lowercase()) {
                continue;
            }
            let g = group(&name, std::path::Path::new(&p).is_dir());
            by.entry((rank(g), g)).or_default().push(p);
        }
        // One of a kind is no reason for a folder of its own.
        let alone: Vec<String> = by.iter_mut().filter(|(k, v)| v.len() < 2 && k.1 != OTHER).flat_map(|(_, v)| std::mem::take(v)).collect();
        if !alone.is_empty() {
            by.entry((rank(OTHER), OTHER)).or_default().extend(alone);
        }
        by.retain(|_, v| !v.is_empty());
        let n = by.values().map(Vec::len).sum();
        if n > 0 {
            self.set(|c| {
                (c.desk.on, c.desk.tuck) = (true, true);
                for ((_, name), v) in by {
                    c.desk.put(name, v);
                }
            });
        }
        n
    }
    /// What has come to the desktop goes into the folder of its kind. Only if there is one, and not while it may still be in use.
    pub fn tidy_new(&mut self) {
        let desk = &self.st.cfg.desk;
        if !desk.auto || !desk.on || self.run.hands_off {
            return;
        }
        let kept: Vec<String> = desk.folders.iter().flat_map(|f| &f.items).map(|i| i.to_lowercase()).collect();
        let resting = |p: &str| std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 120));
        let mut new: Vec<(&'static str, String)> = vec![];
        for p in crate::tuck::desktop() {
            let name = p.rsplit('\\').next().unwrap_or(&p);
            if name == "desktop.ini" || name.starts_with("~$") || kept.contains(&p.to_lowercase()) || crate::tuck::hidden(&p) {
                continue;
            }
            let g = smooth_core::files::group(name, std::path::Path::new(&p).is_dir());
            let open = smooth_core::tuck::is_open(&p, self.st.wins.iter().map(|w| w.title.as_str()));
            if desk.folders.iter().any(|f| f.name == g) && !open && resting(&p) {
                new.push((g, p));
            }
        }
        if let Some((g, p)) = new.first().cloned() {
            let (n, name) = (new.len(), self.st.app_name(&p));
            self.set(|c| new.into_iter().for_each(|(g, p)| c.desk.put(g, [p])));
            if n == 1 {
                self.say(&format!("Guardado em {g}"), &name);
            } else {
                self.say("Tela organizada", &format!("{n} itens guardados nas pastas"));
            }
        }
    }
    pub fn look_into(&self) {
        let (dir, tell) = (self.st.files.dir.clone(), self.link_files());
        util::thread("files", move || {
            let v = read(&dir);
            tell(Msg::Listed(dir, v, stats::disks()));
        });
    }
    pub fn listed(&mut self, dir: String, v: std::result::Result<Vec<Entry>, String>, disks: Vec<stats::Disk>) {
        let f = &mut self.st.files;
        f.disks = disks;
        if f.dir == dir {
            f.loading = false;
            match v {
                Ok(v) => f.list = v,
                Err(e) => f.error = Some(e),
            }
        }
        self.dirty |= topic::VIEW;
    }
    pub fn files_up(&mut self) {
        let up = std::path::Path::new(&self.st.files.dir).parent().map(|p| p.to_string_lossy().into_owned());
        if up.is_some() {
            self.files_at(up, false);
        }
    }
    pub fn files_back(&mut self) {
        if let Some(d) = self.st.files.back.pop() {
            self.files_at(Some(d), true);
        }
    }
    /// Do something in the folder on show, then look at it again.
    fn in_folder(&self, f: impl FnOnce(&str) + Send + 'static) {
        let (dir, tell) = (self.st.files.dir.clone(), self.link_files());
        util::thread("files", move || {
            f(&dir);
            let v = read(&dir);
            tell(Msg::Listed(dir, v, stats::disks()));
        });
    }
    pub fn files_new(&self) {
        self.in_folder(|dir| {
            let name = |n: u32| std::path::Path::new(dir).join(if n == 1 { "Nova pasta".to_string() } else { format!("Nova pasta ({n})") });
            if let Some(p) = (1..100).map(name).find(|p| !p.exists()) {
                let _ = std::fs::create_dir(p);
            }
        });
    }
    pub fn files_paste(&mut self) {
        match clipboard::read(0) {
            // Windows knows whether they were cut or copied.
            Some(clipboard::Clip::Files(_)) => {
                let dir = self.st.files.dir.clone();
                self.file_verb("paste", dir)
            }
            _ => self.say("Nada para colar", "Copie um arquivo primeiro"),
        }
    }
    /// One of the things Windows can do with a file, or the menu with all of them.
    pub fn file_verb(&mut self, verb: &'static str, path: String) {
        use smooth_platform::shellmenu::{ask, RENAME};
        if self.run.hands_off {
            return;
        }
        if crate::tuck::is_ours(&path) {
            self.st.using.push((path.clone(), std::time::Instant::now()));
        }
        if verb == smooth_platform::shellmenu::OPEN_WITH {
            self.close(false);
        }
        let (dark, tell, link) = (self.st.pal.dark, self.link_files(), self.link_files());
        let dir = self.st.files.dir.clone();
        util::thread("file menu", move || {
            if ask(verb, &path, dark, || link(Msg::Elsewhere)) == Some(RENAME) {
                tell(Msg::Rename(path));
            }
            if !dir.is_empty() {
                let v = read(&dir);
                tell(Msg::Listed(dir, v, stats::disks()));
            }
        });
    }
    /// Ask for another name, where the file is on show.
    pub fn rename(&mut self, path: String) {
        let p = std::path::Path::new(&path);
        let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else { return };
        let dir = p.parent().map(|d| d.to_string_lossy().into_owned());
        if self.panel() != Some(&What::Files) || dir.as_ref() != Some(&self.st.files.dir) {
            self.files_at(dir, false);
        }
        self.st.files.renaming = Some(path);
        self.st.drafts.insert(Field::File, smooth_core::edit::TextBox::new(&name));
        self.set_field(Some(Field::File));
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    pub fn rename_done(&mut self, yes: bool) {
        let name = self.st.draft(Field::File).trim().to_string();
        let old = self.st.files.renaming.take();
        self.set_field(None);
        self.dirty |= topic::VIEW;
        let Some(old) = old.filter(|_| yes && !name.is_empty()) else { return };
        if name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
            return self.say("Esse nome não serve", "Não use \\ / : * ? \" < > |");
        }
        let p = std::path::Path::new(&old);
        let new = p.with_file_name(&name).to_string_lossy().into_owned();
        if new == old {
            return;
        }
        if std::path::Path::new(&new).exists() && !new.eq_ignore_ascii_case(&old) {
            return self.say("Já existe um com esse nome", &name);
        }
        // In our folders it goes by its path.
        let (from, to) = (old.clone(), new.clone());
        let kept = self.st.cfg.desk.folders.iter().any(|f| f.items.contains(&old));
        if kept {
            crate::tuck::show(&old);
        }
        let done = std::fs::rename(&old, &new);
        if done.is_ok() && kept {
            self.set(|c| c.desk.folders.iter_mut().flat_map(|f| &mut f.items).filter(|i| **i == from).for_each(|i| i.clone_from(&to)));
        }
        if done.is_err() {
            self.say("Não consegui mudar o nome", "Feche o arquivo se ele estiver aberto e tente de novo");
        }
        self.look_into();
    }
    /// Run something out of sight in the folder of a file, then look at that folder again.
    fn with_powershell(&mut self, title: &str, script: String, good: String) {
        self.say(title, "Aviso quando terminar");
        let (dir, tell, link) = (self.st.files.dir.clone(), self.link_files(), self.link_files());
        util::thread("pack", move || {
            use std::os::windows::process::CommandExt;
            let script = format!("$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; {script}");
            let ok = std::process::Command::new("powershell.exe").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script]).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success());
            link(Msg::Packed(ok.then_some(good)));
            let v = read(&dir);
            tell(Msg::Listed(dir, v, stats::disks()));
        });
    }
    fn unused(dir: &std::path::Path, stem: &str, ending: &str) -> std::path::PathBuf {
        unused(dir, stem, ending)
    }
    pub fn pack(&mut self, path: String) {
        let p = std::path::Path::new(&path);
        let (Some(dir), Some(name)) = (p.parent(), if p.is_dir() { p.file_name() } else { p.file_stem() }) else { return };
        let to = Self::unused(dir, &name.to_string_lossy(), ".zip");
        let q = |s: &str| s.replace('\'', "''");
        let script = format!("Compress-Archive -LiteralPath '{}' -DestinationPath '{}'", q(&path), q(&to.to_string_lossy()));
        self.with_powershell("Compactando…", script, format!("{} pronto", to.file_name().unwrap_or_default().to_string_lossy()));
    }
    pub fn unpack(&mut self, path: String) {
        let p = std::path::Path::new(&path);
        let (Some(dir), Some(stem)) = (p.parent(), p.file_stem()) else { return };
        let to = Self::unused(dir, &stem.to_string_lossy(), "");
        let q = |s: &str| s.replace('\'', "''");
        let script = format!("Expand-Archive -LiteralPath '{}' -DestinationPath '{}'", q(&path), q(&to.to_string_lossy()));
        self.with_powershell("Extraindo…", script, format!("Extraído em {}", to.file_name().unwrap_or_default().to_string_lossy()));
    }
    pub fn recycle(&self, path: String) {
        self.in_folder(move |_| operate(FO_DELETE, &[path], None));
    }
    /// Enter in the search: the first of what is left.
    pub fn find_first(&mut self) -> Option<Act> {
        if self.st.draft(Field::Find).trim().is_empty() {
            return None;
        }
        match self.panel()? {
            What::Files => crate::views::files::first(&self.st).map(|e| if e.folder { Act::Files(e.path.clone()) } else { Act::Url(e.path.clone()) }),
            What::Folder(n) => crate::views::folder::found(&self.st, *n).first().map(|i| crate::views::folder::go(i.1)),
            _ => None,
        }
    }
}
