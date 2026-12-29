//! What is drawn over a picture of the screen: arrows, light, and what is not to be read any more. Pixels are BGRA.

/// The part of a picture that may be changed: left, top, right, bottom.
pub type Area = (i32, i32, i32, i32);
type At = (i32, i32);

/// Both corners in any order, within `clip`.
pub fn area(a: At, b: At, clip: Area) -> Area {
    (a.0.min(b.0).max(clip.0), a.1.min(b.1).max(clip.1), a.0.max(b.0).min(clip.2), a.1.max(b.1).min(clip.3))
}
fn mix(p: &mut [u8], c: [u8; 3], a: f32) {
    for (x, c) in p.iter_mut().zip(c) {
        *x = (*x as f32 + (c as f32 - *x as f32) * a).round() as u8;
    }
}

/// How far a point is from a line between two others.
fn line(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (px, py, bx, by) = (p.0 - a.0, p.1 - a.1, b.0 - a.0, b.1 - a.1);
    let t = ((px * bx + py * by) / (bx * bx + by * by).max(1e-6)).clamp(0.0, 1.0);
    (px - bx * t).hypot(py - by * t)
}
/// How far a point is from a triangle; negative within.
fn triangle(p: (f32, f32), t: [(f32, f32); 3]) -> f32 {
    let d = (0..3).map(|i| line(p, t[i], t[(i + 1) % 3])).fold(f32::MAX, f32::min);
    let side = |i: usize| (t[(i + 1) % 3].0 - t[i].0) * (p.1 - t[i].1) - (t[(i + 1) % 3].1 - t[i].1) * (p.0 - t[i].0);
    let s = [side(0), side(1), side(2)];
    if s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0) { -d } else { d }
}
/// An arrow to `b`, `thick` pixels wide, with a thin dark rim so that it can be seen on anything.
pub fn arrow(px: &mut [u8], width: usize, clip: Area, a: At, b: At, color: [u8; 3], thick: f32) {
    let (a, b) = ((a.0 as f32, a.1 as f32), (b.0 as f32, b.1 as f32));
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    if len < 1.0 {
        return;
    }
    let (ux, uy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    // A short arrow has a small head.
    let head = (thick * 4.2).min(len * 0.6);
    let half = head * 0.58;
    let neck = (b.0 - ux * head, b.1 - uy * head);
    let tri = [b, (neck.0 - uy * half, neck.1 + ux * half), (neck.0 + uy * half, neck.1 - ux * half)];
    let far = half + thick + 3.0;
    let (l, t) = (a.0.min(b.0) - far, a.1.min(b.1) - far);
    let (r, q) = (a.0.max(b.0) + far, a.1.max(b.1) + far);
    for y in (t as i32).max(clip.1)..(q as i32).min(clip.3) {
        for x in (l as i32).max(clip.0)..(r as i32).min(clip.2) {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            // Its corners are a little round.
            let d = (line(p, a, neck) - thick / 2.0).min(triangle(p, tri) - thick * 0.18);
            if d < 2.5 {
                let i = (y as usize * width + x as usize) * 4;
                mix(&mut px[i..i + 3], [20, 16, 14], (2.0 - d).clamp(0.0, 1.0) * 0.45);
                mix(&mut px[i..i + 3], color, (0.5 - d).clamp(0.0, 1.0));
            }
        }
    }
}
/// A box with round corners and smooth edges: left, top, right, bottom. `alpha` 0 to 1.
pub fn round(px: &mut [u8], width: usize, clip: Area, r: (f32, f32, f32, f32), radius: f32, color: [u8; 3], alpha: f32) {
    boxed(r, clip, 1.0, |x, y, d| {
        let _ = (x, y);
        (0.5 - d).clamp(0.0, 1.0) * alpha
    }, radius, px, width, color);
}
/// Only its outline, `thick` pixels wide, on the inside.
pub fn outline(px: &mut [u8], width: usize, clip: Area, r: (f32, f32, f32, f32), radius: f32, thick: f32, color: [u8; 3], alpha: f32) {
    boxed(r, clip, 1.0, |_, _, d| ((0.5 - d).clamp(0.0, 1.0) - (0.5 - d - thick).clamp(0.0, 1.0)) * alpha, radius, px, width, color);
}
/// The soft shadow of such a box, reaching `far` pixels.
pub fn shadow(px: &mut [u8], width: usize, clip: Area, r: (f32, f32, f32, f32), radius: f32, far: f32, alpha: f32) {
    boxed(r, clip, far, |_, _, d| {
        let t = (1.0 - d.max(0.0) / far).clamp(0.0, 1.0);
        t * t * alpha
    }, radius, px, width, [0, 0, 0]);
}
#[allow(clippy::too_many_arguments)]
fn boxed(r: (f32, f32, f32, f32), clip: Area, far: f32, cover: impl Fn(i32, i32, f32) -> f32, radius: f32, px: &mut [u8], width: usize, color: [u8; 3]) {
    let (hw, hh) = ((r.2 - r.0) / 2.0, (r.3 - r.1) / 2.0);
    let (cx, cy, q) = (r.0 + hw, r.1 + hh, radius.min(hw).min(hh));
    for y in ((r.1 - far).floor() as i32).max(clip.1)..((r.3 + far).ceil() as i32).min(clip.3) {
        for x in ((r.0 - far).floor() as i32).max(clip.0)..((r.2 + far).ceil() as i32).min(clip.2) {
            let (dx, dy) = ((x as f32 + 0.5 - cx).abs() - hw + q, (y as f32 + 0.5 - cy).abs() - hh + q);
            let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - q;
            let a = cover(x, y, d);
            if a > 0.0 {
                let i = (y as usize * width + x as usize) * 4;
                mix(&mut px[i..i + 3], color, a.min(1.0));
            }
        }
    }
}
/// As if gone over with a marker: what is bright takes the colour, what is dark stays readable.
pub fn light(px: &mut [u8], width: usize, r: Area, color: [u8; 3]) {
    for y in r.1..r.3 {
        for x in r.0..r.2 {
            let i = (y as usize * width + x as usize) * 4;
            // On a dark picture there is nothing to take away from, so a little is added.
            let bright = px[i..i + 3].iter().map(|v| *v as f32).sum::<f32>() / 765.0;
            for (p, c) in px[i..i + 3].iter_mut().zip(color) {
                let marked = *p as f32 * (0.18 + 0.82 * c as f32 / 255.0);
                *p = (marked + c as f32 * 0.34 * (1.0 - bright)).min(255.0) as u8;
            }
        }
    }
}
/// Nobody shall read what is there: of every `block` pixels only their average is left, and those run into each other.
pub fn blur(px: &mut [u8], width: usize, r: Area, block: f32) {
    let (w, h) = (r.2 - r.0, r.3 - r.1);
    if w < 1 || h < 1 {
        return;
    }
    let (cols, rows) = (((w as f32 / block).round() as usize).max(1), ((h as f32 / block).round() as usize).max(1));
    let (bw, bh) = (w as f32 / cols as f32, h as f32 / rows as f32);
    let mut sum = vec![[0f32; 4]; cols * rows];
    for y in 0..h {
        for x in 0..w {
            let i = ((r.1 + y) as usize * width + (r.0 + x) as usize) * 4;
            let s = &mut sum[((y as f32 / bh) as usize).min(rows - 1) * cols + ((x as f32 / bw) as usize).min(cols - 1)];
            for k in 0..3 {
                s[k] += px[i + k] as f32;
            }
            s[3] += 1.0;
        }
    }
    let at = |c: i32, l: i32, k: usize| {
        let s = sum[l.clamp(0, rows as i32 - 1) as usize * cols + c.clamp(0, cols as i32 - 1) as usize];
        s[k] / s[3].max(1.0)
    };
    for y in 0..h {
        for x in 0..w {
            let i = ((r.1 + y) as usize * width + (r.0 + x) as usize) * 4;
            let (fx, fy) = ((x as f32 + 0.5) / bw - 0.5, (y as f32 + 0.5) / bh - 0.5);
            let (c, l) = (fx.floor(), fy.floor());
            let (u, v) = (fx - c, fy - l);
            for k in 0..3 {
                let top = at(c as i32, l as i32, k) * (1.0 - u) + at(c as i32 + 1, l as i32, k) * u;
                let low = at(c as i32, l as i32 + 1, k) * (1.0 - u) + at(c as i32 + 1, l as i32 + 1, k) * u;
                px[i + k] = (top * (1.0 - v) + low * v) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: usize = 60;
    fn page(v: u8) -> Vec<u8> {
        vec![v; W * 40 * 4]
    }
    fn at(p: &[u8], x: usize, y: usize) -> [u8; 3] {
        let i = (y * W + x) * 4;
        [p[i], p[i + 1], p[i + 2]]
    }
    #[test]
    fn an_arrow_stays_within() {
        let mut p = page(255);
        arrow(&mut p, W, (5, 5, 50, 35), (-20, 20), (200, 20), [0, 0, 255], 4.0);
        assert_eq!(at(&p, 30, 20), [0, 0, 255]);
        assert!((0..40).all(|y| at(&p, 4, y) == [255; 3] && at(&p, 50, y) == [255; 3]));
        // Every direction, and none at all.
        for b in [(0, 0), (59, 39), (30, 20), (30, 0), (0, 39)] {
            arrow(&mut p, W, (0, 0, 60, 40), (30, 20), b, [9, 9, 9], 4.0);
        }
    }
    #[test]
    fn boxes_have_smooth_corners() {
        let mut p = page(255);
        round(&mut p, W, (0, 0, 60, 40), (10.0, 10.0, 50.0, 30.0), 10.0, [0, 0, 0], 1.0);
        assert_eq!((at(&p, 30, 20), at(&p, 10, 10), at(&p, 9, 20)), ([0; 3], [255; 3], [255; 3]));
        // Somewhere along the corner there are shades in between.
        assert!((10..20).any(|x| (40..215).contains(&at(&p, x, 12)[0])));
        outline(&mut p, W, (0, 0, 60, 40), (-9.0, -9.0, 90.0, 90.0), 10.0, 2.0, [9; 3], 1.0);
        shadow(&mut p, W, (0, 0, 60, 40), (50.0, 30.0, 70.0, 50.0), 4.0, 12.0, 0.5);
    }
    #[test]
    fn a_marker_leaves_ink_dark() {
        let mut p = page(255);
        p[(10 * W + 10) * 4..][..3].fill(0);
        light(&mut p, W, (0, 0, 30, 30), [0, 230, 255]);
        assert!(at(&p, 12, 10)[0] < 60 && at(&p, 12, 10)[2] == 255);
        assert!(at(&p, 10, 10).iter().all(|v| *v < 90));
        assert_eq!(at(&p, 31, 10), [255; 3]);
    }
    #[test]
    fn what_is_blurred_is_gone() {
        // Stripes of black and white, one pixel each, are all the same grey.
        let mut p = page(0);
        for i in 0..W * 40 {
            if i % 2 == 0 {
                p[i * 4..i * 4 + 3].fill(255);
            }
        }
        blur(&mut p, W, area((55, 38), (2, 1), (0, 0, 60, 40)), 12.0);
        let seen: Vec<u8> = (3..54).map(|x| at(&p, x, 20)[0]).collect();
        assert!(seen.iter().max().unwrap() - seen.iter().min().unwrap() < 24, "{seen:?}");
        assert_eq!(at(&p, 0, 20)[0], 255);
        blur(&mut p, W, (5, 5, 5, 9), 12.0);
    }
}
