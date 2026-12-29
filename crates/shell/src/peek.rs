//! A look into a file: read it off the thread of the interface, show it, go on to the next one.
use crate::app::App;
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_compose::Bitmap;
use smooth_core::files::group;
use smooth_core::office::{self, Zip};
use smooth_platform::image::{self, Pixels};
use smooth_platform::{apps, explorer, util, wins};
use std::path::Path;

/// What a thread found in a file.
pub enum Found {
    Picture(Pixels, u32),
    Text(String),
    Sheet(office::Table),
    List(Vec<String>),
    Nothing(String),
}
/// Nothing larger than this is read as a whole.
const MOST: u64 = 60 << 20;

fn look(path: &str, page: u32) -> Found {
    let nothing = |s: &str| Found::Nothing(s.into());
    let p = Path::new(path);
    let Ok(m) = p.metadata() else { return nothing("Não consegui ler este arquivo") };
    if m.is_dir() {
        let mut v: Vec<(bool, String)> = std::fs::read_dir(p).into_iter().flatten().flatten().take(2000).map(|e| (!e.path().is_dir(), e.file_name().to_string_lossy().into_owned())).filter(|e| e.1 != "desktop.ini").collect();
        v.sort_by_key(|x| (x.0, x.1.to_lowercase()));
        return if v.is_empty() { nothing("Pasta vazia") } else { Found::List(v.into_iter().map(|(file, n)| if file { n } else { format!("{n}\\") }).collect()) };
    }
    let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let end = name.rsplit_once('.').map_or("", |e| e.1);
    let small = m.len() <= MOST;
    let read = || std::fs::read(p).ok();
    let start = || {
        use std::io::Read;
        let mut b = vec![];
        std::fs::File::open(p).ok()?.take(300_000).read_to_end(&mut b).ok()?;
        Some(b)
    };
    let found = match end {
        "pdf" => explorer::page(path, page, 1500).ok().map(|(p, n)| Found::Picture(p, n)),
        "xlsx" | "xlsm" if small => read().and_then(|b| office::sheet(&b, page as usize)).map(|t| Found::Sheet(t)),
        "docx" if small => read().and_then(|b| office::words(&b)).filter(|s| !s.trim().is_empty()).map(|s| Found::Text(s)),
        "csv" | "tsv" => start().map(|b| Found::Sheet(office::csv(&office::text(&b)))),
        "zip" if small => read().and_then(|b| Zip::open(&b).map(|z| z.parts.iter().take(2000).map(|p| p.0.replace('/', "\\")).collect::<Vec<_>>())).filter(|v| !v.is_empty()).map(|v| Found::List(v)),
        "txt" | "md" | "log" | "json" | "xml" | "ini" | "toml" | "yaml" | "yml" | "html" | "htm" | "css" | "js" | "ts" | "py" | "rs" | "bat" | "cmd" | "ps1" | "sql" | "srt" | "ofx" | "url" => start().map(|b| Found::Text(office::text(&b))),
        _ if group(&name, false) == "Imagens" => image::load(path, 2200).ok().map(|p| Found::Picture(p, 1)),
        _ => None,
    };
    // Many programs leave a picture of what is in their files.
    let picture = || if matches!(end, "exe" | "msi" | "lnk" | "bat") { None } else { apps::preview(path, 1024).filter(|p| p.w.max(p.h) > 300).map(|p| Found::Picture(p, 1)) };
    found.or_else(picture).unwrap_or_else(|| nothing("Este tipo de arquivo não tem prévia"))
}

impl App {
    /// Show what is in a file. `all`: those to go through from there.
    pub fn peek(&mut self, path: String, all: Vec<String>) {
        use std::os::windows::fs::MetadataExt;
        let m = std::fs::metadata(&path).ok();
        // Written in units of 100 nanoseconds since 1601.
        let time = m.as_ref().map_or(0, |m| util::to_local((m.last_write_time() / 10_000_000) as i64 - 11_644_473_600));
        let from = match self.panel() {
            Some(What::Peek) => self.st.peek.as_ref().and_then(|p| p.from.clone()),
            Some(w @ (What::Files | What::Folder(_))) => Some(w.clone()),
            _ => None,
        };
        let name = path.trim_end_matches('\\').rsplit('\\').next().unwrap_or(&path).to_string();
        let folder = m.as_ref().is_some_and(|m| m.is_dir());
        self.st.peek = Some(Peek { name, folder, size: m.map_or(0, |m| m.len()), time, page: 0, pages: 1, look: Look::Wait, from, all, path });
        self.dirty |= topic::VIEW;
        self.peek_read();
        if self.panel() != Some(&What::Peek) {
            self.open(What::Peek, None, None);
        }
    }
    fn peek_read(&self) {
        let Some(p) = &self.st.peek else { return };
        let (path, page, link) = (p.path.clone(), p.page, self.link.clone());
        util::thread("peek", move || {
            let f = look(&path, page);
            link.send(Msg::Peeked(path, page, f));
        });
    }
    pub fn peeked(&mut self, path: String, page: u32, f: Found) {
        // Somebody may have gone on already.
        let Some(p) = self.st.peek.as_mut().filter(|p| p.path == path && p.page == page) else { return };
        match f {
            Found::Picture(b, pages) => {
                p.look = Look::Picture(Bitmap::new(b.w, b.h, b.bgra));
                p.pages = pages.max(1);
            }
            Found::Sheet(t) => {
                p.pages = t.names.len().max(1) as u32;
                p.look = Look::Sheet(t);
            }
            Found::Text(s) => p.look = Look::Text(s),
            Found::List(v) => p.look = Look::List(v),
            Found::Nothing(s) => p.look = Look::Nothing(s),
        }
        self.dirty |= topic::VIEW;
    }
    pub fn peek_page(&mut self, n: u32) {
        let Some(p) = self.st.peek.as_mut().filter(|p| n < p.pages && n != p.page) else { return };
        p.page = n;
        self.peek_read();
    }
    pub fn peek_next(&mut self, by: isize) {
        let Some(p) = self.st.peek.as_ref().filter(|p| p.all.len() > 1) else { return };
        let at = p.all.iter().position(|x| *x == p.path).unwrap_or(0) as isize;
        let next = p.all[(at + by).rem_euclid(p.all.len() as isize) as usize].clone();
        let all = p.all.clone();
        self.peek(next, all);
    }
    /// Back to where the file was found.
    pub fn peek_close(&mut self) {
        let from = self.st.peek.as_ref().and_then(|p| p.from.clone());
        let before = self.before;
        match from {
            Some(w) => {
                self.close(false);
                self.before = before;
                self.open(w, None, None);
            }
            None => self.close(true),
        }
        // A picture of a page is large.
        self.st.peek = None;
    }
    /// Space in Explorer: what is selected there, if it is about files at all.
    pub fn peek_there(&mut self) {
        if self.st.peek.is_some() && self.panel() == Some(&What::Peek) {
            return self.peek_close();
        }
        let link = self.link.clone();
        util::thread("peek", move || {
            let h = wins::foreground();
            if !explorer::on_files(h) {
                return;
            }
            let Some(p) = explorer::selected(h) else { return };
            // Its neighbours, in the order of their names.
            let mut all: Vec<String> = Path::new(&p).parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().take(3000).filter(|e| e.file_type().is_ok_and(|t| t.is_file())).map(|e| e.path().to_string_lossy().into_owned()).filter(|n| !n.to_lowercase().ends_with("desktop.ini")).collect();
            all.sort_by_key(|n| n.to_lowercase());
            link.send(Msg::Peek(p, all));
        });
    }
    /// Space in our own window of files: what the pointer or the keyboard is on.
    pub fn peek_here(&mut self) -> bool {
        let Some((n, slot)) = self.front() else { return false };
        let place = self.focus.filter(|f| f.1 == slot).map(|f| f.2).or(self.hover.filter(|h| h.1 == slot).and_then(|h| h.2));
        let Some(act) = place.and_then(|p| Some(self.screens[n].surface(slot)?.page.spot(p)?.act.clone())) else { return false };
        let path = match (act, self.panel()) {
            (Act::Url(p), _) if p.contains(":\\") => p,
            (Act::Files(p), Some(What::Files)) if p.contains(":\\") => p,
            _ => return false,
        };
        let all = match self.panel() {
            Some(What::Files) => crate::views::files::shown(&self.st).iter().filter(|e| !e.folder).map(|e| e.path.clone()).collect(),
            _ => vec![],
        };
        self.focus = None;
        self.peek(path, all);
        true
    }
}
