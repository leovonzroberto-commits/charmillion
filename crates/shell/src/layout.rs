//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_compose::Pen;
use smooth_core::config::{Align, Corners, Edge, Island, Model};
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
    if st.cfg.bar.model == Model::Pomar && i != Island::Apps {
        return if st.cfg.bar.edge == Edge::Bottom { Edge::Top } else { Edge::Bottom };
    }
    match (st.cfg.bar.edge, i) {
        (e, _) if !st.cfg.bar.model.split() => e,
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

/// How far the middle of an island rests from its edge.
fn axis(m: Model, i: Island) -> f32 {
    match (m, i) {
        (Model::Moldura, _) => 29.0,
        (Model::Classica, _) => THIN / 2.0,
        (Model::Degrau, Island::Pill) => 48.0,
        (Model::Degrau, _) => 31.0,
        (Model::Topo, Island::Pill) => 27.0,
        (Model::Console, _) => 64.0,
        (Model::Sobrado, Island::Apps) => 36.0,
        (Model::Sobrado, _) => 91.0,
        (Model::Berco, Island::Pill) => 57.0,
        (Model::Onda | Model::Cockpit, Island::Pill) => 36.0,
        (Model::Arco, Island::Pill) => 47.0,
        (Model::Escada, Island::Pill) => 45.0,
        (Model::Fita, Island::Pill) => 41.0,
        (Model::Fita, _) => 31.0,
        (Model::Ponte, Island::Pill) => 40.0,
        (Model::Arco | Model::Onda | Model::Berco | Model::Cockpit | Model::Mare | Model::Ponte | Model::Escada, _) => 29.0,
        (Model::Canto, Island::Apps) => 38.0,
        (Model::Canto, _) => 97.0,
        (Model::Letras, _) => 29.0,
        _ => 34.0,
    }
}
/// The strip kept free for the bar, at the edge it is on.
pub fn strip(st: &State) -> f32 {
    match st.cfg.bar.model {
        Model::Console => 122.0,
        Model::Sobrado => 124.0,
        Model::Pomar => 78.0,
        // It stands at the side.
        Model::Lateral => 0.0,
        Model::Classica => THIN + 4.0,
        _ => STRIP,
    }
}
/// The thin bar of `Pomar`.
pub const MENU: f32 = 32.0;
/// What is kept free at the edge across from the bar.
pub fn across(st: &State) -> f32 {
    if st.cfg.bar.model == Model::Pomar { MENU } else { 0.0 }
}
/// How far from its edge the highest part of the bar reaches.
pub fn reach(st: &State) -> f32 {
    match st.cfg.bar.model {
        Model::Console => 122.0,
        Model::Classica => THIN + 14.0,
        Model::Canto => 146.0,
        Model::Degrau | Model::Arco => 104.0,
        Model::Sobrado => 126.0,
        Model::Berco => 94.0,
        Model::Onda | Model::Cockpit => 80.0,
        Model::Escada => 92.0,
        Model::Pomar | Model::Fita | Model::Ponte | Model::Nuvem => 78.0,
        _ => 76.0,
    }
}
/// The room an upright bar takes from the side of the screen.
pub const COLUMN: f32 = 88.0;
/// Whether there is an upright bar, and if it is at the left side.
pub fn column(st: &State) -> Option<bool> {
    (st.cfg.bar.model == Model::Lateral).then_some(st.cfg.bar.align != Align::Right)
}
/// What the pill may take before the apps have to give way.
const PILL: f32 = 380.0;

/// All models but `Horizonte`: a row at one edge, unless it is upright or in a corner.
fn glass(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let model = st.cfg.bar.model;
    match model {
        Model::Lateral => return upright(st, sh, ctx, grown),
        Model::Canto | Model::Sobrado => return corner(st, sh, ctx, grown),
        Model::Pomar => return dock(st, sh, ctx, grown),
        _ => {}
    }
    let item = |c: Ctx, i: Island| Item { kind: i, w: bar::size(st, sh, c, i).0 };
    // Everything side by side, instead of at the ends.
    let close = matches!(model, Model::Doca | Model::Aba | Model::Topo | Model::Bolhas | Model::Console | Model::Gotas | Model::Ingresso);
    // Drops, and the parts of a ticket, are further from each other.
    let necks = matches!(model, Model::Gotas | Model::Ingresso);
    let between = match model {
        Model::Bolhas => 12.0,
        Model::Console => 26.0,
        _ => TOGETHER,
    };
    let side = match model {
        Model::Moldura => 20.0,
        Model::Classica => 8.0,
        _ => SIDE,
    };
    let pill = item(*ctx, Island::Pill);
    // A notification may be wider than what is kept free for it.
    let wide = pill.w.max(PILL);
    let half = match model {
        _ if close => ctx.w * 0.42,
        Model::Degrau => (ctx.w - wide) / 2.0 - WING - SIDE,
        _ if apart(model) > 0.0 => (ctx.w - wide) / 2.0 - apart(model) - side,
        _ => (ctx.w - wide) / 2.0 - GAP - side,
    };
    let mut right: Vec<_> = st.cfg.bar.order.iter().filter(|i| !matches!(i, Island::Pill | Island::Apps | Island::Status)).map(|i| item(*ctx, *i)).collect();
    right.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    right.push(item(*ctx, Island::Status));
    // Those furthest from the end go first when it gets tight.
    let long = |v: &[Item<Island>]| v.iter().map(|i| i.w + GAP).sum::<f32>() - GAP;
    while right.len() > 1 && long(&right) > half * if close { 0.76 } else { 1.0 } {
        right.remove(0);
    }
    let n = st.tasks_on(ctx.monitor).len();
    let room = match model {
        Model::Topo => ctx.w - 2.0 * SIDE - 40.0 - long(&right),
        _ if close => ctx.w - 2.0 * SIDE - 60.0 - 2.0 * between - if necks { 2.0 * NECK } else { 0.0 } - pill.w.max(200.0) - long(&right),
        // In the middle of the screen the longer side counts twice.
        Model::Central | Model::Classica => ctx.w - 2.0 * (SIDE + GAP + wide.max(long(&right))),
        _ => half,
    };
    ctx.apps = fit_apps(n, bar::slot(st), bar::first(st), room);
    let apps = item(*ctx, Island::Apps);
    let cx = ctx.w / 2.0;
    let line = |all: Vec<Item<Island>>| -> Vec<Placed<Island>> {
        // Drops leave room for what holds them together.
        let after = |i: Island| if necks && matches!(i, Island::Apps | Island::Pill) { NECK } else { between };
        let total = all.iter().map(|i| i.w + after(i.kind)).sum::<f32>() - between;
        // The glass is wider than what lies on it.
        let edge = SIDE + 12.0;
        let mut x = match st.cfg.bar.align {
            Align::Center => ((ctx.w - total) / 2.0).round(),
            Align::Left => edge,
            Align::Right => (ctx.w - edge - total).floor(),
        };
        let place = |i: Item<Island>| {
            let p = Placed { kind: i.kind, x, w: i.w };
            x += i.w + after(i.kind);
            p
        };
        all.into_iter().map(place).collect()
    };
    let row: Vec<Placed<Island>> = match model {
        Model::Topo => {
            let mut v = line([apps].into_iter().chain(right).collect());
            v.push(Placed { kind: Island::Pill, x: (cx - pill.w / 2.0).round(), w: pill.w });
            v
        }
        Model::Console => line([pill, apps].into_iter().chain(right).collect()),
        _ if close => line([apps, pill].into_iter().chain(right).collect()),
        Model::Degrau => {
            // Both wings are as long as the longer one needs.
            let out = pill.w / 2.0 + WING + apps.w.max(long(&right));
            let mut v = vec![Placed { kind: Island::Apps, x: (cx - out).round(), w: apps.w }, Placed { kind: Island::Pill, x: (cx - pill.w / 2.0).round(), w: pill.w }];
            let mut x = (cx + out - long(&right)).round();
            for i in right {
                v.push(Placed { kind: i.kind, x, w: i.w });
                x += i.w + GAP;
            }
            v
        }
        Model::Central | Model::Classica => flank(pill, apps, &right, ctx.w, GAP, side),
        _ => flank(apps, pill, &right, ctx.w, GAP, side),
    };
    let centred = !close && !matches!(model, Model::Central | Model::Classica) || model == Model::Topo;
    row.into_iter()
        .map(|p| {
            let rest = bar::rest(st, p.kind);
            let now = if p.kind == Island::Pill { bar::pill_height(st) } else { rest };
            let (x, w, h, low) = match grown {
                // A panel opens over its neighbours, which stay where they are: out of itself, wherever it rests, and in
                // the middle of the screen if that is where it belongs.
                Some((i, s)) if p.kind == i => {
                    let x = match i {
                        Island::Pill if centred => (ctx.w - s.0) / 2.0,
                        Island::Pill => p.x + (p.w - s.0) / 2.0,
                        _ => p.x + p.w - s.0,
                    };
                    (x.round().clamp(MARGIN, (ctx.w - MARGIN - s.0).max(MARGIN)), s.0, s.1, rest)
                }
                // A little taller it rises, a little lower it stays in the middle.
                _ => (p.x, p.w, now, rest.min(now)),
            };
            let foot = axis(model, p.kind) - low / 2.0;
            (p.kind, rect(x, if edge(st, p.kind) == Edge::Bottom { ctx.h - foot - h } else { foot }, w, h))
        })
        .collect()
}
/// Between the drops of `Gotas`.
const NECK: f32 = 66.0;
/// What a drawn piece needs between the pill and its neighbours.
fn apart(m: Model) -> f32 {
    match m {
        Model::Onda => 96.0,
        Model::Cockpit => 88.0,
        Model::Berco => 66.0,
        Model::Contorno => 34.0,
        Model::Arco => 24.0,
        Model::Escada => 104.0,
        Model::Mare | Model::Hexagono | Model::Fita | Model::Ponte => 48.0,
        Model::Nuvem => 40.0,
        _ => 0.0,
    }
}
/// From the pill to what lies on the wings of `Degrau`, the slope between them included.
const WING: f32 = 84.0;

/// `Lateral`: the apps from the top, the status from the bottom, the pill above it.
fn upright(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let left = column(st) == Some(true);
    let x = if left { MARGIN * 2.0 } else { ctx.w - MARGIN * 2.0 - bar::WIDE };
    let (top, end) = (26.0, ctx.h - 26.0);
    let status = bar::size(st, sh, *ctx, Island::Status).1;
    let pill = bar::size(st, sh, *ctx, Island::Pill);
    let n = st.tasks_on(ctx.monitor).len();
    ctx.apps = fit_apps(n, bar::TALL, bar::TALL, end - top - status - bar::TALL - 12.0);
    let apps = bar::size(st, sh, *ctx, Island::Apps).1;
    let mid = end - status - bar::TALL / 2.0 - 4.0;
    let all = [
        (Island::Apps, rect(x, top, bar::WIDE, apps)),
        // With something to say it is as wide as that takes, towards the middle of the screen.
        (Island::Pill, rect(if left { x } else { x + bar::WIDE - pill.0 }, (mid - pill.1 / 2.0).min(end - status - 2.0 - pill.1), pill.0, pill.1)),
        (Island::Status, rect(x, end - status, bar::WIDE, status)),
    ];
    let open = |i: Island, r: Rect| match grown {
        Some((g, s)) if g == i => rect(if left { COLUMN } else { ctx.w - COLUMN - s.0 }, (r.cy() - s.1 / 2.0).clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)).round(), s.0, s.1),
        _ => r,
    };
    all.into_iter().map(|(i, r)| (i, open(i, r))).collect()
}

/// `Canto`: the pill and the status above the apps. `Sobrado`: the same, but not in the corner.
fn corner(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let n = st.tasks_on(ctx.monitor).len();
    ctx.apps = fit_apps(n, bar::slot(st), bar::first(st), ctx.w * 0.5);
    let w = |i: Island| bar::size(st, sh, *ctx, i).0;
    let (apps, pill, status) = (w(Island::Apps), w(Island::Pill), w(Island::Status));
    let wide = apps.max(pill + 20.0 + status);
    let model = st.cfg.bar.model;
    let x = match (model, st.cfg.bar.align) {
        (Model::Canto, Align::Right) => ctx.w - 20.0 - wide,
        (Model::Canto, _) => 20.0,
        (_, Align::Center) => ((ctx.w - wide) / 2.0).round(),
        (_, Align::Left) => SIDE + 6.0,
        (_, Align::Right) => ctx.w - SIDE - 6.0 - wide,
    };
    // In the middle the shorter row is in the middle too.
    let shift = if model == Model::Sobrado { ((wide - apps) / 2.0).round() } else { 0.0 };
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    [(Island::Apps, x + shift, apps), (Island::Pill, x, pill), (Island::Status, x + wide - status, status)]
        .into_iter()
        .map(|(i, x, w)| {
            let rest = bar::rest(st, i);
            let now = if i == Island::Pill { bar::pill_height(st) } else { rest };
            let (x, w, h, low) = match grown {
                Some((g, s)) if g == i => (x.clamp(MARGIN, (ctx.w - MARGIN - s.0).max(MARGIN)), s.0, s.1, rest),
                _ => (x, w, now, rest.min(now)),
            };
            let foot = axis(model, i) - low / 2.0;
            (i, rect(x, if bottom { ctx.h - foot - h } else { foot }, w, h))
        })
        .collect()
}

/// `Pomar`: the apps at one edge, everything else in a thin bar at the other, with the pill in its middle.
fn dock(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let n = st.tasks_on(ctx.monitor).len();
    ctx.apps = fit_apps(n, bar::slot(st), bar::first(st), ctx.w - 2.0 * SIDE - 24.0);
    let ctx = *ctx;
    let w = |i: Island| bar::size(st, sh, ctx, i).0;
    let (apps, pill) = (w(Island::Apps), bar::size(st, sh, ctx, Island::Pill));
    let end = 10.0;
    let mut v = vec![];
    let half = (ctx.w - pill.0.max(PILL)) / 2.0 - GAP - end;
    let mut right: Vec<_> = st.cfg.bar.order.iter().filter(|i| !matches!(i, Island::Pill | Island::Apps | Island::Status)).map(|i| (*i, w(*i))).collect();
    right.retain(|i| i.0 != Island::Tray || i.1 > 0.0);
    right.push((Island::Status, w(Island::Status)));
    while right.len() > 1 && right.iter().map(|i| i.1 + TOGETHER).sum::<f32>() > half {
        right.remove(0);
    }
    let mut x = ctx.w - end - right.iter().map(|i| i.1 + TOGETHER).sum::<f32>() + TOGETHER;
    for (i, w) in right {
        v.push((i, rect(x, 1.0, w, bar::rest(st, i))));
        x += w + TOGETHER;
    }
    v.push((Island::Front, rect(end, 1.0, w(Island::Front).min(half), bar::rest(st, Island::Front))));
    // At rest it hangs from the edge; with something to say it lets go of it.
    let idle = pill.1 <= MENU;
    v.push((Island::Pill, rect(((ctx.w - pill.0) / 2.0).round(), if idle { 0.0 } else { 6.0 }, pill.0, pill.1)));
    let h = bar::rest(st, Island::Apps);
    let x = match st.cfg.bar.align {
        Align::Center => ((ctx.w - apps) / 2.0).round(),
        Align::Left => 24.0,
        Align::Right => ctx.w - 24.0 - apps,
    };
    v.push((Island::Apps, rect(x, 12.0, apps, h)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    v.into_iter()
        .map(|(i, r)| {
            let r = match grown {
                Some((g, s)) if g == i => rect((r.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - MARGIN - s.0).max(MARGIN)).round(), 6.0, s.0, s.1),
                _ => r,
            };
            let low = bottom == (i == Island::Apps);
            (i, if low { rect(r.x, ctx.h - r.y - r.h, r.w, r.h) } else { r })
        })
        .collect()
}

/// Between the islands of a bar that is one piece.
const TOGETHER: f32 = 4.0;
const EDGE_H: f32 = 62.0;
/// How high the bar of `Classica` is.
const THIN: f32 = 52.0;
const BEYOND: f32 = 40.0;

/// The glass under all islands: places and corners. `rest`: the islands, none of them grown.
pub fn bands(st: &State, ctx: Ctx, rest: &[(Island, Rect)]) -> Vec<(Rect, f32)> {
    let model = st.cfg.bar.model;
    if !model.one_piece() || rest.is_empty() {
        return vec![];
    }
    let span = |skip: Option<Island>| rest.iter().filter(|i| Some(i.0) != skip).fold((f32::MAX, f32::MIN), |m, i| (m.0.min(i.1.x), m.1.max(i.1.right())));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    // It goes on past the edge of the screen, so that no corner shows there.
    let grow = |x: f32, w: f32, h: f32, low: bool| rect(x, if low { ctx.h - h } else { -BEYOND }, w, h + BEYOND);
    let float = |x: f32, w: f32, foot: f32, h: f32| rect(x, if bottom { ctx.h - foot - h } else { foot }, w, h);
    let round = |auto: f32, h: f32| match st.cfg.bar.corners {
        Corners::Auto => auto,
        Corners::Square => 4.0,
        Corners::Soft => 14.0,
        Corners::Round => (h / 2.0).min(34.0),
    };
    let (l, r) = span(None);
    match model {
        Model::Doca => vec![(float(l - 8.0, r - l + 16.0, 8.0, 52.0), round(20.0, 52.0))],
        Model::Aba => vec![(grow(l - 20.0, r - l + 40.0, EDGE_H, bottom), round(28.0, 62.0))],
        Model::Faixa => vec![(grow(-BEYOND, ctx.w + 2.0 * BEYOND, EDGE_H, bottom), 0.0)],
        Model::Classica => vec![(grow(-BEYOND, ctx.w + 2.0 * BEYOND, THIN, bottom), 0.0)],
        Model::Console => vec![(float(l - 26.0, r - l + 52.0, 12.0, 104.0), round(30.0, 104.0))],
        Model::Topo => {
            let (l, r) = span(Some(Island::Pill));
            let p = rest.iter().find(|i| i.0 == Island::Pill).map_or(rect(ctx.w / 2.0, 0.0, 0.0, 0.0), |i| i.1);
            vec![(float(l - 8.0, r - l + 16.0, 8.0, 52.0), round(20.0, 52.0)), (grow(p.x - 14.0, p.w + 28.0, 54.0, !bottom), round(26.0, 54.0))]
        }
        Model::Canto => {
            let w = r - l + 48.0;
            let x = if st.cfg.bar.align == Align::Right { ctx.w - w + 8.0 } else { -BEYOND };
            vec![(grow(x, w - 8.0 + BEYOND, 138.0, bottom), round(38.0, 138.0))]
        }
        Model::Sobrado => vec![(float(l - 22.0, r - l + 44.0, 8.0, 114.0), round(30.0, 114.0))],
        Model::Pomar => {
            let a = rest.iter().find(|i| i.0 == Island::Apps).map_or(rect(ctx.w / 2.0, 0.0, 0.0, 0.0), |i| i.1);
            vec![(grow(-BEYOND, ctx.w + 2.0 * BEYOND, MENU, !bottom), 0.0), (float(a.x - 6.0, a.w + 12.0, 8.0, 62.0), round(19.0, 62.0))]
        }
        Model::Lateral => {
            let x = if column(st) == Some(true) { MARGIN * 2.0 } else { ctx.w - MARGIN * 2.0 - bar::WIDE };
            vec![(rect(x, MARGIN * 2.0, bar::WIDE, ctx.h - MARGIN * 4.0), round(26.0, bar::WIDE))]
        }
        _ => vec![],
    }
}

/// What lies under the islands and is no rounded box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Figure {
    /// From one end to the other, where it begins to rise and to fall, its height, and if it stands on the lower edge.
    Step { l: f32, r: f32, rise: f32, fall: f32, low: bool },
    /// The size of the screen, and if the wide side is the lower one.
    Frame { w: f32, h: f32, low: bool },
    /// A thin line above the names.
    Rule { w: f32, h: f32, low: bool },
    /// Where the apps, the pill and the rest are, for a piece that is drawn around them.
    Trio { model: Model, s: [(f32, f32); 3], w: f32, low: bool },
    /// The gaps between the islands, which are on a rail.
    Rail { s: [(f32, f32); GAPS], w: f32, low: bool },
}
const GAPS: usize = 12;
/// How high the part of the screen is that a trio is drawn on.
const TALL: f32 = 112.0;
/// The band of `Onda` where nothing lies on it.
const SHALLOW: f32 = 13.0;
/// The height of the wings and of the middle of `Degrau`.
const LOW: f32 = 62.0;
const HIGH: f32 = 100.0;

pub fn figure(st: &State, ctx: Ctx, rest: &[(Island, Rect)]) -> Option<Figure> {
    let low = st.cfg.bar.edge == Edge::Bottom;
    match st.cfg.bar.model {
        Model::Degrau => {
            let (l, r) = rest.iter().fold((f32::MAX, f32::MIN), |m, i| (m.0.min(i.1.x), m.1.max(i.1.right())));
            let p = rest.iter().find(|i| i.0 == Island::Pill)?.1;
            Some(Figure::Step { l: l - 18.0, r: r + 18.0, rise: p.x - 26.0, fall: p.right() + 26.0, low })
        }
        Model::Moldura => Some(Figure::Frame { w: ctx.w, h: ctx.h, low }),
        Model::Letras => Some(Figure::Rule { w: ctx.w, h: ctx.h, low }),
        Model::Trilho => {
            let mut v: Vec<(f32, f32)> = rest.iter().map(|i| (i.1.x, i.1.right())).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut s = [(0.0, 0.0); GAPS];
            let mut x = 0.0;
            for (n, (l, r)) in v.into_iter().chain([(ctx.w, ctx.w)]).take(GAPS).enumerate() {
                s[n] = (x, l);
                x = r;
            }
            Some(Figure::Rail { s, w: ctx.w, low })
        }
        m if m.drawn() => {
            let of = |f: fn(Island) -> bool| rest.iter().filter(|i| f(i.0)).fold((f32::MAX, f32::MIN), |m, i| (m.0.min(i.1.x), m.1.max(i.1.right())));
            let s = [of(|i| i == Island::Apps), of(|i| i == Island::Pill), of(|i| !matches!(i, Island::Apps | Island::Pill))];
            s.iter().all(|s| s.0 < s.1).then_some(Figure::Trio { model: m, s, w: ctx.w, low })
        }
        _ => None,
    }
}
impl Figure {
    /// The part of the screen it is drawn on.
    pub fn area(&self, h: f32) -> Rect {
        match *self {
            Figure::Step { l, r, low, .. } => rect(l, if low { h - HIGH } else { 0.0 }, r - l, HIGH),
            Figure::Frame { w, h, .. } => rect(0.0, 0.0, w, h),
            Figure::Trio { w, low, .. } => rect(0.0, if low { h - TALL } else { 0.0 }, w, TALL),
            Figure::Rail { w, low, .. } => rect(0.0, if low { h - 36.0 } else { 32.0 }, w, 4.0),
            Figure::Rule { w, h, low } => rect(SIDE, if low { h - 59.0 } else { 58.0 }, w - 2.0 * SIDE, 1.0),
        }
    }
    /// Its outlines in that part. The second one is a hole.
    pub fn outlines(&self) -> Vec<Vec<Pen>> {
        let turn = |v: Vec<Pen>, h: f32, low: bool| -> Vec<Pen> {
            if low {
                return v;
            }
            let flip = |p: Pen| match p {
                Pen::Line(x, y) => Pen::Line(x, h - y),
                Pen::Curve(a, b, c, d, x, y) => Pen::Curve(a, h - b, c, h - d, x, h - y),
            };
            v.into_iter().map(flip).collect()
        };
        match *self {
            Figure::Step { l, r, rise, fall, low } => {
                let (w, y, q, s) = (r - l, HIGH - LOW, 24.0, 58.0);
                let (a, b) = (rise - l, fall - l);
                // Half a pixel inside, so that the line around it is not cut.
                let v = vec![
                    Pen::Line(0.5, HIGH + 2.0),
                    Pen::Line(0.5, y + q),
                    Pen::Curve(0.5, y + q * 0.4, q * 0.4, y, q, y),
                    Pen::Line(a - s, y),
                    Pen::Curve(a - s * 0.45, y, a - s * 0.55, 0.5, a, 0.5),
                    Pen::Line(b, 0.5),
                    Pen::Curve(b + s * 0.55, 0.5, b + s * 0.45, y, b + s, y),
                    Pen::Line(w - q, y),
                    Pen::Curve(w - q * 0.4, y, w - 0.5, y + q * 0.4, w - 0.5, y + q),
                    Pen::Line(w - 0.5, HIGH + 2.0),
                ];
                vec![turn(v, HIGH, low)]
            }
            Figure::Frame { w, h, low } => {
                let (l, t, r, b, q, k) = (6.0, 6.0, w - 6.0, h - 58.0, 22.0, 22.0 * 0.45);
                let hole = vec![
                    Pen::Line(l + q, t),
                    Pen::Line(r - q, t),
                    Pen::Curve(r - k, t, r, t + k, r, t + q),
                    Pen::Line(r, b - q),
                    Pen::Curve(r, b - k, r - k, b, r - q, b),
                    Pen::Line(l + q, b),
                    Pen::Curve(l + k, b, l, b - k, l, b - q),
                    Pen::Line(l, t + q),
                    Pen::Curve(l, t + k, l + k, t, l + q, t),
                ];
                vec![vec![Pen::Line(-4.0, -4.0), Pen::Line(w + 4.0, -4.0), Pen::Line(w + 4.0, h + 4.0), Pen::Line(-4.0, h + 4.0)], turn(hole, h, low)]
            }
            Figure::Trio { model, s, w, low } => trio(model, s, w).into_iter().map(|v| turn(v, TALL, low)).collect(),
            Figure::Rule { .. } | Figure::Rail { .. } => vec![],
        }
    }
}

/// An outline, told in distances from the edge the bar is on.
struct Path(Vec<Pen>);
impl Path {
    fn at(x: f32, up: f32) -> Path {
        Path(vec![Pen::Line(x, TALL - up)])
    }
    fn to(mut self, x: f32, up: f32) -> Path {
        self.0.push(Pen::Line(x, TALL - up));
        self
    }
    fn curve(mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> Path {
        self.0.push(Pen::Curve(a.0, TALL - a.1, b.0, TALL - b.1, c.0, TALL - c.1));
        self
    }
    /// From one height to another, level at both ends.
    fn ease(self, from: (f32, f32), to: (f32, f32)) -> Path {
        let m = (to.0 - from.0) * 0.5;
        self.to(from.0, from.1).curve((from.0 + m, from.1), (to.0 - m, to.1), to)
    }
}
fn boxed(l: f32, r: f32, low: f32, up: f32, q: f32) -> Vec<Pen> {
    let k = q * 0.45;
    Path::at(l + q, up)
        .to(r - q, up)
        .curve((r - k, up), (r, up - k), (r, up - q))
        .to(r, low + q)
        .curve((r, low + k), (r - k, low), (r - q, low))
        .to(l + q, low)
        .curve((l + k, low), (l, low + k), (l, low + q))
        .to(l, up - q)
        .curve((l, up - k), (l + k, up), (l + q, up))
        .0
}
/// The apps, the pill and the rest, and what is drawn around them on a screen `w` wide.
pub fn trio(model: Model, [a, p, c]: [(f32, f32); 3], w: f32) -> Vec<Vec<Pen>> {
    // Beyond the screen, where no line shows.
    const OUT: f32 = -3.0;
    // How far a slope may reach between two of them.
    let room = |from: f32, to: f32, most: f32| ((to - from) / 2.0).clamp(6.0, most);
    match model {
        Model::Gotas => {
            const PAD: f32 = 11.0;
            let (low, up, mid, half) = (8.0, 60.0, 34.0, 7.0);
            let s = [(a.0 - PAD, a.1 + PAD), (p.0 - PAD, p.1 + PAD), (c.0 - PAD, c.1 + PAD)];
            let q = 26.0;
            let mut v = Path::at(s[0].0, mid).curve((s[0].0, mid + q * 0.56), (s[0].0 + q * 0.44, up), (s[0].0 + q, up));
            for n in 0..2 {
                let (r, l) = (s[n].1, s[n + 1].0);
                let m = (r + l) / 2.0;
                v = v.to(r - q, up).curve((r - 4.0, up), (r - 2.0, mid + half), (m, mid + half)).curve((l + 2.0, mid + half), (l + 4.0, up), (l + q, up));
            }
            let e = s[2].1;
            v = v.to(e - q, up).curve((e - q * 0.44, up), (e, mid + q * 0.56), (e, mid)).curve((e, mid - q * 0.56), (e - q * 0.44, low), (e - q, low));
            for n in (0..2).rev() {
                let (r, l) = (s[n].1, s[n + 1].0);
                let m = (r + l) / 2.0;
                v = v.to(l + q, low).curve((l + 4.0, low), (l + 2.0, mid - half), (m, mid - half)).curve((r - 2.0, mid - half), (r - 4.0, low), (r - q, low));
            }
            let b = s[0].0;
            vec![v.to(b + q, low).curve((b + q * 0.44, low), (b, mid - q * 0.56), (b, mid)).0]
        }
        Model::Onda => {
            let (up, top) = (59.0, 74.0);
            let (l, r) = (room(a.1 + 14.0, p.0 - 14.0, 74.0), room(p.1 + 14.0, c.0 - 14.0, 74.0));
            vec![Path::at(OUT, OUT)
                .to(OUT, up)
                .ease((a.1 + 14.0, up), (a.1 + 14.0 + l, SHALLOW))
                .ease((p.0 - 14.0 - l, SHALLOW), (p.0 - 14.0, top))
                .ease((p.1 + 14.0, top), (p.1 + 14.0 + r, SHALLOW))
                .ease((c.0 - 14.0 - r, SHALLOW), (c.0 - 14.0, up))
                .to(w - OUT, up)
                .to(w - OUT, OUT)
                .0]
        }
        Model::Berco => {
            let (up, deep, q) = (58.0, 15.0, 32.0);
            vec![Path::at(OUT, OUT)
                .to(OUT, up)
                .to(p.0 - 46.0, up)
                .curve((p.0 - 8.0, up), (p.0 - 22.0, deep), (p.0 + q, deep))
                .to(p.1 - q, deep)
                .curve((p.1 + 22.0, deep), (p.1 + 8.0, up), (p.1 + 46.0, up))
                .to(w - OUT, up)
                .to(w - OUT, OUT)
                .0]
        }
        Model::Arco => {
            let (end, top) = (52.0, 98.0);
            let c = end + (top - end) * 4.0 / 3.0;
            vec![Path::at(OUT, OUT).to(OUT, end).curve((w / 3.0, c), (w * 2.0 / 3.0, c), (w - OUT, end)).to(w - OUT, OUT).0]
        }
        Model::Cockpit => {
            let (up, top, lean) = (58.0, 74.0, 30.0);
            let side = |x: f32, d: f32, end: f32| Path::at(end, OUT).to(end, up).to(x + d * (12.0 + lean - 6.0), up).to(x + d * (12.0 + lean), up - 7.0).to(x + d * 12.0, OUT).0;
            let mid = Path::at(p.0 - 12.0 - lean * 1.25, OUT).to(p.0 - 12.0, top - 7.0).to(p.0 - 5.0, top).to(p.1 + 5.0, top).to(p.1 + 12.0, top - 7.0).to(p.1 + 12.0 + lean * 1.25, OUT).0;
            vec![side(a.1, 1.0, OUT), mid, side(c.0, -1.0, w - OUT)]
        }
        Model::Mare => {
            // Thin where nothing lies on it, and climbing around what does.
            let film = 9.0;
            let mut v = Path::at(-90.0, OUT).to(-90.0, film);
            for (l, r) in [a, p, c].map(|s| (s.0 - 9.0, s.1 + 9.0)) {
                v = v
                    .to(l - 46.0, film)
                    .curve((l - 20.0, film), (l - 7.0, 13.0), (l - 6.0, 28.0))
                    .curve((l - 5.0, 48.0), (l + 6.0, 61.0), (l + 30.0, 61.0))
                    .to(r - 30.0, 61.0)
                    .curve((r - 6.0, 61.0), (r + 5.0, 48.0), (r + 6.0, 28.0))
                    .curve((r + 7.0, 13.0), (r + 20.0, film), (r + 46.0, film));
            }
            let mut out = vec![v.to(w + 90.0, film).to(w + 90.0, OUT).0];
            // Drops that have jumped off.
            for (l, r) in [(a.1, p.0), (p.1, c.0)] {
                if r - l > 190.0 {
                    let m = (l + r) / 2.0;
                    for (x, up, q) in [(m - 15.0, 30.0, 6.5), (m + 7.0, 40.0, 4.0), (m + 20.0, 24.0, 5.0)] {
                        out.push(boxed(x - q, x + q, up - q, up + q, q));
                    }
                }
            }
            out
        }
        Model::Nuvem => [a, p, c]
            .map(|s| {
                let (l, r, q) = (s.0 - 14.0, s.1 + 14.0, 21.0);
                let (from, to) = (l + 10.0, r - 10.0);
                let n = ((to - from) / 58.0).round().max(2.0) as usize;
                let d = (to - from) / n as f32;
                let mut v = Path::at(l + q, 8.0).curve((l + 5.0, 8.0), (l - 4.0, 20.0), (l - 2.0, 33.0)).curve((l - 1.0, 43.0), (l + 2.0, 50.0), (from, 54.0));
                for i in 0..n {
                    // Not all of them are as high.
                    let up = [72.0, 79.0, 74.0][i % 3];
                    let x = from + i as f32 * d;
                    v = v.curve((x + d * 0.12, up), (x + d * 0.88, up), (x + d, 54.0));
                }
                v.curve((r - 2.0, 50.0), (r + 1.0, 43.0), (r + 2.0, 33.0)).curve((r + 4.0, 20.0), (r - 5.0, 8.0), (r - q, 8.0)).0
            })
            .into(),
        Model::Hexagono => [a, p, c]
            .map(|s| {
                let (l, r) = (s.0 - 4.0, s.1 + 4.0);
                Path::at(l, 60.0).to(r, 60.0).to(r + 20.0, 34.0).to(r, 8.0).to(l, 8.0).to(l - 20.0, 34.0).0
            })
            .into(),
        Model::Fita => {
            let side = |l: f32, r: f32, d: f32| {
                // `d`: 1 where the notch is at the left end.
                let (tail, tip) = if d > 0.0 { (l - 22.0, r + 10.0) } else { (r + 22.0, l - 10.0) };
                Path::at(tail, 8.0).to(tail + d * 15.0, 31.0).to(tail, 54.0).to(tip, 54.0).to(tip + d * 15.0, 31.0).to(tip, 8.0).0
            };
            vec![side(a.0, a.1, 1.0), boxed(p.0 - 14.0, p.1 + 14.0, 12.0, 70.0, 9.0), side(c.0, c.1, -1.0)]
        }
        Model::Ingresso => {
            let (l, r, low, up, q, s) = (a.0 - 16.0, c.1 + 16.0, 8.0, 60.0, 14.0, 9.0);
            let k = s * 0.56;
            let at = [(a.1 + p.0) / 2.0, (p.1 + c.0) / 2.0];
            let mut v = Path::at(l + q, up);
            for m in at {
                v = v.to(m - s, up).curve((m - s, up - k), (m - k, up - s), (m, up - s)).curve((m + k, up - s), (m + s, up - k), (m + s, up));
            }
            v = v.to(r - q, up).curve((r - q * 0.45, up), (r, up - q * 0.45), (r, up - q)).to(r, low + q).curve((r, low + q * 0.45), (r - q * 0.45, low), (r - q, low));
            for m in at.into_iter().rev() {
                v = v.to(m + s, low).curve((m + s, low + k), (m + k, low + s), (m, low + s)).curve((m - k, low + s), (m - s, low + k), (m - s, low));
            }
            let mut out = vec![v.to(l + q, low).curve((l + q * 0.45, low), (l, low + q * 0.45), (l, low + q)).to(l, up - q).curve((l, up - q * 0.45), (l + q * 0.45, up), (l + q, up)).0];
            // Where it is torn.
            for m in at {
                for y in [23.0, 32.0, 41.0] {
                    out.push(Path::at(m - 1.0, y).to(m + 1.0, y).to(m + 1.0, y + 4.5).to(m - 1.0, y + 4.5).0);
                }
            }
            out
        }
        Model::Ponte => {
            let (up, top) = (59.0, 71.0);
            let deck = Path::at(OUT, OUT).to(OUT, up).to(p.0 - 30.0, up).to(p.0 - 20.0, top).to(p.1 + 20.0, top).to(p.1 + 30.0, up).to(w - OUT, up).to(w - OUT, OUT).0;
            let mut out = vec![deck];
            for (l, r) in [(a.1 + 16.0, p.0 - 24.0), (p.1 + 24.0, c.0 - 16.0)] {
                let n = ((r - l) / 92.0).round().clamp(0.0, 9.0) as usize;
                if n == 0 {
                    continue;
                }
                let d = (r - l) / n as f32;
                for i in 0..n {
                    let (x, e) = (l + i as f32 * d + 6.0, l + (i + 1) as f32 * d - 6.0);
                    let m = (x + e) / 2.0;
                    out.push(Path::at(x, OUT).to(x, 14.0).curve((x, 34.0), (m - (m - x) * 0.55, 46.0), (m, 46.0)).curve((m + (e - m) * 0.55, 46.0), (e, 34.0), (e, 14.0)).to(e, OUT).0);
                }
            }
            out
        }
        Model::Escada => {
            let (low, step, deep) = (58.0, 9.5, 26.0);
            let mut v = Path::at(OUT, OUT).to(OUT, low);
            let l = p.0 - 16.0 - 2.0 * deep;
            for n in 0..3 {
                let (x, y) = (l + n as f32 * deep, low + n as f32 * step);
                v = v.to(x, y).to(x, y + step);
            }
            let r = p.1 + 16.0;
            for n in (0..3).rev() {
                let (x, y) = (r + (2 - n) as f32 * deep, low + n as f32 * step);
                v = v.to(x, y + step).to(x, y);
            }
            vec![v.to(w - OUT, low).to(w - OUT, OUT).0]
        }
        Model::Contorno => [a, p, c].map(|s| boxed(s.0 - 9.0, s.1 + 9.0, 8.0, 60.0, 20.0)).into(),
        _ => vec![],
    }
}

/// Which half of the screen the owner of something is in decides where that opens.
fn low(ctx: Ctx, r: Rect) -> bool {
    r.cy() > ctx.h / 2.0
}

/// Next to an upright bar, level with what it belongs to.
fn beside(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Option<Rect> {
    let left = column(st)?;
    if if left { from.x > COLUMN } else { from.right() < ctx.w - COLUMN } {
        return None;
    }
    let y = (from.cy() - s.1 / 2.0).clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN));
    Some(rect(if left { COLUMN - 8.0 + gap } else { ctx.w - COLUMN + 8.0 - gap - s.0 }, y.round(), s.0, s.1))
}
/// Keep the row or the island clear, even when a notification makes it taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { (bar::rise(st) + 8.0).max(16.0) } else { 10.0 };
    if let Some(r) = beside(st, ctx, from, size, gap) {
        return r;
    }
    let inset = (FOOT + bar::H).max(MARGIN + bar::pill_height(st)).max(strip(st) - 4.0) + gap;
    // The thin bar is not as high.
    let inset = if across(st) > 0.0 && low(ctx, from) != (st.cfg.bar.edge == Edge::Bottom) { across(st).max(6.0 + bar::pill_height(st)) + gap } else { inset };
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    rect(x, if low(ctx, from) { ctx.h - inset - h } else { inset }, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the nearer edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    if let Some(r) = beside(st, ctx, from, s, gap) {
        return r;
    }
    // What is large lines up with the ends of the row, small tips may come closer to the side.
    let side = if s.0 > 300.0 { SIDE } else { MARGIN };
    let x = (from.cx() - s.0 / 2.0).clamp(side, (ctx.w - s.0 - side).max(side));
    let row = FOOT + bar::H;
    let y = if low(ctx, from) { from.y.min(ctx.h - row + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + 8.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let (mut first, mut last) = (strip(st), strip(st));
    if across(st) > 0.0 {
        *(if st.cfg.bar.edge == Edge::Bottom { &mut first } else { &mut last }) = across(st);
    }
    if y > ctx.h - last || y < first {
        return above(st, ctx, rect(x, if y < first { first } else { ctx.h - last }, 0.0, 0.0), s, 4.0);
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
            for (w, h) in [(1920.0, 1080.0), (1536.0, 864.0), (1366.0, 768.0), (1280.0, 720.0)] {
                for align in [Align::Center, Align::Left, Align::Right] {
                    for e in [Edge::Bottom, Edge::Top] {
                        let (mut ctx, mut st) = screen(w, h);
                        (st.cfg.bar.model, st.cfg.bar.align, st.cfg.bar.edge) = (model, align, e);
                        let v = islands(&st, &sh, &mut ctx, None);
                        let what = format!("{model:?} {align:?} {e:?} {w} {v:?}");
                        for (n, a) in v.iter().enumerate() {
                            let r = a.1;
                            assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{what}");
                            assert!(v[n + 1..].iter().all(|b| r.right() <= b.1.x + 0.5 || b.1.right() <= r.x + 0.5 || r.bottom() <= b.1.y + 0.5 || b.1.bottom() <= r.y + 0.5), "{what}");
                        }
                        let glass = bands(&st, ctx, &v);
                        if !glass.is_empty() {
                            assert!(v.iter().all(|i| glass.iter().any(|(b, _)| i.1.x >= b.x && i.1.right() <= b.right() && i.1.y >= b.y && i.1.bottom() <= b.bottom())), "{what} {glass:?}");
                        }
                        assert_eq!(model.one_piece(), !glass.is_empty() || model.drawn());
                        assert_eq!(figure(&st, ctx, &v).is_some(), model.drawn() || matches!(model, Model::Letras | Model::Trilho));
                        for g in [(Island::Pill, (456.0, 600.0)), (Island::Status, (380.0, 520.0))] {
                            let r = islands(&st, &sh, &mut ctx.clone(), Some(g)).into_iter().find(|i| i.0 == g.0).unwrap().1;
                            assert!((r.w, r.h) == g.1 && r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{what} {r:?}");
                        }
                    }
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
