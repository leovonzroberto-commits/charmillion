//! Taking a picture of the screen: it stands still and darkens, and what is chosen stays bright.
//! Dragging takes an area, a click the window under the pointer, Enter the whole screen, Esc nothing.
use crate::jobs::{Copied, Link, Msg};
use smooth_core::date;
use smooth_core::stash::{Picture, StashKind};
use smooth_platform::image::Pixels;
use smooth_platform::util;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static BUSY: AtomicBool = AtomicBool::new(false);
/// Pointer travel that makes a click the beginning of an area.
const DRAG: i32 = 5;
/// `#e8cda6`, the way GDI wants it.
const GOLD: COLORREF = COLORREF(0x00a6cde8);

/// A picture GDI can copy from.
struct Bits {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    data: *mut u8,
}
impl Bits {
    fn new(w: i32, h: i32) -> Option<Bits> {
        unsafe {
            let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut data = std::ptr::null_mut();
            let bmp = CreateDIBSection(None, &head, DIB_RGB_COLORS, &mut data, None, 0).ok()?;
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, bmp.into());
            Some(Bits { dc, bmp, old, data: data as *mut u8 })
        }
    }
}
impl Drop for Bits {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

struct Job {
    size: (i32, i32),
    /// The screen as it was, the same darker, and where the next picture is put together.
    clear: Bits,
    dark: Bits,
    page: Bits,
    /// From the front to the back, as places on the picture.
    windows: Vec<RECT>,
    screens: Vec<RECT>,
    at: (i32, i32),
    from: Option<(i32, i32)>,
    area: bool,
    font: HFONT,
    done: Option<RECT>,
}
thread_local!(static JOB: RefCell<Option<Job>> = const { RefCell::new(None) });

fn inside(r: &RECT, p: (i32, i32)) -> bool {
    p.0 >= r.left && p.0 < r.right && p.1 >= r.top && p.1 < r.bottom
}
/// The area between two corners, which may be any two.
fn between(a: (i32, i32), b: (i32, i32), size: (i32, i32)) -> RECT {
    RECT { left: a.0.min(b.0).max(0), top: a.1.min(b.1).max(0), right: a.0.max(b.0).min(size.0), bottom: a.1.max(b.1).min(size.1) }
}

impl Job {
    fn screen(&self) -> RECT {
        self.screens.iter().find(|s| inside(s, self.at)).copied().unwrap_or(RECT { left: 0, top: 0, right: self.size.0, bottom: self.size.1 })
    }
    /// What would be taken if it ended now.
    fn chosen(&self) -> RECT {
        match self.from {
            Some(f) if self.area => between(f, self.at, self.size),
            _ => self.windows.iter().find(|w| inside(w, self.at)).copied().unwrap_or_else(|| self.screen()),
        }
    }
    fn paint(&self, to: HDC) {
        let (w, h) = self.size;
        let r = self.chosen();
        let dc = self.page.dc;
        unsafe {
            let _ = BitBlt(dc, 0, 0, w, h, Some(self.dark.dc), 0, 0, SRCCOPY);
            let _ = BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(self.clear.dc), r.left, r.top, SRCCOPY);
            let gold = CreateSolidBrush(GOLD);
            for n in 0..2 {
                FrameRect(dc, &RECT { left: r.left - n, top: r.top - n, right: r.right + n, bottom: r.bottom + n }, gold);
            }
            let _ = DeleteObject(gold.into());
            let old = SelectObject(dc, self.font.into());
            SetBkMode(dc, TRANSPARENT);
            let s = self.screen();
            self.label(dc, "Arraste para recortar    ·    Clique pega a janela    ·    Enter pega a tela toda    ·    Esc cancela", ((s.left + s.right) / 2, s.top + 28), true);
            if self.area {
                let y = if r.top > 44 { r.top - 40 } else { r.top + 8 };
                self.label(dc, &format!("{} × {}", r.right - r.left, r.bottom - r.top), (r.left, y), false);
            }
            SelectObject(dc, old);
            let _ = BitBlt(to, 0, 0, w, h, Some(dc), 0, 0, SRCCOPY);
        }
    }
    /// Words on a dark capsule; `at` is the middle of its top, or its corner.
    unsafe fn label(&self, dc: HDC, s: &str, at: (i32, i32), middle: bool) {
        unsafe {
            let mut t: Vec<u16> = s.encode_utf16().collect();
            let mut z = SIZE::default();
            let _ = GetTextExtentPoint32W(dc, &t, &mut z);
            let (w, h) = (z.cx + 32, z.cy + 14);
            let x = if middle { at.0 - w / 2 } else { at.0 };
            let mut r = RECT { left: x, top: at.1, right: x + w, bottom: at.1 + h };
            let back = CreateSolidBrush(COLORREF(0x001a1614));
            let (b, p) = (SelectObject(dc, back.into()), SelectObject(dc, GetStockObject(NULL_PEN)));
            let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, h, h);
            SelectObject(dc, b);
            SelectObject(dc, p);
            let _ = DeleteObject(back.into());
            SetTextColor(dc, COLORREF(0x00f4f2f0));
            DrawTextW(dc, &mut t, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
    let job = |f: &mut dyn FnMut(&mut Job)| JOB.with(|j| if let Ok(mut j) = j.try_borrow_mut() { if let Some(j) = j.as_mut() { f(j) } });
    unsafe {
        let again = || {
            let _ = InvalidateRect(Some(h), None, false);
        };
        let end = || {
            let _ = ReleaseCapture();
            PostQuitMessage(0);
        };
        match m {
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                job(&mut |j| j.paint(dc));
                let _ = EndPaint(h, &p);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_SETCURSOR => {
                if let Ok(c) = LoadCursorW(None, IDC_CROSS) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_LBUTTONDOWN => {
                SetCapture(h);
                job(&mut |j| (j.at, j.from) = (at, Some(at)));
            }
            WM_MOUSEMOVE => {
                job(&mut |j| {
                    j.at = at;
                    j.area |= j.from.is_some_and(|f| (f.0 - at.0).abs().max((f.1 - at.1).abs()) > DRAG);
                });
                again();
            }
            WM_LBUTTONUP => {
                job(&mut |j| {
                    if j.from.is_some() {
                        j.at = at;
                        j.done = Some(j.chosen());
                    }
                });
                end();
            }
            WM_RBUTTONUP => end(),
            WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => end(),
            WM_KEYDOWN if w.0 as u16 == VK_RETURN.0 => {
                job(&mut |j| j.done = Some(j.screen()));
                end();
            }
            // Something else took the keyboard, so nobody could get out of here any more.
            WM_KILLFOCUS => end(),
            _ => return DefWindowProcW(h, m, w, l),
        }
    }
    LRESULT(0)
}

/// Let the user choose. `windows`: from the front to the back.
fn choose(windows: Vec<isize>) -> Option<Pixels> {
    unsafe {
        let m = |i| GetSystemMetrics(i);
        let (x, y, w, h) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN), m(SM_CXVIRTUALSCREEN), m(SM_CYVIRTUALSCREEN));
        let (clear, dark, page) = (Bits::new(w, h)?, Bits::new(w, h)?, Bits::new(w, h)?);
        let screen = GetDC(None);
        let copied = BitBlt(clear.dc, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT);
        ReleaseDC(None, screen);
        copied.ok()?;
        let _ = GdiFlush();
        let n = w as usize * h as usize * 4;
        let (from, to) = (std::slice::from_raw_parts(clear.data, n), std::slice::from_raw_parts_mut(dark.data, n));
        for (a, b) in from.iter().zip(to) {
            *b = (*a as u16 * 105 / 256) as u8;
        }
        let local = |r: RECT| RECT { left: (r.left - x).max(0), top: (r.top - y).max(0), right: (r.right - x).min(w), bottom: (r.bottom - y).min(h) };
        let windows = windows
            .into_iter()
            .filter_map(|h| {
                let mut r = RECT::default();
                // Without the invisible border around it.
                DwmGetWindowAttribute(util::hwnd(h), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).ok()?;
                Some(local(r)).filter(|r| r.right > r.left && r.bottom > r.top)
            })
            .collect();
        let all = util::monitors();
        let scale = all.first().map_or(1.0, |m| m.scale);
        let screens = all.iter().map(|m| local(RECT { left: m.x, top: m.y, right: m.x + m.w, bottom: m.y + m.h })).collect();
        let font = CreateFontW((-14.0 * scale) as i32, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let (cx, cy) = util::cursor();
        JOB.set(Some(Job { size: (w, h), clear, dark, page, windows, screens, at: (cx - x, cy - y), from: None, area: false, font, done: None }));

        let hi = GetModuleHandleW(None).ok()?;
        let name = w!("HorizonteSnip");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: name, ..Default::default() });
        let win = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, name, w!("Capturar tela"), WS_POPUP, x, y, w, h, None, None, Some(hi.into()), None);
        if let Ok(win) = win {
            let _ = ShowWindow(win, SW_SHOW);
            util::foreground(win);
            let _ = SetFocus(Some(win));
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let _ = DestroyWindow(win);
        }
        let job = JOB.take()?;
        let _ = DeleteObject(job.font.into());
        let r = job.done.filter(|r| r.right - r.left > 2 && r.bottom - r.top > 2)?;
        Some(cut(std::slice::from_raw_parts(job.clear.data, n), w as usize, r))
    }
}
/// Part of a picture. The screen has no transparency, whatever its fourth byte says.
fn cut(all: &[u8], width: usize, r: RECT) -> Pixels {
    let (w, h) = ((r.right - r.left) as usize, (r.bottom - r.top) as usize);
    let mut bgra = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let i = ((r.top as usize + y) * width + r.left as usize) * 4;
        bgra.extend_from_slice(&all[i..i + w * 4]);
    }
    bgra.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    Pixels { w: w as u32, h: h as u32, bgra }
}

/// Where the pictures go: the folder Windows uses for them, wherever the user moved it.
fn folder() -> std::path::PathBuf {
    use windows::Win32::UI::Shell::*;
    let known = unsafe { SHGetKnownFolderPath(&FOLDERID_Pictures, KNOWN_FOLDER_FLAG(0), None) }.map(util::take).ok();
    known.map(std::path::PathBuf::from).unwrap_or_else(util::data_dir).join("Capturas Horizonte")
}

/// The screen is being cut: nothing of ours may come in front of it.
pub fn busy() -> bool {
    BUSY.load(SeqCst)
}
/// `wait`: something of ours is still on its way out of the picture.
pub fn start(link: &Link, windows: Vec<isize>, wait: bool) {
    if BUSY.swap(true, SeqCst) {
        return;
    }
    let link = link.clone();
    util::thread("snip", move || {
        if wait {
            std::thread::sleep(std::time::Duration::from_millis(320));
        }
        let p = choose(windows);
        BUSY.store(false, SeqCst);
        let Some(p) = p else { return };
        let dir = folder();
        let path = dir.join(format!("Captura {}.png", date::stamp(util::local_now())));
        let saved = std::fs::create_dir_all(&dir).is_ok() && smooth_platform::image::save_png(&path, &p).is_ok();
        let k = (crate::jobs::BIG as f32 / p.w.max(p.h) as f32).min(1.0);
        let c = saved.then(|| Copied {
            kind: StashKind::Image(path.to_string_lossy().into_owned()),
            picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot: true }),
            small: Some(p.shrink(((p.w as f32 * k) as u32).max(1), ((p.h as f32 * k) as u32).max(1))),
        });
        link.send(Msg::Snipped(p, c));
    });
}
