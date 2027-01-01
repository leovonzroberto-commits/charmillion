//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    pub shadow: CompositionNineGridBrush,
    pub shadow_reach: f32,
    /// It looks thick and wet, with this many pixels to a unit; `None` for a plain pane.
    pub liquid: Option<f32>,
}

impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, strength: f32) -> Result<GlassStyle> {
        let (reach, corner) = ((34.0 * scale).round(), (22.0 * scale).round());
        let inset = reach + corner;
        let n = (inset * 2.0) as u32 + 2;
        let px = shadow_pixels(n, reach, corner, strength);
        let layer = gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        layer.stretch()?;
        let nine = gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        nine.SetSource(layer.brush())?;
        Ok(GlassStyle { backdrop, shadow: nine, shadow_reach: reach, liquid: None })
    }
}

fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let a = ((soft + tight) * strength).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    shadow: SpriteVisual,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    /// Below the glass and not cut to its shape.
    pub below: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    lifted: Cell<f32>,
    bare: Cell<bool>,
    fade_until: Cell<Option<Instant>>,
    /// Its two outlines as a rounded box, which it has unless something draws it out of shape: that of its body and
    /// that of the line around it. The second of each is the other shape.
    outlines: [(CompositionRoundedRectangleGeometry, CompositionPathGeometry); 2],
    warped: Cell<bool>,
    /// How much of the pane is left, see `clear`.
    left: Cell<f32>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    /// What makes it look thick: the light in its edge and on its top, and where the pointer is.
    wet: RefCell<Option<Wet>>,
}
struct Wet {
    edge: ShapeVisual,
    top: SpriteVisual,
    spot: SpriteVisual,
    reach: f32,
    lit: Cell<bool>,
    /// The lines in the edge, how far inside each of them is, and its two shapes.
    lines: Vec<(CompositionSpriteShape, f32, CompositionRoundedRectangleGeometry, CompositionPathGeometry)>,
}

/// All it covers: the box, and as far as it is drawn out on each side.
const WIDE_AT: &str = "Vector3(g.px - g.w * g.ax - g.el, g.py - g.h * g.ay - g.et, 0)";
const WIDE: &str = "Vector2(g.w + g.el + g.er, g.h + g.et + g.eb)";
const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay"), h!("el"), h!("et"), h!("er"), h!("eb")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let (wide_at, wide) = (expr(&HSTRING::from(WIDE_AT))?, expr(&HSTRING::from(WIDE))?);
        let radius = expr(h!("Vector2(Min(g.r, g.h / 2), Min(g.r, g.h / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&backdrop, &tint] {
            v.StartAnimation(h!("Offset"), &wide_at)?;
            v.StartAnimation(h!("Size"), &wide)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Min(g.r, g.h / 2) - 0.5, Min(g.r, g.h / 2) - 0.5)"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        let below = c.CreateContainerVisual()?;
        kids.InsertAtBottom(&below)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tint,
            shadow,
            rim,
            content,
            above,
            below,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            lifted: Cell::new(0.0),
            bare: Cell::new(false),
            fade_until: Cell::new(None),
            outlines: [(geo, c.CreatePathGeometry()?), (line, c.CreatePathGeometry()?)],
            warped: Cell::new(false),
            left: Cell::new(1.0),
            frost: RefCell::new(None),
            wet: RefCell::new(None),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// Only what is in it, without the glass itself.
    pub fn bare(&self, on: bool, time: Duration) -> Result<()> {
        if self.bare.replace(on) == on {
            return Ok(());
        }
        self.left.set(1.0);
        let to = if on { 0.0 } else { 1.0 };
        for v in [&self.backdrop, &self.tint, &self.shadow] {
            fade(v, None, to, time, Duration::ZERO)?;
        }
        if let Some(w) = &*self.wet.borrow() {
            fade(&w.edge, None, to, time, Duration::ZERO)?;
            fade(&w.top, None, to, time, Duration::ZERO)?;
        }
        fade(&self.rim, None, to, time, Duration::ZERO)
    }
    /// Let more of what is behind through: this much of the pane is left. Its line stays longer than the rest.
    pub fn clear(&self, left: f32, time: Duration) -> Result<()> {
        if self.bare.get() || self.left.replace(left) == left {
            return Ok(());
        }
        for v in [&self.backdrop, &self.tint, &self.shadow] {
            fade(v, None, left, time, Duration::ZERO)?;
        }
        fade(&self.rim, None, 0.35 + 0.65 * left, time, Duration::ZERO)
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    /// Only other colours, and those not at once.
    pub fn recolor(&self, p: &Palette, time: Duration) -> Result<()> {
        let c = &self.gfx.compositor;
        let turn = |b: CompositionBrush, to: [Color; 2]| -> Result<()> {
            let stops = b.cast::<CompositionGradientBrush>()?.ColorStops()?;
            for (n, to) in to.into_iter().enumerate() {
                let a = c.CreateColorKeyFrameAnimation()?;
                a.InsertKeyFrame(1.0, ui_color(to))?;
                a.SetDuration(span(time.max(Duration::from_millis(1))))?;
                stops.GetAt(n as u32)?.StartAnimation(h!("Color"), &a)?;
            }
            Ok(())
        };
        turn(self.tint.Brush()?, [p.tint.0, p.tint.1])?;
        turn(self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.StrokeBrush()?, [p.rim, p.rim.alpha(p.rim.a * 0.3)])?;
        if let Ok(b) = self.backdrop.Brush()?.cast::<CompositionColorBrush>() {
            b.SetColor(ui_color(p.solid))?;
        }
        Ok(())
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        match &s.backdrop {
            Backdrop::Live => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    // Raw blur washes colours out; put some life back.
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 });
                    let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                    brush.SetSourceParameter(h!("behind"), &behind)?;
                    self.backdrop.SetBrush(&brush)?;
                } else {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(&HSTRING::from(WIDE_AT))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(&HSTRING::from(WIDE))?)?;
        }
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.tint.0))?)?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.tint.1))?)?;
        self.tint.SetBrush(&tint)?;

        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.rim))?)?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.rim.alpha(p.rim.a * 0.3)))?)?;
        self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&rim)?;

        self.soak(s.liquid, p)?;
        self.shadow.SetBrush(&s.shadow)?;
        let r = s.shadow_reach;
        self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - {r} + {}, 0)", (r * 0.18).round())))?)?;
        self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)
    }

    /// Make it look like something poured: light runs around inside its edge as in a lens, its top
    /// shines, and there is a light where the pointer is.
    fn soak(&self, k: Option<f32>, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        let body = self.tint.Parent()?.Children()?;
        if let Some(w) = self.wet.take() {
            self.root.Children()?.Remove(&w.edge)?;
            body.Remove(&w.top)?;
            body.Remove(&w.spot)?;
        }
        let Some(k) = k else { return Ok(()) };
        let white = Color::WHITE;
        let slope = |to: (f32, f32), stops: &[(f32, Color)]| -> Result<CompositionLinearGradientBrush> {
            let b = c.CreateLinearGradientBrush()?;
            b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            b.SetEndPoint(Vector2 { X: to.0, Y: to.1 })?;
            stops.iter().try_for_each(|(t, col)| b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(*t, ui_color(*col))?))?;
            Ok(b)
        };
        let edge = c.CreateShapeVisual()?;
        edge.SetSize(self.rim.Size()?)?;
        // The far side of a thick edge is darker, which is what makes it look thick.
        let shade = if p.dark { Color::BLACK.alpha(0.16) } else { Color::BLACK.alpha(0.07) };
        let lines = [
            (7.0 * k, 4.5 * k, slope((1.0, 1.0), &[(0.0, white.alpha(0.20)), (0.30, white.alpha(0.03)), (0.62, shade), (1.0, white.alpha(0.13))])?),
            (3.0 * k, 2.4 * k, slope((1.0, 1.0), &[(0.0, white.alpha(0.38)), (0.24, white.alpha(0.05)), (0.72, white.alpha(0.02)), (1.0, white.alpha(0.26))])?),
            (1.3 * k, 0.8 * k, slope((1.0, 1.0), &[(0.0, white.alpha(0.90)), (0.22, white.alpha(0.18)), (0.70, white.alpha(0.08)), (1.0, white.alpha(0.62))])?),
        ];
        let mut kept = vec![];
        for (thick, i, brush) in lines {
            let g = c.CreateRoundedRectangleGeometry()?;
            for (n, e) in [
                (h!("Offset"), format!("Vector2(g.px - g.w * g.ax + {i}, g.py - g.h * g.ay + {i})")),
                (h!("Size"), format!("Vector2(Max(g.w - {0}, 0), Max(g.h - {0}, 0))", i * 2.0)),
                (h!("CornerRadius"), format!("Vector2(Max(Min(g.r, g.h / 2) - {i}, 0), Max(Min(g.r, g.h / 2) - {i}, 0))")),
            ] {
                g.StartAnimation(n, &self.expr(&HSTRING::from(e))?)?;
            }
            let shape = c.CreateSpriteShapeWithGeometry(&g)?;
            shape.SetStrokeThickness(thick)?;
            shape.SetStrokeBrush(&brush)?;
            edge.Shapes()?.Append(&shape)?;
            kept.push((shape, i, g, c.CreatePathGeometry()?));
        }
        let top = c.CreateSpriteVisual()?;
        top.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        top.StartAnimation(h!("Size"), &self.expr(&HSTRING::from(format!("Vector2(g.w, Min(g.h * 0.55, {}))", 90.0 * k)))?)?;
        let shine = if p.dark { 0.13 } else { 0.30 };
        top.SetBrush(&slope((0.0, 1.0), &[(0.0, white.alpha(shine)), (0.45, white.alpha(shine * 0.35)), (1.0, white.alpha(0.0))])?)?;
        let reach = 150.0 * k;
        let spot = c.CreateSpriteVisual()?;
        spot.SetSize(Vector2 { X: reach * 2.0, Y: reach * 2.0 })?;
        let b = c.CreateRadialGradientBrush()?;
        let glow = if p.dark { 0.20 } else { 0.42 };
        for (t, a) in [(0.0, glow), (0.3, glow * 0.6), (0.65, glow * 0.16), (1.0, 0.0)] {
            b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(t, ui_color(white.alpha(a)))?)?;
        }
        spot.SetBrush(&b)?;
        spot.SetOpacity(0.0)?;
        // Above the colour of the glass, below what is written on it.
        body.InsertAbove(&top, &self.tint)?;
        body.InsertAbove(&spot, &top)?;
        self.root.Children()?.InsertAbove(&edge, &self.rim)?;
        if self.bare.get() {
            edge.SetOpacity(0.0)?;
            top.SetOpacity(0.0)?;
        }
        self.wet.replace(Some(Wet { edge, top, spot, reach, lit: Cell::new(false), lines: kept }));
        Ok(())
    }
    /// The pointer is here, or no longer on it.
    pub fn shine(&self, at: Option<(f32, f32)>, time: Duration) -> Result<()> {
        let wet = self.wet.borrow();
        let Some(w) = wet.as_ref() else { return Ok(()) };
        if let Some((x, y)) = at {
            w.spot.SetOffset(Vector3 { X: x - w.reach, Y: y - w.reach, Z: 0.0 })?;
        }
        let on = at.is_some() && !self.bare.get();
        if w.lit.replace(on) != on {
            fade(&w.spot, None, if on { 1.0 } else { 0.0 }, if on { time } else { time * 2 }, Duration::ZERO)?;
        }
        Ok(())
    }
    /// Give way like jelly: what it loses in height it gains in width. The two sides swing back
    /// at different speeds, so it wobbles.
    pub fn jelly(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        let more = |s: Spring| Spring::new(s.omega * 1.3, s.zeta * 0.8);
        let (x, y) = if down { (1.0 + (0.05f32).min(0.22 * r.h / r.w.max(1.0)), 0.90) } else { (1.0, 1.0) };
        go(&self.root, h!("Scale.X"), None, x, on, Duration::ZERO)?;
        go(&self.root, h!("Scale.Y"), None, y, if down { on } else { on.map(more) }, Duration::ZERO)
    }
    /// One wobble by itself.
    pub fn wobble(&self, k: f32, on: Option<Spring>) -> Result<()> {
        if self.pressed.get() || on.is_none() {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        go(&self.root, h!("Scale.X"), Some(1.0 + 0.07 * k), 1.0, on, Duration::ZERO)?;
        go(&self.root, h!("Scale.Y"), Some(1.0 - 0.12 * k), 1.0, on.map(|s| Spring::new(s.omega * 1.3, s.zeta * 0.8)), Duration::ZERO)
    }

    /// Take another shape: the box and what `more` says it has gained, that far inside of its edge. All of it goes along,
    /// the glass, the light in its edge and what is cut off at it. `area` is the part of the screen it reaches to.
    pub fn warp(&self, area: Rect, more: &dyn Fn(f32) -> Vec<Vec<(f32, f32)>>) -> Result<()> {
        let s = self.shape(Instant::now());
        let r = s.rect;
        let path = |inside: f32| crate::shape::grown(&self.gfx.paths, r.inset(inside, inside), s.radius - inside, &more(inside));
        let [(_, body), (_, line)] = &self.outlines;
        // First everything that can go wrong: half of it would look broken.
        let (outer, thin) = (path(0.0)?, path(0.5)?);
        let wet = self.wet.borrow();
        let lit = wet.iter().flat_map(|w| &w.lines).map(|l| Ok((l, path(l.1)?))).collect::<Result<Vec<_>>>()?;
        body.SetPath(&outer)?;
        line.SetPath(&thin)?;
        for (l, p) in lit {
            l.3.SetPath(&p)?;
            l.0.SetGeometry(&l.3)?;
        }
        let e = [(r.x - area.x).max(0.0), (r.y - area.y).max(0.0), (area.right() - r.right()).max(0.0), (area.bottom() - r.bottom()).max(0.0)];
        for (n, v) in [h!("el"), h!("et"), h!("er"), h!("eb")].into_iter().zip(e) {
            self.props.InsertScalar(n, v)?;
        }
        // Its colours stay where they were.
        self.slope(e[1], e[3], r.h)?;
        if let Some(w) = wet.as_ref().filter(|_| !self.bare.get()) {
            // The light on its top would end in the middle of what it has become.
            put(&w.top, h!("Opacity"), 1.0 - (e.iter().fold(0.0f32, |a, b| a.max(*b)) / 24.0).min(1.0))?;
        }
        if !self.warped.replace(true) {
            self.clip()?.SetGeometry(body)?;
            self.thin()?.SetGeometry(line)?;
        }
        Ok(())
    }
    /// A plain box again.
    pub fn unwarp(&self) -> Result<()> {
        if !self.warped.replace(false) {
            return Ok(());
        }
        self.clip()?.SetGeometry(&self.outlines[0].0)?;
        self.thin()?.SetGeometry(&self.outlines[1].0)?;
        for n in [h!("el"), h!("et"), h!("er"), h!("eb")] {
            self.props.InsertScalar(n, 0.0)?;
        }
        self.slope(0.0, 0.0, 1.0)?;
        if let Some(w) = &*self.wet.borrow() {
            w.lines.iter().try_for_each(|l| l.0.SetGeometry(&l.2))?;
            put(&w.top, h!("Opacity"), if self.bare.get() { 0.0 } else { 1.0 })?;
        }
        Ok(())
    }
    pub fn is_bare(&self) -> bool {
        self.bare.get()
    }
    fn clip(&self) -> Result<CompositionGeometricClip> {
        self.content.Parent()?.Clip()?.cast()
    }
    fn thin(&self) -> Result<CompositionSpriteShape> {
        self.rim.Shapes()?.GetAt(0)?.cast()
    }
    /// The tint runs from the top to the bottom of the box, whatever is above and below.
    fn slope(&self, above: f32, below: f32, h: f32) -> Result<()> {
        let all = (above + h + below).max(1.0);
        let b: CompositionLinearGradientBrush = self.tint.Brush()?.cast()?;
        b.SetStartPoint(Vector2 { X: 0.0, Y: above / all })?;
        b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 - below / all })
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    /// How long until nothing of it is more than a pixel from where it belongs.
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by `dy` pixels; 0 to lie down again.
    pub fn lift(&self, dy: f32, on: Option<Spring>) -> Result<()> {
        if self.lifted.replace(dy) == dy {
            return Ok(());
        }
        go(&self.root, h!("Offset.Y"), None, dy, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.93), 1.0, time)
    }
    /// The same with a swing: from `small` of its size, and from `dy` pixels away, after a while.
    pub fn arrive(&self, from: (f32, f32), small: f32, dy: f32, on: Option<Spring>, time: Duration, after: Duration) -> Result<()> {
        self.show()?;
        if on.is_none() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, after)?;
        if dy != 0.0 {
            go(&self.root, h!("Offset.Y"), Some(dy), 0.0, on, after)?;
        }
        scale(&self.root, Some(small), 1.0, on, after)
    }
    /// Swell a little and stay that way; 1 is as it was.
    pub fn swell(&self, to: f32, on: Option<Spring>) -> Result<()> {
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, to, on, Duration::ZERO)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        zoom(&self.root, None, 0.96, time)
    }
    /// Go back into where it came from, and be gone when it is there.
    pub fn sink(&self, to: Shape, on: Option<Spring>, time: Duration) -> Result<()> {
        if on.is_none() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        self.move_to(to, on)?;
        fade(&self.root, None, 0.0, time.mul_f32(0.45), time.mul_f32(0.5))
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}
