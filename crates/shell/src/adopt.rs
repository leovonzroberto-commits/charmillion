//! From the time when this program was called Horizonte: its running copy leaves, its data folder comes along,
//! and what it had set up in Windows is taken away once the new copy is in place.
use crate::win::{call_in, Call};
use smooth_core::adopt::{self, OLD};
use smooth_platform::{util, wallpaper};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

pub const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Horizonte";
const TASK: &str = "Horizonte - abrir com o Windows";

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Horizonte")
}
pub fn exe() -> PathBuf {
    home().join("horizonte.exe")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Horizonte.lnk")
}
fn data() -> PathBuf {
    util::data_dir().with_file_name(OLD)
}
/// A folder chosen by a variable has nothing to do with names.
fn mine() -> bool {
    std::env::var_os("SMOOTH_HOME").is_none()
}
pub fn installed() -> bool {
    mine() && exe().is_file() && util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_some()
}

/// Both would fight for the same screen. `true`: there was one.
pub fn quit() -> bool {
    let Some(pid) = mine().then(|| call_in(Call::Quit, &data())).flatten() else { return false };
    crate::guard::ended(pid, Duration::from_secs(12));
    true
}

/// Before anything reads the settings. The old copy has to have left.
pub fn bring() -> std::io::Result<()> {
    let (old, new) = (data(), util::data_dir());
    if !mine() || !adopt::due(&old, &new) {
        return Ok(());
    }
    // Only tried out: the old one stays, and with it what it needs.
    let keep = installed();
    let within = |p: &Path| format!("{}\\", p.display());
    let pair = |a: &Path, b: &Path| (a.to_string_lossy().into_owned(), b.to_string_lossy().into_owned());
    let mut paths = vec![(within(&old), within(&new))];
    if !keep {
        paths.push(pair(&exe(), &crate::install::target()));
        paths.push(pair(&shortcut(), &crate::install::shortcut()));
    }
    let picture = std::thread::spawn(|| {
        util::com();
        wallpaper::current(0, 0)
    })
    .join();
    adopt::bring(&old, &new, keep, &paths)?;
    // Windows keeps the place of the wallpaper, and it may be one of ours.
    if let Ok(wallpaper::Picture::File(p)) = picture {
        if let Some(rest) = p.strip_prefix(&within(&old)) {
            let to = new.join(rest).to_string_lossy().into_owned();
            let _ = std::thread::spawn(move || {
                util::com();
                wallpaper::set(&to)
            })
            .join();
        }
    }
    Ok(())
}

/// The status line of Claude Code may still start the old copy.
fn line() {
    let _ = crate::install::claude_follow(&exe());
}

/// Nobody needs the old copy any more: the new one is installed and has everything.
pub fn clear() {
    if !mine() {
        return;
    }
    line();
    crate::install::forget_start(OLD, TASK);
    let _ = std::fs::remove_file(shortcut());
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    crate::update::clean_beside(&exe());
    let _ = std::fs::remove_file(exe());
    let _ = std::fs::remove_dir(home());
    // Only an empty one, or one whose content is all here.
    let _ = std::fs::remove_dir(data());
}
