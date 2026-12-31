//! What the folder or the bar does when something is dragged near to it: its own outline changes. Nothing is laid
//! around it. Here is the outline; the glass takes that shape.
use crate::color::Color;
use crate::config::Catch;
use crate::{rect, Rect};
use std::f32::consts::PI;

/// The outline as it is by itself, in pixels of the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    Box(Rect, f32),
    /// Closed lines. Where two lie in each other, the inner one is a hole.
    Lines(Vec<Vec<(f32, f32)>>),
}
impl Default for Body {
    fn default() -> Self {
        Body::Box(Rect::default(), 0.0)
    }
}
impl Body {
    /// How far a point is outside; less than nothing inside.
    pub fn far(&self, x: f32, y: f32) -> f32 {
        match self {
            Body::Box(b, q) => outside(b, *q, x, y),
            Body::Lines(v) => {
                let (mut near, mut odd) = (f32::MAX, false);
                for (a, b) in edges(v) {
                    near = near.min(apart(a, b, x, y));
                    odd ^= crosses(a, b, y).is_some_and(|c| x < c);
                }
                if odd { -near } else { near }
            }
        }
    }
    /// The next point of the edge, which way is out there, and how far away that is.
    pub fn door(&self, (x, y): (f32, f32)) -> ((f32, f32), (f32, f32), f32) {
        let d = self.far(x, y);
        const E: f32 = 1.5;
        let (nx, ny) = (self.far(x + E, y) - self.far(x - E, y), self.far(x, y + E) - self.far(x, y - E));
        let l = nx.hypot(ny);
        let n = if l < 1e-3 { (0.0, -1.0) } else { (nx / l, ny / l) };
        ((x - n.0 * d, y - n.1 * d), n, d)
    }
}
fn edges(v: &[Vec<(f32, f32)>]) -> impl Iterator<Item = ((f32, f32), (f32, f32))> + '_ {
    v.iter().flat_map(|l| (0..l.len()).map(move |i| (l[i], l[(i + 1) % l.len()])))
}
/// Where a line crosses a height.
fn crosses(a: (f32, f32), b: (f32, f32), y: f32) -> Option<f32> {
    ((a.1 > y) != (b.1 > y)).then(|| a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0))
}
/// From a point to a line between two others.
fn apart(a: (f32, f32), b: (f32, f32), x: f32, y: f32) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let t = if l < 1e-6 { 0.0 } else { (((x - a.0) * dx + (y - a.1) * dy) / l).clamp(0.0, 1.0) };
    (x - a.0 - dx * t).hypot(y - a.1 - dy * t)
}

/// All in pixels of the screen.
#[derive(Clone, Debug)]
pub struct Scene<'a> {
    /// What takes it.
    pub home: &'a Body,
    /// The middle of what is dragged, and how far it reaches.
    pub at: (f32, f32),
    pub r: f32,
    /// 0: far away. 1: it touches.
    pub near: f32,
    /// In seconds, for what moves by itself.
    pub time: f32,
    /// Pixels to a unit.
    pub k: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub glass: Color,
    pub line: Color,
}
/// From how far away it is noticed, in units, beyond its own edge.
pub const REACH: f32 = 84.0;

fn soft(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}
fn outside(b: &Rect, q: f32, x: f32, y: f32) -> f32 {
    let q = q.min(b.w / 2.0).min(b.h / 2.0);
    let (dx, dy) = ((x - b.cx()).abs() - b.w / 2.0 + q, (y - b.cy()).abs() - b.h / 2.0 + q);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - q
}
/// Both at once, with a neck where they come close: `k` is how far they feel each other.
fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * h * k / 6.0
}
/// The same to a line that gets thinner.
fn taper(a: (f32, f32, f32), b: (f32, f32, f32), x: f32, y: f32) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let t = if l < 1e-6 { 0.0 } else { (((x - a.0) * dx + (y - a.1) * dy) / l).clamp(0.0, 1.0) };
    (x - a.0 - dx * t).hypot(y - a.1 - dy * t) - a.2 - (b.2 - a.2) * t
}
/// A line and the box it is in.
fn around(v: Vec<(f32, f32, f32)>) -> (Rect, Vec<(f32, f32, f32)>) {
    let e = v.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |m, p| (m.0.min(p.0 - p.2), m.1.min(p.1 - p.2), m.2.max(p.0 + p.2), m.3.max(p.1 + p.2)));
    (rect(e.0, e.1, e.2 - e.0, e.3 - e.1), v)
}
/// Whole numbers only, so that it is the same on every computer.
fn chance(n: u32) -> f32 {
    let mut v = n.wrapping_mul(0x9E37_79B1);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 13;
    v as f32 / u32::MAX as f32
}
/// How near `at` is to a place, from 0 to 1.
pub fn nearness(home: &Body, at: (f32, f32), r: f32, k: f32) -> f32 {
    soft(1.0 - (home.far(at.0, at.1) - r).max(0.0) / (REACH * k))
}

/// The outline is where this is nothing, as a function of a point and of how far that is from the home.
struct Form<'a> {
    how: Catch,
    s: &'a Scene<'a>,
    /// The next point of the edge, the way out, and along the edge.
    g: (f32, f32),
    n: (f32, f32),
    dist: f32,
    /// How much of it is there.
    e: f32,
    /// Where the liquid has got to.
    mid: (f32, f32),
    /// What is dragged is on the home itself, where only the liquid makes sense.
    deep: f32,
    /// The lines of the fingers, with their thickness, and the place each of them takes.
    arms: Vec<(Rect, Vec<(f32, f32, f32)>)>,
    /// Where the rubber is held.
    feet: [(f32, f32); 2],
}
impl<'a> Form<'a> {
    fn new(how: Catch, s: &'a Scene<'a>) -> Form<'a> {
        let (g, n, dist) = s.home.door(s.at);
        // Never more than where it is allows, or it would tear off.
        let e = s.near.min(soft(1.0 - (dist - s.r).max(0.0) / (REACH * s.k)));
        // It comes out of the home, and does not appear beside it.
        let from = dist.min(-0.55 * s.r);
        let l = from + (dist - from) * e;
        let mid = (g.0 + n.0 * l, g.1 + n.1 * l);
        let deep = if how == Catch::Liquido { 1.0 } else { soft((4.0 * s.k - dist) / (14.0 * s.k)) };
        let mut f = Form { how, s, g, n, dist, e, mid, deep, arms: vec![], feet: [g; 2] };
        if how == Catch::Dedos && e > 0.0 {
            f.arms = (-1..=1).map(|i| f.arm(i as f32)).map(around).collect();
        }
        if how == Catch::Simbionte && e > 0.0 {
            f.arms = (0..8).map(|i| f.tendril(i)).map(around).collect();
        }
        if how == Catch::Espinhos && e > 0.0 {
            f.arms = (-3..=3).map(|i| f.spike(i as f32)).map(around).collect();
        }
        if how == Catch::Elastico {
            f.feet = [-1.0, 1.0].map(|i| f.root(i * (34.0 + 62.0 * e) * s.k, 12.0));
        }
        f
    }
    /// From along the edge and out of it to a point of the screen.
    fn point(&self, t: f32, h: f32) -> (f32, f32) {
        (self.g.0 - self.n.1 * t + self.n.0 * h, self.g.1 + self.n.0 * t + self.n.1 * h)
    }
    /// A point below the edge, this far along it; around a corner too.
    fn root(&self, t: f32, below: f32) -> (f32, f32) {
        let below = below * self.s.k;
        let p = self.point(t, -below);
        let ((x, y), n, d) = self.s.home.door(p);
        if d > 1.0 - below { (x - n.0 * below, y - n.1 * below) } else { p }
    }
    /// One finger: up beside what is dragged and around it.
    fn arm(&self, i: f32) -> Vec<(f32, f32, f32)> {
        let (k, r, e) = (self.s.k, self.s.r, self.e);
        let turn = i * 0.74 * PI;
        let to = (turn.sin() * r * 0.98, self.dist - turn.cos() * r * 0.96);
        let root = self.root(i * 20.0 * k, 9.0);
        let bow = self.point(i * (22.0 * k + r * 1.25), (to.1 - 9.0 * k) * 0.5 - r * 0.10);
        let to = self.point(to.0, to.1);
        // The last one also swings a little, each in its own time.
        let hum = |u: f32| (self.s.time * 5.0 + i * 1.7 + u * 3.0).sin() * 3.5 * k * (u * PI).sin();
        (0..=7)
            .map(|n| {
                let u = n as f32 / 7.0 * e;
                let v = 1.0 - u;
                let on = |a: f32, b: f32, c: f32| v * v * a + 2.0 * v * u * b + u * u * c;
                (on(root.0, bow.0, to.0) - self.n.1 * hum(u), on(root.1, bow.1, to.1) + self.n.0 * hum(u), (9.5 - 3.5 * u) * k * (e * 4.0).min(1.0))
            })
            .collect()
    }
    /// One of many that feel their way to it and wind around it. The last ones only wave beside it.
    fn tendril(&self, i: usize) -> Vec<(f32, f32, f32)> {
        let (k, r, e, time) = (self.s.k, self.s.r, self.e, self.s.time);
        let of = |m: f32| chance(i as u32 * 31 + m as u32);
        let left = if i % 2 == 0 { 1.0 } else { -1.0 };
        let swing = |u: f32| (time * (3.2 + 2.6 * of(1.0)) + i as f32 * 2.1 + u * 5.0).sin() * (5.0 + 5.0 * of(2.0)) * k * u;
        let free = i >= 6;
        let (from, bow, to, thick) = if free {
            let t = left * (76.0 + 12.0 * of(3.0)) * k;
            let tall = (26.0 + 30.0 * of(4.0)) * k;
            (t, (t + left * 7.0 * k, tall * 0.6), (t - left * (12.0 + 16.0 * of(5.0)) * k, tall), 9.0)
        } else {
            let n = (i / 2) as f32;
            let turn = left * (0.36 + 0.24 * n + 0.05 * of(3.0)) * PI;
            let reach = r * (0.88 + 0.10 * n);
            let to = (turn.sin() * reach, self.dist - turn.cos() * reach);
            (left * (8.0 + 19.0 * n) * k, (left * (12.0 * k + r * (0.45 + 0.50 * n)), to.1 * 0.42 - 6.0 * k), to, 12.5 - 1.5 * n)
        };
        let root = self.root(from, 9.0);
        let (bow, to) = (self.point(bow.0, bow.1), self.point(to.0, to.1));
        // Each in its own time, but all there in the end.
        let grown = (e * (1.25 + 0.5 * of(6.0)) - 0.25 * of(7.0)).clamp(0.0, 1.0);
        (0..=6)
            .map(|n| {
                let u = n as f32 / 6.0 * grown;
                let v = 1.0 - u;
                let on = |a: f32, b: f32, c: f32| v * v * a + 2.0 * v * u * b + u * u * c;
                let tip = 1.0 - n as f32 / 6.0;
                (on(root.0, bow.0, to.0) - self.n.1 * swing(u), on(root.1, bow.1, to.1) + self.n.0 * swing(u), (2.6 + (thick - 2.6) * tip) * k * (grown * 5.0).min(1.0))
            })
            .collect()
    }
    /// One thorn that points to it.
    fn spike(&self, i: f32) -> Vec<(f32, f32, f32)> {
        let (k, r, e) = (self.s.k, self.s.r, self.e);
        let root = self.root(i * 23.0 * k, 9.0);
        let beat = 0.80 + 0.20 * (self.s.time * 7.0 + i * 2.4).sin();
        let side = i / 3.6;
        // Those in the middle reach it, those at the side only try.
        let (dx, dy) = (self.s.at.0 - root.0, self.s.at.1 - root.1);
        let long = dx.hypot(dy).max(1.0);
        let far = ((long - r * 0.42).max(20.0 * k) * (1.0 - side * side * 0.62) * beat * e).max(1.0);
        (0..=1).map(|n| n as f32).map(|u| (root.0 + dx / long * far * u, root.1 + dy / long * far * u, (11.0 - 8.6 * u) * k * (e * 5.0).min(1.0))).collect()
    }
    fn hand(&self, x: f32, y: f32) -> f32 {
        let mut best = f32::MAX;
        for (a, v) in &self.arms {
            // It cannot be nearer than the box around it.
            let (dx, dy) = ((a.x - x).max(x - a.right()).max(0.0), (a.y - y).max(y - a.bottom()).max(0.0));
            if dx.hypot(dy) < best {
                best = v.windows(2).fold(best, |m, w| m.min(taper(w[0], w[1], x, y)));
            }
        }
        best
    }
    /// How far out the liquid has got.
    fn mid_up(&self) -> f32 {
        (self.mid.0 - self.g.0) * self.n.0 + (self.mid.1 - self.g.1) * self.n.1
    }
    fn liquid(&self, x: f32, y: f32, b: f32) -> f32 {
        let (s, e) = (self.s, self.e);
        let (dx, dy) = (x - self.mid.0, y - self.mid.1);
        let t = dy.atan2(dx);
        // Its skin is never quite still.
        let skin = ((t * 3.0 + s.time * 5.0).sin() + (t * 2.0 - s.time * 3.4).sin()) * 0.8 * s.k * e;
        melt(b, dx.hypot(dy) - s.r * (0.25 + 0.75 * e) + skin, (8.0 + 84.0 * e) * s.k)
    }
    fn at(&self, x: f32, y: f32, b: f32) -> f32 {
        if self.deep >= 1.0 {
            return self.liquid(x, y, b);
        }
        let own = self.own(x, y, b);
        if self.deep <= 0.0 { own } else { own + (self.liquid(x, y, b) - own) * self.deep }
    }
    fn own(&self, x: f32, y: f32, b: f32) -> f32 {
        let (s, e, k, r) = (self.s, self.e, self.s.k, self.s.r);
        let (px, py) = (x - self.g.0, y - self.g.1);
        let h = px * self.n.0 + py * self.n.1;
        let ball = (x - self.mid.0).hypot(y - self.mid.1);
        // Only on the side it comes from, or a thin bar would swell on both.
        let side = soft((h + 48.0 * k) / (44.0 * k));
        match self.how {
            Catch::Nenhum | Catch::Liquido => b,
            // A balloon on a short stem.
            Catch::Bolha => {
                let stem = apart(self.point(0.0, -10.0 * k), self.mid, x, y) - 9.0 * k * e;
                let beat = 1.0 + 0.025 * (s.time * 6.0).sin();
                melt(b, melt(stem, ball - r * (0.25 + 0.93 * e * beat), 14.0 * k * e + 0.1), 20.0 * k * e + 0.1)
            }
            // Two lips that close around it.
            Catch::Boca => {
                let (big, thick) = (r * (0.2 + 0.84 * e), 6.5 * k * (e * 2.4).min(1.0));
                let open = PI * (0.34 + 0.60 * soft(s.near * 1.6 - 0.6) + 0.02 * (s.time * 7.0).sin());
                let (dx, dy) = (x - self.mid.0, y - self.mid.1);
                let (up, along) = (dx * self.n.0 + dy * self.n.1, dy * self.n.0 - dx * self.n.1);
                let turn = along.abs().atan2(-up);
                let cup = if turn <= open { (ball - big).abs() } else { (along.abs() - open.sin() * big).hypot(up + open.cos() * big) };
                // It stays on a stem as long as it is away.
                let stem = apart(self.point(0.0, -10.0 * k), self.point(0.0, (self.dist.min(self.mid_up()) - big).max(-10.0 * k)), x, y) - 9.0 * k * e;
                melt(b, melt(cup - thick, stem, 12.0 * k * e + 0.1), 26.0 * k * e + 0.1)
            }
            Catch::Dedos => {
                melt(b, self.hand(x, y), 18.0 * k * e + 0.1)
            }
            // Something alive: a lump that climbs, many arms, and skin between them.
            Catch::Simbionte => {
                let (dx, dy) = (x - self.mid.0, y - self.mid.1);
                let turn = dy.atan2(dx);
                let skin = ((turn * 5.0 + s.time * 4.0).sin() + (turn * 3.0 - s.time * 5.5).sin()) * 1.5 * k * e;
                let lump = melt(b, ball - r * (0.24 + 0.62 * e) + skin, (8.0 + 60.0 * e) * k);
                melt(lump, self.hand(x, y), 22.0 * k * e + 0.1)
            }
            Catch::Espinhos => melt(b, self.hand(x, y), 12.0 * k * e + 0.1),
            // The edge itself runs in waves, away from the place.
            Catch::Ondas => {
                let away = px.hypot(py);
                let run = 0.5 + 0.5 * (away.hypot(9.0 * k) / (9.5 * k) - s.time * 9.0).cos();
                b - (16.0 * run + 13.0) * k * e * (1.0 - (away / (150.0 * k)).powi(2)).max(0.0).powi(2) * side
            }
            // It rises towards it as a whole.
            Catch::Colina => melt(b, ball - r * (0.25 + 0.70 * e), (8.0 + 160.0 * e) * k),
            // Drawn out to a point, as a rubber sheet with something under it.
            Catch::Elastico => {
                let [p, q] = self.feet;
                let hum = (s.time * 28.0).sin() * 1.4 * k * e;
                let tip = (self.mid.0 - self.n.1 * hum, self.mid.1 + self.n.0 * hum);
                let v = [(p, q), (q, tip), (tip, p)];
                let near = v.iter().fold(f32::MAX, |m, (a, b)| m.min(apart(*a, *b, x, y)));
                let sheet = if v.iter().filter(|(a, b)| crosses(*a, *b, y).is_some_and(|c| x < c)).count() % 2 == 1 { -near } else { near } - 5.0 * k * e;
                melt(b, melt(sheet, ball - r * (0.2 + 0.66 * e), 16.0 * k * e + 0.1), 14.0 * k * e + 0.1)
            }
        }
    }
}

/// What the outline gains, on a grid. Joined with the home it is the new outline, without a seam.
pub struct Blob {
    x: f32,
    y: f32,
    step: f32,
    w: usize,
    h: usize,
    f: Vec<f32>,
}
impl Blob {
    /// `None`: it is as always.
    pub fn new(how: Catch, s: &Scene) -> Option<Blob> {
        if how == Catch::Nenhum || s.near <= 0.0 {
            return None;
        }
        let form = Form::new(how, s);
        let a = area(s, form.g);
        let step = 3.0 * s.k.max(1.0);
        let (w, h) = ((a.w / step) as usize + 2, (a.h / step) as usize + 2);
        let mut f = vec![1.0f32; w * h];
        // Only the lines nearby decide how far something is, but all of them where inside is.
        let lines: Vec<_> = match s.home {
            Body::Box(..) => vec![],
            Body::Lines(v) => edges(v).collect(),
        };
        let wide = 90.0 * s.k;
        let close: Vec<_> = lines.iter().filter(|(p, q)| p.0.min(q.0) < a.right() + wide && p.0.max(q.0) > a.x - wide && p.1.min(q.1) < a.bottom() + wide && p.1.max(q.1) > a.y - wide).collect();
        let mut cuts = vec![];
        for y in 1..h - 1 {
            let fy = a.y + y as f32 * step;
            cuts.clear();
            cuts.extend(lines.iter().filter_map(|(p, q)| crosses(*p, *q, fy)));
            for x in 1..w - 1 {
                let fx = a.x + x as f32 * step;
                let b = match s.home {
                    Body::Box(r, q) => outside(r, *q, fx, fy),
                    Body::Lines(_) => {
                        let d = close.iter().fold(wide * 4.0, |m, (p, q)| m.min(apart(*p, *q, fx, fy)));
                        if cuts.iter().filter(|c| fx < **c).count() % 2 == 1 { -d } else { d }
                    }
                };
                let v = form.at(fx, fy, b);
                // Where nothing has changed there is nothing to add.
                f[y * w + x] = v.max(v - b + 0.02);
            }
        }
        let b = Blob { x: a.x, y: a.y, step, w, h, f };
        b.f.iter().any(|v| *v < 0.0).then_some(b)
    }
    /// The part of the screen it takes.
    pub fn bounds(&self) -> Rect {
        let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (i, _) in self.f.iter().enumerate().filter(|(_, v)| **v < 0.0) {
            let (x, y) = (self.x + (i % self.w) as f32 * self.step, self.y + (i / self.w) as f32 * self.step);
            (l, t, r, b) = (l.min(x - self.step), t.min(y - self.step), r.max(x + self.step), b.max(y + self.step));
        }
        rect(l, t, r - l, b - t)
    }
    /// Its outlines, this far inside of its edge.
    pub fn lines(&self, inside: f32) -> Vec<Vec<(f32, f32)>> {
        let (w, h) = (self.w, self.h);
        // Nothing is below at the rim of the grid, so every line comes back to where it began.
        let of = |x: usize, y: usize| {
            let v = self.f[y * w + x];
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 { v.max(0.1) } else { v + inside }
        };
        // Each side of a cell that a line crosses, by the side it goes to next. Even: to the right of a point; odd: below.
        let mut next = vec![u32::MAX; w * h * 2];
        for y in 0..h - 1 {
            for x in 0..w - 1 {
                let bit = |x, y, n: usize| ((of(x, y) < 0.0) as usize) << n;
                let c = bit(x, y, 0) | bit(x + 1, y, 1) | bit(x + 1, y + 1, 2) | bit(x, y + 1, 3);
                let top = (y * w + x) * 2;
                let (left, low, right) = (top + 1, ((y + 1) * w + x) * 2, (y * w + x + 1) * 2 + 1);
                let mut go = |a: usize, b: usize| next[a] = b as u32;
                match c {
                    1 => go(left, top),
                    2 => go(top, right),
                    3 => go(left, right),
                    4 => go(right, low),
                    5 => {
                        go(left, top);
                        go(right, low)
                    }
                    6 => go(top, low),
                    7 => go(left, low),
                    8 => go(low, left),
                    9 => go(low, top),
                    10 => {
                        go(top, right);
                        go(low, left)
                    }
                    11 => go(low, right),
                    12 => go(right, left),
                    13 => go(right, top),
                    14 => go(top, left),
                    _ => {}
                }
            }
        }
        let spot = |i: usize| {
            let (x, y) = (i / 2 % w, i / 2 / w);
            let (a, b) = (of(x, y), if i % 2 == 0 { of(x + 1, y) } else { of(x, y + 1) });
            let t = (a / (a - b)).clamp(0.0, 1.0);
            let (dx, dy) = if i % 2 == 0 { (t, 0.0) } else { (0.0, t) };
            (self.x + (x as f32 + dx) * self.step, self.y + (y as f32 + dy) * self.step)
        };
        let mut all = vec![];
        for i in 0..next.len() {
            let (mut at, mut line) = (i, vec![]);
            while next[at] != u32::MAX {
                line.push(spot(at));
                at = std::mem::replace(&mut next[at], u32::MAX) as usize;
            }
            // A speck between two arms is nothing to draw, whether it is a hole or not.
            let size = line.iter().zip(line.iter().cycle().skip(1)).map(|(a, b)| (a.0 - self.x) * (b.1 - self.y) - (b.0 - self.x) * (a.1 - self.y)).sum::<f32>().abs() / 2.0;
            if line.len() > 2 && size > 4.0 {
                all.push(line);
            }
        }
        all
    }
}
/// The part of the screen in which something may change.
fn area(s: &Scene, g: (f32, f32)) -> Rect {
    let (far, wide) = (s.r * 1.3 + 40.0 * s.k, 200.0 * s.k);
    let (l, t) = ((s.at.0 - far).min(g.0 - wide), (s.at.1 - far).min(g.1 - wide));
    let (r, b) = ((s.at.0 + far).max(g.0 + wide), (s.at.1 + far).max(g.1 + wide));
    rect(l.floor(), t.floor(), (r - l).ceil(), (b - t).ceil())
}

/// Premultiplied, and laid over what is there.
fn over(p: &mut [u8; 4], c: Color, a: f32) {
    let a = a.clamp(0.0, 1.0);
    if a < 0.004 {
        return;
    }
    for (v, n) in p.iter_mut().zip([c.b * a, c.g * a, c.r * a, a]) {
        *v = (*v as f32 * (1.0 - a) + n * 255.0).min(255.0) as u8;
    }
}
/// A small picture of it: a bar, and an icon that comes near.
pub fn thumb(how: Catch, w: usize, h: usize, ink: &Ink) -> Vec<u8> {
    let (fw, fh) = (w as f32, h as f32);
    let k = fh / 190.0;
    let bar = rect(fw * 0.07, fh * 0.68, fw * 0.86, fh * 0.25);
    let home = Body::Box(bar, fh * 0.125);
    let at = (fw * 0.5, fh * if how == Catch::Nenhum { 0.34 } else { 0.36 });
    let s = Scene { home: &home, at, r: 40.0 * k, near: 1.0, time: 0.37, k };
    let form = Form::new(how, &s);
    let mut out = vec![0; w * h * 4];
    let px = out.as_chunks_mut::<4>().0;
    let f: Vec<f32> = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            let b = home.far(x, y);
            if how == Catch::Nenhum { b } else { form.at(x, y, b).min(b) }
        })
        .collect();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            // How steep it is, so that the line has the same width everywhere.
            let (dx, dy) = (f[i + (x + 1 < w) as usize] - f[i - (x > 0) as usize], f[i + if y + 1 < h { w } else { 0 }] - f[i - if y > 0 { w } else { 0 }]);
            let v = f[i] / (dx.hypot(dy) / 2.0).clamp(0.4, 2.0);
            over(&mut px[i], ink.glass, ink.glass.a * (0.5 - v).clamp(0.0, 1.0));
            over(&mut px[i], ink.line, ink.line.a * (1.2 - (v + 0.6).abs()).clamp(0.0, 1.0));
        }
    }
    let slab = |px: &mut [[u8; 4]], b: Rect, q: f32, c: Color| {
        for y in b.y as usize..(b.bottom() as usize + 2).min(h) {
            for x in b.x as usize..(b.right() as usize + 2).min(w) {
                over(&mut px[y * w + x], c, 0.5 - outside(&b, q, x as f32 + 0.5, y as f32 + 0.5));
            }
        }
    };
    for n in 0..4 {
        let c = [0x57c878, 0xf0ab47, 0x7a83fa, 0xe86a8a][n];
        let m = if n < 2 { bar.x + fh * (0.13 + 0.21 * n as f32) } else { bar.right() - fh * (0.26 + 0.21 * (3 - n) as f32) };
        slab(px, rect(m, bar.y + fh * 0.06, fh * 0.13, fh * 0.13), fh * 0.035, crate::color::rgb(c));
    }
    slab(px, rect(at.0 - 21.0 * k, at.1 - 21.0 * k, 42.0 * k, 42.0 * k), 11.0 * k, crate::color::rgb(0x25d366));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;
    fn homes() -> Vec<Body> {
        let round = |b: Rect, q: f32| -> Vec<(f32, f32)> {
            let c = [(b.right() - q, b.bottom() - q), (b.x + q, b.bottom() - q), (b.x + q, b.y + q), (b.right() - q, b.y + q)];
            (0..4).flat_map(|i| (0..=16).map(move |n| (c[i], (i as f32 + n as f32 / 16.0) * TAU / 4.0))).map(|(c, t)| (c.0 + q * t.cos(), c.1 + q * t.sin())).collect()
        };
        vec![Body::Box(rect(300.0, 300.0, 210.0, 230.0), 24.0), Body::Box(rect(200.0, 640.0, 900.0, 52.0), 20.0), Body::Lines(vec![round(rect(200.0, 640.0, 900.0, 58.0), 29.0)])]
    }
    fn inside(v: &[Vec<(f32, f32)>], x: f32, y: f32) -> bool {
        edges(v).filter_map(|(a, b)| crosses(a, b, y)).filter(|c| x < *c).count() % 2 == 1
    }
    const HOWS: [Catch; 9] = [Catch::Liquido, Catch::Bolha, Catch::Boca, Catch::Dedos, Catch::Ondas, Catch::Colina, Catch::Elastico, Catch::Simbionte, Catch::Espinhos];
    fn scene(home: &Body, at: (f32, f32), near: f32) -> Scene<'_> {
        Scene { home, at, r: 42.0, near, time: 0.4, k: 1.0 }
    }
    #[test]
    fn lines_and_boxes_measure_the_same() {
        let b = rect(200.0, 640.0, 900.0, 58.0);
        let (a, c) = (Body::Box(b, 29.0), homes().pop().unwrap());
        for (x, y) in [(210.0, 630.0), (190.0, 670.0), (600.0, 660.0), (640.0, 700.0), (1098.0, 640.0), (204.0, 660.0)] {
            assert!((a.far(x, y) - c.far(x, y)).abs() < 0.1, "{x} {y}");
        }
    }
    #[test]
    fn far_away_nothing_happens() {
        for home in homes() {
            assert_eq!(nearness(&home, (600.0, 120.0), 42.0, 1.0), 0.0);
            for how in HOWS {
                assert!(Blob::new(how, &scene(&home, (600.0, 120.0), 0.0)).is_none());
            }
        }
        assert!(Blob::new(Catch::Nenhum, &scene(&homes()[0], (400.0, 280.0), 1.0)).is_none());
    }
    /// It comes out of the edge and never out of nowhere: the first of it is next to nothing, and it is one piece with the home.
    #[test]
    fn it_begins_at_the_edge() {
        for home in homes() {
            for at in [(400.0, 560.0), (240.0, 600.0), (160.0, 600.0), (1130.0, 610.0), (400.0, 260.0), (270.0, 270.0)] {
                if nearness(&home, at, 42.0, 1.0) == 0.0 {
                    continue;
                }
                for how in HOWS {
                    let Some(b) = Blob::new(how, &scene(&home, at, 0.05)) else { continue };
                    let out = b.lines(0.0).iter().flatten().map(|p| home.far(p.0, p.1)).fold(f32::MIN, f32::max);
                    assert!(out < 3.0, "{how:?} {at:?}: {out}");
                }
            }
        }
    }
    /// Each line is joined to the home, for otherwise something would float beside it.
    #[test]
    fn it_is_one_piece() {
        for home in homes() {
            for at in [(400.0, 570.0), (240.0, 600.0), (170.0, 610.0), (1130.0, 620.0), (400.0, 240.0), (700.0, 665.0)] {
                if nearness(&home, at, 42.0, 1.0) == 0.0 {
                    continue;
                }
                for n in 1..=20 {
                    for how in HOWS {
                        let Some(b) = Blob::new(how, &scene(&home, at, n as f32 / 20.0)) else { continue };
                        for l in b.lines(0.0) {
                            let hole = l.iter().zip(l.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>() > 0.0;
                            let to = l.iter().map(|p| home.far(p.0, p.1)).fold(f32::MAX, f32::min);
                            assert!(hole || to < 0.5, "{how:?} {at:?} {n}: {to}");
                        }
                    }
                }
            }
        }
    }
    /// What moves by itself must not tear at any moment.
    #[test]
    fn it_never_tears() {
        for home in homes() {
            for at in [(400.0, 570.0), (240.0, 600.0), (400.0, 240.0), (700.0, 610.0), (560.0, 420.0)] {
                if nearness(&home, at, 42.0, 1.0) == 0.0 {
                    continue;
                }
                for n in 0..40 {
                    for how in [Catch::Simbionte, Catch::Espinhos, Catch::Dedos] {
                        let mut s = scene(&home, at, (n % 10 + 1) as f32 / 10.0);
                        s.time = n as f32 * 0.137;
                        let Some(b) = Blob::new(how, &s) else { continue };
                        for l in b.lines(0.0) {
                            let area = l.iter().zip(l.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>() / 2.0;
                            let to = l.iter().map(|p| home.far(p.0, p.1)).fold(f32::MAX, f32::min);
                            assert!(area > 0.0 || to < 0.5, "{how:?} {at:?} {n}: {to}, {area}, {:?}", l[0]);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn it_holds_what_comes_near() {
        for home in homes() {
            let y = if let Body::Box(Rect { y: 300.0, .. }, _) = home { 262.0 } else { 602.0 };
            let x = 405.0;
            for how in HOWS {
                let s = scene(&home, (x, y), 1.0);
                let v = Blob::new(how, &s).unwrap().lines(0.0);
                let low = home.door((x, y)).0 .1;
                // Under it there is always something, and most forms are all around it.
                assert!(inside(&v, x, low - 6.0) || matches!(how, Catch::Dedos | Catch::Espinhos), "{how:?}");
                if matches!(how, Catch::Liquido | Catch::Bolha) {
                    assert!((0..12).all(|n| inside(&v, x + (n as f32 / 12.0 * TAU).cos() * 34.0, y + (n as f32 / 12.0 * TAU).sin() * 34.0)), "{how:?}");
                }
            }
        }
    }
    #[test]
    fn further_in_it_is_smaller() {
        let home = &homes()[0];
        let b = Blob::new(Catch::Liquido, &scene(home, (405.0, 262.0), 1.0)).unwrap();
        let size = |v: Vec<Vec<(f32, f32)>>| v.iter().flat_map(|l| l.iter().zip(l.iter().cycle().skip(1))).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>().abs();
        assert!(size(b.lines(0.0)) > size(b.lines(2.0)) && size(b.lines(2.0)) > size(b.lines(5.0)));
        let a = b.bounds();
        assert!(b.lines(0.0).iter().flatten().all(|p| a.inset(-1.0, -1.0).contains(p.0, p.1)));
    }
}
