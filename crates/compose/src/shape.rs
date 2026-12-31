//! Outlines for the compositor that are no rounded box, made by Direct2D.
use smooth_shapes::Rect;
use windows::core::*;
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::UI::Composition::CompositionPath;
use windows_numerics::Vector2;

#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Source(ID2D1Geometry);
impl IGeometrySource2D_Impl for Source_Impl {}
impl IGeometrySource2DInterop_Impl for Source_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
    fn TryGetGeometryUsingFactory(&self, _: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}

/// How far a line may be from the curve it stands for, in pixels.
const FLAT: f32 = 0.08;

/// Closed lines as one shape; where two lie in each other, the inner one is a hole.
pub(crate) fn polygon(f: &ID2D1Factory1, all: &[Vec<(f32, f32)>]) -> Result<ID2D1PathGeometry1> {
    unsafe {
        let g = f.CreatePathGeometry()?;
        let s = g.Open()?;
        for one in all.iter().filter(|o| o.len() > 2) {
            let v: Vec<Vector2> = one.iter().map(|p| Vector2 { X: p.0, Y: p.1 }).collect();
            s.BeginFigure(v[0], D2D1_FIGURE_BEGIN_FILLED);
            s.AddLines(&v[1..]);
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        }
        s.Close()?;
        Ok(g)
    }
}
/// Both as one, with one outline around them.
pub(crate) fn join(f: &ID2D1Factory1, a: &ID2D1Geometry, b: &ID2D1Geometry) -> Result<ID2D1PathGeometry1> {
    unsafe {
        let g = f.CreatePathGeometry()?;
        let s = g.Open()?;
        a.CombineWithGeometry(b, D2D1_COMBINE_MODE_UNION, None, FLAT, &s.cast::<ID2D1SimplifiedGeometrySink>()?)?;
        s.Close()?;
        Ok(g)
    }
}
/// A rounded box and what it gains.
pub(crate) fn grown(f: &ID2D1Factory1, b: Rect, q: f32, more: &[Vec<(f32, f32)>]) -> Result<CompositionPath> {
    let q = q.min(b.w / 2.0).min(b.h / 2.0).max(0.0);
    let b = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: b.x, top: b.y, right: b.right(), bottom: b.bottom() }, radiusX: q, radiusY: q };
    let b = unsafe { f.CreateRoundedRectangleGeometry(&b)? };
    let all = join(f, &b.cast()?, &polygon(f, more)?.cast()?)?;
    CompositionPath::Create(&IGeometrySource2D::from(Source(all.cast()?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_become_one() {
        unsafe {
            let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None).unwrap();
            let square = |x: f32, y: f32, s: f32| vec![(x, y), (x + s, y), (x + s, y + s), (x, y + s)];
            let a = polygon(&f, &[square(0.0, 0.0, 100.0)]).unwrap();
            // One that reaches out of it, with a hole.
            let b = polygon(&f, &[square(80.0, 20.0, 60.0), square(110.0, 40.0, 20.0)]).unwrap();
            let all: ID2D1Geometry = join(&f, &a.cast().unwrap(), &b.cast().unwrap()).unwrap().cast().unwrap();
            let has = |x: f32, y: f32| all.FillContainsPoint(Vector2 { X: x, Y: y }, None, 0.1).unwrap().as_bool();
            assert!(has(10.0, 10.0) && has(95.0, 50.0) && has(135.0, 50.0) && has(100.0, 50.0));
            assert!(!has(120.0, 50.0) && !has(135.0, 10.0));
            assert_eq!(all.ComputeArea(None, 0.1).map(|v| v.round()).unwrap(), 10_000.0 + 40.0 * 60.0 - 400.0);
        }
    }
}
