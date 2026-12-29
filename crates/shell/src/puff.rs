//! Dust on the screen: what was thrown away, as it was on the screen a moment before.
use smooth_compose::{Gfx, Layer};
use smooth_core::dust::Dust;
use smooth_core::Rect;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub struct Puff {
    host: ContainerVisual,
    layer: Layer,
    dust: Dust,
    /// Pixels of the screen to one of the picture.
    step: usize,
    began: Instant,
    time: Duration,
    out: Vec<u8>,
    /// It comes together instead.
    back: bool,
}
/// How soon the next picture of it is wanted.
const NEXT: Duration = Duration::from_millis(12);

impl Puff {
    /// `r`: where the picture was, in pixels of the host. `px`: premultiplied BGRA of `r` divided by `step`.
    pub fn new(gfx: &Rc<Gfx>, host: &ContainerVisual, r: Rect, px: Vec<u8>, step: usize, k: f32, time: Duration) -> Result<Puff> {
        let (w, h) = ((r.w as usize / step).max(1), (r.h as usize / step).max(1));
        // What is large may have coarser dust, or nobody could draw it in time.
        let cell = match w * h {
            0..700_000 if step > 2 => 1,
            0..700_000 => (1.6 * k).round().max(1.0) as usize,
            _ => 3,
        };
        let dust = |k| Dust::new(w, h, px, cell, k, (1.0, 0.0), (r.x + r.y * 3.0) as u32);
        Puff::with(gfx, host, r, dust(k / step as f32), step, time)
    }
    /// It runs to `to`, in pixels of the host; `back`: it comes from there, over what is to be seen already.
    #[allow(clippy::too_many_arguments)]
    pub fn pour(gfx: &Rc<Gfx>, host: &ContainerVisual, r: Rect, px: Vec<u8>, step: usize, k: f32, time: Duration, to: (f32, f32), back: bool) -> Result<Puff> {
        let (w, h, s) = ((r.w as usize / step).max(1), (r.h as usize / step).max(1), step as f32);
        let cell = if w * h > 700_000 { 3 } else if step > 2 { 1 } else { 2 };
        let mut dust = Dust::pour(w, h, px, cell, k / s, ((to.0 - r.x) / s, (to.1 - r.y) / s), (r.x + r.y * 3.0) as u32);
        dust.loose = back;
        let mut p = Puff::with(gfx, host, r, dust, step, time)?;
        p.back = back;
        Ok(p)
    }
    fn with(gfx: &Rc<Gfx>, host: &ContainerVisual, r: Rect, dust: Dust, step: usize, time: Duration) -> Result<Puff> {
        // From the upper right corner to the lower left one.
        let layer = gfx.layer()?;
        let pad = ((dust.pad().0 * step) as f32, (dust.pad().1 * step) as f32);
        layer.visual.SetOffset(Vector3 { X: r.x.round() - pad.0, Y: r.y.round() - pad.1, Z: 0.0 })?;
        let mut p = Puff { host: host.clone(), layer, dust, step, began: Instant::now(), time, out: vec![], back: false };
        // There at once, so that nobody sees it missing.
        p.paint(0.0)?;
        p.host.Children()?.InsertAtTop(&p.layer.visual)?;
        Ok(p)
    }
    #[allow(clippy::too_many_arguments)]
    /// Dust from all around becomes the picture. `loose`: what it is a picture of is to be seen already.
    pub fn gather(gfx: &Rc<Gfx>, host: &ContainerVisual, r: Rect, px: Vec<u8>, step: usize, k: f32, time: Duration, loose: bool) -> Result<Puff> {
        let mut p = Puff::new(gfx, host, r, px, step, k, time)?;
        (p.back, p.dust.loose) = (true, loose);
        p.paint(1.0)?;
        Ok(p)
    }
    fn paint(&mut self, t: f32) -> Result<()> {
        self.dust.frame(t, &mut self.out);
        let ((w, h), s) = (self.dust.size(), self.step as f32);
        let out = &self.out;
        self.layer.paint(w as f32, h as f32, 1.0, |p| p.raw(w as u32, h as u32, out))?;
        if self.step > 1 {
            self.layer.stretch()?;
            self.layer.visual.SetSize(Vector2 { X: w as f32 * s, Y: h as f32 * s })?;
        }
        Ok(())
    }
    /// The next picture; `None` when there is nothing left of it.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let t = now.saturating_duration_since(self.began).as_secs_f32() / self.time.as_secs_f32().max(0.01);
        if self.back {
            // Quick at first, then every grain finds its place. At last only the real thing is left.
            let _ = self.layer.visual.SetOpacity(if self.dust.loose { 1.0 } else { ((1.0 - t) / 0.16).clamp(0.0, 1.0) });
            return (t < 1.0 && self.paint((1.0 - t).powf(1.35) * 0.92).is_ok()).then(|| now + NEXT);
        }
        (t < 1.0 && self.paint(t).is_ok()).then(|| now + NEXT)
    }
}
impl Drop for Puff {
    fn drop(&mut self) {
        let _ = self.host.Children().and_then(|c| c.Remove(&self.layer.visual));
    }
}

/// The glass a window leaves behind, a third as large as it was.
pub fn pane(w: usize, h: usize, col: smooth_core::color::Color) -> Vec<u8> {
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corners_are_cut_and_halves_fit() {
        let mut v = vec![255u8; 41 * 21 * 4];
        round(&mut v, 41, 21, 8.0);
        assert_eq!((v[3], v[(10 * 41 + 20) * 4 + 3], v[(20 * 41 + 40) * 4 + 3], v[20 * 4 + 3]), (0, 255, 0, 255));
        assert_eq!(half(&v, 41, 21).len(), 20 * 10 * 4);
        round(&mut [], 0, 0, 8.0);
    }
}
