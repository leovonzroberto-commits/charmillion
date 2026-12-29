//! Windows that are about to be seen. What was in their place is kept, so that they can come together there
//! instead of being there at once. Pictures stay in memory for a moment and go nowhere.
use crate::util::hwnd;
use crate::{util, wins, Post};
use smooth_core::Rect;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum Arrive {
    /// A new window, where it is, and what was there before it.
    Place(isize, Rect, Vec<u8>),
    /// What it looks like, if that can be found out.
    Face(isize, Option<(Rect, Vec<u8>)>),
}
pub static ON: AtomicBool = AtomicBool::new(false);

/// What is in a window, even if something else lies over it. Opaque BGRA of the part that is seen.
/// The program has to draw it, so not for the thread of the interface.
pub fn face(h: isize) -> Option<(Rect, Vec<u8>)> {
    let (r, _) = wins::frame(h)?;
    unsafe {
        let mut all = RECT::default();
        GetWindowRect(hwnd(h), &mut all).ok()?;
        let (w, t) = (all.right - all.left, all.bottom - all.top);
        if w < 1 || t < 1 || w as i64 * t as i64 > 40_000_000 {
            return None;
        }
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -t, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut data = std::ptr::null_mut();
        let out = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut data, None, 0).ok().and_then(|b| {
            let was = SelectObject(dc, b.into());
            // 2: also what the graphics card has drawn.
            let ok = PrintWindow(hwnd(h), dc, PRINT_WINDOW_FLAGS(2)).as_bool();
            let _ = GdiFlush();
            let v = (ok && !data.is_null()).then(|| cut(std::slice::from_raw_parts(data as *const u8, (w * t) as usize * 4), (w, t), (r.x as i32 - all.left, r.y as i32 - all.top, r.w as i32, r.h as i32))).flatten();
            SelectObject(dc, was);
            let _ = DeleteObject(b.into());
            v
        });
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        out.map(|v| (r, v))
    }
}
/// A part of a picture. `None` if there is nothing in it but black, which is what a program that does not answer gives.
fn cut(p: &[u8], (w, h): (i32, i32), (x, y, cw, ch): (i32, i32, i32, i32)) -> Option<Vec<u8>> {
    if x < 0 || y < 0 || cw < 1 || ch < 1 || x + cw > w || y + ch > h {
        return None;
    }
    let mut v = Vec::with_capacity((cw * ch) as usize * 4);
    for n in y..y + ch {
        let at = ((n * w + x) * 4) as usize;
        v.extend_from_slice(&p[at..at + cw as usize * 4]);
    }
    let mut any = false;
    for q in v.chunks_exact_mut(4) {
        any |= q[0] | q[1] | q[2] != 0;
        q[3] = 255;
    }
    any.then_some(v)
}
/// Its face as soon as it has one.
pub fn ask(h: isize, wait: Duration, post: impl Fn(Arrive) + Send + 'static) {
    util::thread("face", move || {
        std::thread::sleep(wait);
        post(Arrive::Face(h, face(h)));
    });
}

thread_local! {
    static POST: RefCell<Option<Post<Arrive>>> = const { RefCell::new(None) };
    static LAST: RefCell<Vec<(isize, Instant)>> = const { RefCell::new(vec![]) };
}
pub fn watch(post: Post<Arrive>) {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if !ON.load(Relaxed) || obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() || !wins::on_taskbar(h) {
            return;
        }
        // A tab that is pulled out of its window is in somebody's hand.
        if unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0 {
            return;
        }
        let id = h.0 as isize;
        // Some show themselves twice.
        let again = LAST.with_borrow_mut(|v| {
            v.retain(|x| x.1.elapsed() < Duration::from_secs(4));
            let again = v.iter().any(|x| x.0 == id);
            v.push((id, Instant::now()));
            again
        });
        if again {
            return;
        }
        let Some((r, _)) = wins::frame(id) else { return };
        // What is small is there soon enough; what takes the whole screen is a game or a film.
        if r.w < 260.0 || r.h < 180.0 || wins::fullscreen(id).is_some() {
            return;
        }
        let Some(px) = wins::grab(r.x as i32, r.y as i32, r.w as i32, r.h as i32) else { return };
        POST.with_borrow(|p| {
            if let Some(p) = p {
                p(Arrive::Place(id, r, px));
                let p = p.clone();
                ask(id, Duration::from_millis(95), move |a| p(a));
            }
        });
    }
    util::thread("arrive", move || unsafe {
        POST.set(Some(post));
        SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_part_is_cut_out() {
        let p: Vec<u8> = (0..4 * 3).flat_map(|n| [n as u8 + 1, 0, 0, 0]).collect();
        let v = cut(&p, (4, 3), (1, 1, 2, 2)).unwrap();
        assert_eq!(v.chunks(4).map(|q| (q[0], q[3])).collect::<Vec<_>>(), [(6, 255), (7, 255), (10, 255), (11, 255)]);
        assert!(cut(&p, (4, 3), (3, 0, 2, 2)).is_none() && cut(&[0; 48], (4, 3), (0, 0, 4, 3)).is_none());
    }
}
