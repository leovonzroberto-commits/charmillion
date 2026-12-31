//! The apps that come out of the side of the screen. Where everything goes is worked out in `core`.
use super::folder;
use crate::state::*;
use crate::ui::*;
use smooth_compose::Pen;
use smooth_core::config::Tray;
use smooth_core::drawer::{free, gap, plan, Plan, Who, END, HANG};
use smooth_core::{rect, Rect};

/// What is in it: the user's choice, or else what is on the bar.
pub fn items(st: &State) -> Vec<String> {
    st.cfg.drawer.items.clone().unwrap_or_else(|| st.pins().to_vec())
}
/// Something held over it that is not known yet: Windows only tells what it is when it is let go of.
pub const NEW: &str = "?";
/// The same with what is held over it in its new place.
pub fn shown(st: &State) -> Vec<String> {
    let mut v = items(st);
    if let Some((id, at)) = &st.drawer_ghost {
        v.retain(|x| x != id);
        v.insert((*at).min(v.len()), id.clone());
    }
    v
}
/// Those that are open and not in it already.
fn others(st: &State, kept: &[String]) -> Vec<String> {
    if !st.cfg.drawer.open {
        return vec![];
    }
    st.tasks.iter().filter(|t| !t.windows.is_empty() && !kept.contains(&t.id)).map(|t| t.id.clone()).take(5).collect()
}
fn high(st: &State, ctx: Ctx) -> f32 {
    // The bar may be in the way at either end.
    (ctx.h - 2.0 * crate::layout::reach(st) - 16.0).clamp(240.0, 900.0)
}
fn planned(st: &State, ctx: Ctx, kept: usize, open: usize) -> Plan {
    let d = &st.cfg.drawer;
    plan(d.look, kept, open, high(st, ctx), d.left, st.drawer_from)
}
fn now(st: &State, ctx: Ctx) -> (Vec<String>, Vec<String>, Plan) {
    let kept = shown(st);
    let open = others(st, &kept);
    let p = planned(st, ctx, kept.len(), open.len());
    (kept, open, p)
}
/// Its two ends, if there are any, and for one without a list where it has got to and whether it goes on.
pub fn ends(st: &State, ctx: Ctx) -> (Option<[Rect; 2]>, usize, (bool, bool)) {
    let p = now(st, ctx).2;
    (p.ends, p.from, p.rest)
}
/// Where what is held would go; `None`: that is not among those shown now.
pub fn ghost(st: &State, ctx: Ctx) -> Option<Rect> {
    let at = st.drawer_ghost.as_ref()?.1;
    now(st, ctx).2.seats.iter().find(|s| s.who == Who::Kept(at)).map(|s| s.hit)
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    now(st, ctx).2.size
}
/// Where it stands, called at the height `y`.
pub fn place(st: &State, ctx: Ctx, s: (f32, f32), y: f32) -> Rect {
    use smooth_core::config::Reach;
    let d = &st.cfg.drawer;
    let away = crate::layout::reach(st) + 8.0;
    let top = match d.reach {
        Reach::Meio => (ctx.h - s.1) / 2.0,
        Reach::Cima => away,
        Reach::Baixo => ctx.h - away - s.1,
        Reach::Toda => y - s.1 / 2.0,
    };
    let top = top.clamp(away.min((ctx.h - s.1) / 2.0), (ctx.h - away - s.1).max((ctx.h - s.1) / 2.0)).round();
    // An upright bar at the same side comes first.
    let bar = if crate::layout::column(st) == Some(d.left) { crate::layout::COLUMN } else { 0.0 };
    let off = if bar > 0.0 { bar + gap(d.look).max(0.0) } else { gap(d.look) };
    rect(if d.left { off } else { ctx.w - s.0 - off }, top, s.0, s.1)
}
/// What is left of its glass.
pub fn veil(st: &State) -> f32 {
    1.0 - st.cfg.drawer.clear
}
pub fn bare(st: &State) -> bool {
    free(st.cfg.drawer.look)
}

pub fn draw(ui: &mut Ui) {
    let (_, _, p) = now(ui.st, ui.ctx);
    let a = ui.p.area();
    if p.shapes.is_empty() {
        // The bar of a list that is scrolled is not to be beyond the edge of the screen.
        let out = if ui.st.cfg.drawer.look == Tray::Colada && !ui.st.cfg.drawer.left { HANG } else { 0.0 };
        let list = if p.ends.is_some() { a.inset(0.0, END) } else { a };
        ui.out.body = Some((rect(list.x, list.y, list.w - out, list.h), p.tall));
    } else {
        seats(ui);
    }
    // At its ends it goes on by itself under the pointer; a click takes a larger step.
    let rest = if p.shapes.is_empty() { ui.st.drawer_rest } else { p.rest };
    for (r, (more, down)) in p.ends.into_iter().flatten().zip([(rest.0, false), (rest.1, true)]) {
        let c = ui.c;
        ui.p.icon(if down { g::DOWN } else { g::UP }, r, 13.0, if more { c.accent } else { c.faint });
        if more {
            ui.spot(r, if down { "Descer" } else { "Subir" }, 14.0, Act::Drift(down)).glow = None;
        }
    }
}
pub fn body(ui: &mut Ui) {
    seats(ui);
}
/// Its own shape, if it has one: in units from its upper left corner. It is drawn below everything else.
pub fn outline(st: &State, ctx: Ctx) -> Vec<Vec<(f32, f32)>> {
    now(st, ctx).2.shapes
}
/// What that is drawn with.
pub fn ink(st: &State) -> (smooth_core::color::Color, smooth_core::color::Color) {
    let c = &st.pal;
    (c.solid.alpha(if c.dark { 0.88 } else { 0.92 } * veil(st)), c.rim)
}
/// `more`: what it has gained, as one with it.
pub fn under(p: &smooth_compose::Painter, all: &[Vec<(f32, f32)>], at: (f32, f32), more: &[Vec<(f32, f32)>], (fill, rim): (smooth_core::color::Color, smooth_core::color::Color)) {
    let v: Vec<Vec<Pen>> = all.iter().map(|s| s.iter().map(|q| Pen::Line(at.0 + q.0, at.1 + q.1)).collect()).collect();
    let v: Vec<&[Pen]> = v.iter().map(|s| s.as_slice()).collect();
    p.outline_with(&v, more, fill, rim, 1.0);
}
fn shapes(ui: &Ui, p: &Plan, a: Rect, k: f32) {
    let c = &ui.c;
    for s in &p.shapes {
        let v: Vec<Pen> = s.iter().map(|q| Pen::Line(a.x + q.0 * k, a.y + q.1 * k)).collect();
        ui.p.outline(&[&v], ink(ui.st).0, c.rim, 0.8);
    }
}
fn seats(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let (kept, open, p) = now(st, ui.ctx);
    let how = st.cfg.drawer.look;
    let left = st.cfg.drawer.left;
    if let Some(l) = p.line {
        ui.p.fill(l, 0.0, c.line);
    }
    for s in &p.seats {
        let glow = if how == Tray::Bolhas { s.hit.h / 2.0 } else { 16.0f32.min(s.hit.h / 2.0) };
        let id = match s.who {
            Who::Kept(n) => &kept[n],
            Who::Open(n) => &open[n],
            Who::More => {
                let t = ui.spot(s.hit, "Escolher os apps da gaveta", glow, Act::Open(What::Settings(Page::Drawer)));
                t.tip = Some("Escolher os apps".into());
                if let Some(i) = s.icon {
                    ui.p.icon(g::ADD, i, (i.h * 0.42).max(13.0), c.dim);
                }
                if let Some(n) = s.name {
                    match how {
                        Tray::Lista => ui.text("Escolher apps", n, 13.0, 400, c.dim),
                        Tray::Nomes if left => ui.text("Escolher…", n, 13.0, 400, c.faint),
                        Tray::Nomes => ui.right("Escolher…", n, 13.0, 400, c.faint),
                        _ => ui.center("Escolher", n, 11.5, 400, c.dim),
                    }
                }
                continue;
            }
        };
        if st.drawer_ghost.as_ref().is_some_and(|g| g.0 == *id) {
            // Here it goes when it is let go of.
            let r = s.hit.inset(1.5, 1.5);
            ui.p.fill(r, glow.min(r.h / 2.0), c.accent.alpha(0.20));
            ui.p.stroke(r, glow.min(r.h / 2.0), 2.0, c.accent);
            if let Some(i) = s.icon {
                if id == NEW { ui.p.icon(g::ADD, i, i.h * 0.46, c.accent) } else { folder::icon(ui, id, i.inset(i.w * 0.08, i.h * 0.08)) }
            }
            if let Some(n) = s.name {
                match how {
                    Tray::Lista => ui.text("Soltar aqui", n, 13.5, 600, c.accent),
                    Tray::Nomes if left => ui.text("Soltar aqui", n, 14.0, 600, c.accent),
                    Tray::Nomes => ui.right("Soltar aqui", n, 14.0, 600, c.accent),
                    _ => ui.center("Soltar aqui", n, 11.5, 600, c.accent),
                }
            }
            let t = ui.spot(s.hit, "Soltar aqui", glow, Act::None);
            t.alt = Act::Open(What::Menu(Menu::Drawer(id.clone())));
            t.glow = None;
            continue;
        }
        let name = st.app_name(id);
        let running = st.tasks.iter().any(|t| t.id == *id && !t.windows.is_empty());
        let t = ui.spot(s.hit, &name, glow, if running { Act::App(id.clone()) } else { folder::go(id) });
        t.alt = Act::Open(What::Menu(Menu::Drawer(id.clone())));
        if s.name.is_none() {
            t.tip = Some(name.clone());
        }
        if let Some(i) = s.icon {
            folder::icon(ui, id, i);
            if running && how != Tray::Lista {
                // At the side that looks to the edge.
                let x = if left { s.hit.x + 2.0 } else { s.hit.right() - 2.0 };
                let at = if free(how) { (i.cx(), i.bottom() + 5.0) } else { (x, i.cy()) };
                ui.p.circle(at.0, at.1, 2.2, c.accent);
            }
        }
        if let Some(n) = s.name {
            let col = if running { c.accent } else { c.text };
            match how {
                Tray::Lista => ui.text(&name, n, 13.5, 600, col),
                Tray::Nomes if left => ui.text(&name, n, 14.0, 600, col),
                Tray::Nomes => ui.right(&name, n, 14.0, 600, col),
                _ => ui.center(&name, n, 11.5, 400, c.text),
            }
        }
    }
}

/// A small picture of one of its looks, at the edge of a small screen.
pub fn small(ui: &mut Ui, r: Rect, how: Tray) {
    let (st, c) = (ui.st, ui.c);
    let left = st.cfg.drawer.left;
    let p = plan(how, if how == Tray::Grade { 8 } else { 6 }, 0, 620.0, left, 0);
    let k = ((r.h - 10.0) / p.size.1).min((r.w * 0.62) / p.size.0).min(0.30);
    let (w, h) = (p.size.0 * k, p.size.1 * k);
    let off = gap(how).max(0.0) * k;
    let hang = if how == Tray::Colada { 0.0 } else { off };
    let a = rect(if left { r.x + hang } else { r.right() - w - hang }, r.cy() - h / 2.0, w, h);
    if p.shapes.is_empty() {
        ui.p.fill(a, (smooth_core::drawer::radius(how) * k).min(w / 2.0), c.solid.alpha(0.92 * veil(st)));
        ui.p.stroke(a, (smooth_core::drawer::radius(how) * k).min(w / 2.0), 0.8, c.rim);
    } else {
        shapes(ui, &p, a, k);
    }
    const COLOURS: [u32; 8] = [0x57c878, 0xf0ab47, 0x7a83fa, 0xe86a8a, 0x3fb6e8, 0xb98cf2, 0xf2d15c, 0x5ad1b8];
    for (n, s) in p.seats.iter().filter(|s| s.who != Who::More).enumerate() {
        let to = |q: Rect| rect(a.x + q.x * k, a.y + q.y * k, q.w * k, q.h * k);
        if let Some(i) = s.icon.map(to) {
            ui.p.fill(i, i.h * 0.28, smooth_core::color::rgb(COLOURS[n % COLOURS.len()]));
        }
        if let Some(q) = s.name.map(to) {
            let long = q.w * [0.62, 0.48, 0.70, 0.55][n % 4];
            let x = match how {
                Tray::Lista => q.x,
                Tray::Nomes if left => q.x,
                Tray::Nomes => q.right() - long,
                _ => q.cx() - long / 2.0,
            };
            ui.p.fill(rect(x, q.cy() - 1.1, long, 2.2), 1.1, c.text.alpha(if how == Tray::Nomes { 0.75 } else { 0.45 }));
        }
    }
}
