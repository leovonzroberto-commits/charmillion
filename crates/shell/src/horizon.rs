//! The line everything rests on. The bright part is how much of the day has gone by. A soft shade
//! behind it keeps what is on it readable on any wallpaper.
use crate::layout::{LINE, SIDE};
use smooth_compose::glass::{fade, ui_color};
use smooth_compose::Gfx;
use smooth_core::color::{Color, Palette};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

const SHADE: f32 = 118.0;

pub struct Horizon {
    pub visual: ContainerVisual,
    shade: SpriteVisual,
    rest: SpriteVisual,
    done: SpriteVisual,
    gfx: Rc<Gfx>,
    size: (f32, f32),
    scale: f32,
    now: Cell<Option<(f32, bool)>>,
    shown: Cell<bool>,
}

impl Horizon {
    /// `size` in pixels.
    pub fn new(gfx: &Rc<Gfx>, size: (f32, f32), scale: f32) -> Result<Horizon> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let (shade, rest, done) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&shade, &rest, &done] {
            visual.Children()?.InsertAtTop(v)?;
        }
        visual.SetOpacity(0.0)?;
        Ok(Horizon { visual, shade, rest, done, gfx: gfx.clone(), size, scale, now: Cell::new(None), shown: Cell::new(false) })
    }
    pub fn style(&self, p: &Palette, bottom: bool) -> Result<()> {
        let c = &self.gfx.compositor;
        let base = if p.dark { Color::BLACK } else { Color::WHITE };
        let b = c.CreateLinearGradientBrush()?;
        let (from, to) = if bottom { (0.0, 1.0) } else { (1.0, 0.0) };
        b.SetStartPoint(Vector2 { X: 0.0, Y: from })?;
        b.SetEndPoint(Vector2 { X: 0.0, Y: to })?;
        for (at, a) in [(0.0, 0.0), (0.45, 0.46), (1.0, 0.78)] {
            b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(base.alpha(a)))?)?;
        }
        self.shade.SetBrush(&b)?;
        self.rest.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.text.alpha(0.28)))?)?;
        self.done.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.text.alpha(0.85)))?)?;
        self.now.set(None);
        Ok(())
    }
    /// `day`: 0 at midnight, 1 at the next.
    pub fn at(&self, day: f32, bottom: bool) -> Result<()> {
        if self.now.replace(Some((day, bottom))) == Some((day, bottom)) {
            return Ok(());
        }
        let ((w, h), k) = (self.size, self.scale);
        let shade = (SHADE * k).round();
        self.shade.SetSize(Vector2 { X: w, Y: shade })?;
        self.shade.SetOffset(Vector3 { X: 0.0, Y: if bottom { h - shade } else { 0.0 }, Z: 0.0 })?;
        let thick = (2.0 * k).round().max(1.0);
        let side = (SIDE * k).round();
        let y = (if bottom { h - LINE * k } else { LINE * k } - thick / 2.0).round();
        let long = w - 2.0 * side;
        for (v, share) in [(&self.rest, 1.0), (&self.done, day.clamp(0.0, 1.0))] {
            v.SetOffset(Vector3 { X: side, Y: y, Z: 0.0 })?;
            v.SetSize(Vector2 { X: (long * share).round(), Y: thick })?;
        }
        Ok(())
    }
    pub fn show(&self, on: bool, time: Duration) -> Result<()> {
        if self.shown.replace(on) == on {
            return Ok(());
        }
        fade(&self.visual, None, if on { 1.0 } else { 0.0 }, time, Duration::ZERO)
    }
}
