//! What is there for a moment only: rings, drops, light, and glass that flows from one place to
//! another. The compositor runs all of it. Sizes are physical pixels.
use crate::glass::{ease, span, ui_color};
use crate::Gfx;
use smooth_shapes::color::Color;
use smooth_shapes::Rect;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

type Key = (f32, f32);
type Curve = (f32, f32, f32, f32);
const SOFT: Curve = (0.16, 1.0, 0.3, 1.0);
const FALL: Curve = (0.45, 0.0, 0.8, 0.4);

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

/// A rounded box whose middle, size and corners are numbers of a property set.
struct Blob {
    host: ContainerVisual,
    props: CompositionPropertySet,
    shape: CompositionSpriteShape,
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
    Ok(Blob { host, props, shape })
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
pub fn ring(gfx: &Gfx, area: (f32, f32), r: Rect, radius: f32, far: f32, line: f32, col: Color, time: Duration, after: Duration) -> Result<ContainerVisual> {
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
    Ok(b.host)
}

/// Glass that flows from one place to another: its sides set out first, the rest follows.
pub fn flow(gfx: &Gfx, area: (f32, f32), from: (Rect, f32), to: (Rect, f32), col: Color, line: f32, time: Duration) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let b = blob(gfx, area)?;
    let w = Color::WHITE;
    b.shape.SetFillBrush(&slope(c, &[(0.0, w.alpha(0.34)), (0.35, col.alpha(0.20)), (1.0, col.alpha(0.34))])?)?;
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
    let light: &[Key] = if shrinks { &[(0.0, 0.0), (0.12, 0.8), (0.8, 1.0), (1.0, 0.0)] } else { &[(0.0, 0.0), (0.1, 1.0), (0.55, 0.7), (1.0, 0.0)] };
    run(&b.host, h!("Opacity"), light, (0.3, 0.3, 0.7, 0.7), time, Duration::ZERO)?;
    Ok(b.host)
}

fn round(c: &Compositor, stops: &[(f32, Color)]) -> Result<CompositionRadialGradientBrush> {
    let b = c.CreateRadialGradientBrush()?;
    stops.iter().try_for_each(|(t, k)| b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(*t, ui_color(*k))?))?;
    Ok(b)
}

/// Where drop `i` of `n` goes: to all sides, some further than others. Up is more likely than down.
pub fn throw(i: usize, n: usize, far: f32) -> (f32, f32) {
    let turn = (i as f32 + 0.5) / n.max(1) as f32 * std::f32::consts::TAU;
    let k = far * (0.55 + 0.45 * ((i * 7 + 3) % 5) as f32 / 4.0);
    (turn.cos() * k, turn.sin() * k * 0.85 - far * 0.22)
}
/// Something bursts into drops, which fly off, fall and dry up.
pub fn drops(gfx: &Gfx, at: (f32, f32), far: f32, size: f32, n: usize, col: Color, time: Duration) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let host = c.CreateContainerVisual()?;
    host.SetOffset(Vector3 { X: at.0, Y: at.1, Z: 0.0 })?;
    let w = Color::WHITE;
    // Lit from the upper left, with a rim.
    let brush = round(c, &[(0.0, w.alpha(0.95)), (0.30, col.alpha(0.70)), (0.78, col.alpha(0.55)), (0.90, w.alpha(0.75)), (0.97, w.alpha(0.0)), (1.0, w.alpha(0.0))])?;
    brush.SetGradientOriginOffset(Vector2 { X: -0.18, Y: -0.2 })?;
    for i in 0..n {
        let s = size * (0.45 + 0.55 * ((i * 5 + 2) % 7) as f32 / 6.0);
        let v = c.CreateSpriteVisual()?;
        v.SetSize(Vector2 { X: s, Y: s })?;
        v.SetCenterPoint(Vector3 { X: s / 2.0, Y: s / 2.0, Z: 0.0 })?;
        v.SetBrush(&brush)?;
        host.Children()?.InsertAtTop(&v)?;
        let (x, y) = throw(i, n, far);
        run(&v, h!("Offset.X"), &[(0.0, -s / 2.0), (1.0, x - s / 2.0)], SOFT, time, Duration::ZERO)?;
        // Up to its height softly, then down faster and faster.
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, -s / 2.0)?;
        a.InsertKeyFrameWithEasingFunction(0.45, y - s / 2.0, &ease(c)?)?;
        a.InsertKeyFrameWithEasingFunction(1.0, y + far * 0.55 - s / 2.0, &c.CreateCubicBezierEasingFunction(Vector2 { X: FALL.0, Y: FALL.1 }, Vector2 { X: FALL.2, Y: FALL.3 })?)?;
        a.SetDuration(span(time))?;
        v.StartAnimation(h!("Offset.Y"), &a)?;
        for n in [h!("Scale.X"), h!("Scale.Y")] {
            run(&v, n, &[(0.0, 0.3), (0.2, 1.0), (0.6, 0.9), (1.0, 0.0)], (0.3, 0.3, 0.7, 0.7), time, Duration::ZERO)?;
        }
    }
    Ok(host)
}

/// Light that comes up around a point and goes out. `k` is how bright, 0 to 1.
pub fn glow(gfx: &Gfx, at: (f32, f32), reach: (f32, f32), col: Color, k: f32, time: Duration) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let v = c.CreateSpriteVisual()?;
    v.SetSize(Vector2 { X: reach.0 * 2.0, Y: reach.1 * 2.0 })?;
    v.SetOffset(Vector3 { X: at.0 - reach.0, Y: at.1 - reach.1, Z: 0.0 })?;
    v.SetBrush(&round(c, &[(0.0, col), (0.35, col.alpha(col.a * 0.55)), (0.7, col.alpha(col.a * 0.15)), (1.0, col.alpha(0.0))])?)?;
    let host = c.CreateContainerVisual()?;
    host.Children()?.InsertAtTop(&v)?;
    run(&host, h!("Opacity"), &[(0.0, 0.0), (0.2, k), (0.45, k), (1.0, 0.0)], (0.3, 0.3, 0.7, 0.7), time, Duration::ZERO)?;
    Ok(host)
}

#[cfg(test)]
mod tests {
    #[test]
    fn drops_go_to_all_sides() {
        let v: Vec<_> = (0..12).map(|i| super::throw(i, 12, 50.0)).collect();
        assert!(v.iter().any(|p| p.0 > 20.0) && v.iter().any(|p| p.0 < -20.0) && v.iter().any(|p| p.1 < -20.0));
        assert!(v.iter().all(|p| p.0.hypot(p.1) < 65.0));
    }
}
