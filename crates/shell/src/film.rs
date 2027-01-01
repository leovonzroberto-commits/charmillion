//! Filming the screen: a red line around what is filmed, a small box with the time and a button to stop. Neither is in the film.
use crate::jobs::{Link, Msg};
use smooth_core::film::{even, nv12, time, Mixer, FPS, RATE};
use smooth_core::{annotate, date};
use smooth_platform::film::{Ear, Writer};
use smooth_platform::util;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static ON: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
/// What is to be heard: the computer, the microphone.
static EARS: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
/// The user has changed that in the box.
static TURNED: AtomicBool = AtomicBool::new(false);
/// What the encoders of Windows take at most.
const MOST: (i32, i32) = (4096, 2304);
/// Too small for some of them.
const LEAST: i32 = 128;

pub enum Filmed {
    /// The file, and whether its sound could be had.
    Saved(String, bool),
    /// This Windows has no encoders.
    Unable,
    Failed(String),
}
pub fn on() -> bool {
    ON.load(SeqCst)
}
pub fn stop() {
    STOP.store(true, SeqCst);
}
/// The program is about to end: a film that is not finished cannot be opened.
pub fn finish() {
    stop();
    let from = Instant::now();
    while on() && from.elapsed() < Duration::from_secs(6) {
        std::thread::sleep(Duration::from_millis(20));
    }
}
pub fn folder() -> std::path::PathBuf {
    let known = unsafe { SHGetKnownFolderPath(&FOLDERID_Videos, KNOWN_FOLDER_FLAG(0), None) }.map(util::take).ok();
    known.map(std::path::PathBuf::from).unwrap_or_else(util::data_dir).join("Gravações Charmillion")
}

/// A place of the desktop that can be filmed: with even sizes, and not too small. `all`: the whole desktop.
fn fit(r: RECT, all: RECT) -> RECT {
    let grow = |a: i32, b: i32, lo: i32, hi: i32| {
        let n = even(b - a).max(LEAST).min(even(hi - lo));
        let a = a.min(hi - n).max(lo);
        (a, a + n)
    };
    let (l, e) = grow(r.left, r.right, all.left, all.right);
    let (t, b) = grow(r.top, r.bottom, all.top, all.bottom);
    RECT { left: l, top: t, right: e, bottom: b }
}
/// How large the film is: as it is on the screen, or as much smaller as it has to be.
fn size(w: i32, h: i32) -> (i32, i32) {
    let k = (MOST.0 as f32 / w as f32).min(MOST.1 as f32 / h as f32).min(1.0);
    if k == 1.0 { (w, h) } else { (even((w as f32 * k) as i32), even((h as f32 * k) as i32)) }
}

struct Panel {
    font: HFONT,
    icons: HFONT,
    scale: f32,
    said: String,
    size: (i32, i32),
}
thread_local!(static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) });
const WIDE: f32 = 398.0;
const TALL: f32 = 52.0;
/// Where the buttons begin: the two for the sound, and the one that ends it.
const KEYS: [f32; 3] = [116.0, 200.0, 288.0];

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
    let key = || PANEL.with_borrow(|p| p.as_ref().map_or([0; 3], |p| KEYS.map(|k| (k * p.scale) as i32)));
    unsafe {
        match m {
            WM_NCHITTEST => {
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                // Taken by its left part it can be moved.
                return LRESULT(if at.0 - r.left >= key()[0] { HTCLIENT } else { HTCAPTION } as isize);
            }
            WM_SETCURSOR => {
                let over = l.0 as u32 & 0xffff == HTCLIENT;
                if let Ok(c) = LoadCursorW(None, if over { IDC_HAND } else { IDC_SIZEALL }) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_LBUTTONDOWN => match key().iter().rposition(|k| at.0 >= *k) {
                Some(2) => stop(),
                Some(n) => {
                    EARS[n].fetch_xor(true, SeqCst);
                    TURNED.store(true, SeqCst);
                    let _ = InvalidateRect(Some(h), None, false);
                }
                None => {}
            },
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                PANEL.with_borrow(|s| if let Some(s) = s { s.paint(dc) });
                let _ = EndPaint(h, &p);
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
    }
    LRESULT(0)
}
impl Panel {
    fn paint(&self, to: HDC) {
        let (w, h) = self.size;
        let Some(b) = crate::snip::Bits::new(w, h) else { return };
        let k = self.scale;
        let s = |v: f32| (v * k).round() as i32;
        unsafe {
            let px = std::slice::from_raw_parts_mut(b.data, w as usize * h as usize * 4);
            px.as_chunks_mut::<4>().0.iter_mut().for_each(|q| *q = [30, 25, 22, 255]);
            let clip = (0, 0, w, h);
            let red = [68, 59, 255];
            let (x, y) = (24.0 * k, h as f32 / 2.0);
            annotate::round(px, w as usize, clip, (x - 6.0 * k, y - 6.0 * k, x + 6.0 * k, y + 6.0 * k), 99.0 * k, red, 1.0);
            let on = EARS.each_ref().map(|e| e.load(SeqCst));
            let place = |n: usize| (KEYS[n] * k, 8.0 * k, KEYS.get(n + 1).map_or(w as f32 - 2.0 * k, |x| x * k) - 6.0 * k, h as f32 - 8.0 * k);
            for n in 0..2 {
                annotate::round(px, w as usize, clip, place(n), 11.0 * k, [255; 3], if on[n] { 0.24 } else { 0.06 });
            }
            annotate::round(px, w as usize, clip, place(2), 11.0 * k, red, 1.0);
            let old = SelectObject(b.dc, self.font.into());
            SetBkMode(b.dc, TRANSPARENT);
            SetTextColor(b.dc, COLORREF(0x00ffffff));
            let write = |t: &str, l: i32, r: i32, how, ink: u32| {
                let (mut t, mut r) = (t.encode_utf16().collect::<Vec<u16>>(), RECT { left: l, top: 0, right: r, bottom: h });
                SetTextColor(b.dc, COLORREF(ink));
                DrawTextW(b.dc, &mut t, &mut r, how | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP);
            };
            const WHITE: u32 = 0x00ffffff;
            write(&self.said, s(42.0), s(KEYS[0]), DT_LEFT, WHITE);
            write("Parar", s(KEYS[2]), w - s(8.0), DT_CENTER, WHITE);
            for (n, name) in ["Som", "Voz"].into_iter().enumerate() {
                let ink = if on[n] { WHITE } else { 0x00908a86 };
                write(name, s(KEYS[n] + 36.0), s(KEYS[n + 1]), DT_LEFT, ink);
                SelectObject(b.dc, self.icons.into());
                write(crate::snip::ear(n, on[n]), s(KEYS[n] + 10.0), s(KEYS[n] + 34.0), DT_LEFT, ink);
                SelectObject(b.dc, self.font.into());
            }
            SelectObject(b.dc, old);
            let _ = BitBlt(to, 0, 0, w, h, Some(b.dc), 0, 0, SRCCOPY);
        }
    }
}
unsafe extern "system" fn edge(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}
struct Windows(Vec<HWND>, [HFONT; 2]);
impl Drop for Windows {
    fn drop(&mut self) {
        PANEL.set(None);
        unsafe {
            for h in &self.0 {
                let _ = DestroyWindow(*h);
            }
            for f in self.1 {
                let _ = DeleteObject(f.into());
            }
        }
    }
}
/// The line around `r`, and the box with the button. The box first.
fn windows(r: RECT) -> Option<Windows> {
    unsafe {
        let hi = GetModuleHandleW(None).ok()?;
        let red = CreateSolidBrush(COLORREF(0x00443bff));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: w!("CharmillionFilm"), ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(edge), hInstance: hi.into(), hbrBackground: red, lpszClassName: w!("CharmillionFilmEdge"), ..Default::default() });
        let mid = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let all = util::monitors();
        let m = all.iter().find(|m| mid.0 >= m.x && mid.0 < m.x + m.w && mid.1 >= m.y && mid.1 < m.y + m.h).or(all.first())?;
        let k = m.scale;
        let (w, h, gap) = ((WIDE * k) as i32, (TALL * k) as i32, (14.0 * k) as i32);
        let font = CreateFontW((-15.0 * k) as i32, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, if util::win11() { w!("Segoe UI Variable Text") } else { w!("Segoe UI") });
        let icons = CreateFontW((-17.0 * k) as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, if util::win11() { w!("Segoe Fluent Icons") } else { w!("Segoe MDL2 Assets") });
        PANEL.set(Some(Panel { font, icons, scale: k, said: time(0), size: (w, h) }));
        let mut v = Windows(vec![], [font, icons]);
        let y = if r.bottom + gap + h <= m.y + m.h { r.bottom + gap } else if r.top - gap - h >= m.y { r.top - gap - h } else { m.y + gap };
        let x = (mid.0 - w / 2).clamp(m.x + gap, (m.x + m.w - w - gap).max(m.x + gap));
        let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let b = CreateWindowExW(style, w!("CharmillionFilm"), w!("Gravando a tela"), WS_POPUP, x, y, w, h, None, None, Some(hi.into()), None).ok()?;
        v.0.push(b);
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(b, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, size_of_val(&round) as u32);
        let n = (3.0 * k).round() as i32;
        let (ew, eh) = (r.right - r.left + 2 * n, r.bottom - r.top + 2 * n);
        if let Ok(e) = CreateWindowExW(style | WS_EX_TRANSPARENT | WS_EX_LAYERED, w!("CharmillionFilmEdge"), w!(""), WS_POPUP, r.left - n, r.top - n, ew, eh, None, None, Some(hi.into()), None) {
            v.0.push(e);
            let _ = SetLayeredWindowAttributes(e, COLORREF(0), 255, LWA_ALPHA);
            let (out, hole) = (CreateRectRgn(0, 0, ew, eh), CreateRectRgn(n, n, ew - n, eh - n));
            CombineRgn(Some(out), Some(out), Some(hole), RGN_DIFF);
            let _ = DeleteObject(hole.into());
            SetWindowRgn(e, Some(out), true);
        }
        for h in &v.0 {
            let _ = SetWindowDisplayAffinity(*h, WDA_EXCLUDEFROMCAPTURE);
            let _ = ShowWindow(*h, SW_SHOWNOACTIVATE);
        }
        Some(v)
    }
}
/// The pointer is not part of the screen, so it has to be drawn. `k`: how much smaller the film is.
unsafe fn pointer(dc: HDC, r: RECT, k: f32) {
    unsafe {
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut c).is_err() || c.flags.0 & CURSOR_SHOWING.0 == 0 {
            return;
        }
        let mut i = ICONINFO::default();
        if GetIconInfo(HICON(c.hCursor.0), &mut i).is_err() {
            return;
        }
        let _ = DeleteObject(i.hbmColor.into());
        let _ = DeleteObject(i.hbmMask.into());
        let x = ((c.ptScreenPos.x - i.xHotspot as i32 - r.left) as f32 * k) as i32;
        let y = ((c.ptScreenPos.y - i.yHotspot as i32 - r.top) as f32 * k) as i32;
        let _ = DrawIconEx(dc, x, y, HICON(c.hCursor.0), 0, 0, 0, None, DI_NORMAL);
    }
}

/// `r`: a place of the desktop.
pub fn start(link: &Link, r: RECT, sound: bool, microphone: bool) {
    if ON.swap(true, SeqCst) {
        return;
    }
    STOP.store(false, SeqCst);
    TURNED.store(false, SeqCst);
    EARS[0].store(sound, SeqCst);
    EARS[1].store(microphone, SeqCst);
    let link = link.clone();
    link.send(Msg::Filming);
    util::thread("film", move || {
        let out = if smooth_platform::film::able() { film(&link, r).unwrap_or_else(|e| Filmed::Failed(format!("{:08X}", e.code().0 as u32))) } else { Filmed::Unable };
        ON.store(false, SeqCst);
        link.send(Msg::Filmed(out));
    });
}
fn film(link: &Link, r: RECT) -> Result<Filmed> {
    let gone = || Error::from(E_FAIL);
    unsafe {
        let m = |i| GetSystemMetrics(i);
        let (vx, vy) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN));
        let r = fit(r, RECT { left: vx, top: vy, right: vx + m(SM_CXVIRTUALSCREEN), bottom: vy + m(SM_CYVIRTUALSCREEN) });
        let (sw, sh) = (r.right - r.left, r.bottom - r.top);
        let (w, h) = size(sw, sh);
        let dir = folder();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("Gravação {}.mp4", date::stamp(util::local_now())));
        // There is always room for sound, since it can be switched on later.
        let (out, any) = match Writer::new(&path, w as u32, h as u32, true) {
            Ok(o) => (o, true),
            Err(_) => (Writer::new(&path, w as u32, h as u32, false)?, false),
        };
        let mut heard = any || !EARS.iter().any(|e| e.load(SeqCst));
        let page = crate::snip::Bits::new(w, h).ok_or_else(gone)?;
        let shown = windows(r).ok_or_else(gone)?;
        let mut mix = Mixer::new(2);
        let mut ears: [Option<Ear>; 2] = [None, None];
        let mut picture = vec![];
        let every = Duration::from_nanos(1_000_000_000 / FPS as u64);
        let screen = GetDC(None);
        SetStretchBltMode(page.dc, HALFTONE);
        timeBeginPeriod(1);
        let begin = Instant::now();
        let mut raised = begin;
        let (mut next, mut said, mut result, mut last) = (begin, 0, Ok(()), -1);
        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            let end = STOP.load(SeqCst);
            if TURNED.swap(false, SeqCst) {
                link.send(Msg::Ears(EARS[0].load(SeqCst), EARS[1].load(SeqCst)));
            }
            // Panels, menus and other programs come in front as well; whoever films has to find the button at any time.
            if raised.elapsed() > Duration::from_millis(250) {
                raised = Instant::now();
                for h in shown.0.iter().rev() {
                    let _ = SetWindowPos(*h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                }
            }
            for (n, e) in ears.iter_mut().enumerate().filter(|_| any) {
                match (EARS[n].load(SeqCst), e.is_some()) {
                    (true, false) => match Ear::new(n == 1) {
                        Ok(new) => {
                            // What it has kept from before belongs to no picture.
                            new.listen(|_| {});
                            *e = Some(new);
                        }
                        Err(_) => {
                            heard = false;
                            EARS[n].store(false, SeqCst);
                            shown.0.first().into_iter().for_each(|h| _ = InvalidateRect(Some(*h), None, false));
                        }
                    },
                    (false, true) => {
                        *e = None;
                        mix.forget(n);
                    }
                    _ => {}
                }
                if e.as_ref().is_some_and(|e| !e.listen(|v| mix.feed(n, v.iter().copied()))) {
                    // Another device from now on: it is looked for in the next round.
                    *e = None;
                }
            }
            if any {
                // What is heard gets here a little later than what is seen.
                let until = (begin.elapsed().as_millis() as u64).saturating_sub(if end { 0 } else { 90 }) * RATE as u64 / 1000;
                let (from, v) = mix.take(until);
                result = out.sound(&v, from);
            }
            if end || result.is_err() {
                break;
            }
            let now = Instant::now();
            if now >= next {
                let ok = if (w, h) == (sw, sh) { BitBlt(page.dc, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY).is_ok() } else { StretchBlt(page.dc, 0, 0, w, h, Some(screen), r.left, r.top, sw, sh, SRCCOPY).as_bool() };
                // While Windows asks for a password there is nothing to be seen; the last picture stays.
                if ok {
                    pointer(page.dc, r, w as f32 / sw as f32);
                    let _ = GdiFlush();
                    nv12(std::slice::from_raw_parts(page.data, w as usize * h as usize * 4), w as usize, h as usize, &mut picture);
                }
                let at = ((now - begin).as_nanos() / 100) as i64;
                if !picture.is_empty() && at > last {
                    result = out.picture(&picture, at);
                    last = at;
                }
                next += every;
                if next < now {
                    next = now + every / 4;
                }
                let s = begin.elapsed().as_secs();
                if s != said {
                    said = s;
                    PANEL.with_borrow_mut(|p| p.iter_mut().for_each(|p| p.said = time(s)));
                    if let Some(h) = shown.0.first() {
                        let _ = InvalidateRect(Some(*h), None, false);
                    }
                }
            }
            if result.is_err() {
                break;
            }
            std::thread::sleep(next.saturating_duration_since(Instant::now()).min(Duration::from_millis(8)));
        }
        timeEndPeriod(1);
        ReleaseDC(None, screen);
        drop(shown);
        // Even after an error, for instance a full disk, what is there can often be saved.
        let done = out.finish();
        if last < 0 || done.is_err() {
            let _ = std::fs::remove_file(&path);
            return Err(done.and(result).err().unwrap_or_else(gone));
        }
        Ok(Filmed::Saved(path.to_string_lossy().into_owned(), heard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_filmed_fits() {
        let all = RECT { left: -1920, top: 0, right: 1920, bottom: 1081 };
        let of = |l, t, r, b| {
            let q = fit(RECT { left: l, top: t, right: r, bottom: b }, all);
            assert!(q.left >= all.left && q.right <= all.right && q.top >= all.top && q.bottom <= all.bottom && (q.right - q.left) % 2 == 0 && (q.bottom - q.top) % 2 == 0);
            (q.left, q.top, q.right, q.bottom)
        };
        assert_eq!(of(0, 0, 1920, 1081), (0, 0, 1920, 1080));
        assert_eq!(of(10, 10, 311, 211), (10, 10, 310, 210));
        assert_eq!(of(1900, 1000, 1920, 1010), (1792, 953, 1920, 1081));
        assert_eq!(size(1920, 1080), (1920, 1080));
        let s = size(7680, 2160);
        assert!(s == (4096, 1152), "{s:?}");
    }
}
