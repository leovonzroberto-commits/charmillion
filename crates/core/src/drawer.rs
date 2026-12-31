//! The drawer at the side of the screen: where its things go, for each of its looks. In units of the interface; `y` goes
//! down, and the edge of the screen is at the right end unless it is said to be at the left.
use crate::config::Tray;
use crate::{rect, Rect};
use std::f32::consts::PI;

/// What is in a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// Chosen by the user.
    Kept(usize),
    /// Only there because it is open.
    Open(usize),
    /// Choose what is in it.
    More,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub who: Who,
    pub hit: Rect,
    /// Where its picture goes, if this look has any, and its name.
    pub icon: Option<Rect>,
    pub name: Option<Rect>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// What is seen of it at once.
    pub size: (f32, f32),
    /// All of it. More than that has to be scrolled.
    pub tall: f32,
    pub seats: Vec<Seat>,
    /// Between what was chosen and what is open.
    pub line: Option<Rect>,
    /// At both ends, if not all of it can be seen: the pointer there moves it along.
    pub ends: Option<[Rect; 2]>,
    /// Without a box it is not scrolled but goes on one by one: the first that is shown, and whether there are more
    /// before and after.
    pub from: usize,
    pub rest: (bool, bool),
    /// It has no box of glass: these are drawn instead.
    pub shapes: Vec<Vec<(f32, f32)>>,
}
/// How much of it is out of the screen, where it grows out of the edge.
pub const HANG: f32 = 30.0;
/// How tall an end is.
pub const END: f32 = 30.0;

/// Whether it draws its own shape.
pub fn free(how: Tray) -> bool {
    matches!(how, Tray::Bolhas | Tray::Leque | Tray::Onda | Tray::Colmeia)
}
/// The distance it keeps from the edge.
pub fn gap(how: Tray) -> f32 {
    match how {
        Tray::Colada => -HANG,
        Tray::Leque | Tray::Onda => 0.0,
        _ => 10.0,
    }
}
pub fn radius(how: Tray) -> f32 {
    match how {
        // Its own shape goes up to the ends.
        _ if free(how) => 0.0,
        Tray::Pilula => 34.0,
        Tray::Nomes | Tray::Lista => 22.0,
        _ => 28.0,
    }
}
fn soft(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

/// `high`: the room there is. `from`: how far it has gone on.
pub fn plan(how: Tray, kept: usize, open: usize, high: f32, left: bool, from: usize) -> Plan {
    let mut p = if free(how) { loose(how, kept, open, high, from) } else { boxed(how, kept, open, high) };
    if left {
        let w = p.size.0;
        let turn = |r: Rect| rect(w - r.right(), r.y, r.w, r.h);
        for s in &mut p.seats {
            (s.hit, s.icon, s.name) = (turn(s.hit), s.icon.map(turn), s.name.map(turn));
        }
        p.line = p.line.map(turn);
        p.ends = p.ends.map(|e| e.map(turn));
        p.shapes.iter_mut().flatten().for_each(|q| q.0 = w - q.0);
        // Words are read from the left on both sides, so the picture stays in front of its name.
        if how == Tray::Lista {
            for s in &mut p.seats {
                if let (Some(i), Some(n)) = (&mut s.icon, &mut s.name) {
                    i.x = s.hit.x + 10.0;
                    n.x = i.right() + 12.0;
                }
            }
        }
    }
    p
}
fn list(kept: usize, open: usize) -> impl Iterator<Item = Who> {
    (0..kept).map(Who::Kept).chain((0..open).map(Who::Open)).chain([Who::More])
}
/// Those that are shown of all, where `room` fit, or only `less` if there have to be ends to go on at. The way to change
/// it is always there. Also the first of them, and whether there are more on either side.
fn part(kept: usize, open: usize, room: usize, less: usize, from: usize) -> (Vec<Who>, usize, (bool, bool)) {
    let mut all: Vec<Who> = list(kept, open).collect();
    if all.len() <= room.max(2) {
        return (all, 0, (false, false));
    }
    all.pop();
    let n = less.max(2) - 1;
    let from = from.min(all.len() - n);
    let more = (from > 0, from + n < all.len());
    let mut v = all[from..from + n].to_vec();
    v.push(Who::More);
    (v, from, more)
}

fn boxed(how: Tray, kept: usize, open: usize, high: f32) -> Plan {
    // Columns, the size of a place, the picture in it, the edge all around.
    let (cols, w, h, icon, pad) = match how {
        Tray::Pilula => (1, 56.0, 60.0, 42.0, 7.0),
        Tray::Colada => (1, 60.0, 64.0, 46.0, 8.0),
        Tray::Grade => (3, 86.0, 88.0, 48.0, 10.0),
        Tray::Lista => (1, 212.0, 46.0, 30.0, 8.0),
        Tray::Nomes => (1, 172.0, 36.0, 0.0, 8.0),
        _ => (1, 84.0, 92.0, 54.0, 9.0),
    };
    let mut seats = vec![];
    let mut line = None;
    let (mut x, mut y) = (0, pad);
    let wide = cols as f32 * w;
    for who in list(kept, open) {
        if who == Who::Open(0) && kept > 0 {
            if x > 0 {
                (x, y) = (0, y + h);
            }
            line = Some(rect(pad + 10.0, y + 7.0, wide - 20.0, 1.0));
            y += 15.0;
        }
        let r = rect(pad + x as f32 * w, y, w, h);
        let (pic, name) = match how {
            Tray::Pilula | Tray::Colada => (Some(r.center(icon, icon)), None),
            Tray::Lista => (Some(rect(r.x + 10.0, r.cy() - icon / 2.0, icon, icon)), Some(rect(r.x + 22.0 + icon, r.y, w - icon - 32.0, h))),
            Tray::Nomes => (None, Some(r.inset(14.0, 0.0))),
            _ => (Some(rect(r.cx() - icon / 2.0, r.y + 7.0, icon, icon)), Some(rect(r.x + 3.0, r.bottom() - 27.0, w - 6.0, 18.0))),
        };
        seats.push(Seat { who, hit: r.inset(2.0, 2.0), icon: pic, name });
        x += 1;
        if x == cols {
            (x, y) = (0, y + h);
        }
    }
    let tall = if x > 0 { y + h } else { y } + pad;
    let beyond = if how == Tray::Colada { HANG } else { 0.0 };
    let size = (wide + 2.0 * pad + beyond, tall.min(high));
    let end = |y: f32| rect(0.0, y, wide + 2.0 * pad, END);
    let ends = (tall > high + 0.5).then(|| [end(0.0), end(size.1 - END)]);
    Plan { size, tall, seats, line, ends, ..Default::default() }
}

fn loose(how: Tray, kept: usize, open: usize, high: f32, from: usize) -> Plan {
    let mut p = Plan::default();
    let seat = |who, x: f32, y: f32, hit: f32, icon: f32| Seat { who, hit: rect(x - hit / 2.0, y - hit / 2.0, hit, hit), icon: Some(rect(x - icon / 2.0, y - icon / 2.0, icon, icon)), name: None };
    let round = |x: f32, y: f32, r: f32| (0..56).map(|n| n as f32 / 56.0 * 2.0 * PI).map(|a| (x + r * a.cos(), y + r * a.sin())).collect::<Vec<_>>();
    match how {
        Tray::Bolhas => {
            const EACH: f32 = 70.0;
            let (all, first, rest) = part(kept, open, ((high - 6.0) / EACH) as usize, ((high - 6.0 - 2.0 * END) / EACH) as usize, from);
            (p.from, p.rest) = (first, rest);
            let add = if rest == (false, false) { 0.0 } else { END };
            p.size = (88.0, all.len() as f32 * EACH + 6.0 + 2.0 * add);
            if add > 0.0 {
                let end = |y: f32| rect(26.0, y, 36.0, END);
                p.ends = Some([end(0.0), end(p.size.1 - END)]);
                p.shapes.extend([15.0, p.size.1 - 15.0].map(|y| round(44.0, y, 13.0)));
            }
            for (n, who) in all.into_iter().enumerate() {
                let x = if n % 2 == 0 { 53.0 } else { 35.0 };
                let y = 3.0 + add + (n as f32 + 0.5) * EACH;
                p.shapes.push(round(x, y, 32.0));
                p.seats.push(seat(who, x, y, 62.0, 38.0));
            }
        }
        Tray::Colmeia => {
            const R: f32 = 41.0;
            let (dx, dy) = (R * 1.5 + 5.0, R * 3f32.sqrt() + 5.0);
            let cols = if kept + open > 13 { 3 } else { 2 };
            let rows = |high: f32| ((high - dy / 2.0 - 8.0) / dy) as usize;
            let (all, first, rest) = part(kept, open, rows(high) * cols, rows(high - 2.0 * END) * cols, from);
            (p.from, p.rest) = (first, rest);
            let add = if rest == (false, false) { 0.0 } else { END };
            let rows = all.len().div_ceil(cols) as f32;
            let w = dx * (cols - 1) as f32 + 2.0 * R + 4.0;
            p.size = (w, rows * dy + dy / 2.0 + 4.0 + 2.0 * add);
            if add > 0.0 {
                let end = |y: f32| rect(w / 2.0 - 18.0, y, 36.0, END);
                p.ends = Some([end(0.0), end(p.size.1 - END)]);
                p.shapes.extend([15.0, p.size.1 - 15.0].map(|y| round(w / 2.0, y, 13.0)));
            }
            for (n, who) in all.into_iter().enumerate() {
                let (col, row) = (n % cols, n / cols);
                let x = w - 2.0 - R - col as f32 * dx;
                let y = 2.0 + add + dy / 2.0 + row as f32 * dy + if col % 2 == 1 { dy / 2.0 } else { 0.0 };
                // Six sides, a little round where they meet.
                let at = |k: usize, r: f32| ((k % 6) as f32 * PI / 3.0).sin_cos().pipe(|(s, c)| (x + r * c, y + r * s));
                let mut v = vec![];
                for k in 0..6 {
                    let (a, b, c) = (at(k + 5, R), at(k, R), at(k + 1, R));
                    let to = |p: (f32, f32), q: (f32, f32), t: f32| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
                    let (s, e) = (to(b, a, 0.24), to(b, c, 0.24));
                    v.extend((0..=6).map(|n| n as f32 / 6.0).map(|t| to(to(s, b, t), to(b, e, t), t)));
                }
                p.shapes.push(v);
                p.seats.push(seat(who, x, y, 60.0, 40.0));
            }
        }
        Tray::Onda => {
            const EACH: f32 = 64.0;
            const TAIL: f32 = 66.0;
            const DEEP: f32 = 96.0;
            let room = ((high - 2.0 * TAIL) / EACH) as usize;
            // Its tails have room for the ends.
            let (all, first, rest) = part(kept, open, room, room, from);
            (p.from, p.rest) = (first, rest);
            let h = all.len() as f32 * EACH + 2.0 * TAIL;
            if rest != (false, false) {
                let end = |y: f32| rect(DEEP - 40.0, y, 36.0, END);
                p.ends = Some([end(TAIL - END - 2.0), end(h - TAIL + 2.0)]);
            }
            let deep = |y: f32| DEEP * soft(y / 98.0) * soft((h - y) / 98.0) * (0.88 + 0.12 * (y / h * PI).sin());
            p.size = (DEEP + 4.0, h);
            let steps = (h / 4.0) as usize;
            let mut v = vec![(DEEP + 8.0, 0.0)];
            v.extend((0..=steps).map(|n| n as f32 / steps as f32 * h).map(|y| (DEEP + 4.0 - deep(y), y)));
            v.push((DEEP + 8.0, h));
            p.shapes.push(v);
            for (n, who) in all.into_iter().enumerate() {
                let y = TAIL + (n as f32 + 0.5) * EACH;
                p.seats.push(seat(who, DEEP + 4.0 - deep(y) * 0.52, y, 56.0, 42.0));
            }
        }
        _ => {
            const RINGS: [f32; 4] = [104.0, 172.0, 240.0, 308.0];
            const EACH: f32 = 62.0;
            const RIM: f32 = 42.0;
            // From one end of a half circle to the other, away from the edge at both.
            let turn = |r: f32| PI - 2.0 * (32.0 / r).asin();
            let room = |r: f32| (turn(r) / (EACH / r)) as usize + 1;
            let rings = RINGS.iter().filter(|r| 2.0 * (*r + RIM) <= high).count().max(1);
            // The way to change it is in the middle.
            let room_for = RINGS[..rings].iter().map(|r| room(*r)).sum::<usize>() + 1;
            let (all, first, rest) = part(kept, open, room_for, room_for, from);
            (p.from, p.rest) = (first, rest);
            let mut all = all.into_iter().filter(|w| *w != Who::More).peekable();
            let mut last = RINGS[0];
            let mut found = vec![];
            for r in RINGS {
                if all.peek().is_none() {
                    break;
                }
                last = r;
                let mine: Vec<_> = all.by_ref().take(room(r)).collect();
                let step = if mine.len() > 1 { (turn(r) / (mine.len() - 1) as f32).min(EACH / r * 1.3) } else { 0.0 };
                for (n, who) in mine.iter().enumerate() {
                    let a = (n as f32 - (mine.len() - 1) as f32 / 2.0) * step;
                    found.push((*who, r * a.cos(), r * a.sin()));
                }
            }
            let big = last + RIM;
            p.size = (big + 2.0, 2.0 * big + 4.0);
            let (x, y) = (big + 2.0, big + 2.0);
            let mut v: Vec<_> = (0..=80).map(|n| (n as f32 / 80.0 - 0.5) * PI).map(|a| (x - big * a.cos(), y + big * a.sin())).collect();
            // Its straight side is out of sight.
            v.extend([(x + 6.0, y + big), (x + 6.0, y - big)]);
            p.shapes.push(v);
            p.seats.extend(found.into_iter().map(|(who, dx, dy)| seat(who, x - dx, y + dy, 56.0, 42.0)));
            p.seats.push(seat(Who::More, x - 28.0, y, 40.0, 24.0));
            if rest != (false, false) {
                p.ends = Some([-52.0, 22.0].map(|dy| rect(x - 48.0, y + dy, 40.0, END)));
            }
        }
    }
    p.tall = p.size.1;
    p
}
trait Pipe: Sized {
    fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T {
        f(self)
    }
}
impl Pipe for (f32, f32) {}

#[cfg(test)]
mod tests {
    use super::*;
    fn meets(a: &Rect, b: &Rect) -> bool {
        a.x < b.right() - 0.5 && b.x < a.right() - 0.5 && a.y < b.bottom() - 0.5 && b.y < a.bottom() - 0.5
    }
    #[test]
    fn everything_has_a_place_of_its_own() {
        for how in Tray::ALL {
            for left in [false, true] {
                for (kept, open) in [(0, 0), (1, 0), (0, 3), (4, 2), (7, 4), (12, 0), (30, 6)] {
                    for high in [480.0, 760.0, 1200.0] {
                        let p = plan(*how, kept, open, high, left, 0);
                        let say = format!("{how:?} {left} {kept}+{open} in {high}");
                        assert!(p.size.1 <= high + 0.5, "{say}: {:?}", p.size);
                        assert_eq!(p.seats.iter().filter(|s| s.who == Who::More).count(), 1, "{say}");
                        if !free(*how) {
                            assert_eq!(p.seats.len(), kept + open + 1, "{say}");
                        } else {
                            assert!(p.seats.len() >= (kept + open + 1).min(5), "{say}: {}", p.seats.len());
                        }
                        for (n, s) in p.seats.iter().enumerate() {
                            for r in [Some(s.hit), s.icon, s.name].into_iter().flatten() {
                                assert!(r.x >= -0.5 && r.right() <= p.size.0 + 0.5 && r.y >= -0.5 && r.bottom() <= p.tall + 0.5, "{say}: {r:?} in {:?}", p.size);
                            }
                            for o in &p.seats[..n] {
                                let (a, b) = if free(*how) { (o.icon.unwrap(), s.icon.unwrap()) } else { (o.hit, s.hit) };
                                assert!(!meets(&a, &b), "{say}: {a:?} {b:?}");
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn what_was_chosen_comes_before_what_is_open() {
        let p = plan(Tray::Bolhas, 4, 6, 480.0, false, 0);
        assert_eq!(p.seats.iter().filter(|s| matches!(s.who, Who::Kept(_))).count(), 4);
        assert!(plan(Tray::Gaveta, 3, 2, 900.0, false, 0).line.is_some());
        assert!(plan(Tray::Gaveta, 0, 2, 900.0, false, 0).line.is_none());
    }
    #[test]
    fn all_of_it_can_be_reached() {
        for how in Tray::ALL.iter().filter(|t| free(**t)) {
            for left in [false, true] {
                let (mut seen, mut from) = (std::collections::HashSet::new(), 0);
                for _ in 0..60 {
                    let p = plan(*how, 40, 5, 640.0, left, from);
                    assert!(p.size.1 <= 640.5);
                    let e = p.ends.unwrap();
                    for (n, s) in p.seats.iter().enumerate() {
                        assert!(e.iter().all(|e| !meets(e, &s.icon.unwrap())), "{how:?} {n}: {e:?} {:?}", s.icon);
                    }
                    assert!(e.iter().all(|e| e.x >= -0.5 && e.right() <= p.size.0 + 0.5 && e.y >= -0.5 && e.bottom() <= p.size.1 + 0.5), "{how:?} {e:?} {:?}", p.size);
                    assert_eq!(p.rest.0, from > 0);
                    seen.extend(p.seats.iter().map(|s| format!("{:?}", s.who)));
                    if !p.rest.1 {
                        break;
                    }
                    from = p.from + 1;
                }
                assert_eq!(seen.len(), 46, "{how:?}");
                // Too far is the last there is.
                assert!(!plan(*how, 40, 5, 640.0, left, 999).rest.1);
            }
        }
        assert!(plan(Tray::Gaveta, 30, 0, 640.0, false, 0).ends.is_some() && plan(Tray::Gaveta, 3, 0, 640.0, false, 0).ends.is_none());
    }
}
