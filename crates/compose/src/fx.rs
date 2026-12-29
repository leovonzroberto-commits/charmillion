//! What is there for a moment only: rings, light, and glass that flows from one place to
//! another. The compositor runs all of it. Sizes are physical pixels.
use crate::glass::{span, ui_color};
use crate::{Bitmap, Gfx};
use smooth_shapes::color::Color;
use smooth_shapes::Rect;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

type Key = (f32, f32);
type Curve = (f32, f32, f32, f32);
const SOFT: Curve = (0.16, 1.0, 0.3, 1.0);

/// Lead one number through these values; every step has the same curve.
fn run(o: &impl Interface, name: &HSTRING, keys: &[Key], on: Curve, time: Duration, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    let e = c.CreateCubicBezierEasingFunction(Vector2 { X: on.0, Y: on.1 }, Vector2 { X: on.2, Y: on.3 })?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    keys.iter().try_for_each(|(t, v)| a.InsertKeyFrameWithEasingFunction(*t, *v, &e))?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}

/// Something on the screen, with all that moves it. A property set stops for good as soon as nobody holds it any
/// more, and what follows it stays where it was made, in the corner: keep this until it is over.
pub struct Fx {
    pub visual: ContainerVisual,
    _keep: Vec<CompositionObject>,
}
impl Blob {
    fn done(self) -> Result<Fx> {
        Ok(Fx { _keep: vec![self.props.cast()?, self.geo.cast()?, self.shape.cast()?], visual: self.host })
    }
}

/// A rounded box whose middle, size and corners are numbers of a property set.
struct Blob {
    host: ContainerVisual,
    props: CompositionPropertySet,
    shape: CompositionSpriteShape,
    geo: CompositionRoundedRectangleGeometry,
}
fn blob(gfx: &Gfx, area: (f32, f32)) -> Result<Blob> {
    let c = &gfx.compositor;
    let props = c.CreatePropertySet()?;
    [h!("x"), h!("y"), h!("w"), h!("h"), h!("r")].iter().try_for_each(|n| props.InsertScalar(n, 0.0))?;
    let geo = c.CreateRoundedRectangleGeometry()?;
    for (n, e) in [
        (h!("Offset"), h!("Vector2(p.x - p.w / 2, p.y - p.h / 2)")),
        (h!("Size"), h!("Vector2(Max(p.w, 1), Max(p.h, 1))")),
        (h!("CornerRadius"), h!("Vector2(Min(p.r, Min(p.w, p.h) / 2), Min(p.r, Min(p.w, p.h) / 2))")),
    ] {
        let x = c.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("p"), &props)?;
        geo.StartAnimation(n, &x)?;
    }
    let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
    let v = c.CreateShapeVisual()?;
    v.SetSize(Vector2 { X: area.0, Y: area.1 })?;
    v.Shapes()?.Append(&shape)?;
    let host = c.CreateContainerVisual()?;
    host.SetOpacity(0.0)?;
    host.Children()?.InsertAtTop(&v)?;
    Ok(Blob { host, props, shape, geo })
}
fn slope(c: &Compositor, stops: &[(f32, Color)]) -> Result<CompositionLinearGradientBrush> {
    let b = c.CreateLinearGradientBrush()?;
    b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
    b.SetEndPoint(Vector2 { X: 1.0, Y: 1.0 })?;
    stops.iter().try_for_each(|(t, k)| b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(*t, ui_color(*k))?))?;
    Ok(b)
}

/// A ring that leaves `r` and is `far` away from it when it is gone.
#[allow(clippy::too_many_arguments)]
pub fn ring(gfx: &Gfx, area: (f32, f32), r: Rect, radius: f32, far: f32, line: f32, col: Color, time: Duration, after: Duration) -> Result<Fx> {
    let b = blob(gfx, area)?;
    b.shape.SetStrokeBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
    b.shape.SetStrokeThickness(line)?;
    b.props.InsertScalar(h!("x"), r.cx())?;
    b.props.InsertScalar(h!("y"), r.cy())?;
    run(&b.props, h!("w"), &[(0.0, r.w), (1.0, r.w + far * 2.0)], SOFT, time, after)?;
    run(&b.props, h!("h"), &[(0.0, r.h), (1.0, r.h + far * 2.0)], SOFT, time, after)?;
    run(&b.props, h!("r"), &[(0.0, radius), (1.0, radius + far)], SOFT, time, after)?;
    // It gets thinner like a wave on water.
    let _ = run(&b.shape, h!("StrokeThickness"), &[(0.0, line), (1.0, (line * 0.2).max(0.5))], SOFT, time, after);
    run(&b.host, h!("Opacity"), &[(0.0, 0.0), (0.06, 1.0), (0.45, 0.55), (1.0, 0.0)], (0.3, 0.3, 0.7, 0.7), time, after)?;
    b.done()
}

/// Glass that flows from one place to another: its sides set out first, the rest follows. `icon` is what it comes
/// out of or goes into, and is seen in the middle of it.
#[allow(clippy::too_many_arguments)]
pub fn flow(gfx: &Rc<Gfx>, area: (f32, f32), from: (Rect, f32), to: (Rect, f32), icon: Option<&Bitmap>, col: Color, line: f32, time: Duration) -> Result<Fx> {
    let c = &gfx.compositor;
    let b = blob(gfx, area)?;
    let w = Color::WHITE;
    b.shape.SetFillBrush(&slope(c, &[(0.0, w.alpha(0.34)), (0.35, col.alpha(0.42)), (1.0, col.alpha(0.58))])?)?;
    b.shape.SetStrokeBrush(&slope(c, &[(0.0, w.alpha(0.95)), (0.5, w.alpha(0.15)), (1.0, w.alpha(0.70))])?)?;
    b.shape.SetStrokeThickness(line)?;
    let ((a, ra), (z, rz)) = (from, to);
    let shrinks = z.w * z.h < a.w * a.h;
    let (fast, slow): (Curve, Curve) = ((0.2, 0.75, 0.3, 1.0), (0.6, 0.0, 0.35, 1.0));
    // Into something small it gets narrow and then falls; out of it, it rises and then spreads.
    let (wide, tall, there) = if shrinks { (fast, slow, slow) } else { (slow, fast, fast) };
    let all: [(&HSTRING, f32, f32, Curve); 5] =
        [(h!("x"), a.cx(), z.cx(), fast), (h!("y"), a.cy(), z.cy(), there), (h!("w"), a.w, z.w, wide), (h!("h"), a.h, z.h, tall), (h!("r"), ra, rz, slow)];
    all.into_iter().try_for_each(|(n, a, z, e)| run(&b.props, n, &[(0.0, a), (1.0, z)], e, time, Duration::ZERO))?;
    if let Some(i) = icon {
        let l = gfx.layer()?;
        // Sharp until it is large, and then it is on its way out.
        l.paint(128.0, 128.0, 1.0, |p| p.image(i, p.area(), 0.0, 1.0))?;
        l.stretch()?;
        for (n, e) in [(h!("Offset"), h!("Vector3(p.x - Min(p.w, p.h) * 0.31, p.y - Min(p.w, p.h) * 0.31, 0)")), (h!("Size"), h!("Vector2(Min(p.w, p.h) * 0.62, Min(p.w, p.h) * 0.62)"))] {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("p"), &b.props)?;
            l.visual.StartAnimation(n, &x)?;
        }
        let seen: &[Key] = if shrinks { &[(0.0, 0.0), (0.35, 0.0), (0.75, 1.0), (1.0, 1.0)] } else { &[(0.0, 1.0), (0.25, 0.9), (0.6, 0.0), (1.0, 0.0)] };
        run(&l.visual, h!("Opacity"), seen, (0.3, 0.3, 0.7, 0.7), time, Duration::ZERO)?;
        b.host.Children()?.InsertAtTop(&l.visual)?;
    }
    let light: &[Key] = if shrinks { &[(0.0, 0.0), (0.12, 0.8), (0.8, 1.0), (1.0, 0.0)] } else { &[(0.0, 0.0), (0.1, 1.0), (0.55, 0.7), (1.0, 0.0)] };
    run(&b.host, h!("Opacity"), light, (0.3, 0.3, 0.7, 0.7), time, Duration::ZERO)?;
    b.done()
}

fn round(c: &Compositor, stops: &[(f32, Color)]) -> Result<CompositionRadialGradientBrush> {
    let b = c.CreateRadialGradientBrush()?;
    stops.iter().try_for_each(|(t, k)| b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(*t, ui_color(*k))?))?;
    Ok(b)
}

/// All that is behind our window, out of focus and a little darker, except for one place.
pub fn veil(gfx: &Gfx, (w, h): (f32, f32), hole: Option<Rect>, dim: f32) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let host = c.CreateContainerVisual()?;
    let (blur, shade) = (c.CreateHostBackdropBrush()?, c.CreateColorBrushWithColor(ui_color(Color::BLACK.alpha(dim)))?);
    let q = hole.unwrap_or_default();
    let (l, t, r, b) = (q.x.clamp(0.0, w), q.y.clamp(0.0, h), q.right().clamp(0.0, w), q.bottom().clamp(0.0, h));
    let all = if hole.is_some() { vec![(0.0, 0.0, w, t), (0.0, t, l, b - t), (r, t, w - r, b - t), (0.0, b, w, h - b)] } else { vec![(0.0, 0.0, w, h)] };
    for (x, y, w, h) in all.into_iter().filter(|a| a.2 > 0.5 && a.3 > 0.5) {
        for brush in [blur.cast::<CompositionBrush>()?, shade.cast()?] {
            let v = c.CreateSpriteVisual()?;
            v.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetBrush(&brush)?;
            host.Children()?.InsertAtTop(&v)?;
        }
    }
    Ok(host)
}

/// Light that comes up around a point and goes out. `k` is how bright, 0 to 1.
pub fn glow(gfx: &Gfx, at: (f32, f32), reach: (f32, f32), col: Color, k: f32, time: Duration) -> Result<Fx> {
    let c = &gfx.compositor;
    let v = c.CreateSpriteVisual()?;
    v.SetSize(Vector2 { X: reach.0 * 2.0, Y: reach.1 * 2.0 })?;
    v.SetOffset(Vector3 { X: at.0 - reach.0, Y: at.1 - reach.1, Z: 0.0 })?;
    v.SetBrush(&round(c, &[(0.0, col), (0.35, col.alpha(col.a * 0.55)), (0.7, col.alpha(col.a * 0.15)), (1.0, col.alpha(0.0))])?)?;
    let host = c.CreateContainerVisual()?;
    host.Children()?.InsertAtTop(&v)?;
    run(&host, h!("Opacity"), &[(0.0, 0.0), (0.2, k), (0.45, k), (1.0, 0.0)], (0.3, 0.3, 0.7, 0.7), time, Duration::ZERO)?;
    Ok(Fx { visual: host, _keep: vec![v.cast()?] })
}
