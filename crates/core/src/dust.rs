//! A picture that turns into dust. It starts at a corner and goes through all of it; every grain keeps
//! its colour, drifts off with its neighbours like smoke, and is gone.

/// How much of the time the front needs to get to the other side.
const SWEEP: f32 = 0.52;

struct Grain {
    x: u16,
    y: u16,
    /// Straight, with premultiplied alpha apart.
    col: [f32; 4],
    /// When there is no time for all of them, those with a high one stay away.
    rank: u8,
    start: f32,
    life: f32,
    /// Where it is when it dies, seen from where it was.
    to: (f32, f32),
    wild: (f32, f32),
}
pub struct Dust {
    w: usize,
    h: usize,
    cell: usize,
    /// Room to the left, above, to the right and below.
    pad: [usize; 4],
    /// Everything runs to this place, seen from the picture, instead of blowing away.
    to: Option<(f32, f32)>,
    src: Vec<u8>,
    /// Those that come loose first come first.
    grains: Vec<Grain>,
    /// What has not moved yet, with the room around it, and how many are gone from it.
    rest: Vec<u8>,
    loose: usize,
    /// No grain lives longer.
    longest: f32,
}

/// The same for the same place, between 0 and 1.
fn chance(x: usize, y: usize, n: u32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ n.wrapping_mul(0xC2B2_AE3D);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 12;
    v = v.wrapping_mul(0x297A_2D39);
    v ^= v >> 15;
    v as f32 / u32::MAX as f32
}
/// Changes slowly from place to place, between -1 and 1.
fn wave(x: f32, y: f32, s: f32) -> f32 {
    (x * 1.7 + y * 2.3 + s).sin() * 0.5 + (x * 3.9 - y * 3.1 + s * 2.1).sin() * 0.3 + (y * 5.3 + x * 0.9 + s * 3.7).sin() * 0.2
}

/// The room dust needs around a picture: to the left, above, to the right and below.
pub fn pads(w: usize, h: usize, k: f32, to: Option<(f32, f32)>) -> [usize; 4] {
    let Some(to) = to else { return [(58.0 * k) as usize; 4] };
    let side = |v: f32| (v + 26.0 * k).max(26.0 * k) as usize;
    [side(-to.0), side(-to.1), side(to.0 - w as f32), side(to.1 - h as f32)]
}
/// The picture with that room around it, before anything has moved.
pub fn still(px: &[u8], w: usize, h: usize, pad: [usize; 4]) -> Vec<u8> {
    let all = w + pad[0] + pad[2];
    let mut v = vec![0; all * (h + pad[1] + pad[3]) * 4];
    for (y, line) in px.chunks_exact(w.max(1) * 4).take(h).enumerate() {
        let at = ((y + pad[1]) * all + pad[0]) * 4;
        v[at..at + w * 4].copy_from_slice(line);
    }
    v
}
/// The glass a window leaves behind, a third as large as it was.
pub fn pane(w: usize, h: usize, col: crate::color::Color) -> Vec<u8> {
    let mut v = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            // Lighter at the top left, and where its title was.
            let light = 0.35 + 0.45 * (1.0 - (x as f32 / w as f32 + y as f32 / h as f32) / 2.0) + if y < 11 { 0.15 } else { 0.0 };
            let a = 0.42;
            for c in [col.b, col.g, col.r] {
                v.push(((c + (1.0 - c) * light) * a * 255.0) as u8);
            }
            v.push((a * 255.0) as u8);
        }
    }
    v
}
/// Every second pixel of every second line: what is large need not be sharp while it falls apart.
pub fn half(px: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut v = Vec::with_capacity((w / 2) * (h / 2) * 4);
    for y in 0..h / 2 {
        for x in 0..w / 2 {
            let at = |dx: usize, dy: usize, c: usize| px[((y * 2 + dy) * w + x * 2 + dx) * 4 + c] as u16;
            (0..4).for_each(|c| v.push(((at(0, 0, c) + at(1, 0, c) + at(0, 1, c) + at(1, 1, c)) / 4) as u8));
        }
    }
    v
}
/// Nothing in the corners, where something else was to be seen.
pub fn round(px: &mut [u8], w: usize, h: usize, q: f32) {
    let q = q.min(w as f32 / 2.0).min(h as f32 / 2.0);
    let n = q.ceil() as usize;
    for y in (0..n).chain(h.saturating_sub(n)..h) {
        for x in (0..n).chain(w.saturating_sub(n)..w) {
            let far = |v: usize, all: usize| (q - v as f32 - 0.5).max(v as f32 + 0.5 - (all as f32 - q)).max(0.0);
            let a = (q + 0.5 - far(x, w).hypot(far(y, h))).clamp(0.0, 1.0);
            if a < 1.0 {
                if let Some(p) = px.get_mut((y * w + x) * 4..(y * w + x) * 4 + 4) {
                    p.iter_mut().for_each(|c| *c = (*c as f32 * a) as u8);
                }
            }
        }
    }
}

fn clear(px: &mut [u8], all: usize, x: usize, y: usize, w: usize, h: usize) {
    for row in y..y + h {
        let at = (row * all + x) * 4;
        if let Some(p) = px.get_mut(at..at + w * 4) {
            p.fill(0);
        }
    }
}

impl Dust {
    /// `src`: premultiplied BGRA. `cell`: pixels to a grain. `k`: pixels to a unit. `from`: the corner it
    /// starts at, 0 or 1 each way.
    pub fn new(w: usize, h: usize, mut src: Vec<u8>, cell: usize, k: f32, from: (f32, f32), seed: u32) -> Dust {
        let cell = cell.max(1);
        let pad = pads(w, h, k, None);
        let s = (seed % 97) as f32 * 0.7;
        let long = (w + h).max(1) as f32;
        let mut grains = vec![];
        for y in (0..h).step_by(cell) {
            for x in (0..w).step_by(cell) {
                let i = (y * w + x) * 4;
                let Some(p) = src.get(i..i + 4).filter(|p| p[3] > 8) else {
                    clear(&mut src, w, x, y, cell.min(w - x), cell.min(h - y));
                    continue;
                };
                let (fx, fy) = (x as f32, y as f32);
                let (u, v) = (fx / (120.0 * k), fy / (120.0 * k));
                // Along both sides, the long one counts for more; the front is not straight.
                let way = ((fx - from.0 * w as f32).abs() + (fy - from.1 * h as f32).abs()) / long;
                let start = SWEEP * (way * 0.80 + 0.10 + 0.10 * wave(u * 1.3, v * 1.3, s) + 0.05 * (chance(x, y, 1) - 0.5)).clamp(0.0, 1.0);
                // Ahead of the front and upwards, turning with the place.
                // From the right it is blown back over what is gone already.
                let base = if from.0 > 0.5 && from.1 > 0.5 { std::f32::consts::PI * 1.22 } else { -std::f32::consts::PI * 0.22 };
                let turn = base + 1.15 * wave(u * 0.9 + 3.0, v * 0.9, s + 1.3);
                let far = (22.0 + 26.0 * chance(x, y, 2)) * k;
                grains.push(Grain {
                    x: x as u16,
                    y: y as u16,
                    col: [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32],
                    rank: (chance(x, y, 7) * 255.0) as u8,
                    start,
                    // Most are gone soon, some stay for a while.
                    life: 0.18 + 0.30 * chance(x, y, 3).powi(2),
                    to: (turn.cos() * far, turn.sin() * far - 10.0 * k),
                    wild: ((chance(x, y, 4) - 0.5) * 20.0 * k, (chance(x, y, 5) - 0.5) * 20.0 * k),
                });
            }
        }
        let mut d = Dust { w, h, cell, pad, src, to: None, grains, rest: vec![], loose: 0, longest: 0.0 };
        d.settle();
        d
    }
    fn settle(&mut self) {
        self.grains.sort_unstable_by(|a, b| a.start.total_cmp(&b.start));
        self.longest = self.grains.iter().map(|g| g.life).fold(0.0, f32::max);
        self.rest = still(&self.src, self.w, self.h, self.pad);
        self.loose = 0;
    }
    pub fn grains(&self) -> usize {
        self.grains.len()
    }
    /// The same, but all of it runs to one place: `to`, seen from the picture.
    pub fn pour(w: usize, h: usize, src: Vec<u8>, cell: usize, k: f32, to: (f32, f32), seed: u32) -> Dust {
        let mut d = Dust::new(w, h, src, cell, k, (1.0, 0.0), seed);
        let s = (seed % 97) as f32 * 0.7;
        d.pad = pads(w, h, k, Some(to));
        d.to = Some(to);
        for g in &mut d.grains {
            let (x, y) = (g.x as f32, g.y as f32);
            let n = chance(g.x as usize, g.y as usize, 6);
            g.start *= 0.90;
            g.life = 0.34 + 0.17 * n;
            // Neighbours run side by side, on a bow of their own.
            let bow = wave(x / (170.0 * k), y / (170.0 * k), s) * 46.0 * k + (n - 0.5) * 26.0 * k;
            let (dx, dy) = (to.0 - x, to.1 - y);
            let far = dx.hypot(dy).max(1.0);
            g.to = (-dy / far * bow, dx / far * bow);
            // Not all to the same point.
            g.wild = (g.wild.0 * 0.7, g.wild.1 * 0.7);
        }
        d.settle();
        d
    }
    /// How far around the picture there is dust.
    pub fn pad(&self) -> (usize, usize) {
        (self.pad[0], self.pad[1])
    }
    pub fn size(&self) -> (usize, usize) {
        (self.w + self.pad[0] + self.pad[2], self.h + self.pad[1] + self.pad[3])
    }
    /// How it looks at `t`, from 0 to 1. `out` is premultiplied BGRA. `share` of the loose grains are drawn.
    /// Only what has changed since the last time costs anything, whichever way the time runs.
    pub fn frame(&mut self, t: f32, share: f32, out: &mut Vec<u8>) {
        let (w, h) = self.size();
        while let Some(g) = self.grains.get(self.loose).filter(|g| g.start <= t) {
            let (x, y) = (g.x as usize, g.y as usize);
            clear(&mut self.rest, w, x + self.pad[0], y + self.pad[1], self.cell.min(self.w - x), self.cell.min(self.h - y));
            self.loose += 1;
        }
        while let Some(g) = self.loose.checked_sub(1).map(|i| &self.grains[i]).filter(|g| g.start > t) {
            // Back in its place, with all its detail.
            let (x, y) = (g.x as usize, g.y as usize);
            let n = self.cell.min(self.w - x) * 4;
            for row in y..(y + self.cell).min(self.h) {
                let (from, to) = ((row * self.w + x) * 4, ((row + self.pad[1]) * w + x + self.pad[0]) * 4);
                self.rest[to..to + n].copy_from_slice(&self.src[from..from + n]);
            }
            self.loose -= 1;
        }
        out.clear();
        out.extend_from_slice(&self.rest);
        let most = (share.clamp(0.0, 1.0) * 255.0) as u8;
        let first = self.grains[..self.loose].partition_point(|g| g.start < t - self.longest);
        for g in self.grains[first..self.loose].iter().filter(|g| g.rank <= most) {
            let (x, y) = (g.x as usize, g.y as usize);
            let u = (t - g.start) / g.life;
            if u >= 1.0 {
                continue;
            }
            // It comes loose slowly and is carried off faster and faster.
            let (far, wild) = (u * u.sqrt(), u.sqrt() * (0.25 + 0.75 * u));
            let (dx, dy) = match self.to {
                None => (g.to.0 * far + g.wild.0 * wild, g.to.1 * far + g.wild.1 * wild),
                Some(to) => {
                    let run = u * u * (1.6 - 0.6 * u);
                    let bow = (u * std::f32::consts::PI).sin();
                    ((to.0 - x as f32) * run + g.to.0 * bow + g.wild.0 * wild, (to.1 - y as f32) * run + g.to.1 * bow + g.wild.1 * wild)
                }
            };
            let px = x as f32 + self.pad[0] as f32 + dx;
            let py = y as f32 + self.pad[1] as f32 + dy;
            if px < 0.0 || py < 0.0 {
                continue;
            }
            // A grain is smaller than the piece it was, which leaves gaps, and glints a little.
            let a = if self.to.is_some() { ((1.0 - u) * 5.0).min(1.0) } else if u < 0.5 { 1.0 } else { (1.0 - u) * 2.0 };
            let lift = 0.26 * (1.0 - u * 0.5);
            let n = if u < 0.12 { self.cell } else { (self.cell * 2 / 3).max(1) };
            let top = g.col[3] * a;
            let c = [0, 1, 2].map(|i| ((g.col[i] + (g.col[3] - g.col[i]) * lift) * a).min(top) as u8);
            for yy in py as usize..(py as usize + n).min(h) {
                for xx in px as usize..(px as usize + n).min(w) {
                    let i = (yy * w + xx) * 4;
                    if out[i + 3] as f32 <= top {
                        out[i..i + 3].copy_from_slice(&c);
                        out[i + 3] = top as u8;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plain(w: usize, h: usize) -> Dust {
        Dust::new(w, h, [200, 180, 160, 255].repeat(w * h), 2, 1.0, (1.0, 1.0), 7)
    }
    fn full(v: &[u8]) -> usize {
        v.chunks(4).filter(|p| p[3] > 0).count()
    }
    #[test]
    fn all_of_it_is_there_at_first_and_nothing_at_last() {
        let mut d = plain(301, 81);
        let mut v = vec![];
        d.frame(0.0, 1.0, &mut v);
        assert!(full(&v) > 301 * 81 * 95 / 100);
        d.frame(1.0, 1.0, &mut v);
        assert_eq!(full(&v), 0);
    }
    /// Dust that comes together runs through the same pictures the other way.
    #[test]
    fn it_can_run_backwards() {
        let (mut a, mut b) = (plain(120, 60), plain(120, 60));
        let (mut v, mut w) = (vec![], vec![]);
        for t in [1.0, 0.7, 0.4, 0.2, 0.0] {
            a.frame(t, 1.0, &mut v);
        }
        b.frame(0.0, 1.0, &mut w);
        assert_eq!(v, w);
        a.frame(0.35, 1.0, &mut v);
        b.frame(0.35, 1.0, &mut w);
        assert_eq!(v, w);
        b.frame(0.35, 0.3, &mut w);
        assert!(full(&w) < full(&v));
    }
    #[test]
    fn it_begins_at_its_corner() {
        let mut d = plain(300, 80);
        let mut v = vec![];
        d.frame(0.30, 1.0, &mut v);
        let (w, p) = (d.size().0, d.pad().0);
        let solid = |from: usize, to: usize| (p..p + 80).flat_map(|y| (from + p..to + p).map(move |x| (y * w + x) * 4 + 3)).filter(|i| v[*i] == 255).count();
        assert!(solid(0, 60) > 4 * solid(240, 300).max(1));
    }
    #[test]
    fn a_still_picture_is_what_dust_begins_with() {
        let mut d = plain(40, 20);
        let mut v = vec![];
        d.frame(0.0, 1.0, &mut v);
        let s = still(&[200, 180, 160, 255].repeat(800), 40, 20, pads(40, 20, 1.0, None));
        assert!(s.len() == v.len() && full(&s) == 800);
    }
    #[test]
    fn it_runs_to_a_place() {
        for to in [(150.0, 400.0), (-90.0, -50.0), (700.0, 40.0)] {
            let mut d = Dust::pour(300, 80, [200, 180, 160, 255].repeat(300 * 80), 2, 1.0, to, 7);
            let (mut v, (w, h), (l, t)) = (vec![], d.size(), d.pad());
            assert!(to.0 + l as f32 >= 0.0 && to.0 + (l as f32) < w as f32 && to.1 + t as f32 >= 0.0 && to.1 + (t as f32) < h as f32);
            let near = |v: &[u8]| (0..w * h).filter(|i| v[i * 4 + 3] > 0 && ((i % w) as f32 - l as f32 - to.0).hypot((i / w) as f32 - t as f32 - to.1) < 40.0).count();
            d.frame(0.0, 1.0, &mut v);
            assert!(near(&v) == 0 && full(&v) > 300 * 80 * 95 / 100);
            d.frame(0.6, 1.0, &mut v);
            assert!(near(&v) > 100, "{to:?} {}", near(&v));
            d.frame(1.0, 1.0, &mut v);
            assert_eq!(full(&v), 0);
        }
    }
    #[test]
    fn odd_sizes_and_clear_places_are_fine() {
        for (w, h) in [(1, 1), (3, 200), (200, 3)] {
            let mut d = plain(w, h);
            let mut v = vec![];
            (0..=20).for_each(|t| d.frame(t as f32 / 20.0, 1.0, &mut v));
        }
        let mut d = Dust::new(10, 10, vec![0; 400], 2, 1.0, (0.0, 0.0), 1);
        let mut v = vec![];
        d.frame(0.0, 1.0, &mut v);
        assert_eq!(full(&v), 0);
    }
    #[test]
    fn corners_are_cut_and_halves_fit() {
        let mut v = vec![255u8; 41 * 21 * 4];
        round(&mut v, 41, 21, 8.0);
        assert_eq!((v[3], v[(10 * 41 + 20) * 4 + 3], v[(20 * 41 + 40) * 4 + 3], v[20 * 4 + 3]), (0, 255, 0, 255));
        assert_eq!(half(&v, 41, 21).len(), 20 * 10 * 4);
        round(&mut [], 0, 0, 8.0);
    }
}
