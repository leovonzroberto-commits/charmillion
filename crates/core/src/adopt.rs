//! The program had another name before. What the user has made with it comes along, and nothing is lost on the way.
use std::io;
use std::path::Path;

/// How it was called until 1.0.
pub const OLD: &str = "Horizonte";
/// Its presence tells that everything is here already.
const DONE: &str = "veio-do-horizonte.txt";

/// Whether there is something to bring.
pub fn due(old: &Path, new: &Path) -> bool {
    old.is_dir() && !new.join(DONE).exists() && !new.join("config.toml").exists()
}

/// Bring the data folder. `keep`: the old program stays and needs its own, so it is a copy.
/// `paths` are places that have changed, written inside the files.
pub fn bring(old: &Path, new: &Path, keep: bool, paths: &[(String, String)]) -> io::Result<bool> {
    if !due(old, new) {
        return Ok(false);
    }
    if keep || new.exists() || std::fs::rename(old, new).is_err() {
        copy(old, new, true)?;
    }
    for f in std::fs::read_dir(new)?.flatten().map(|f| f.path()) {
        let ours = f.extension().is_some_and(|e| ["toml", "json", "txt"].iter().any(|x| e == *x));
        if !ours || !f.is_file() {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let now = moved(&text, paths);
        if now != text {
            crate::store::write_atomic(&f, now.as_bytes())?;
        }
    }
    std::fs::write(new.join(DONE), "Dados trazidos do Horizonte.\n")?;
    Ok(true)
}
/// `strict`: every file has to arrive. Deeper down are only pictures and the like, which are made again.
/// What is there already is newer and stays.
fn copy(from: &Path, to: &Path, strict: bool) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)? {
        let f = f?;
        let (a, b) = (f.path(), to.join(f.file_name()));
        if a.is_dir() {
            let _ = copy(&a, &b, false);
        } else if !b.exists() {
            let r = std::fs::copy(&a, &b);
            if strict {
                r?;
            }
        }
    }
    Ok(())
}
/// Paths as they stand in a file: plain, or with every backslash written twice.
fn moved(text: &str, paths: &[(String, String)]) -> String {
    let twice = |s: &str| s.replace('\\', "\\\\");
    paths.iter().fold(text.to_string(), |t, (a, b)| t.replace(&twice(a), &twice(b)).replace(a.as_str(), b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn place(name: &str) -> (PathBuf, PathBuf) {
        let d = std::env::temp_dir().join(format!("charmillion-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (old, new) = (d.join("Horizonte"), d.join("Charmillion"));
        std::fs::create_dir_all(old.join("stash/a")).unwrap();
        std::fs::write(old.join("config.toml"), "w = 'C:\\L\\Horizonte\\temas\\x.jpg'\nv = \"C:\\\\L\\\\Horizonte\\\\temas\\\\y.jpg\"\nmodel = \"horizonte\"").unwrap();
        std::fs::write(old.join("clips.json"), r#"{"p":"C:\\L\\Horizonte\\stash\\a\\p.png","t":"o Horizonte"}"#).unwrap();
        std::fs::write(old.join("stash/a/p.png"), [0xffu8, 0, 1]).unwrap();
        (old, new)
    }
    fn paths() -> Vec<(String, String)> {
        vec![("C:\\L\\Horizonte\\".into(), "C:\\L\\Charmillion\\".into())]
    }
    fn check(new: &Path) {
        let read = |f: &str| std::fs::read_to_string(new.join(f)).unwrap();
        assert_eq!(read("config.toml"), "w = 'C:\\L\\Charmillion\\temas\\x.jpg'\nv = \"C:\\\\L\\\\Charmillion\\\\temas\\\\y.jpg\"\nmodel = \"horizonte\"");
        assert_eq!(read("clips.json"), r#"{"p":"C:\\L\\Charmillion\\stash\\a\\p.png","t":"o Horizonte"}"#);
        assert_eq!(std::fs::read(new.join("stash/a/p.png")).unwrap(), [0xff, 0, 1]);
    }

    #[test]
    fn everything_moves_once() {
        let (old, new) = place("move");
        assert!(bring(&old, &new, false, &paths()).unwrap() && !old.exists());
        check(&new);
        assert!(!bring(&old, &new, false, &paths()).unwrap());
    }
    #[test]
    fn a_copy_leaves_the_old_one_alone() {
        let (old, new) = place("copy");
        assert!(bring(&old, &new, true, &paths()).unwrap());
        check(&new);
        assert!(std::fs::read_to_string(old.join("clips.json")).unwrap().contains("Horizonte\\\\stash"));
        assert!(!bring(&old, &new, false, &paths()).unwrap() && old.exists());
    }
    #[test]
    fn what_was_made_since_is_not_overwritten() {
        let (old, new) = place("newer");
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("crash.txt"), "new").unwrap();
        std::fs::write(old.join("crash.txt"), "old").unwrap();
        assert!(bring(&old, &new, false, &paths()).unwrap());
        assert_eq!(std::fs::read_to_string(new.join("crash.txt")).unwrap(), "new");
        check(&new);
        std::fs::remove_file(new.join(DONE)).unwrap();
        assert!(!due(&old, &new), "settings of its own come first");
    }
}
