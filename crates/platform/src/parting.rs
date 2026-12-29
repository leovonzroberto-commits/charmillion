//! What a window or a tab looked like just before it was closed. Nobody can ask for that afterwards, so it is taken
//! while the pointer is where things are closed. Pictures stay in memory for a few seconds and go nowhere.
use crate::{util, wins, Post};
use smooth_core::Rect;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Parting {
    /// `None` for a tab: its window is still there.
    pub window: Option<isize>,
    /// Not closed, only minimised.
    pub away: bool,
    /// Its button is held down: it will be gone in a moment, and nobody should see how.
    pub hold: bool,
    /// On the desktop.
    pub r: Rect,
    /// Opaque BGRA.
    pub px: Vec<u8>,
}
pub static ON: AtomicBool = AtomicBool::new(false);
/// A window we close ourselves.
static NEXT: Mutex<Option<(isize, Rect, Vec<u8>)>> = Mutex::new(None);
/// Take the picture of a window right now, because it is told to close next.
pub fn expect(h: isize, r: Rect) {
    let p = picture(r).map(|px| (h, r, px));
    *NEXT.lock().unwrap_or_else(|e| e.into_inner()) = p;
}

/// The upper edge of a window, where its buttons and tabs are.
const BAND: f32 = 48.0;
/// From the right: minimise, maximise, close.
const KEYS: f32 = 200.0;
const TABBED: [&str; 11] = ["chrome.exe", "msedge.exe", "brave.exe", "opera.exe", "vivaldi.exe", "firefox.exe", "explorer.exe", "notepad.exe", "windowsterminal.exe", "comet.exe", "arc.exe"];

enum Pressed {
    Minimise,
    Close,
    Other,
    /// Some draw their own buttons and tell nobody.
    Unknown,
}
/// Which button of a window the pointer is on. The window itself knows best.
fn on_key(h: isize, x: i32, y: i32) -> Pressed {
    let mut out = 0usize;
    let at = LPARAM(((y as u32 & 0xffff) << 16 | x as u32 & 0xffff) as i32 as isize);
    unsafe { SendMessageTimeoutW(util::hwnd(h), WM_NCHITTEST, WPARAM(0), at, SMTO_ABORTIFHUNG, 25, Some(&mut out)) };
    match out as u32 {
        HTMINBUTTON => Pressed::Minimise,
        HTCLOSE => Pressed::Close,
        HTCLIENT => Pressed::Unknown,
        _ => Pressed::Other,
    }
}
struct Shot {
    h: isize,
    r: Rect,
    px: Vec<u8>,
    at: Instant,
}
struct Tab {
    r: Rect,
    /// The button in it that closes it, if the pointer is on that.
    close: Option<Rect>,
    px: Vec<u8>,
    at: (i32, i32),
}

fn picture(r: Rect) -> Option<Vec<u8>> {
    wins::grab(r.x as i32, r.y as i32, r.w as i32, r.h as i32)
}
fn down(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) as u16 & 0x8000 != 0 }
}
fn small(h: isize) -> bool {
    unsafe { IsIconic(util::hwnd(h)).as_bool() }
}
fn gone(h: isize) -> bool {
    let w = util::hwnd(h);
    unsafe { !IsWindow(Some(w)).as_bool() || (!IsWindowVisible(w).as_bool() && !IsIconic(w).as_bool()) }
}
fn area(e: &IUIAutomationElement) -> Option<Rect> {
    let r = unsafe { e.CurrentBoundingRectangle() }.ok()?;
    (r.right > r.left && r.bottom > r.top).then(|| smooth_core::rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32))
}
/// The tab under the pointer.
fn tab(ui: &IUIAutomation, x: i32, y: i32) -> Option<Tab> {
    unsafe {
        let first = ui.ElementFromPoint(POINT { x, y }).ok()?;
        let walk = ui.ControlViewWalker().ok()?;
        let (mut e, mut close) = (first, None);
        for _ in 0..4 {
            let kind = e.CurrentControlType().ok()?;
            if kind == UIA_TabItemControlTypeId {
                let r = area(&e).filter(|r| r.h < 90.0 && r.w < 700.0 && r.contains(x as f32, y as f32))?;
                return Some(Tab { r, close, px: picture(r)?, at: (x, y) });
            }
            if kind == UIA_ButtonControlTypeId {
                close = area(&e).filter(|r| r.w < 60.0);
            }
            e = walk.GetParentElement(&e).ok()?;
        }
        None
    }
}

pub fn watch(post: Post<Parting>) {
    util::thread("parting", move || {
        let ui: Option<IUIAutomation> = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
        let me = std::process::id();
        let (mut shot, mut there): (Option<Shot>, Option<Tab>) = (None, None);
        // The window in front, whether it has tabs, and since when the pointer rests where.
        let mut front = (0isize, false, false);
        let (mut rest, mut asked) = (((0, 0), Instant::now()), (0, 0));
        let (mut left, mut middle) = (false, false);
        loop {
            if !ON.load(Relaxed) {
                (shot, there) = (None, None);
                std::thread::sleep(Duration::from_millis(400));
                continue;
            }
            if let Some((h, r, px)) = NEXT.lock().unwrap_or_else(|e| e.into_inner()).take() {
                shot = Some(Shot { h, r, px, at: Instant::now() });
            }
            let near = shot.is_some() || there.is_some();
            std::thread::sleep(Duration::from_millis(if near { 14 } else { 45 }));
            if shot.as_ref().is_some_and(|s| gone(s.h) || small(s.h)) {
                let s = shot.take().unwrap();
                there = None;
                post(Parting { window: Some(s.h), away: small(s.h), hold: false, r: s.r, px: s.px });
                continue;
            }
            if shot.as_ref().is_some_and(|s| s.at.elapsed() > Duration::from_secs(9)) {
                shot = None;
            }
            let h = wins::foreground();
            if h == 0 {
                continue;
            }
            if front.0 != h {
                let mut pid = 0;
                unsafe { GetWindowThreadProcessId(util::hwnd(h), Some(&mut pid)) };
                let exe = util::process_path(pid).unwrap_or_default().to_lowercase();
                front = (h, pid == me || wins::is_desktop(h), TABBED.iter().any(|t| exe.rsplit('\\').next() == Some(t)));
                there = None;
            }
            if front.1 {
                continue;
            }
            let Some((r, _)) = wins::frame(h) else { continue };
            let (x, y) = util::cursor();
            let (fx, fy) = (x as f32, y as f32);
            let k = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(util::hwnd(h)) }.max(96) as f32 / 96.0;
            let band = fx >= r.x && fx < r.right() && fy >= r.y - 1.0 && fy < r.y + BAND * k;
            let stale = |s: &Option<Shot>, ms| s.as_ref().is_none_or(|s| s.h != h || s.r != r || s.at.elapsed() > Duration::from_millis(ms));
            let pressed = down(VK_LBUTTON);
            // On the way to its button, or with the keys that close it; not while something is held down.
            if !pressed && (band && fx > r.right() - KEYS * k && stale(&shot, 1500) || down(VK_MENU) && stale(&shot, 4000)) {
                shot = picture(r).map(|px| Shot { h, r, px, at: Instant::now() });
            }
            if pressed && !left && band && fx > r.right() - KEYS * k {
                if let Some(s) = shot.as_ref().filter(|s| s.h == h && s.r == r) {
                    match on_key(h, x, y) {
                        Pressed::Other => {}
                        // Then only Windows is told to keep still.
                        Pressed::Unknown => post(Parting { window: Some(h), away: true, hold: true, r, px: vec![] }),
                        k => post(Parting { window: Some(h), away: matches!(k, Pressed::Minimise), hold: true, r, px: s.px.clone() }),
                    }
                }
            }
            if rest.0 != (x, y) {
                rest = ((x, y), Instant::now());
            }
            if !band {
                there = None;
                asked = (0, 0);
            } else if let (true, Some(ui)) = (front.2, &ui) {
                let still = rest.1.elapsed() > Duration::from_millis(50);
                if still && !pressed && asked != (x, y) && fx < r.right() - 100.0 * k {
                    asked = (x, y);
                    there = tab(ui, x, y);
                }
            }
            let m = down(VK_MBUTTON);
            let let_go = (left && !pressed, middle && !m);
            (left, middle) = (pressed, m);
            if let_go.0 || let_go.1 {
                let hit = there.take().filter(|t| (x - t.at.0).abs() < 14 && (y - t.at.1).abs() < 14 && (let_go.1 || t.close.is_some_and(|c| c.contains(fx, fy))));
                if let Some(t) = hit {
                    post(Parting { window: None, away: false, hold: false, r: t.r, px: t.px });
                }
                asked = (0, 0);
            }
        }
    });
}
