//! The banners Windows slides in from the side when a program has something to say. While we show notifications
//! ourselves they are only in the way: Windows goes on as always, but nothing of it is to be seen, and clicks go
//! through. The list Windows keeps, where we read them, is not touched.
use crate::util::{self, hwnd};
use crate::Post;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Whether they are kept out of sight.
pub static ON: AtomicBool = AtomicBool::new(false);
/// Until then they are to be seen all the same: a call that can only be answered there.
static SHOWN: AtomicU64 = AtomicU64::new(0);

const CORE: &str = "Windows.UI.Core.CoreWindow";
/// What that window calls itself, in the languages of Windows we know of.
const NAMES: [&str; 6] = ["nova notificação", "new notification", "nueva notificación", "nouvelle notification", "neue benachrichtigung", "nuova notifica"];

/// A call or an alarm: for so long Windows may show it.
pub fn let_through(time: Duration) {
    SHOWN.store(unsafe { GetTickCount64() } + time.as_millis() as u64, Relaxed);
    sweep();
}
fn named(title: &str) -> bool {
    NAMES.contains(&title.trim().to_lowercase().as_str())
}
fn is_banner(h: HWND) -> bool {
    let mut b = [0u16; 128];
    unsafe {
        let n = GetClassNameW(h, &mut b).max(0) as usize;
        if String::from_utf16_lossy(&b[..n]) != CORE {
            return false;
        }
        let n = GetWindowTextW(h, &mut b).max(0) as usize;
        if !named(&String::from_utf16_lossy(&b[..n])) {
            return false;
        }
        // Any app from the store has windows of this kind, and may call them what it likes.
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        util::process_path(pid).is_some_and(|p| p.to_lowercase().ends_with("\\shellexperiencehost.exe"))
    }
}
fn all() -> Vec<isize> {
    let (mut v, mut after) = (vec![], None);
    while let Ok(h) = unsafe { FindWindowExW(None, after, &HSTRING::from(CORE), None) } {
        if is_banner(h) {
            v.push(h.0 as isize);
        }
        after = Some(h);
    }
    v
}
/// Out of sight with it, or back again if it was us who did that.
fn set(h: isize, hide: bool) {
    let w = hwnd(h);
    let ours = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
    unsafe {
        let ex = GetWindowLongW(w, GWL_EXSTYLE) as u32;
        let mut alpha = 255;
        let clear = ex & ours == ours && GetLayeredWindowAttributes(w, None, Some(&mut alpha), None).is_ok() && alpha == 0;
        if hide && !clear {
            SetWindowLongW(w, GWL_EXSTYLE, (ex | ours) as i32);
            let _ = SetLayeredWindowAttributes(w, COLORREF(0), 0, LWA_ALPHA);
        } else if !hide && clear {
            let _ = SetLayeredWindowAttributes(w, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongW(w, GWL_EXSTYLE, (ex & !ours) as i32);
        }
    }
}
fn hiding() -> bool {
    ON.load(Relaxed) && unsafe { GetTickCount64() } >= SHOWN.load(Relaxed)
}
fn sweep() {
    let hide = hiding();
    all().into_iter().for_each(|h| set(h, hide));
}
/// We are leaving: Windows shows them again.
pub fn release() {
    ON.store(false, Relaxed);
    all().into_iter().for_each(|h| set(h, false));
}

thread_local! {
    static POST: RefCell<Option<Post<()>>> = const { RefCell::new(None) };
}
/// Tells when one comes, so that nobody has to wait for ours.
pub fn watch(post: Post<()>) {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() || !is_banner(h) {
            return;
        }
        set(h.0 as isize, hiding());
        POST.with_borrow(|p| {
            if let Some(p) = p {
                p(());
            }
        });
    }
    util::thread("banners", move || unsafe {
        POST.set(Some(post));
        for e in [EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED] {
            SetWinEventHook(e, e, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        // Windows may start that program anew at any time, and settings change.
        SetTimer(None, 0, 1500, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_TIMER {
                sweep();
            }
            DispatchMessageW(&m);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_banners_are_meant() {
        assert!(named("Nova notificação") && named("New notification"));
        assert!(!named("Central de Notificações") && !named("Notification Center") && !named(""));
    }
}
