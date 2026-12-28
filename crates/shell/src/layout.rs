//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island, Model};
use smooth_core::layout::{fit_apps, flank, make_room, row, spread, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::H + FOOT + 4.0;

/// How far the line and the ends of the row stay from the sides.
pub const SIDE: f32 = 28.0;
/// Between the row and the edge: the line is in here.
pub const FOOT: f32 = 14.0;
/// The middle of the line, from the edge.
pub const LINE: f32 = 9.0;

/// The island floats at the other end of the screen, everything else rests on the line.
pub fn edge(st: &State, i: Island) -> Edge {
    match (st.cfg.bar.edge, i) {
        (e, _) if st.cfg.bar.model != Model::Horizonte => e,
        (Edge::Bottom, Island::Pill) => Edge::Top,
        (Edge::Top, Island::Pill) => Edge::Bottom,
        (e, _) => e,
    }
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    if st.cfg.bar.model != Model::Horizonte {
        return glass(st, sh, ctx, grown);
    }
    let order = &st.cfg.bar.order;
    let mut items: Vec<_> =
        order.iter().filter(|i| **i != Island::Pill).map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    let n = st.tasks_on(ctx.monitor).len();
    let least = 10.0 + bar::SLOT;
    loop {
        let mid = items.iter().position(|i| i.kind == Island::Apps).unwrap_or(0);
        let sum = |v: &[Item<Island>]| v.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum::<f32>();
        let (left, right) = (sum(&items[..mid]), sum(&items[mid..]));
        // The apps stay in the middle of the screen, so the longer side counts twice.
        let room = ctx.w - 2.0 * (SIDE + left.max(right));
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from them go first.
        let Some(out) = items.iter().enumerate().filter(|(_, i)| !i.kind.fixed()).max_by_key(|(k, _)| k.abs_diff(mid)).map(|(_, i)| i.kind) else {
            // Nothing left to give up: side by side, then.
            ctx.apps = fit_apps(n, bar::SLOT, least, ctx.w - MARGIN * 2.0 - left - right);
            break;
        };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = spread(&items, Island::Apps, ctx.w, GAP, SIDE).unwrap_or_else(|| row(&items, ctx.w, GAP));
    if let Some((i, s)) = grown.filter(|g| g.0 != Island::Pill) {
        let place = |k: Island| placed.iter().position(|p| p.kind == k);
        let hold = match place(i).cmp(&place(Island::Apps)) {
            Ordering::Less => 0.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 1.0,
        };
        placed = make_room(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let mut out: Vec<_> = placed
        .into_iter()
        .map(|p| {
            // Panels grow away from the edge.
            let h = grown.filter(|g| g.0 == p.kind).map_or(bar::H, |g| g.1 .1);
            (p.kind, rect(p.x, if bottom { ctx.h - FOOT - h } else { FOOT }, p.w, h))
        })
        .collect();
    let (w, h) = grown.filter(|g| g.0 == Island::Pill).map_or_else(|| bar::size(st, sh, *ctx, Island::Pill), |g| g.1);
    let off = if h < bar::H { 5.0 } else { MARGIN };
    out.push((Island::Pill, rect(((ctx.w - w) / 2.0).round(), if bottom { off } else { ctx.h - off - h }, w, h)));
    out
}

/// The middle of the glass islands, from the edge.
const AXIS: f32 = 34.0;
/// What the pill may take before the apps have to give way.
const PILL: f32 = 380.0;

/// Islands of glass: the apps at the left end, the pill in the middle, everything else at the right end.
fn glass(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let item = |c: Ctx, i: Island| Item { kind: i, w: bar::size(st, sh, c, i).0 };
    let model = st.cfg.bar.model;
    // Everything side by side in the middle, instead of at the ends.
    let close = matches!(model, Model::Doca | Model::Aba);
    let half = if close { ctx.w * 0.32 } else { (ctx.w - PILL) / 2.0 - GAP - SIDE };
    let mut right: Vec<_> = st.cfg.bar.order.iter().filter(|i| !matches!(i, Island::Pill | Island::Apps | Island::Status)).map(|i| item(*ctx, *i)).collect();
    right.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    right.push(item(*ctx, Island::Status));
    // Those furthest from the end go first when it gets tight.
    let long = |v: &[Item<Island>]| v.iter().map(|i| i.w + GAP).sum::<f32>() - GAP;
    while right.len() > 1 && long(&right) > half {
        right.remove(0);
    }
    let n = st.tasks_on(ctx.monitor).len();
    let room = match model {
        Model::Doca | Model::Aba => ctx.w - 2.0 * SIDE - 24.0 - PILL - GAP - long(&right),
        // In the middle of the screen the longer side counts twice.
        Model::Central => ctx.w - 2.0 * (SIDE + GAP + PILL.max(long(&right))),
        _ => half,
    };
    ctx.apps = fit_apps(n, bar::SLOT, 10.0 + bar::SLOT + bar::LABEL, room);
    let (apps, pill) = (item(*ctx, Island::Apps), item(*ctx, Island::Pill));
    let row = match model {
        Model::Doca | Model::Aba => {
            let all: Vec<_> = [apps, pill].into_iter().chain(right).collect();
            let mut x = ((ctx.w - all.iter().map(|i| i.w + TOGETHER).sum::<f32>() + TOGETHER) / 2.0).round();
            let place = |i: Item<Island>| {
                let p = Placed { kind: i.kind, x, w: i.w };
                x += i.w + TOGETHER;
                p
            };
            all.into_iter().map(place).collect()
        }
        Model::Central => flank(pill, apps, &right, ctx.w, GAP, SIDE),
        _ => flank(apps, pill, &right, ctx.w, GAP, SIDE),
    };
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    row.into_iter()
        .map(|p| {
            let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
            let (x, w, h) = match grown {
                // A panel opens over its neighbours, which stay where they are.
                Some((Island::Pill, s)) if p.kind == Island::Pill => {
                    // Out of itself, wherever it rests; in the middle of the screen if that is where it belongs.
                    let x = if close || model == Model::Central { p.x + (p.w - s.0) / 2.0 } else { (ctx.w - s.0) / 2.0 };
                    (x.round().clamp(MARGIN, (ctx.w - MARGIN - s.0).max(MARGIN)), s.0, s.1)
                }
                Some((i, s)) if p.kind == i => ((p.x + p.w - s.0).max(MARGIN), s.0, s.1),
                _ => (p.x, p.w, if p.kind == Island::Pill { bar::pill_height(st) } else { bar::H }),
            };
            (p.kind, rect(x, if bottom { ctx.h - AXIS + rest / 2.0 - h } else { AXIS - rest / 2.0 }, w, h))
        })
        .collect()
}

/// Between the islands of a bar that is one piece.
const TOGETHER: f32 = 4.0;
/// The one piece of glass under all islands: its place and its corners. `rest`: the islands, none of them grown.
pub fn band(st: &State, ctx: Ctx, rest: &[(Island, Rect)]) -> Option<(Rect, f32)> {
    let model = st.cfg.bar.model;
    if !model.one_piece() || rest.is_empty() {
        return None;
    }
    let (l, r) = rest.iter().fold((f32::MAX, f32::MIN), |m, i| (m.0.min(i.1.x), m.1.max(i.1.right())));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    // It goes on past the edge of the screen, so that no corner shows there.
    let edge = |x: f32, w: f32| rect(x, if bottom { ctx.h - EDGE_H } else { -BEYOND }, w, EDGE_H + BEYOND);
    Some(match model {
        Model::Doca => (rect(l - 8.0, if bottom { ctx.h - AXIS - 26.0 } else { AXIS - 26.0 }, r - l + 16.0, 52.0), 20.0),
        Model::Aba => (edge(l - 20.0, r - l + 40.0), 28.0),
        _ => (edge(-BEYOND, ctx.w + 2.0 * BEYOND), 0.0),
    })
}
const EDGE_H: f32 = 62.0;
const BEYOND: f32 = 40.0;

/// Which half of the screen the owner of something is in decides where that opens.
fn low(ctx: Ctx, r: Rect) -> bool {
    r.cy() > ctx.h / 2.0
}

/// Keep the row or the island clear, even when a notification makes it taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = (FOOT + bar::H).max(MARGIN + bar::pill_height(st)) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    rect(x, if low(ctx, from) { ctx.h - inset - h } else { inset }, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the nearer edge.
pub fn above(_: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    // What is large lines up with the ends of the row, small tips may come closer to the side.
    let side = if s.0 > 300.0 { SIDE } else { MARGIN };
    let x = (from.cx() - s.0 / 2.0).clamp(side, (ctx.w - s.0 - side).max(side));
    let row = FOOT + bar::H;
    let y = if low(ctx, from) { from.y.min(ctx.h - row + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + 8.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    if y > ctx.h - STRIP || y < STRIP {
        return above(st, ctx, rect(x, if y < STRIP { STRIP } else { ctx.h - STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                for (_, from) in &islands(&st, &sh, &mut ctx, None) {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        assert!(if low(ctx, *from) { r.bottom() + 10.0 <= from.y } else { r.y >= from.bottom() + 10.0 });
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - FOOT - bar::H - 10.0);
        }
    }
    #[test]
    fn the_island_is_on_top_and_the_apps_in_the_middle() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (2560.0, 1440.0)] {
            let (mut ctx, mut st) = screen(w, h);
            st.cfg.bar.model = Model::Horizonte;
            for e in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = e;
                let v = islands(&st, &sh, &mut ctx, None);
                let of = |i| v.iter().find(|x| x.0 == i).unwrap().1;
                for i in [Island::Pill, Island::Apps] {
                    assert!((of(i).cx() - w / 2.0).abs() <= 1.0, "{i:?}");
                }
                assert_eq!(of(Island::Status).right(), w - SIDE);
                assert_eq!(of(Island::Pill).cy() < h / 2.0, e == Edge::Bottom);
                assert_eq!(of(Island::Apps).cy() < h / 2.0, e == Edge::Top);
            }
        }
    }
    #[test]
    fn every_model_fits_on_the_screen() {
        let sh = shared();
        for model in Model::ALL.iter().copied() {
            for w in [1920.0, 1366.0, 1280.0] {
                let (mut ctx, mut st) = screen(w, 800.0);
                st.cfg.bar.model = model;
                let v = islands(&st, &sh, &mut ctx, None);
                let mut row: Vec<_> = v.iter().filter(|i| model != Model::Horizonte || i.0 != Island::Pill).map(|i| i.1).collect();
                row.sort_by(|a, b| a.x.total_cmp(&b.x));
                assert!(row.windows(2).all(|p| p[0].right() <= p[1].x), "{model:?} {row:?}");
                assert!(row[0].x >= MARGIN && row[row.len() - 1].right() <= w - MARGIN, "{model:?} {row:?}");
                assert_eq!(band(&st, ctx, &v).is_some(), model.one_piece());
                if let Some((b, _)) = band(&st, ctx, &v) {
                    assert!(row.iter().all(|r| r.x >= b.x && r.right() <= b.right() && r.y >= b.y && r.bottom() <= b.bottom()), "{model:?}");
                }
            }
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let mut row: Vec<_> = v.iter().filter(|i| i.0 != Island::Pill).map(|i| i.1).collect();
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            assert!(row.windows(2).all(|p| p[0].right() <= p[1].x), "{row:?} on {w}");
            assert!(row[0].x >= MARGIN && row[row.len() - 1].right() <= w - MARGIN, "{row:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
