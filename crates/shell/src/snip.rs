//! Taking a picture of the screen: it stands still and darkens, and what is chosen stays bright.
//! Dragging takes an area, a click the window under the pointer, Enter the whole screen, Esc nothing.
//! After that it can be drawn and written on.
use crate::jobs::{Copied, Link, Msg};
use smooth_core::{annotate, date};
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
pub struct Bits {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub data: *mut u8,
}
impl Bits {
    pub fn new(w: i32, h: i32) -> Option<Bits> {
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

/// What becomes of the part that is chosen.
#[derive(Clone, Copy, PartialEq)]
pub enum For {
    /// Kept as a picture.
    Picture,
    /// The same, after somebody has drawn on it.
    Drawing,
    /// Only the words in it.
    Words,
    /// It is filmed.
    Film,
}
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Arrow,
    Text,
    Light,
    Blur,
}
#[derive(Clone, Copy, PartialEq)]
enum Button {
    Tool(Tool),
    Color(usize),
    Gap,
    Undo,
    /// Take the words out of it instead.
    Read,
    Cancel,
    Done,
}
/// Blue, green, red, as they lie in memory.
const COLORS: [[u8; 3]; 4] = [[68, 59, 255], [10, 204, 255], [89, 199, 52], [255, 132, 10]];
/// The dark of the bar.
const INK: [u8; 3] = [30, 25, 22];
fn whole(r: RECT) -> (f32, f32, f32, f32) {
    (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32)
}
struct Mark {
    tool: Tool,
    a: (i32, i32),
    b: (i32, i32),
    color: usize,
    text: String,
}
/// What is being done to the part that was chosen.
struct Edit {
    r: RECT,
    marks: Vec<Mark>,
    tool: Tool,
    color: usize,
    /// The last mark is still being drawn, or written.
    drawing: bool,
    typing: bool,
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
    /// The signs of Windows.
    icons: HFONT,
    /// For what is written on the picture.
    pen: HFONT,
    scale: f32,
    what: For,
    /// What a film hears: the computer, the microphone.
    ears: [bool; 2],
    edit: Option<Edit>,
    /// The picture, and where on it that was.
    done: Option<(Pixels, RECT)>,
}
thread_local!(static JOB: RefCell<Option<Job>> = const { RefCell::new(None) });

fn inside(r: &RECT, p: (i32, i32)) -> bool {
    p.0 >= r.left && p.0 < r.right && p.1 >= r.top && p.1 < r.bottom
}
/// The area between two corners, which may be any two.
fn between(a: (i32, i32), b: (i32, i32), size: (i32, i32)) -> RECT {
    RECT { left: a.0.min(b.0).max(0), top: a.1.min(b.1).max(0), right: a.0.max(b.0).min(size.0), bottom: a.1.max(b.1).min(size.1) }
}

impl Edit {
    /// Whoever writes is done with that.
    fn written(&mut self) {
        if std::mem::take(&mut self.typing) && self.marks.last().is_some_and(|m| m.text.trim().is_empty()) {
            self.marks.pop();
        }
    }
    fn undo(&mut self) {
        (self.typing, self.drawing) = (false, false);
        self.marks.pop();
    }
    fn key(&mut self, c: u16) {
        let Some(m) = self.marks.last_mut().filter(|_| self.typing) else { return };
        match c {
            8 => drop(m.text.pop()),
            0..=31 | 127 => {}
            c => m.text.extend(char::from_u32(c as u32)),
        }
    }
}
/// The sign of the sound of the computer or of the microphone.
pub fn ear(n: usize, on: bool) -> &'static str {
    match (n, on) {
        (0, true) => "\u{e767}",
        (0, false) => "\u{e74f}",
        (_, true) => "\u{e720}",
        _ => "\u{ec54}",
    }
}
impl Job {
    /// The switches for the sound of a film, while no area is being drawn.
    fn ears(&self) -> Vec<RECT> {
        if self.what != For::Film || self.area {
            return vec![];
        }
        let s = self.screen();
        let k = |v: f32| (v * self.scale) as i32;
        let (mid, top) = ((s.left + s.right) / 2, s.top + 28 + k(54.0));
        [-k(298.0), k(6.0)].map(|x| RECT { left: mid + x, top, right: mid + x + k(292.0), bottom: top + k(46.0) }).to_vec()
    }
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
    /// It is chosen: draw on it, or be done.
    fn choose(&mut self, r: RECT) -> bool {
        self.from = None;
        if r.right - r.left < 3 || r.bottom - r.top < 3 {
            return true;
        }
        if self.what == For::Drawing {
            self.edit = Some(Edit { r, marks: vec![], tool: Tool::Arrow, color: 0, drawing: false, typing: false });
            return false;
        }
        let n = self.size.0 as usize * self.size.1 as usize * 4;
        self.done = Some((cut(unsafe { std::slice::from_raw_parts(self.clear.data, n) }, self.size.0 as usize, r), r));
        true
    }
    /// The picture as it will be kept, put together on the page.
    fn compose(&self, e: &Edit, last: bool) {
        let (w, h) = self.size;
        let (dc, r) = (self.page.dc, e.r);
        let clip = (r.left, r.top, r.right, r.bottom);
        unsafe {
            let _ = BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(self.clear.dc), r.left, r.top, SRCCOPY);
            for (i, m) in e.marks.iter().enumerate() {
                let _ = GdiFlush();
                let px = std::slice::from_raw_parts_mut(self.page.data, w as usize * h as usize * 4);
                let c = COLORS[m.color];
                match m.tool {
                    Tool::Arrow => annotate::arrow(px, w as usize, clip, m.a, m.b, c, 5.0 * self.scale),
                    Tool::Light => annotate::light(px, w as usize, annotate::area(m.a, m.b, clip), c),
                    Tool::Blur => annotate::blur(px, w as usize, annotate::area(m.a, m.b, clip), 15.0 * self.scale),
                    Tool::Text => {
                        let caret = e.typing && !last && i + 1 == e.marks.len();
                        let t: Vec<u16> = format!("{}{}", m.text, if caret { "|" } else { "" }).encode_utf16().collect();
                        let kept = SaveDC(dc);
                        IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
                        SelectObject(dc, self.pen.into());
                        SetBkMode(dc, TRANSPARENT);
                        let edge = (self.scale.round() as i32).max(1);
                        SetTextColor(dc, COLORREF(0x00140f10));
                        for (dx, dy) in [(-edge, 0), (edge, 0), (0, -edge), (0, edge), (edge, edge)] {
                            let _ = TextOutW(dc, m.a.0 + dx, m.a.1 + dy, &t);
                        }
                        SetTextColor(dc, COLORREF(u32::from_be_bytes([0, c[0], c[1], c[2]])));
                        let _ = TextOutW(dc, m.a.0, m.a.1, &t);
                        let _ = RestoreDC(dc, kept);
                    }
                }
            }
            let _ = GdiFlush();
        }
    }
    /// The buttons below the picture, or above, or in it where there is no room. With their icon, if they have one.
    fn tools(&self, e: &Edit) -> Vec<(RECT, Button, &'static str, char)> {
        let s = |v: f32| (v * self.scale).round() as i32;
        let all = [
            (Button::Tool(Tool::Arrow), "Seta", '\0', 84.0),
            (Button::Tool(Tool::Text), "Texto", '\u{E8D2}', 90.0),
            (Button::Tool(Tool::Light), "Destaque", '\u{E7E6}', 116.0),
            (Button::Tool(Tool::Blur), "Borrão", '\u{ED1A}', 100.0),
            (Button::Gap, "", '\0', 17.0),
            (Button::Color(0), "", '\0', 36.0),
            (Button::Color(1), "", '\0', 36.0),
            (Button::Color(2), "", '\0', 36.0),
            (Button::Color(3), "", '\0', 36.0),
            (Button::Gap, "", '\0', 17.0),
            (Button::Undo, "", '\u{E7A7}', 46.0),
            (Button::Read, "Copiar texto", '\u{E8C8}', 146.0),
            (Button::Cancel, "", '\u{E711}', 46.0),
            (Button::Done, "Salvar", '\u{E73E}', 104.0),
        ];
        let (w, h) = (all.iter().map(|b| s(b.3)).sum::<i32>() + s(14.0), s(56.0));
        let mid = ((e.r.left + e.r.right) / 2, (e.r.top + e.r.bottom) / 2);
        let screen = self.screens.iter().find(|q| inside(q, mid)).copied().unwrap_or(RECT { left: 0, top: 0, right: self.size.0, bottom: self.size.1 });
        let gap = s(14.0);
        let y = if e.r.bottom + gap + h <= screen.bottom {
            e.r.bottom + gap
        } else if e.r.top - gap - h >= screen.top {
            e.r.top - gap - h
        } else {
            screen.bottom - h - s(22.0)
        };
        let mut x = (mid.0 - w / 2).min(screen.right - w - gap).max(screen.left + gap) + s(7.0);
        all.into_iter()
            .map(|(b, label, icon, bw)| {
                let q = RECT { left: x, top: y, right: x + s(bw), bottom: y + h };
                x = q.right;
                (q, b, label, icon)
            })
            .collect()
    }
    /// A smooth box on the page. Colours as they lie in memory.
    fn plate(&self, r: RECT, radius: f32, color: [u8; 3], alpha: f32) {
        self.on_page(|px, w, clip| annotate::round(px, w, clip, whole(r), radius * self.scale, color, alpha));
    }
    /// The same with a shadow and a fine edge: what buttons and words lie on.
    fn panel(&self, r: RECT, radius: f32) {
        let (r, q, k) = (whole(r), radius * self.scale, self.scale);
        self.on_page(|px, w, clip| {
            annotate::shadow(px, w, clip, (r.0, r.1 + 4.0 * k, r.2, r.3 + 4.0 * k), q, 18.0 * k, 0.45);
            annotate::round(px, w, clip, r, q, INK, 0.97);
            annotate::outline(px, w, clip, r, q, k.max(1.0), [255; 3], 0.16);
        });
    }
    fn on_page(&self, f: impl FnOnce(&mut [u8], usize, annotate::Area)) {
        let (w, h) = self.size;
        unsafe {
            let _ = GdiFlush();
            f(std::slice::from_raw_parts_mut(self.page.data, w as usize * h as usize * 4), w as usize, (0, 0, w, h));
        }
    }
    /// A press while drawing. `true`: that was the end.
    fn press(&mut self) -> bool {
        let at = self.at;
        let Some(e) = &self.edit else { return false };
        let hit = self.tools(e).into_iter().find(|b| inside(&b.0, at)).map(|b| b.1);
        let Some(e) = &mut self.edit else { return false };
        match hit {
            Some(Button::Done) => return self.finish(),
            Some(Button::Cancel) => return true,
            Some(Button::Read) => {
                let r = e.r;
                self.edit = None;
                self.what = For::Words;
                return self.choose(r);
            }
            Some(Button::Undo) => e.undo(),
            Some(Button::Color(c)) => {
                e.color = c;
                if e.typing {
                    e.marks.last_mut().into_iter().for_each(|m| m.color = c);
                }
            }
            Some(Button::Tool(t)) => {
                e.written();
                e.tool = t;
            }
            None if inside(&e.r, at) => {
                e.written();
                e.marks.push(Mark { tool: e.tool, a: at, b: at, color: e.color, text: String::new() });
                (e.typing, e.drawing) = (e.tool == Tool::Text, e.tool != Tool::Text);
            }
            Some(Button::Gap) | None => {}
        }
        false
    }
    fn finish(&mut self) -> bool {
        if let Some(mut e) = self.edit.take() {
            e.written();
            self.compose(&e, true);
            let n = self.size.0 as usize * self.size.1 as usize * 4;
            self.done = Some((cut(unsafe { std::slice::from_raw_parts(self.page.data, n) }, self.size.0 as usize, e.r), e.r));
        }
        true
    }
    fn paint_edit(&self, e: &Edit, to: HDC) {
        let (w, h) = self.size;
        let dc = self.page.dc;
        unsafe {
            let _ = BitBlt(dc, 0, 0, w, h, Some(self.dark.dc), 0, 0, SRCCOPY);
            self.compose(e, false);
            let gold = CreateSolidBrush(GOLD);
            for n in 1..3 {
                FrameRect(dc, &RECT { left: e.r.left - n, top: e.r.top - n, right: e.r.right + n, bottom: e.r.bottom + n }, gold);
            }
            let old = SelectObject(dc, self.font.into());
            SetBkMode(dc, TRANSPARENT);
            let tools = self.tools(e);
            let (first, last) = (tools[0].0, tools[tools.len() - 1].0);
            let k = self.scale;
            let s = |v: f32| (v * k).round() as i32;
            self.panel(RECT { left: first.left - s(7.0), top: first.top, right: last.right + s(7.0), bottom: first.bottom }, 18.0);
            for (r, b, label, icon) in tools {
                let q = RECT { left: r.left + s(2.0), top: r.top + s(8.0), right: r.right - s(2.0), bottom: r.bottom - s(8.0) };
                let (x, y) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
                let dot = |d: f32, c: [u8; 3]| self.on_page(|px, w, clip| annotate::round(px, w, clip, (x - d * k, y - d * k, x + d * k, y + d * k), 99.0 * k, c, 1.0));
                let mut ink = [240, 242, 244];
                match b {
                    Button::Color(c) => {
                        if c == e.color {
                            dot(14.0, [255; 3]);
                            dot(12.0, INK);
                        }
                        dot(9.0, COLORS[c]);
                        continue;
                    }
                    Button::Gap => {
                        self.on_page(|px, w, clip| annotate::round(px, w, clip, (x - 0.5 * k, y - 13.0 * k, x + 0.5 * k, y + 13.0 * k), 0.0, [255; 3], 0.18));
                        continue;
                    }
                    Button::Tool(t) if t == e.tool => self.plate(q, 11.0, [255; 3], 0.17),
                    Button::Done => {
                        self.plate(q, 11.0, [255, 255, 255], 1.0);
                        ink = INK;
                    }
                    _ if !inside(&r, self.at) => {}
                    _ => self.plate(q, 11.0, [255; 3], 0.08),
                }
                if b == Button::Undo && e.marks.is_empty() {
                    ink = [120, 116, 112];
                }
                SetTextColor(dc, COLORREF(u32::from_be_bytes([0, ink[0], ink[1], ink[2]])));
                let write = |s: &str, r: RECT, f: HFONT, how| {
                    let (mut t, mut r) = (s.encode_utf16().collect::<Vec<u16>>(), r);
                    SelectObject(dc, f.into());
                    DrawTextW(dc, &mut t, &mut r, how | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP);
                };
                if label.is_empty() {
                    write(&icon.to_string(), r, self.icons, DT_CENTER);
                    continue;
                }
                let left = RECT { left: r.left + s(12.0), right: r.left + s(32.0), ..r };
                if icon == '\0' {
                    // The arrow is one of ours.
                    let (l, y) = (left.left, y as i32);
                    self.on_page(|px, w, clip| annotate::arrow(px, w, clip, (l + s(2.0), y + s(7.0)), (l + s(17.0), y - s(8.0)), ink, 2.4 * k));
                } else {
                    write(&icon.to_string(), left, self.icons, DT_CENTER);
                }
                write(label, RECT { left: r.left + s(38.0), ..r }, self.font, DT_LEFT);
            }
            let _ = DeleteObject(gold.into());
            SelectObject(dc, old);
            let _ = BitBlt(to, 0, 0, w, h, Some(dc), 0, 0, SRCCOPY);
        }
    }
    fn paint(&self, to: HDC) {
        if let Some(e) = &self.edit {
            return self.paint_edit(e, to);
        }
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
            let hint = match self.what {
                For::Words => "Arraste em volta do texto para copiar    ·    Enter lê a tela toda    ·    Esc cancela",
                For::Film => "Arraste a área para gravar    ·    Clique grava a janela    ·    Enter grava a tela toda    ·    Esc cancela",
                _ => "Arraste para recortar    ·    Clique pega a janela    ·    Enter pega a tela toda    ·    Esc cancela",
            };
            self.label(dc, hint, ((s.left + s.right) / 2, s.top + 28), true);
            for (n, (r, name)) in self.ears().into_iter().zip(["Som do computador", "Microfone"]).enumerate() {
                let (on, k) = (self.ears[n], |v: f32| (v * self.scale) as i32);
                self.panel(r, 14.0);
                SetTextColor(dc, COLORREF(if on { 0x00f4f2f0 } else { 0x00908a86 }));
                let put = |t: &str, mut r: RECT, how| {
                    let mut t: Vec<u16> = t.encode_utf16().collect();
                    DrawTextW(dc, &mut t, &mut r, how | DT_VCENTER | DT_SINGLELINE);
                };
                put(name, RECT { left: r.left + k(46.0), ..r }, DT_LEFT);
                if on {
                    SetTextColor(dc, GOLD);
                }
                put(if on { "Ligado" } else { "Desligado" }, RECT { right: r.right - k(16.0), ..r }, DT_RIGHT);
                SelectObject(dc, self.icons.into());
                put(ear(n, on), RECT { left: r.left + k(16.0), ..r }, DT_LEFT);
                SelectObject(dc, self.font.into());
            }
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
            let (w, h) = (z.cx + (36.0 * self.scale) as i32, z.cy + (18.0 * self.scale) as i32);
            let x = if middle { at.0 - w / 2 } else { at.0 };
            let mut r = RECT { left: x, top: at.1, right: x + w, bottom: at.1 + h };
            self.panel(r, 14.0);
            SetTextColor(dc, COLORREF(0x00f4f2f0));
            DrawTextW(dc, &mut t, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
    let job = |f: &mut dyn FnMut(&mut Job)| JOB.with(|j| if let Ok(mut j) = j.try_borrow_mut() { if let Some(j) = j.as_mut() { f(j) } });
    unsafe {
        let editing = || JOB.with(|j| j.try_borrow().is_ok_and(|j| j.as_ref().is_some_and(|j| j.edit.is_some())));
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
                let mut over = IDC_CROSS;
                job(&mut |j| {
                    if let Some(e) = &j.edit {
                        over = match () {
                            _ if j.tools(e).iter().any(|b| inside(&b.0, j.at)) => IDC_HAND,
                            _ if !inside(&e.r, j.at) => IDC_ARROW,
                            _ if e.tool == Tool::Text => IDC_IBEAM,
                            _ => IDC_CROSS,
                        };
                    } else if j.ears().iter().any(|r| inside(r, j.at)) {
                        over = IDC_HAND;
                    }
                });
                if let Ok(c) = LoadCursorW(None, over) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_LBUTTONDOWN => {
                SetCapture(h);
                let mut over = false;
                job(&mut |j| {
                    j.at = at;
                    if j.edit.is_some() {
                        over = j.press();
                    } else if let Some(n) = j.ears().iter().position(|r| inside(r, at)) {
                        j.ears[n] ^= true;
                    } else {
                        j.from = Some(at);
                    }
                });
                if over {
                    end();
                } else {
                    // Another window may have had the keyboard since.
                    let _ = SetFocus(Some(h));
                    again();
                }
            }
            WM_MOUSEMOVE => {
                job(&mut |j| {
                    j.at = at;
                    if let Some(e) = &mut j.edit {
                        if let Some(m) = e.marks.last_mut().filter(|_| e.drawing) {
                            m.b = at;
                        }
                    }
                    j.area |= j.from.is_some_and(|f| (f.0 - at.0).abs().max((f.1 - at.1).abs()) > DRAG);
                });
                again();
            }
            WM_LBUTTONUP => {
                let mut over = false;
                job(&mut |j| {
                    j.at = at;
                    if let Some(e) = &mut j.edit {
                        // A click without a way is no arrow.
                        let small = e.marks.last().is_some_and(|m| (m.a.0 - m.b.0).abs().max((m.a.1 - m.b.1).abs()) < DRAG);
                        if std::mem::take(&mut e.drawing) && small {
                            e.marks.pop();
                        }
                    } else if j.from.is_some() {
                        over = j.choose(j.chosen());
                    }
                });
                if over {
                    end();
                } else {
                    let _ = ReleaseCapture();
                    again();
                }
            }
            WM_RBUTTONUP if !editing() => end(),
            WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 || w.0 as u16 == VK_RETURN.0 => {
                let enter = w.0 as u16 == VK_RETURN.0;
                let mut over = false;
                job(&mut |j| match &mut j.edit {
                    // First only the writing ends.
                    Some(e) if e.typing => e.written(),
                    Some(_) => over = !enter || j.finish(),
                    None => over = !enter || j.choose(j.screen()),
                });
                if over {
                    end();
                } else {
                    again();
                }
            }
            WM_KEYDOWN if w.0 as u16 == VK_Z.0 && GetKeyState(VK_CONTROL.0 as i32) < 0 => {
                job(&mut |j| j.edit.iter_mut().for_each(|e| e.undo()));
                again();
            }
            WM_CHAR => {
                job(&mut |j| j.edit.iter_mut().for_each(|e| e.key(w.0 as u16)));
                again();
            }
            // Something else took the keyboard, so nobody could get out of here any more. What has been drawn is worth
            // waiting for; a click brings the keyboard back.
            WM_KILLFOCUS if !editing() => end(),
            _ => return DefWindowProcW(h, m, w, l),
        }
    }
    LRESULT(0)
}

/// Let the user choose. `windows`: from the front to the back.
/// The place it returns is one of the desktop. Which of the uses it was in the end may have changed.
fn choose(windows: Vec<isize>, what: For, ears: [bool; 2]) -> Option<(Pixels, RECT, For, [bool; 2])> {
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
        let font = CreateFontW((-15.0 * scale) as i32, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, if util::win11() { w!("Segoe UI Variable Text") } else { w!("Segoe UI") });
        let icons = CreateFontW((-18.0 * scale) as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, if util::win11() { w!("Segoe Fluent Icons") } else { w!("Segoe MDL2 Assets") });
        let pen = CreateFontW((-24.0 * scale) as i32, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
        let (cx, cy) = util::cursor();
        JOB.set(Some(Job { size: (w, h), clear, dark, page, windows, screens, at: (cx - x, cy - y), from: None, area: false, font, icons, pen, scale, what, ears, edit: None, done: None }));

        let hi = GetModuleHandleW(None).ok()?;
        let name = w!("CharmillionSnip");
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
        let _ = DeleteObject(job.pen.into());
        let _ = DeleteObject(job.icons.into());
        let (p, r) = job.done?;
        Some((p, RECT { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y }, job.what, job.ears))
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
    known.map(std::path::PathBuf::from).unwrap_or_else(util::data_dir).join("Capturas Charmillion")
}

/// The screen is being cut: nothing of ours may come in front of it.
pub fn busy() -> bool {
    BUSY.load(SeqCst)
}
/// `wait`: something of ours is still on its way out of the picture.
/// `sound`: for a film, that of the computer and that of the microphone.
pub fn start(link: &Link, windows: Vec<isize>, wait: bool, what: For, sound: (bool, bool)) {
    if BUSY.swap(true, SeqCst) {
        return;
    }
    let link = link.clone();
    util::thread("snip", move || {
        if wait {
            std::thread::sleep(std::time::Duration::from_millis(320));
        }
        let p = choose(windows, what, [sound.0, sound.1]);
        BUSY.store(false, SeqCst);
        let Some((p, place, what, [sound, voice])) = p else { return };
        match what {
            For::Words => return link.send(Msg::Words(smooth_platform::ocr::read(&p))),
            For::Film => {
                link.send(Msg::Ears(sound, voice));
                return crate::film::start(&link, place, sound, voice);
            }
            _ => {}
        }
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
