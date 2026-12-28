//! Hides on the desktop what is in a folder of ours, and brings it back. It only sets the "hidden" mark of
//! a file; which ones we marked is written down first, so that they come back even after a crash.
use smooth_core::{store, tuck};
use smooth_platform::util;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::UI::Shell::*;

/// One at a time, and only the last wish counts.
static TURN: Mutex<()> = Mutex::new(());
static LATEST: AtomicU64 = AtomicU64::new(0);

fn list() -> PathBuf {
    util::data_dir().join("guardados.txt")
}
fn ours() -> BTreeSet<String> {
    store::read(&list()).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(str::to_string).collect()
}
fn note(v: &BTreeSet<String>) -> bool {
    store::write_atomic(&list(), v.iter().cloned().collect::<Vec<_>>().join("\n").as_bytes()).is_ok()
}
/// Everything on the desktop: that of the user, and that of all users.
fn desktop() -> Vec<String> {
    let dirs = [FOLDERID_Desktop, FOLDERID_PublicDesktop];
    let dirs = dirs.iter().filter_map(|d| unsafe { SHGetKnownFolderPath(d, KNOWN_FOLDER_FLAG(0), None) }.map(util::take).ok());
    dirs.filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path().to_string_lossy().into_owned()).collect()
}
/// Set or take away the mark. `None`: it is not there any more.
fn mark(path: &str, hide: bool) -> Option<bool> {
    let p = HSTRING::from(path);
    unsafe {
        let now = GetFileAttributesW(&p);
        if now == INVALID_FILE_ATTRIBUTES {
            return None;
        }
        let hidden = now & FILE_ATTRIBUTE_HIDDEN.0 != 0;
        if hidden == hide {
            return Some(true);
        }
        // Only these can be set; the rest, such as that of a file in the cloud, stays by itself.
        let may = FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_ARCHIVE | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED | FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_PINNED | FILE_ATTRIBUTE_UNPINNED;
        let mut new = now & may.0;
        if hide {
            new |= FILE_ATTRIBUTE_HIDDEN.0;
        }
        if new == 0 {
            new = FILE_ATTRIBUTE_NORMAL.0;
        }
        let done = SetFileAttributesW(&p, FILE_FLAGS_AND_ATTRIBUTES(new)).is_ok();
        if done {
            SHChangeNotify(SHCNE_ATTRIBUTES, SHCNF_PATHW, Some(p.as_ptr() as _), None);
            SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(p.as_ptr() as _), None);
        }
        Some(done)
    }
}
fn is_hidden(path: &str) -> bool {
    let a = unsafe { GetFileAttributesW(&HSTRING::from(path)) };
    a != INVALID_FILE_ATTRIBUTES && a & FILE_ATTRIBUTE_HIDDEN.0 != 0
}

/// Make the desktop fit the folders. Returns how many Windows did not let us hide.
fn fit(want: BTreeSet<String>) -> usize {
    let mut mine = ours();
    for p in tuck::returning(&mine, &want) {
        if mark(&p, false) != Some(false) {
            mine.remove(&p);
        }
    }
    // What was hidden before we came is not ours to show again.
    let new: Vec<&String> = want.iter().filter(|p| !is_hidden(p)).collect();
    mine.extend(new.iter().map(|p| p.to_string()));
    if !note(&mine) {
        // Without the list nobody would know what to bring back.
        return 0;
    }
    let refused: Vec<String> = new.into_iter().filter(|p| mark(p, true) != Some(true)).cloned().collect();
    if !refused.is_empty() {
        mine.retain(|p| !refused.contains(p));
        note(&mine);
    }
    refused.iter().filter(|p| std::path::Path::new(p).exists()).count()
}

/// `files` and `apps` are what the folders hold. Tells how many could not be hidden.
pub fn start(files: Vec<String>, apps: Vec<String>, told: impl FnOnce(usize) + Send + 'static) {
    let turn = LATEST.fetch_add(1, SeqCst) + 1;
    util::thread("tuck", move || {
        let _one = TURN.lock().unwrap_or_else(|e| e.into_inner());
        if LATEST.load(SeqCst) == turn {
            let want = if files.is_empty() && apps.is_empty() { BTreeSet::new() } else { tuck::wanted(&desktop(), &files, &apps) };
            told(fit(want));
        }
    });
}
/// Everything back in its place, at once.
pub fn release() {
    LATEST.fetch_add(1, SeqCst);
    let _one = TURN.lock().unwrap_or_else(|e| e.into_inner());
    if !ours().is_empty() {
        fit(BTreeSet::new());
    }
}
/// Some programs cannot save over a hidden file, so one that is about to be opened is shown first.
pub fn show(path: &str) {
    let _one = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let mut mine = ours();
    if mine.contains(path) && mark(path, false) == Some(true) {
        mine.remove(path);
        note(&mine);
    }
}
/// Explorer is set to show hidden files, so they only turn pale.
pub fn sees_hidden() -> bool {
    util::reg_u32(windows::Win32::System::Registry::HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Hidden") == Some(1)
}
