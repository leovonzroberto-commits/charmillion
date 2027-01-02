//! Hides on the desktop what is in a folder of ours, and brings it back. It only sets the "hidden" mark of
//! a file; which ones we marked is written down first, so that they come back even after a crash.
use smooth_core::{store, tuck};
use smooth_platform::util;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;

/// One at a time, and only the last wish counts.
static TURN: Mutex<()> = Mutex::new(());
static LATEST: AtomicU64 = AtomicU64::new(0);

fn list() -> PathBuf {
    util::data_dir().join("guardados.txt")
}
/// What we have hidden, and where its icon was.
type Ours = BTreeMap<String, Option<(i32, i32)>>;
fn ours() -> Ours {
    store::read(&list()).unwrap_or_default().lines().filter_map(tuck::read).collect()
}
fn note(v: &Ours) -> bool {
    store::write_atomic(&list(), v.iter().map(|(p, at)| tuck::line(p, *at)).collect::<Vec<_>>().join("\n").as_bytes()).is_ok()
}

/// The icons of the desktop, as Explorer has them.
fn view() -> Result<IFolderView> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let (none, mut h) = (VARIANT::default(), 0);
        let desk = all.FindWindowSW(&none, &none, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = desk.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        browser.QueryActiveShellView()?.cast()
    }
}
/// The item of a file in that view; call `free` with it.
fn item(folder: &IShellFolder, path: &str) -> Option<*mut Common::ITEMIDLIST> {
    let name = HSTRING::from(std::path::Path::new(path).file_name()?);
    let mut id = std::ptr::null_mut();
    unsafe { folder.ParseDisplayName(HWND::default(), None, &name, None, &mut id, std::ptr::null_mut()) }.ok()?;
    Some(id).filter(|i| !i.is_null())
}
fn free(id: *mut Common::ITEMIDLIST) {
    unsafe { CoTaskMemFree(Some(id as _)) };
}
fn where_is(paths: &[String]) -> Ours {
    let find = || -> Result<(IFolderView, IShellFolder)> {
        let v = view()?;
        let f = unsafe { v.GetFolder()? };
        Ok((v, f))
    };
    let found = find().ok();
    let at = |p: &String| {
        let (v, f) = found.as_ref()?;
        let id = item(f, p)?;
        let r = unsafe { v.GetItemPosition(id) };
        free(id);
        r.ok().map(|p| (p.x, p.y))
    };
    paths.iter().map(|p| (p.clone(), at(p))).collect()
}
/// Icons that have come back go where they were. If Explorer arranges them by itself, it has the last word.
fn put_back(v: &[(String, (i32, i32))]) -> Result<()> {
    if v.is_empty() {
        return Ok(());
    }
    // Explorer has to have noticed them first.
    std::thread::sleep(std::time::Duration::from_millis(450));
    let desk = view()?;
    let folder: IShellFolder = unsafe { desk.GetFolder()? };
    for (p, (x, y)) in v {
        if let Some(id) = item(&folder, p) {
            let (ids, at) = ([id as *const _], POINT { x: *x, y: *y });
            let _ = unsafe { desk.SelectAndPositionItems(1, ids.as_ptr(), Some(&at), SVSI_POSITIONITEM.0 as u32) };
            free(id);
        }
    }
    Ok(())
}
/// Everything on the desktop: that of the user, and that of all users.
pub fn desktop() -> Vec<String> {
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
/// Where Windows keeps which of its own icons are not on the desktop, and the recycle bin among them.
const OWN_ICONS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
const BIN: &str = "{645FF040-5081-101B-9F08-00AA002F954E}";
/// Is there while it was us who took it away.
fn bin_note() -> std::path::PathBuf {
    smooth_platform::util::data_dir().join("lixeira.txt")
}
pub fn bin_hidden() -> bool {
    smooth_platform::util::reg_u32(windows::Win32::System::Registry::HKEY_CURRENT_USER, OWN_ICONS, BIN) == Some(1)
}
/// Take the recycle bin off the desktop or put it back. What is in it stays. Says whether Windows let us.
pub fn hide_bin(on: bool) -> bool {
    let done = smooth_platform::util::reg_set_u32(windows::Win32::System::Registry::HKEY_CURRENT_USER, OWN_ICONS, BIN, on as u32).is_ok();
    if done {
        let _ = if on { std::fs::write(bin_note(), "1") } else { std::fs::remove_file(bin_note()) };
        // The desktop reads that again.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
    done
}
/// Put it back if we are the ones who took it away.
pub fn return_bin() {
    if bin_note().exists() {
        hide_bin(false);
    }
}
/// Hidden by us, and not by its owner.
pub fn is_ours(path: &str) -> bool {
    ours().contains_key(path)
}
pub fn hidden(path: &str) -> bool {
    is_hidden(path)
}
fn is_hidden(path: &str) -> bool {
    let a = unsafe { GetFileAttributesW(&HSTRING::from(path)) };
    a != INVALID_FILE_ATTRIBUTES && a & FILE_ATTRIBUTE_HIDDEN.0 != 0
}

/// Make the desktop fit the folders. Returns how many Windows did not let us hide.
fn fit(want: BTreeSet<String>) -> usize {
    let mut mine = ours();
    let mut back = vec![];
    for p in tuck::returning(mine.keys(), &want) {
        if mark(&p, false) != Some(false) {
            if let Some(Some(at)) = mine.remove(&p) {
                back.push((p, at));
            }
        }
    }
    // What was hidden before we came is not ours to show again.
    let new: Vec<String> = want.into_iter().filter(|p| !is_hidden(p)).collect();
    if !new.is_empty() {
        for (p, at) in where_is(&new) {
            // One that was in sight for a moment keeps its first place.
            let old = mine.get(&p).copied().flatten();
            mine.insert(p, old.or(at));
        }
    }
    if !note(&mine) {
        // Without the list nobody would know what to bring back.
        return 0;
    }
    let _ = put_back(&back);
    let refused: Vec<String> = new.into_iter().filter(|p| mark(p, true) != Some(true)).collect();
    if !refused.is_empty() {
        mine.retain(|p, _| !refused.contains(p));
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
/// The same from a process that has nothing else to do and has not set anything up.
pub fn release_alone() {
    let _ = std::thread::spawn(|| {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        release();
    })
    .join();
}
/// Everything back, and also what is in a folder and hidden though the list does not know of it any more. Tells how many.
pub fn show_all(files: Vec<String>, told: impl FnOnce(usize) + Send + 'static) {
    LATEST.fetch_add(1, SeqCst);
    util::thread("show all", move || {
        let _one = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let n = ours().keys().filter(|p| is_hidden(p)).count();
        fit(BTreeSet::new());
        let here: Vec<String> = desktop().into_iter().map(|p| p.to_lowercase()).collect();
        let lost = files.iter().filter(|p| here.contains(&p.to_lowercase()) && is_hidden(p) && mark(p, false) == Some(true)).count();
        told(n + lost);
    });
}
/// Something is about to come back into sight here, in pixels of the desktop, and not where it was.
pub fn place(path: &str, at: (i32, i32)) {
    let _one = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let mut mine = ours();
    if let Some(p) = mine.get_mut(path) {
        *p = Some(at);
        note(&mine);
    }
}
/// Some programs cannot save over a hidden file, so one that is about to be opened is shown first.
pub fn show(path: &str) {
    let _one = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let mut mine = ours();
    if mine.contains_key(path) && mark(path, false) == Some(true) {
        let at = mine.remove(path).flatten();
        note(&mine);
        if let Some(at) = at {
            let _ = put_back(&[(path.to_string(), at)]);
        }
    }
}
/// Explorer is set to show hidden files, so they only turn pale.
pub fn sees_hidden() -> bool {
    util::reg_u32(windows::Win32::System::Registry::HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Hidden") == Some(1)
}
