//! How a picture of a window goes away, or comes when the time runs backwards: as dust, through the neck of a bottle,
//! in splinters and so on. Everything is made of the picture alone.
use crate::config::Effect;
use crate::dust::{pads, Dust};
use std::f32::consts::{PI, TAU};

type Px = [u8; 4];
struct Shard {
    /// Its corners and its middle, on the picture.
    at: [(f32, f32); 3],
    mid: (f32, f32),
    start: f32,
    turn: f32,
    push: (f32, f32),
}
pub struct Play {
    kind: Effect,
    w: usize,
    h: usize,
    k: f32,
    to: Option<(f32, f32)>,
    pad: [usize; 4],
    src: Vec<Px>,
    dust: Option<Dust>,
    shards: Vec<Shard>,
    /// One number for each column, or for each row.
    line: Vec<(f32, f32)>,
    /// Every few pixels: how far outside of what is alive it is, and how bright. Or when the ink gets there.
    net: Vec<(f32, f32)>,
}
/// Pixels from one knot of that net to the next.
const MESH: usize = 4;

fn chance(n: usize, m: u32) -> f32 {
    let mut v = (n as u32).wrapping_mul(0x9E37_79B1) ^ m.wrapping_mul(0x85EB_CA77);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 13;
    v as f32 / u32::MAX as f32
}
fn soft(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}
fn part(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn dim(p: Px, a: f32) -> Px {
    let a = (a.clamp(0.0, 1.0) * 256.0) as u16;
    p.map(|c| (c as u16 * a >> 8) as u8)
}

/// Whether it can go to a place, instead of only being gone.
fn travels(kind: Effect) -> bool {
    matches!(kind, Effect::Poeira | Effect::Genio | Effect::Zoom | Effect::Estilhacos | Effect::Redemoinho | Effect::Simbionte)
}
/// A bottle needs a neck: without a place to go to, it is below the picture.
fn place(kind: Effect, w: usize, h: usize, k: f32, to: Option<(f32, f32)>) -> Option<(f32, f32)> {
    match kind {
        Effect::Genio => to.or(Some((w as f32 / 2.0, h as f32 + 60.0 * k))),
        _ => to.filter(|_| travels(kind)),
    }
}
/// The room it needs around the picture: to the left, above, to the right and below.
pub fn room(kind: Effect, w: usize, h: usize, k: f32, to: Option<(f32, f32)>) -> [usize; 4] {
    let u = |v: f32| (v * k) as usize;
    match (kind, place(kind, w, h, k, to)) {
        (Effect::Poeira, to) | (_, to @ Some(_)) => pads(w, h, k, to),
        (Effect::Estilhacos, _) => [u(40.0), u(24.0), u(40.0), u(150.0)],
        (Effect::Liquido, _) => [0, 0, 0, u(120.0)],
        (Effect::Simbionte, _) => [u(34.0); 4],
        (Effect::Giro, _) => [0, h / 10, 0, h / 10],
        _ => [0; 4],
    }
}
/// How long it takes, compared to dust.
pub fn pace(kind: Effect) -> f32 {
    match kind {
        Effect::Poeira => 1.0,
        Effect::Estilhacos | Effect::Liquido => 0.62,
        Effect::Genio | Effect::Redemoinho => 0.56,
        Effect::Zoom => 0.38,
        Effect::Simbionte => 0.86,
        Effect::Tinta => 0.62,
        _ => 0.46,
    }
}

impl Play {
    /// `src`: premultiplied BGRA. `cell`: pixels to a grain of dust. `k`: pixels to a unit. `to`: seen from the picture.
    #[allow(clippy::too_many_arguments)]
    pub fn new(kind: Effect, w: usize, h: usize, src: Vec<u8>, cell: usize, k: f32, to: Option<(f32, f32)>, seed: u32) -> Play {
        let to = place(kind, w, h, k, to);
        let mut p = Play { kind, w, h, k, to, pad: room(kind, w, h, k, to), src: vec![], dust: None, shards: vec![], line: vec![], net: vec![] };
        if kind == Effect::Poeira {
            p.dust = Some(match to {
                Some(to) => Dust::pour(w, h, src, cell, k, to, seed),
                None => Dust::new(w, h, src, cell, k, (1.0, 0.0), seed),
            });
            return p;
        }
        p.src = src.as_chunks::<4>().0.to_vec();
        p.src.resize(w * h, [0; 4]);
        match kind {
            Effect::Estilhacos => p.crack(seed),
            // How late each column begins to run.
            Effect::Liquido => {
                p.line = (0..w)
                    .map(|x| {
                        let u = x as f32 / (90.0 * k) + seed as f32 * 0.13;
                        let v = (u * 1.9).sin() * 0.5 + (u * 4.3 + 1.0).sin() * 0.32 + (u * 9.1 + 2.0).sin() * 0.18;
                        (0.17 * (v + 1.0), 0.0)
                    })
                    .collect()
            }
            Effect::Tinta => p.drip(seed),
            _ => {}
        }
        p
    }
    /// Lay a net over the picture whose knots are a little out of place, and cut every mesh in two.
    fn crack(&mut self, seed: u32) {
        let (w, h) = (self.w as f32, self.h as f32);
        let each = (96.0 * self.k).max(w.max(h) / 14.0);
        let (nx, ny) = ((w / each).round().max(2.0) as usize, (h / each).round().max(2.0) as usize);
        let knot = |x: usize, y: usize| {
            let (sx, sy) = (w / nx as f32, h / ny as f32);
            let off = |n: u32, edge: bool| if edge { 0.0 } else { (chance(y * 97 + x, n + seed) - 0.5) * 0.72 };
            (sx * (x as f32 + off(1, x == 0 || x == nx)), sy * (y as f32 + off(2, y == 0 || y == ny)))
        };
        // Where it was hit.
        let hit = (w * 0.56, h * 0.42);
        let long = w.hypot(h) * 0.6;
        for y in 0..ny {
            for x in 0..nx {
                let q = [knot(x, y), knot(x + 1, y), knot(x + 1, y + 1), knot(x, y + 1)];
                let two = if (x + y) % 2 == 0 { [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] } else { [[q[0], q[1], q[3]], [q[1], q[2], q[3]]] };
                for at in two {
                    let n = self.shards.len();
                    let mid = ((at[0].0 + at[1].0 + at[2].0) / 3.0, (at[0].1 + at[1].1 + at[2].1) / 3.0);
                    let (dx, dy) = (mid.0 - hit.0, mid.1 - hit.1);
                    let far = dx.hypot(dy).max(1.0);
                    let push = (8.0 + 26.0 * chance(n, 5 + seed)) * self.k;
                    self.shards.push(Shard {
                        at,
                        mid,
                        start: 0.30 * (far / long).min(1.0) + 0.08 * chance(n, 6 + seed),
                        turn: (chance(n, 7 + seed) - 0.5) * 3.4,
                        push: (dx / far * push, dy / far * push),
                    });
                }
            }
        }
    }
    pub fn grains(&self) -> usize {
        self.dust.as_ref().map_or(0, |d| d.grains())
    }
    pub fn size(&self) -> (usize, usize) {
        (self.w + self.pad[0] + self.pad[2], self.h + self.pad[1] + self.pad[3])
    }
    pub fn pad(&self) -> [usize; 4] {
        self.pad
    }
    /// How it looks at `t`, from 0 to 1. `out` is premultiplied BGRA. `share`: of the dust, if there is no time for all.
    pub fn frame(&mut self, t: f32, share: f32, out: &mut Vec<u8>) {
        if let Some(d) = &mut self.dust {
            return d.frame(t, share, out);
        }
        let (all, tall) = self.size();
        out.clear();
        out.resize(all * tall * 4, 0);
        let to = out.as_chunks_mut::<4>().0;
        let t = t.clamp(0.0, 1.0);
        if t >= 1.0 || self.w == 0 || self.h == 0 {
            return;
        }
        match self.kind {
            Effect::Genio => self.bottle(t, all, to),
            Effect::Zoom => self.zoom(t, all, to),
            Effect::Estilhacos => self.splinters(t, all, to),
            Effect::Redemoinho => self.whirl(t, all, to),
            Effect::Giro => self.spin(t, all, to),
            Effect::Liquido => self.melt(t, all, to),
            Effect::Tv => self.tube(t, all, to),
            Effect::Simbionte => self.alive(t, all, to),
            Effect::Tinta => self.ink(t, all, to),
            _ => self.mask(t, all, to),
        }
    }
    fn row(&self, y: usize) -> &[Px] {
        &self.src[y * self.w..(y + 1) * self.w]
    }
    /// One row of the picture, squeezed between two places.
    fn squeeze(&self, from: usize, l: f32, r: f32, a: f32, line: &mut [Px]) {
        let src = self.row(from);
        let (x0, x1) = (l.max(0.0) as usize, (r.ceil().max(0.0) as usize).min(line.len()));
        if r - l < 0.5 || x0 >= x1 {
            return;
        }
        let step = self.w as f32 / (r - l);
        let mut u = (x0 as f32 + 0.5 - l) * step;
        for p in &mut line[x0..x1] {
            let i = u as usize;
            if u >= 0.0 && i < src.len() {
                *p = if a < 0.996 { dim(src[i], a) } else { src[i] };
            }
            u += step;
        }
    }
    fn bottle(&self, t: f32, all: usize, out: &mut [Px]) {
        let (w, h) = (self.w as f32, self.h as f32);
        let Some((tx, ty)) = self.to else { return };
        // The neck may be above as well: then everything is upside down.
        let down = ty >= h / 2.0;
        let ty = if down { ty } else { h - ty };
        let neck = soft(part(t, 0.0, 0.46));
        let slide = part(t, 0.16, 1.0).powf(1.7);
        let (top, low) = (ty * slide, mix(h, ty, soft(part(t, 0.0, 0.42))));
        let thin = 13.0 * self.k;
        let a = 1.0 - part(t, 0.92, 1.0);
        let tall = out.len() / all;
        for y in top.max(0.0) as usize..(low.max(0.0) as usize + 1).min(tall * 2) {
            let v = (y as f32 + 0.5 - top) / (low - top).max(1.0);
            if !(0.0..1.0).contains(&v) {
                continue;
            }
            let s = neck * soft(part(y as f32, 0.0, ty.max(1.0)));
            let (l, r) = (mix(0.0, tx - thin, s), mix(w, tx + thin, s));
            let from = ((v * h) as usize).min(self.h - 1);
            let (from, at) = if down { (from, y as f32) } else { (self.h - 1 - from, h - 1.0 - y as f32) };
            let at = at + self.pad[1] as f32;
            if at < 0.0 || at as usize >= tall {
                continue;
            }
            let at = at as usize;
            self.squeeze(from, l + self.pad[0] as f32, r + self.pad[0] as f32, a, &mut out[at * all..(at + 1) * all]);
        }
    }
    fn zoom(&self, t: f32, all: usize, out: &mut [Px]) {
        let (w, h) = (self.w as f32, self.h as f32);
        let e = soft(t);
        let (s, cx, cy, a) = match self.to {
            Some(to) => (mix(1.0, (34.0 * self.k / w).min(1.0), e), mix(w / 2.0, to.0, e * e.sqrt()), mix(h / 2.0, to.1, e), 1.0 - part(t, 0.72, 1.0)),
            None => (mix(1.0, 0.72, e), w / 2.0, h / 2.0, 1.0 - soft(part(t, 0.08, 0.95))),
        };
        let (l, top) = (cx - w * s / 2.0 + self.pad[0] as f32, cy - h * s / 2.0 + self.pad[1] as f32);
        for y in top.max(0.0) as usize..((top + h * s).max(0.0) as usize).min(out.len() / all) {
            let from = ((y as f32 + 0.5 - top) / s) as usize;
            if from < self.h {
                self.squeeze(from, l, l + w * s, a, &mut out[y * all..(y + 1) * all]);
            }
        }
    }
    fn splinters(&self, t: f32, all: usize, out: &mut [Px]) {
        let tall = out.len() / all;
        for s in &self.shards {
            let u = part(t, s.start, 1.0);
            let (fall, turn) = (u * u, s.turn * u * u.sqrt());
            let (x, y, k, a) = match self.to {
                Some(to) => {
                    let e = u * u * (1.5 - 0.5 * u);
                    let bow = (u * PI).sin() * 1.6;
                    (mix(s.mid.0, to.0, e) + s.push.0 * bow, mix(s.mid.1, to.1, e) + s.push.1 * bow, 1.0 - 0.82 * e, 1.0 - part(u, 0.84, 1.0))
                }
                None => (s.mid.0 + s.push.0 * 1.5 * u, s.mid.1 + s.push.1 * u + 170.0 * self.k * fall, 1.0 - 0.45 * fall, 1.0 - part(u, 0.45, 0.98)),
            };
            if a <= 0.0 {
                continue;
            }
            let (sin, cos) = turn.sin_cos();
            let put = |p: (f32, f32)| {
                let (dx, dy) = ((p.0 - s.mid.0) * k, (p.1 - s.mid.1) * k);
                (x + dx * cos - dy * sin + self.pad[0] as f32, y + dx * sin + dy * cos + self.pad[1] as f32)
            };
            let q = s.at.map(put);
            let least = |f: fn(&(f32, f32)) -> f32| q.iter().map(f).fold(f32::MAX, f32::min).max(0.0) as usize;
            let most = |f: fn(&(f32, f32)) -> f32, n: usize| (q.iter().map(f).fold(f32::MIN, f32::max).max(0.0) as usize + 1).min(n);
            // Which way round its corners go.
            let area = (q[1].0 - q[0].0) * (q[2].1 - q[0].1) - (q[2].0 - q[0].0) * (q[1].1 - q[0].1);
            if area.abs() < 0.5 {
                continue;
            }
            let sign = area.signum();
            let edges = [0, 1, 2].map(|n| {
                let (a, b) = (q[n], q[(n + 1) % 3]);
                let (ex, ey) = ((b.0 - a.0) * sign, (b.1 - a.1) * sign);
                (a, ex, ey, ex.hypot(ey) * 0.55)
            });
            // It catches the light as it turns.
            let glint = (turn * 1.6).sin().abs() * u.min(0.35) * 0.9;
            for py in least(|p| p.1)..most(|p| p.1, tall) {
                let fy = py as f32 + 0.5;
                // From where to where it reaches in this row.
                let (mut l, mut r) = (0.0f32, all as f32);
                for (a, ex, ey, slack) in edges {
                    // ex·(y−a.y) − ey·(x−a.x) ≥ −slack
                    let c = ex * (fy - a.1) + ey * a.0 + slack;
                    if ey > 1e-4 {
                        r = r.min(c / ey);
                    } else if ey < -1e-4 {
                        l = l.max(c / ey);
                    } else if c < 0.0 {
                        r = -1.0;
                    }
                }
                for px in (l - 0.5).ceil().max(0.0) as usize..((r - 0.5).floor() + 1.0).clamp(0.0, all as f32) as usize {
                    let (dx, dy) = ((px as f32 + 0.5 - self.pad[0] as f32 - x) / k, (fy - self.pad[1] as f32 - y) / k);
                    let (sx, sy) = (s.mid.0 + dx * cos + dy * sin, s.mid.1 - dx * sin + dy * cos);
                    let (sx, sy) = (sx.clamp(0.0, self.w as f32 - 1.0) as usize, sy.clamp(0.0, self.h as f32 - 1.0) as usize);
                    let mut p = self.src[sy * self.w + sx];
                    if glint > 0.02 {
                        let top = p[3] as f32;
                        p = [0, 1, 2, 3].map(|n| if n == 3 { p[3] } else { (p[n] as f32 + (top - p[n] as f32) * glint) as u8 });
                    }
                    out[py * all + px] = if a < 0.996 { dim(p, a) } else { p };
                }
            }
        }
    }
    fn whirl(&self, t: f32, all: usize, out: &mut [Px]) {
        let (w, h) = (self.w as f32, self.h as f32);
        let e = soft(t);
        let to = self.to.unwrap_or((w / 2.0, h / 2.0));
        let (cx, cy) = (mix(w / 2.0, to.0, e * e) + self.pad[0] as f32, mix(h / 2.0, to.1, e * e) + self.pad[1] as f32);
        let big = w.hypot(h) / 2.0;
        let s = (1.0 - e).max(0.02).powf(1.15);
        let a = 1.0 - part(t, 0.86, 1.0);
        // The nearer to the middle, the further it has turned.
        const N: usize = 256;
        let turn: Vec<(f32, f32)> = (0..=N).map(|n| (e * TAU * 1.25 * (1.0 - n as f32 / N as f32).powf(1.5)).sin_cos()).collect();
        let r = big * s;
        let tall = out.len() / all;
        for y in (cy - r).max(0.0) as usize..((cy + r).max(0.0) as usize + 1).min(tall) {
            let dy = (y as f32 + 0.5 - cy) / s;
            let half = (big * big - dy * dy).max(0.0).sqrt() * s;
            let line = &mut out[y * all..(y + 1) * all];
            for x in (cx - half).max(0.0) as usize..((cx + half).max(0.0) as usize).min(all) {
                let dx = (x as f32 + 0.5 - cx) / s;
                let (sin, cos) = turn[((dx * dx + dy * dy).sqrt() / big * N as f32).min(N as f32) as usize];
                let (sx, sy) = (w / 2.0 + dx * cos - dy * sin, h / 2.0 + dx * sin + dy * cos);
                if sx >= 0.0 && sy >= 0.0 && sx < w && sy < h {
                    let p = self.src[sy as usize * self.w + sx as usize];
                    line[x] = if a < 0.996 { dim(p, a) } else { p };
                }
            }
        }
    }
    /// It turns around the line from top to bottom through its middle, until nobody sees more than an edge.
    fn spin(&mut self, t: f32, all: usize, out: &mut [Px]) {
        let (w, h) = (self.w as f32, self.h as f32);
        let (sin, cos) = (t * t * (1.6 - 0.6 * t) * PI / 2.0).sin_cos();
        let deep = 0.34 / w;
        let mut line = std::mem::take(&mut self.line);
        line.clear();
        for x in 0..all {
            let o = x as f32 + 0.5 - w / 2.0;
            let u = o / (cos - o * sin * deep).max(1e-3);
            line.push(if u.abs() < w / 2.0 && cos - o * sin * deep > 1e-3 { (u + w / 2.0, 1.0 + u * sin * deep) } else { (-1.0, 1.0) });
        }
        let light = 1.0 - 0.45 * sin;
        let tall = out.len() / all;
        for y in 0..tall {
            let o = y as f32 + 0.5 - self.pad[1] as f32 - h / 2.0;
            for (x, (u, k)) in line.iter().enumerate() {
                let sy = o * k + h / 2.0;
                if *u >= 0.0 && sy >= 0.0 && sy < h {
                    let p = self.src[sy as usize * self.w + *u as usize];
                    out[y * all + x] = if light < 0.996 { let q = dim(p, light); [q[0], q[1], q[2], p[3]] } else { p };
                }
            }
        }
        self.line = line;
    }
    fn melt(&mut self, t: f32, all: usize, out: &mut [Px]) {
        let deep = self.h as f32 + self.pad[3] as f32;
        for l in &mut self.line {
            let u = part(t, l.0, l.0 + 0.66);
            l.1 = u * u * deep;
        }
        let a = 1.0 - part(t, 0.72, 1.0);
        let tall = out.len() / all;
        for y in 0..tall {
            let line = &mut out[y * all..(y + 1) * all];
            for (x, (l, p)) in self.line.iter().zip(line).enumerate() {
                // What has begun to run is drawn out.
                let sy = (y as f32 + 0.5 - l.1) / (1.0 + l.1 / deep * 0.35);
                if sy >= 0.0 && sy < self.h as f32 {
                    let q = self.src[sy as usize * self.w + x];
                    *p = if a < 0.996 { dim(q, a) } else { q };
                }
            }
        }
    }
    /// Something black and wet creeps in from all sides, closes over the picture, and pulls itself together with it.
    fn alive(&mut self, t: f32, all: usize, out: &mut [Px]) {
        let (w, h, k) = (self.w as f32, self.h as f32, self.k);
        let tall = out.len() / all;
        let (nx, ny) = (all.div_ceil(MESH) + 1, tall.div_ceil(MESH) + 1);
        let (cx, cy) = (w / 2.0, h / 2.0);
        const SHUT: f32 = 0.50;
        let cover = part(t, 0.0, SHUT);
        let pull = part(t, SHUT - 0.04, 0.97);
        let time = t * 9.0;
        let half = w.min(h) / 2.0;
        // How far in the tongues are, all around.
        let tongue = |a: f32, deep: f32| {
            let a = a + (deep * 5.0 + time * 0.35).sin() * 0.16;
            let v = 0.5 + 0.22 * (a * 7.0 + 1.0).sin() + 0.17 * (a * 13.0 - time * 0.5).sin() + 0.13 * (a * 23.0 + 2.0).sin();
            v.clamp(0.0, 1.0).powf(1.8)
        };
        let e = soft(pull);
        let goal = self.to.unwrap_or((cx, cy));
        let (mx, my) = (mix(cx, goal.0, e * e), mix(cy, goal.1, e * e));
        // The body is ahead, the arms still hold on to where it was.
        let lump = (1.0 - e).powf(1.25);
        let body = (cx * lump, cy * lump);
        let end = 1.0 - part(t, 0.88, 0.995);
        let arms: Vec<[(f32, f32, f32); 3]> = (0..11)
            .filter(|_| pull > 0.0)
            .map(|n| {
                let a = (n as f32 + 0.7 * chance(n, 11)) / 11.0 * TAU;
                let (s, c) = a.sin_cos();
                // Where the edge of the picture was in that direction.
                let edge = (cx / c.abs().max(1e-3)).min(cy / s.abs().max(1e-3));
                let hold = 1.0 - part(pull, 0.30 + 0.30 * chance(n, 12), 0.72 + 0.26 * chance(n, 13)).powi(2);
                let far = edge * hold * (0.86 + 0.14 * chance(n, 14));
                let tip = (mix(mx, cx, hold) + c * far, mix(my, cy, hold) + s * far);
                let sway = (time * 1.6 + n as f32 * 1.9).sin() * 0.16 * far;
                let mid = ((mx + tip.0) / 2.0 - s * sway, (my + tip.1) / 2.0 + c * sway);
                let fat = (10.0 + 9.0 * chance(n, 15)) * k * end;
                [(mx, my, fat * 1.3), (mid.0, mid.1, fat * 0.62), (tip.0, tip.1, fat * 0.24)]
            })
            .collect();
        let far = |a: (f32, f32, f32), b: (f32, f32, f32), x: f32, y: f32| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let u = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-3)).clamp(0.0, 1.0);
            let (px, py) = (x - a.0 - dx * u, y - a.1 - dy * u);
            (px * px + py * py).sqrt() - a.2 - (b.2 - a.2) * u
        };
        let mut net = std::mem::take(&mut self.net);
        net.clear();
        for j in 0..ny {
            let y = (j * MESH) as f32 - self.pad[1] as f32;
            for i in 0..nx {
                let x = (i * MESH) as f32 - self.pad[0] as f32;
                let v = if pull <= 0.0 {
                    let (dx, dy) = ((x - cx) / cx, (y - cy) / cy);
                    let rho = dx.abs().max(dy.abs());
                    let a = (y - cy).atan2(x - cx);
                    let g = tongue(a, rho);
                    let c = cover * (0.18 + 1.05 * g) + part(cover, 0.45, 1.0).powi(2) * 1.05;
                    // A little of it swells over the edge.
                    let over = (x - w).max(-x).max(y - h).max(-y);
                    let out = over - (26.0 * g + 3.0) * k * soft(cover * 1.6);
                    ((1.0 - c - rho) * half).max(out)
                } else {
                    let q = (body.0.min(body.1) * mix(0.25, 1.0, e)).max(0.0);
                    let (dx, dy) = ((x - mx).abs() - body.0 + q, (y - my).abs() - body.1 + q);
                    let b = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - q;
                    let a = (y - my).atan2(x - mx);
                    let skin = ((a * 5.0 + time * 1.3).sin() + (a * 9.0 - time * 1.9).sin() * 0.6) * 7.0 * k * (pull * 5.0).min(1.0) * (1.0 - e);
                    // It has just closed, and reaches a little over the edge all around.
                    let b = b + skin - 5.0 * k * (1.0 - pull) - 15.0 * k * e * end;
                    let hold = arms.iter().fold(f32::MAX, |m, v| m.min(far(v[0], v[1], x, y)).min(far(v[1], v[2], x, y)));
                    let n = 30.0 * k * end + 0.1;
                    let m = (n - (b - hold).abs()).max(0.0) / n;
                    b.min(hold) - m * m * n / 4.0 + (1.0 - end) * 24.0 * k
                };
                net.push((v, 0.0));
            }
        }
        // It is wet: bright at the edge that looks to the light, and streaks on its back.
        for j in 0..ny {
            for i in 0..nx {
                let at = j * nx + i;
                let v = net[at].0;
                if v > MESH as f32 * 1.5 {
                    continue;
                }
                let gx = net[at + (i + 1 < nx) as usize].0 - net[at - (i > 0) as usize].0;
                let gy = net[if j + 1 < ny { at + nx } else { at }].0 - net[if j > 0 { at - nx } else { at }].0;
                let l = gx.hypot(gy).max(1e-3);
                let light = -(gx * 0.50 + gy * 0.86) / l;
                let deep = -v / k;
                let brim = (-((deep - 6.0) / 4.5).powi(2)).exp();
                let (x, y) = ((i * MESH) as f32 / k, (j * MESH) as f32 / k);
                let flow = (x * 0.021 + (y * 0.017 + time * 0.8).sin() * 1.6).sin() + (y * 0.034 - (x * 0.013 - time * 0.6).sin() * 1.9).sin();
                let streak = (1.0 - (flow - 0.9).abs() * 3.2).max(0.0).powi(2) * soft((deep - 8.0) / 16.0) * (0.5 + 0.5 * (x * 0.041 - y * 0.029 + 1.0).sin()).powi(2);
                net[at].1 = (brim * light.max(0.0).powi(2) * 0.95 + brim * (-light).max(0.0) * 0.16 + streak * 0.42).min(1.0);
            }
        }
        // Thin arms have no room for a knot at the brightest place, so it is spread a little.
        for step in [1, nx] {
            for at in step..net.len() - step {
                net[at].1 = net[at].1 * 0.5 + (net[at - step].1 + net[at + step].1) * 0.25;
            }
        }
        for y in 0..tall {
            let (j, v) = (y / MESH, (y % MESH) as f32 / MESH as f32);
            let (up, low) = (&net[j * nx..(j + 1) * nx], &net[(j + 1) * nx..(j + 2) * nx]);
            let sy = y as i32 - self.pad[1] as i32;
            let src = (pull <= 0.0 && sy >= 0 && (sy as usize) < self.h).then(|| &self.src[sy as usize * self.w..(sy as usize + 1) * self.w]);
            for (i, cell) in out[y * all..(y + 1) * all].chunks_mut(MESH).enumerate() {
                let ends = [i, i + 1].map(|n| (mix(up[n].0, low[n].0, v), mix(up[n].1, low[n].1, v)));
                let none = ends[0].0 > 1.0 && ends[1].0 > 1.0;
                for (n, p) in cell.iter_mut().enumerate() {
                    let u = n as f32 / MESH as f32;
                    let below = src.and_then(|s| s.get((i * MESH + n).wrapping_sub(self.pad[0]))).copied().unwrap_or([0; 4]);
                    if none {
                        *p = below;
                        continue;
                    }
                    let a = (0.5 - mix(ends[0].0, ends[1].0, u)).clamp(0.0, 1.0);
                    let s = mix(ends[0].1, ends[1].1, u);
                    let c = [12.0 + 236.0 * s, 8.0 + 224.0 * s, 8.0 + 214.0 * s, 255.0];
                    *p = std::array::from_fn(|n| (c[n] * a + below[n] as f32 * (1.0 - a)) as u8);
                }
            }
        }
        self.net = net;
    }
    /// Where drops of ink fall, and when it gets where.
    fn drip(&mut self, seed: u32) {
        let (w, h) = (self.w as f32, self.h as f32);
        let long = w.hypot(h);
        let drops: Vec<(f32, f32, f32)> = (0..7).map(|n| (w * (0.08 + 0.84 * (n as f32 + chance(n, seed + 21)) / 7.0), h * (0.12 + 0.76 * chance(n, seed + 22)), 0.20 * chance(n, seed + 23))).collect();
        let k = 1.0 / self.k;
        let (nx, ny) = (self.w.div_ceil(MESH) + 1, self.h.div_ceil(MESH) + 1);
        self.net = (0..nx * ny)
            .map(|i| {
                let (x, y) = ((i % nx * MESH) as f32, (i / nx * MESH) as f32);
                let (u, v) = (x * k, y * k);
                let rough = (u * 0.031 + (v * 0.023).sin() * 2.0).sin() * 0.5 + (v * 0.043 + (u * 0.037).sin() * 1.7).sin() * 0.32 + (u * 0.11 + v * 0.09).sin() * (v * 0.10 - u * 0.05).sin() * 0.2;
                let when = drops.iter().fold(f32::MAX, |m, d| m.min(d.2 + (x - d.0).hypot(y - d.1) / long * 1.9));
                (when + rough * 0.10, 0.0)
            })
            .collect();
        // From the first drop to the last corner.
        let (a, b) = self.net.iter().fold((f32::MAX, f32::MIN), |m, v| (m.0.min(v.0), m.1.max(v.0)));
        self.net.iter_mut().for_each(|v| v.0 = (v.0 - a) / (b - a).max(1e-3));
    }
    /// Ink spreads over the picture, and where it has been nothing is left.
    fn ink(&self, t: f32, all: usize, out: &mut [Px]) {
        let nx = self.w.div_ceil(MESH) + 1;
        // Black from here to there.
        let (front, back) = (t * 1.42 - 0.02, t * 1.42 - 0.40);
        for y in 0..self.h {
            let (j, v) = (y / MESH, (y % MESH) as f32 / MESH as f32);
            let (up, low) = (&self.net[j * nx..(j + 1) * nx], &self.net[(j + 1) * nx..(j + 2) * nx]);
            for (x, p) in out[y * all..y * all + self.w].iter_mut().enumerate() {
                let (i, u) = (x / MESH, (x % MESH) as f32 / MESH as f32);
                let when = mix(mix(up[i].0, up[i + 1].0, u), mix(low[i].0, low[i + 1].0, u), v);
                let q = self.src[y * self.w + x];
                let wet = ((front - when) * 70.0).clamp(0.0, 1.0);
                if wet <= 0.0 {
                    *p = q;
                    continue;
                }
                let left = ((when - back) * 9.0).clamp(0.0, 1.0);
                let shade = if left < 1.0 { left } else { 1.0 };
                // A little blue where it is thin, as ink is.
                let thin = (1.0 - ((front - when) * 14.0).min(1.0)) * 0.35;
                let c = [46.0 + 120.0 * thin, 22.0 + 60.0 * thin, 18.0 + 30.0 * thin, 255.0];
                let a = q[3] as f32 / 255.0;
                *p = std::array::from_fn(|n| ((c[n] * a * wet + q[n] as f32 * (1.0 - wet)) * shade) as u8);
            }
        }
    }
    /// As an old screen is switched off: a line, then a point.
    fn tube(&self, t: f32, all: usize, out: &mut [Px]) {
        let (w, h) = (self.w as f32, self.h as f32);
        let flat = soft(part(t, 0.0, 0.58));
        let tall = mix(h, 2.6 * self.k, flat).max(1.0);
        let wide = mix(w, 5.0 * self.k, soft(part(t, 0.55, 0.92))).max(1.0);
        let (l, top) = ((w - wide) / 2.0, (h - tall) / 2.0);
        let glow = flat * flat * 0.92;
        let a = 1.0 - part(t, 0.88, 1.0);
        for y in top as usize..((top + tall).ceil() as usize).min(self.h) {
            let from = (((y as f32 + 0.5 - top) / tall).clamp(0.0, 0.999) * h) as usize;
            let line = &mut out[y * all..(y + 1) * all];
            self.squeeze(from, l, l + wide, 1.0, line);
            for p in &mut line[l as usize..((l + wide).ceil() as usize).min(all)] {
                let full = p[3] as f32;
                *p = dim([0, 1, 2, 3].map(|n| if n == 3 { p[3] } else { (p[n] as f32 + (full - p[n] as f32) * glow) as u8 }), a);
            }
        }
    }
    /// What stays in its place and is only covered or folded.
    fn mask(&self, t: f32, all: usize, out: &mut [Px]) {
        let (w, h) = (self.w, self.h);
        match self.kind {
            Effect::Pixels => {
                let c = (15.0 * self.k).round().max(3.0) as usize;
                for cy in 0..h.div_ceil(c) {
                    for cx in 0..w.div_ceil(c) {
                        // From one corner to the other, and not in order.
                        let way = (cx * c) as f32 / w as f32 * 0.6 + (cy * c) as f32 / h as f32 * 0.4;
                        let late = 0.56 * (1.0 - way) + 0.14 * chance(cy * 977 + cx, 3);
                        let s = 1.0 - soft(part(t, late, late + 0.30));
                        let half = (c as f32 * s / 2.0).round() as usize;
                        if half == 0 {
                            continue;
                        }
                        let (mx, my) = (cx * c + c / 2, cy * c + c / 2);
                        let (x0, x1) = if s > 0.999 { (cx * c, cx * c + c) } else { (mx - half.min(mx), mx + half) };
                        let (y0, y1) = if s > 0.999 { (cy * c, cy * c + c) } else { (my - half.min(my), my + half) };
                        for y in y0..y1.min(h) {
                            let (x0, x1) = (x0.min(w), x1.min(w));
                            out[y * all + x0..y * all + x1].copy_from_slice(&self.row(y)[x0..x1]);
                        }
                    }
                }
            }
            Effect::Persiana => {
                let n = ((h as f32 / (46.0 * self.k)).round() as usize).clamp(3, 24);
                let each = h as f32 / n as f32;
                for y in 0..h {
                    let slat = ((y as f32 / each) as usize).min(n - 1);
                    let late = 0.42 * slat as f32 / n as f32;
                    let open = 1.0 - soft(part(t, late, late + 0.56));
                    // Each closes upwards, and what is on it is pressed together.
                    let v = (y as f32 + 0.5 - slat as f32 * each) / each;
                    if v < open {
                        let from = ((slat as f32 + v / open) * each) as usize;
                        let line = self.row(from.min(h - 1));
                        let light = 0.55 + 0.45 * open;
                        for (p, q) in out[y * all..y * all + w].iter_mut().zip(line) {
                            *p = if light < 0.996 { let d = dim(*q, light); [d[0], d[1], d[2], q[3]] } else { *q };
                        }
                    }
                }
            }
            // Two halves that are drawn to the sides, with folds.
            _ => {
                let e = soft(t);
                let half = w as f32 / 2.0;
                let wide = half * (1.0 - e);
                if wide < 1.0 {
                    return;
                }
                let folds = 7.0;
                let map: Vec<(usize, f32)> = (0..w)
                    .map(|x| {
                        let left = (x as f32) < half;
                        let o = if left { x as f32 + 0.5 } else { w as f32 - x as f32 - 0.5 };
                        if o >= wide {
                            return (usize::MAX, 0.0);
                        }
                        let v = o / wide;
                        let fold = 1.0 - (0.5 - 0.5 * (v * folds * TAU).cos()) * 0.55 * e.min(0.7);
                        let from = (v + 0.018 * e * (v * folds * TAU).sin()).clamp(0.0, 0.999) * half;
                        ((if left { from } else { w as f32 - 1.0 - from }) as usize, fold)
                    })
                    .collect();
                for y in 0..h {
                    let src = self.row(y);
                    for (p, (from, light)) in out[y * all..y * all + w].iter_mut().zip(&map) {
                        if let Some(q) = src.get(*from) {
                            *p = if *light < 0.996 { let d = dim(*q, *light); [d[0], d[1], d[2], q[3]] } else { *q };
                        }
                    }
                }
            }
        }
    }
}

/// A small window that never was, to show an effect with. Opaque BGRA.
pub fn sample(w: usize, h: usize, k: f32, accent: crate::color::Color, dark: bool) -> Vec<u8> {
    let of = |v: u32| [v as u8, (v >> 8) as u8, (v >> 16) as u8, 255];
    let col = [accent.b, accent.g, accent.r].map(|c| (c * 255.0) as u8);
    let accent = [col[0], col[1], col[2], 255];
    let (page, bar, text, card) = if dark { (of(0x23252e), of(0x2e313c), of(0x8d93a3), of(0x343845)) } else { (of(0xf6f7fa), of(0xe6e9f0), of(0x8a90a0), of(0xffffff)) };
    let mut v = page.repeat(w * h);
    let mut fill = |x: f32, y: f32, dx: f32, dy: f32, c: [u8; 4]| {
        for y in (y * k) as usize..(((y + dy) * k) as usize).min(h) {
            for x in (x * k) as usize..(((x + dx) * k) as usize).min(w) {
                v[(y * w + x) * 4..][..4].copy_from_slice(&c);
            }
        }
    };
    let (wide, tall) = (w as f32 / k, h as f32 / k);
    fill(0.0, 0.0, wide, 34.0, bar);
    fill(14.0, 11.0, 12.0, 12.0, accent);
    fill(36.0, 14.0, 90.0, 6.0, text);
    fill(wide - 26.0, 14.0, 10.0, 6.0, text);
    fill(18.0, 52.0, wide - 36.0, tall * 0.36, accent);
    for n in 0..3 {
        let each = (wide - 60.0) / 3.0;
        let x = 18.0 + n as f32 * (each + 12.0);
        fill(x, 66.0 + tall * 0.36, each, tall * 0.26, card);
        fill(x + 10.0, 78.0 + tall * 0.36, each * 0.6, 6.0, text);
    }
    fill(18.0, tall - 34.0, wide * 0.5, 6.0, text);
    fill(18.0, tall - 20.0, wide * 0.36, 6.0, text);
    v
}

/// A small picture of it, halfway through. `away`: on its way into an icon below.
pub fn thumb(kind: Effect, w: usize, h: usize, away: bool, accent: crate::color::Color, dark: bool) -> Vec<u8> {
    let (sw, sh) = (w * 62 / 100, h * 64 / 100);
    let k = sh as f32 / 210.0;
    let mut px = sample(sw, sh, k, accent, dark);
    crate::dust::round(&mut px, sw, sh, 12.0 * k);
    let to = away.then_some((sw as f32 / 2.0, sh as f32 * 1.34));
    let t = match kind {
        Effect::Nenhum => 0.0,
        Effect::Poeira => if away { 0.42 } else { 0.30 },
        Effect::Zoom => if away { 0.5 } else { 0.45 },
        Effect::Giro => 0.70,
        Effect::Redemoinho => 0.36,
        Effect::Tv => 0.36,
        Effect::Genio => 0.44,
        Effect::Simbionte => if away { 0.66 } else { 0.36 },
        Effect::Tinta => 0.34,
        _ => 0.42,
    };
    let mut p = Play::new(kind, sw, sh, px, 1, k * 1.6, to, 5);
    let mut one = vec![];
    p.frame(t, 1.0, &mut one);
    let ((ow, oh), pad) = (p.size(), p.pad());
    let mut out = vec![0; w * h * 4];
    let (l, t) = (((w - sw) / 2) as i32 - pad[0] as i32, (h as f32 * if away { 0.08 } else { 0.18 }) as i32 - pad[1] as i32);
    for y in 0..oh as i32 {
        for x in 0..ow as i32 {
            let (x1, y1) = (x + l, y + t);
            if x1 >= 0 && y1 >= 0 && x1 < w as i32 && y1 < h as i32 {
                let (a, b) = ((y as usize * ow + x as usize) * 4, (y1 as usize * w + x1 as usize) * 4);
                out[b..b + 4].copy_from_slice(&one[a..a + 4]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn full(v: &[u8]) -> usize {
        v.chunks(4).filter(|p| p[3] > 0).count()
    }
    #[test]
    fn whole_at_first_and_gone_at_last() {
        for kind in Effect::ALL.iter().copied().filter(|k| *k != Effect::Nenhum) {
            for to in [None, Some((90.0, 260.0)), Some((-60.0, -40.0)), Some((300.0, 60.0))] {
                let mut p = Play::new(kind, 200, 120, [90, 120, 200, 255].repeat(200 * 120), 2, 1.0, to, 5);
                let mut v = vec![];
                p.frame(0.0, 1.0, &mut v);
                let (w, h) = p.size();
                assert!(v.len() == w * h * 4 && p.pad() == room(kind, 200, 120, 1.0, to), "{kind:?}");
                assert!(full(&v) >= 200 * 120 * 97 / 100, "{kind:?} {to:?} {}", full(&v));
                (1..20).for_each(|n| p.frame(n as f32 / 20.0, 1.0, &mut v));
                p.frame(1.0, 1.0, &mut v);
                assert_eq!(full(&v), 0, "{kind:?}");
            }
        }
    }
    #[test]
    fn nothing_is_too_small() {
        for kind in Effect::ALL.iter().copied() {
            for (w, h) in [(1, 1), (3, 90), (90, 3)] {
                let mut p = Play::new(kind, w, h, vec![255; w * h * 4], 2, 1.0, Some((5.0, 200.0)), 1);
                let mut v = vec![];
                (0..=20).for_each(|t| p.frame(t as f32 / 20.0, 1.0, &mut v));
            }
        }
    }
}
