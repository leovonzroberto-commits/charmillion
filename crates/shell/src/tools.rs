//! What can be done with a file without any other program: smaller photos, other formats, PDF files in one.
//! The original is never touched; what is new lies next to it.
use crate::app::App;
use crate::jobs::Msg;
use crate::state::*;
use smooth_core::pdf::{self, Fault};
use smooth_platform::image;
use std::path::{Path, PathBuf};

/// Large enough for any screen, small enough for any chat.
const SMALLER: u32 = 1600;
const PHOTOS: [&str; 9] = ["jpg", "jpeg", "png", "webp", "bmp", "heic", "heif", "tif", "tiff"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    Shrink,
    Jpg,
    Png,
    /// This photo, and others that can be added, as one PDF file.
    Album,
    Join,
}
fn ending(p: &str) -> String {
    Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
/// What there is for this file.
pub fn of(path: &str) -> Vec<(Tool, &'static str)> {
    let e = ending(path);
    if e == "pdf" {
        return vec![(Tool::Join, "Juntar com outros PDFs…")];
    }
    if !PHOTOS.contains(&e.as_str()) {
        return vec![];
    }
    let mut v = vec![(Tool::Shrink, "Diminuir foto")];
    if !matches!(e.as_str(), "jpg" | "jpeg") {
        v.push((Tool::Jpg, "Converter para JPG"));
    }
    if e != "png" {
        v.push((Tool::Png, "Converter para PNG"));
    }
    v.push((Tool::Album, "Fazer PDF com fotos…"));
    v
}
fn unused(like: &str, add: &str, ending: &str) -> PathBuf {
    let p = Path::new(like);
    let (dir, stem) = (p.parent().unwrap_or(Path::new("")), p.file_stem().unwrap_or_default().to_string_lossy());
    crate::files::unused(dir, &format!("{stem}{add}"), ending)
}
fn name(p: &str) -> String {
    Path::new(p).file_name().unwrap_or_default().to_string_lossy().into_owned()
}
fn kb(n: u64) -> String {
    if n < 1_000_000 { format!("{} KB", (n / 1000).max(1)) } else { format!("{:.1} MB", n as f64 / 1e6).replace('.', ",") }
}

type Made = Result<(PathBuf, String), String>;
fn work(t: Tool, path: &str) -> Option<Made> {
    let unreadable = |p: &str| format!("Não consegui abrir {}", name(p));
    let save = |to: PathBuf, v: Vec<u8>, said: String| std::fs::write(&to, v).map(|_| (to, said)).map_err(|_| "Não consegui salvar nesta pasta".to_string());
    Some(match t {
        Tool::Shrink => {
            let was = std::fs::metadata(path).map_or(0, |m| m.len());
            image::photo(path, SMALLER).and_then(|p| image::jpeg(&p, 0.82)).map_err(|_| unreadable(path)).and_then(|v| {
                let n = v.len() as u64;
                if was > 0 && n >= was {
                    return Err("Esta foto já é pequena".into());
                }
                save(unused(path, " (menor)", ".jpg"), v, format!("De {} para {}", kb(was), kb(n)))
            })
        }
        Tool::Jpg => image::photo(path, 0).and_then(|p| image::jpeg(&p, 0.92)).map_err(|_| unreadable(path)).and_then(|v| save(unused(path, "", ".jpg"), v, "Convertida para JPG".into())),
        Tool::Png => {
            let to = unused(path, "", ".png");
            image::photo(path, 0).map_err(|_| unreadable(path)).and_then(|p| image::save_png(&to, &p).map(|_| (to, "Convertida para PNG".to_string())).map_err(|_| "Não consegui salvar nesta pasta".to_string()))
        }
        Tool::Album => {
            // Nobody has to add another one.
            let v = with(path, crate::pick::files("Escolha mais fotos, ou cancele para usar só esta", "*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.heic;*.heif;*.tif;*.tiff", path));
            let all: Result<Vec<_>, String> = v.iter().map(|p| image::photo(p, 2400).and_then(|x| Ok((image::jpeg(&x, 0.85)?, x.w, x.h))).map_err(|_| unreadable(p))).collect();
            all.and_then(|a| pdf::album(&a).map_err(|_| "Não consegui montar o PDF".to_string())).and_then(|b| save(unused(path, "", ".pdf"), b, match v.len() { 1 => "PDF com 1 foto".into(), n => format!("PDF com {n} fotos") }))
        }
        Tool::Join => {
            let more = crate::pick::files("Escolha os PDFs para juntar com este", "*.pdf", path);
            let v = with(path, more);
            if v.len() < 2 {
                return None;
            }
            let read: Result<Vec<_>, String> = v.iter().map(|p| std::fs::read(p).map_err(|_| unreadable(p))).collect();
            read.and_then(|f| {
                pdf::join(&f).map_err(|e| match e {
                    Fault::Locked(n) => format!("{} tem senha", name(&v[n])),
                    Fault::Broken(n) => unreadable(&v[n]),
                    Fault::Other => "Não consegui montar o PDF".into(),
                })
            })
            .and_then(|(b, pages)| save(unused(path, " (junto)", ".pdf"), b, format!("{} arquivos, {pages} páginas", v.len())))
        }
    })
}
/// The one that was clicked first, the others by their names.
fn with(first: &str, mut more: Vec<String>) -> Vec<String> {
    more.retain(|p| !p.eq_ignore_ascii_case(first));
    more.sort_by(|a, b| pdf::in_order(&name(a), &name(b)));
    more.insert(0, first.to_string());
    more
}

impl App {
    pub fn tool(&mut self, t: Tool, path: String) {
        let asks = matches!(t, Tool::Album | Tool::Join);
        // The window that asks would open behind ours.
        self.close(false);
        if !asks {
            self.say("Só um instante", &name(&path));
        }
        let link = self.link.clone();
        // Files made by others may be nested deeply.
        let r = std::thread::Builder::new().name("tool".into()).stack_size(16 << 20).spawn(move || {
            smooth_platform::util::com();
            let made = std::panic::catch_unwind(|| work(t, &path)).unwrap_or(Some(Err("Este arquivo tem algo que não entendi".into())));
            if let Some(m) = made {
                link.send(Msg::Made(m.map(|(p, s)| (p.to_string_lossy().into_owned(), s))));
            }
        });
        if r.is_err() {
            self.say("Não consegui agora", "Tente de novo");
        }
    }
    pub fn made(&mut self, m: Result<(String, String), String>) {
        match m {
            Ok((p, s)) => {
                self.say_to(&s, &format!("{}. Clique para ver", name(&p)), To::Show(p));
                self.look_into();
            }
            Err(s) => self.say("Não deu certo", &s),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_file_has_its_tools() {
        let t = |p: &str| of(p).into_iter().map(|t| t.0).collect::<Vec<_>>();
        assert_eq!(t("C:\\a.PDF"), [Tool::Join]);
        assert_eq!(t("C:\\a.jpg"), [Tool::Shrink, Tool::Png, Tool::Album]);
        assert_eq!(t("C:\\a.heic"), [Tool::Shrink, Tool::Jpg, Tool::Png, Tool::Album]);
        assert!(t("C:\\a.xlsx").is_empty() && t("C:\\pdf").is_empty());
        assert_eq!(with("b.pdf", vec!["n 10.pdf".into(), "B.PDF".into(), "n 2.pdf".into()]), ["b.pdf", "n 2.pdf", "n 10.pdf"]);
        assert_eq!((kb(400), kb(812_000), kb(3_460_000)), ("1 KB".into(), "812 KB".into(), "3,5 MB".into()));
    }
}
