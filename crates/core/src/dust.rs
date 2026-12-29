//! A picture that turns into dust. It starts at a corner and goes through all of it; every grain keeps
//! its colour, drifts off with its neighbours like smoke, and is gone.

/// How much of the time the front needs to get to the other side.
const SWEEP: f32 = 0.52;

struct Grain {
    x: u16,
    y: u16,
    /// Straight, with premultiplied alpha apart.
    col: [f32; 4],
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
    pad: usize,
    src: Vec<u8>,
    grains: Vec<Grain>,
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

impl Dust {
    /// `src`: premultiplied BGRA. `cell`: pixels to a grain. `k`: pixels to a unit. `from`: the corner it
    /// starts at, 0 or 1 each way.
    pub fn new(w: usize, h: usize, src: Vec<u8>, cell: usize, k: f32, from: (f32, f32), seed: u32) -> Dust {
        let cell = cell.max(1);
        let pad = (58.0 * k) as usize;
        let s = (seed % 97) as f32 * 0.7;
        let long = (w + h).max(1) as f32;
        let mut grains = vec![];
        for y in (0..h).step_by(cell) {
            for x in (0..w).step_by(cell) {
                let i = (y * w + x) * 4;
                let Some(p) = src.get(i..i + 4).filter(|p| p[3] > 8) else { continue };
                let (fx, fy) = (x as f32, y as f32);
                let (u, v) = (fx / (120.0 * k), fy / (120.0 * k));
                // Along both sides, the long one counts for more; the front is not straight.
                let way = ((fx - from.0 * w as f32).abs() + (fy - from.1 * h as f32).abs()) / long;
                let start = SWEEP * (way * 0.80 + 0.10 + 0.10 * wave(u * 1.3, v * 1.3, s) + 0.05 * (chance(x, y, 1) - 0.5)).clamp(0.0, 1.0);
                // Ahead of the front and upwards, turning with the place.
                let base = if from.0 > 0.5 { std::f32::consts::PI * 1.22 } else { -std::f32::consts::PI * 0.22 };
                let turn = base + 1.15 * wave(u * 0.9 + 3.0, v * 0.9, s + 1.3);
                let far = (22.0 + 26.0 * chance(x, y, 2)) * k;
                grains.push(Grain {
                    x: x as u16,
                    y: y as u16,
                    col: [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32],
                    start,
                    // Most are gone soon, some stay for a while.
                    life: 0.18 + 0.30 * chance(x, y, 3).powi(2),
                    to: (turn.cos() * far, turn.sin() * far - 10.0 * k),
                    wild: ((chance(x, y, 4) - 0.5) * 20.0 * k, (chance(x, y, 5) - 0.5) * 20.0 * k),
                });
            }
        }
        Dust { w, h, cell, pad, src, grains }
    }
    /// How far around the picture there is dust.
    pub fn pad(&self) -> usize {
        self.pad
    }
    pub fn size(&self) -> (usize, usize) {
        (self.w + 2 * self.pad, self.h + 2 * self.pad)
    }
    /// How it looks at `t`, from 0 to 1. `out` is premultiplied BGRA.
    pub fn frame(&self, t: f32, out: &mut Vec<u8>) {
        let (w, h) = self.size();
        out.clear();
        out.resize(w * h * 4, 0);
        for g in &self.grains {
            let (x, y) = (g.x as usize, g.y as usize);
            if t < g.start {
                // Still part of the picture, with all its detail.
                let n = self.cell.min(self.w - x) * 4;
                for row in y..(y + self.cell).min(self.h) {
                    let (from, to) = ((row * self.w + x) * 4, ((row + self.pad) * w + x + self.pad) * 4);
                    out[to..to + n].copy_from_slice(&self.src[from..from + n]);
                }
                continue;
            }
            let u = (t - g.start) / g.life;
            if u >= 1.0 {
                continue;
            }
            // It comes loose slowly and is carried off faster and faster.
            let (far, wild) = (u.powf(1.5), u.sqrt() * (0.25 + 0.75 * u));
            let px = x as f32 + self.pad as f32 + g.to.0 * far + g.wild.0 * wild;
            let py = y as f32 + self.pad as f32 + g.to.1 * far + g.wild.1 * wild;
            if px < 0.0 || py < 0.0 {
                continue;
            }
            // A grain is smaller than the piece it was, which leaves gaps, and glints a little.
            let a = if u < 0.5 { 1.0 } else { (1.0 - u) * 2.0 };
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
        let d = plain(301, 81);
        let mut v = vec![];
        d.frame(0.0, &mut v);
        assert!(full(&v) > 301 * 81 * 95 / 100);
        d.frame(1.0, &mut v);
        assert_eq!(full(&v), 0);
    }
    #[test]
    fn it_begins_at_its_corner() {
        let d = plain(300, 80);
        let mut v = vec![];
        d.frame(0.30, &mut v);
        let (w, p) = (d.size().0, d.pad());
        let solid = |from: usize, to: usize| (p..p + 80).flat_map(|y| (from + p..to + p).map(move |x| (y * w + x) * 4 + 3)).filter(|i| v[*i] == 255).count();
        assert!(solid(0, 60) > 4 * solid(240, 300).max(1));
    }
    #[test]
    fn odd_sizes_and_clear_places_are_fine() {
        for (w, h) in [(1, 1), (3, 200), (200, 3)] {
            let d = plain(w, h);
            let mut v = vec![];
            (0..=20).for_each(|t| d.frame(t as f32 / 20.0, &mut v));
        }
        let d = Dust::new(10, 10, vec![0; 400], 2, 1.0, (0.0, 0.0), 1);
        let mut v = vec![];
        d.frame(0.0, &mut v);
        assert_eq!(full(&v), 0);
    }
}
