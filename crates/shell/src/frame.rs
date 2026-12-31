//! Our own windows, those in the middle of the screen: taken by an edge they change their size, by their head they move.
use crate::app::App;
use crate::input::Grab;
use crate::overlay::Slot;
use crate::state::*;
use crate::ui::Ctx;
use crate::views::topic;
use crate::{layout, win};
use smooth_core::config::Frame;
use smooth_core::{rect, Rect};
use smooth_platform::wins;
use std::time::Instant;

/// How far from the edge it can be taken, and from a corner.
const EDGE: f32 = 8.0;
const CORNER: f32 = 22.0;
/// What is empty this far down is the head.
const HEAD: f32 = 60.0;
const MARGIN: f32 = 6.0;
/// Which edges are being moved: -1 the left or upper one, 1 the right or lower one. None: all of it.
pub type Sides = (i8, i8);

pub struct Hold {
    n: usize,
    what: What,
    sides: Sides,
    start: Rect,
    from: (f32, f32),
    moved: bool,
}

/// The name its size is kept under, for those that can have another one.
pub fn name(w: &What) -> Option<&'static str> {
    Some(match w {
        What::Files => "arquivos",
        What::Settings(_) => "ajustes",
        What::Map => "mapa",
        What::Folder(_) => "pasta",
        What::Peek => "espiar",
        _ => return None,
    })
}
/// Smaller than this, something in it has no room.
fn least(name: &str) -> (f32, f32) {
    match name {
        "arquivos" => (760.0, 420.0),
        "ajustes" => (740.0, 520.0),
        "mapa" => (760.0, 440.0),
        "pasta" => (560.0, 340.0),
        _ => (480.0, 340.0),
    }
}
fn fit(r: Rect, least: (f32, f32), room: (f32, f32)) -> Rect {
    let side = |a: f32, n: f32, least: f32, room: f32| {
        let most = (room - 2.0 * MARGIN).max(1.0);
        let n = n.max(least).min(most);
        (a.min(room - MARGIN - n).max(MARGIN).round(), n.round())
    };
    let ((x, w), (y, h)) = (side(r.x, r.w, least.0, room.0), side(r.y, r.h, least.1, room.1));
    rect(x, y, w, h)
}
/// The size and the place the user gave it.
pub fn kept(st: &State, ctx: Ctx, w: &What) -> Option<Rect> {
    let n = name(w).filter(|_| !st.wide)?;
    let f = st.cfg.frames.iter().find(|f| f.name == n)?;
    Some(fit(rect(f.x, f.y, f.w, f.h), least(n), (ctx.w, ctx.h)))
}
pub fn place(st: &State, ctx: Ctx, w: &What, s: (f32, f32)) -> Rect {
    kept(st, ctx, w).unwrap_or_else(|| layout::middle(ctx, s))
}
/// Which edges are under the pointer.
pub fn sides(r: Rect, x: f32, y: f32) -> Option<Sides> {
    if !r.contains(x, y) {
        return None;
    }
    let near = |a: f32, b: f32, reach: f32| if a < reach { -1 } else if b < reach { 1 } else { 0 };
    let (l, t, e, b) = (x - r.x, y - r.y, r.right() - x, r.bottom() - y);
    let (h, v) = (near(l, e, EDGE), near(t, b, EDGE));
    let (wide, tall) = (near(l, e, CORNER), near(t, b, CORNER));
    match (h, v) {
        (0, 0) => None,
        (h, 0) => Some((h, tall)),
        (0, v) => Some((wide, v)),
        both => Some(both),
    }
}
/// `r` after the pointer has gone this far. The edge across stays where it is.
fn stretch(r: Rect, s: Sides, by: (f32, f32), least: (f32, f32), room: (f32, f32)) -> Rect {
    let side = |a: f32, n: f32, s: i8, by: f32, least: f32, room: f32| {
        let end = a + n;
        let least = least.min(n);
        match s {
            -1 => {
                let a = (a + by).max(MARGIN).min(end - least);
                (a, end - a)
            }
            1 => (a, (n + by).min(room - MARGIN - a).max(least)),
            _ => (a, n),
        }
    };
    if s == (0, 0) {
        return fit(rect(r.x + by.0, r.y + by.1, r.w, r.h), (0.0, 0.0), room);
    }
    let ((x, w), (y, h)) = (side(r.x, r.w, s.0, by.0, least.0, room.0), side(r.y, r.h, s.1, by.1, least.1, room.1));
    rect(x.round(), y.round(), w.round(), h.round())
}
pub fn cursor(s: Sides) -> win::Look {
    match s {
        (_, 0) => win::Look::Wide,
        (0, _) => win::Look::Tall,
        (a, b) if a == b => win::Look::Down,
        _ => win::Look::Up,
    }
}

impl App {
    /// The edges of an open window under this point of the screen.
    pub fn at_side(&self, n: usize, x: f32, y: f32) -> Option<Sides> {
        if self.shown.menu.is_some() {
            return None;
        }
        let s = self.screens[n].surface(Slot::Sheet).filter(|s| name(&s.what).is_some())?;
        sides(s.rect, x, y)
    }
    /// The button went down: whether an edge or the head was taken by it.
    pub fn take_frame(&mut self, n: usize, h: isize, x: f32, y: f32, empty: bool) -> bool {
        let Some((what, r)) = self.screens[n].surface(Slot::Sheet).filter(|s| name(&s.what).is_some() && s.rect.contains(x, y)).map(|s| (s.what.clone(), s.rect)) else { return false };
        let sides = self.at_side(n, x, y);
        if sides.is_none() && !(empty && y - r.y < HEAD) {
            return false;
        }
        if wins::foreground() != h {
            self.keep_open(h);
        }
        if sides.is_none() {
            // Twice on the head: large, or as before.
            let twice = self.headed.replace((Instant::now(), self.last)).is_some_and(|(t, p)| t.elapsed() < smooth_platform::tray::double_click_time() && (p.0 - self.last.0).abs() + (p.1 - self.last.1).abs() < 8);
            if twice {
                self.headed = None;
                self.st.wide ^= true;
                self.dirty |= topic::VIEW;
                return true;
            }
            if self.st.wide {
                return true;
            }
        }
        self.set_field(self.home_field());
        win::capture(Some(h));
        self.grab = Grab::Frame(Hold { n, what, sides: sides.unwrap_or_default(), start: r, from: (x, y), moved: false });
        true
    }
    pub fn pull_frame(&mut self, x: f32, y: f32) {
        let Grab::Frame(h) = &mut self.grab else { return };
        let by = (x - h.from.0, y - h.from.1);
        if !h.moved && by.0.hypot(by.1) < 3.0 {
            return;
        }
        h.moved = true;
        let (Some(name), Some(screen)) = (name(&h.what), self.screens.get(h.n)) else { return };
        let r = stretch(h.start, h.sides, by, least(name), screen.room());
        self.st.wide = false;
        self.shown.sizing = true;
        let f = Frame { name: name.into(), x: r.x, y: r.y, w: r.w, h: r.h };
        match self.st.cfg.frames.iter_mut().find(|f| f.name == name) {
            Some(old) => *old = f,
            None => self.st.cfg.frames.push(f),
        }
        self.dirty |= topic::VIEW;
    }
    pub fn drop_frame(&mut self) {
        if std::mem::take(&mut self.shown.sizing) {
            self.unsaved.config = true;
            self.after(crate::app::Tick::Save, 400);
        }
    }
}

/// As many side by side as before when it is as wide as before, more or fewer otherwise.
pub fn columns(w: f32, each: f32) -> usize {
    ((w / each).round() as usize).max(1)
}
/// The same for `n` things: a little more or fewer of them side by side, if that leaves no gap in the last row.
pub fn even(w: f32, each: f32, n: usize) -> usize {
    let best = columns(w, each);
    let near = |c: usize| (w / c as f32 / each - 1.0).abs();
    (1..=n).filter(|c| n % c == 0 && w / *c as f32 >= each * 0.8 && w / *c as f32 <= each * 1.4).min_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or(best)
}
/// The size of one of these windows, if it is not its usual one.
pub fn size(st: &State, ctx: Ctx, w: &What) -> Option<(f32, f32)> {
    kept(st, ctx, w).map(|r| (r.w, r.h))
}

#[cfg(test)]
mod tests {
    use super::*;
    const ROOM: (f32, f32) = (1920.0, 1080.0);
    #[test]
    fn edges_and_corners() {
        let r = rect(100.0, 100.0, 800.0, 600.0);
        assert_eq!(sides(r, 103.0, 400.0), Some((-1, 0)));
        assert_eq!(sides(r, 500.0, 697.0), Some((0, 1)));
        assert_eq!(sides(r, 895.0, 685.0), Some((1, 1)));
        assert_eq!(sides(r, 885.0, 103.0), Some((1, -1)));
        // The button that closes it is not in the way.
        assert_eq!(sides(r, 880.0, 120.0), None);
        assert_eq!(sides(r, 50.0, 120.0), None);
    }
    #[test]
    fn the_other_edge_stays() {
        let r = rect(400.0, 200.0, 1000.0, 660.0);
        let least = (700.0, 420.0);
        let q = stretch(r, (1, 1), (100.0, 50.0), least, ROOM);
        assert_eq!((q.x, q.y, q.w, q.h), (400.0, 200.0, 1100.0, 710.0));
        let q = stretch(r, (-1, 0), (900.0, 5.0), least, ROOM);
        assert_eq!((q.x, q.right(), q.h), (700.0, 1400.0, 660.0));
        let q = stretch(r, (1, 1), (9e3, 9e3), least, ROOM);
        assert_eq!((q.right(), q.bottom()), (1914.0, 1074.0));
        let q = stretch(r, (0, 0), (-9e3, 40.0), least, ROOM);
        assert_eq!((q.x, q.y, q.w, q.h), (6.0, 240.0, 1000.0, 660.0));
    }
    #[test]
    fn a_smaller_screen_still_shows_all_of_it() {
        let q = fit(rect(1500.0, 900.0, 1400.0, 900.0), (700.0, 420.0), (1280.0, 720.0));
        assert!(q.x >= 0.0 && q.y >= 0.0 && q.right() <= 1280.0 && q.bottom() <= 720.0);
    }
}
