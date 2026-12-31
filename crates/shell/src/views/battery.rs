//! The battery, in many ways to draw it. Each has a sign that tells how the computer runs: a leaf saves, two bars are
//! balanced, a flame is fast.
use crate::ui::*;
use smooth_compose::painter::Pen;
use smooth_core::color::{rgb, Color};
use smooth_core::config::Cell;
use smooth_core::{rect, Rect};
use smooth_platform::power::{Battery, Mode};

pub const ALL: [(Cell, &str); 18] = [
    (Cell::Lado, "Ao lado"),
    (Cell::Dentro, "Por dentro"),
    (Cell::Pilula, "Pílula"),
    (Cell::Anel, "Anel"),
    (Cell::Esfera, "Esfera"),
    (Cell::Carinha, "Carinha"),
    (Cell::EmPe, "Em pé"),
    (Cell::Degraus, "Degraus"),
    (Cell::Ponteiro, "Ponteiro"),
    (Cell::Simbolo, "Só símbolo"),
    (Cell::Liquida, "Líquida"),
    (Cell::Gota, "Gota"),
    (Cell::Frasco, "Frasco"),
    (Cell::Tubo, "Tubo"),
    (Cell::Lava, "Lava"),
    (Cell::Coracao, "Coração"),
    (Cell::Broto, "Broto"),
    (Cell::Blocos, "Blocos"),
];
/// The sign of the mode stands before it.
fn beside(k: Cell) -> bool {
    matches!(k, Cell::Lado | Cell::EmPe | Cell::Degraus | Cell::Liquida | Cell::Gota | Cell::Frasco | Cell::Tubo | Cell::Lava | Cell::Coracao | Cell::Broto | Cell::Blocos)
}
/// An outline as points close to each other.
fn points(v: &[Pen]) -> Vec<(f32, f32)> {
    let (mut out, mut at) = (vec![], (0.0, 0.0));
    for p in v {
        match *p {
            Pen::Line(x, y) => at = (x, y),
            Pen::Curve(a, b, c, d, x, y) => {
                for n in 1..8 {
                    let t = n as f32 / 8.0;
                    let u = 1.0 - t;
                    let mix = |p: f32, q: f32, r: f32, s: f32| u * u * u * p + 3.0 * u * u * t * q + 3.0 * u * t * t * r + t * t * t * s;
                    out.push((mix(at.0, a, c, x), mix(at.1, b, d, y)));
                }
                at = (x, y);
            }
        }
        out.push(at);
    }
    out
}
/// What a vessel holds: the part of its outline below a surface with waves. `y`: where that is, `high`: the waves,
/// `long`: from one to the next, `turn`: where the first begins, in turns.
pub(super) fn liquid(vessel: &[Pen], y: f32, high: f32, long: f32, turn: f32) -> Vec<Pen> {
    let wave = |x: f32| y + high * ((x / long + turn) * std::f32::consts::TAU).sin();
    // Seen from the surface it is a straight cut.
    let v: Vec<_> = points(vessel).into_iter().map(|(x, y)| (x, y - wave(x))).collect();
    let mut cut: Vec<(f32, f32)> = vec![];
    for (i, a) in v.iter().enumerate() {
        let b = v[(i + 1) % v.len()];
        if a.1 >= 0.0 {
            cut.push(*a);
        }
        if (a.1 >= 0.0) != (b.1 >= 0.0) {
            cut.push((a.0 + (b.0 - a.0) * a.1 / (a.1 - b.1), 0.0));
        }
    }
    let mut out = vec![];
    for (i, a) in cut.iter().enumerate() {
        out.push(Pen::Line(a.0, a.1 + wave(a.0)));
        let b = cut[(i + 1) % cut.len()];
        if a.1.abs() < 1e-3 && b.1.abs() < 1e-3 {
            for n in 1..16 {
                let x = a.0 + (b.0 - a.0) * n as f32 / 16.0;
                out.push(Pen::Line(x, wave(x)));
            }
        }
    }
    out
}
/// A box with round corners as an outline.
pub(super) fn tub(r: Rect, q: f32) -> Vec<Pen> {
    let (q, k) = (q.min(r.w / 2.0).min(r.h / 2.0), q.min(r.w / 2.0).min(r.h / 2.0) * 0.45);
    let (l, t, e, b) = (r.x, r.y, r.right(), r.bottom());
    vec![
        Pen::Line(l + q, t),
        Pen::Line(e - q, t),
        Pen::Curve(e - k, t, e, t + k, e, t + q),
        Pen::Line(e, b - q),
        Pen::Curve(e, b - k, e - k, b, e - q, b),
        Pen::Line(l + q, b),
        Pen::Curve(l + k, b, l, b - k, l, b - q),
        Pen::Line(l, t + q),
        Pen::Curve(l, t + k, l + k, t, l + q, t),
    ]
}
/// Fill a vessel up to `v` of its height; near the ends the surface is calm.
pub(super) fn pour(ui: &Ui, vessel: &[Pen], v: f32, high: f32, col: Color) {
    let p = points(vessel);
    let (l, r, t, b) = p.iter().fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |m, p| (m.0.min(p.0), m.1.max(p.0), m.2.min(p.1), m.3.max(p.1)));
    let v = v.clamp(0.0, 1.0);
    if v <= 0.0 {
        return;
    }
    let one = liquid(vessel, b - (b - t) * v, high * (v * 6.0).min((1.0 - v) * 6.0).min(1.0), r - l, 0.12);
    if one.len() > 2 {
        ui.p.outline(&[&one], col, col.alpha(0.0), 0.1);
    }
}
/// Whether the charge is written in it already.
pub fn tells(k: Cell) -> bool {
    k == Cell::Pilula
}
/// The saver of Windows goes before the mode.
fn shown(b: &Battery, mode: Option<Mode>) -> Option<Mode> {
    if b.saver { Some(Mode::Efficiency) } else { mode }
}
/// How wide it is for its height, with the bolt when it is plugged in.
pub fn width(h: f32, b: &Battery, mode: Option<Mode>, k: Cell) -> f32 {
    let sign = if shown(b, mode).is_some() { 1.1 } else { 0.0 };
    let w = match k {
        Cell::Lado => 1.68 + sign,
        Cell::Dentro => 2.1,
        Cell::Pilula => 1.95 + sign * 0.8,
        Cell::Anel | Cell::Esfera => 1.3,
        Cell::Carinha => 1.9,
        Cell::EmPe => 0.72 + sign,
        Cell::Degraus => 1.36 + sign,
        Cell::Ponteiro => 1.36,
        Cell::Simbolo => 1.2,
        Cell::Liquida => 1.74 + sign,
        Cell::Blocos => 1.68 + sign,
        Cell::Gota => 0.94 + sign,
        Cell::Frasco => 1.06 + sign,
        Cell::Tubo => 0.62 + sign,
        Cell::Lava => 0.78 + sign,
        Cell::Coracao => 1.2 + sign,
        Cell::Broto => 1.0 + sign,
    };
    (h * (w + if b.plugged { 0.6 } else { 0.0 })).round()
}
/// The colour of a mode. Balanced has none of its own.
pub fn tint(ui: &Ui, m: Mode) -> Color {
    match m {
        Mode::Efficiency => ui.c.good,
        Mode::Balanced => ui.c.text,
        Mode::Performance => rgb(if ui.c.dark { 0xfb923c } else { 0xd9480f }),
    }
}
/// Only the sign, `s` from its middle to its edge.
pub fn sign(ui: &Ui, m: Mode, x: f32, y: f32, s: f32, col: Color) {
    let l = |a: f32, b: f32| Pen::Line(x + a * s, y + b * s);
    let q = |a: f32, b: f32, c: f32, d: f32, e: f32, f: f32| Pen::Curve(x + a * s, y + b * s, x + c * s, y + d * s, x + e * s, y + f * s);
    match m {
        Mode::Efficiency => {
            let leaf = [l(-0.62, 0.62), q(-1.05, -0.25, -0.25, -0.98, 0.92, -0.92), q(0.98, 0.25, 0.25, 1.05, -0.62, 0.62)];
            let stem = [l(-1.0, 0.84), l(-0.5, 0.34), l(-0.34, 0.5), l(-0.84, 1.0)];
            ui.p.outline(&[&leaf], col, col, 0.2);
            ui.p.outline(&[&stem], col, col, 0.2);
        }
        Mode::Balanced => {
            for k in [-0.42, 0.42] {
                ui.p.fill(rect(x - 0.8 * s, y + (k - 0.2) * s, 1.6 * s, 0.4 * s), 0.2 * s, col);
            }
        }
        Mode::Performance => {
            let flame = [
                l(0.08, -1.05),
                q(0.16, -0.5, 0.78, -0.25, 0.78, 0.35),
                q(0.78, 0.8, 0.4, 1.05, 0.0, 1.05),
                q(-0.42, 1.05, -0.78, 0.78, -0.78, 0.32),
                q(-0.78, 0.0, -0.58, -0.2, -0.44, -0.42),
                q(-0.36, -0.2, -0.28, -0.12, -0.16, -0.1),
                q(-0.24, -0.5, -0.14, -0.82, 0.08, -1.05),
            ];
            ui.p.outline(&[&flame], col, col, 0.2);
        }
    }
}
/// Ink that can be read on a colour.
fn ink(col: Color) -> Color {
    if col.luminance() > 0.3 { rgb(0x12141a) } else { rgb(0xffffff) }
}
/// Draw the same twice, in one colour where it is full and in another where it is empty. `full` is part of `all`.
pub(super) fn twice(ui: &mut Ui, all: Rect, full: Rect, on: Color, off: Color, draw: &dyn Fn(&Ui, Color)) {
    // What is left of `all` above and to the right of `full`: one of them is empty.
    let above = rect(all.x, all.y, all.w, full.y - all.y);
    let beside = rect(full.right(), all.y, all.right() - full.right(), all.h);
    for (part, col) in [(full, on), (above, off), (beside, off)] {
        if part.w > 0.2 && part.h > 0.2 {
            ui.p.clip(part);
            draw(ui, col);
            ui.p.unclip();
        }
    }
}
/// A lying battery that is filled from the left. Gives the part that is full.
fn case(ui: &Ui, body: Rect, h: f32, v: f32, col: Color, empty: f32) -> Rect {
    let line = ui.c.text.alpha(0.8);
    ui.p.stroke(body, body.h * 0.32, 1.3, line);
    ui.p.fill(rect(body.right() + 1.4, body.cy() - h * 0.13, h * 0.1, h * 0.26), h * 0.05, line);
    let room = body.inset(2.2, 2.2);
    if empty > 0.0 {
        ui.p.fill(room, h * 0.16, col.alpha(empty));
    }
    let full = (room.w * v).max(h * 0.14);
    ui.p.fill(rect(room.x, room.y, full, room.h), (h * 0.16).min(full / 2.0), col);
    rect(body.x, body.y, room.x + full - body.x, body.h)
}
/// Asleep, content, or wide awake; and sad when there is little left.
fn face(ui: &Ui, m: Mode, low: bool, x: f32, y: f32, s: f32, col: Color) {
    let l = |a: f32, b: f32| Pen::Line(x + a * s, y + b * s);
    let q = |a: f32, b: f32, c: f32, d: f32, e: f32, f: f32| Pen::Curve(x + a * s, y + b * s, x + c * s, y + d * s, x + e * s, y + f * s);
    // A bow with some body: down along one curve and back along a flatter one.
    let bow = |cx: f32, cy: f32, w: f32, deep: f32| {
        let one = [l(cx - w, cy), q(cx - w * 0.6, cy + deep, cx + w * 0.6, cy + deep, cx + w, cy), q(cx + w * 0.55, cy + deep * 0.45, cx - w * 0.55, cy + deep * 0.45, cx - w, cy)];
        ui.p.outline(&[&one], col, col, (s * 0.1).max(0.5));
    };
    if low {
        ui.p.circle(x - 0.78 * s, y - 0.25 * s, 0.24 * s, col);
        ui.p.circle(x + 0.78 * s, y - 0.25 * s, 0.24 * s, col);
        return bow(0.0, 0.72, 0.45, -0.55);
    }
    match m {
        Mode::Efficiency => {
            bow(-0.8, -0.3, 0.42, 0.5);
            bow(0.8, -0.3, 0.42, 0.5);
            bow(0.0, 0.42, 0.26, 0.3);
        }
        Mode::Balanced => {
            ui.p.circle(x - 0.78 * s, y - 0.22 * s, 0.24 * s, col);
            ui.p.circle(x + 0.78 * s, y - 0.22 * s, 0.24 * s, col);
            bow(0.0, 0.2, 0.5, 0.65);
        }
        Mode::Performance => {
            ui.p.circle(x - 0.82 * s, y - 0.28 * s, 0.34 * s, col);
            ui.p.circle(x + 0.82 * s, y - 0.28 * s, 0.34 * s, col);
            let mouth = [l(-0.55, 0.16), l(0.55, 0.16), q(0.5, 1.0, -0.5, 1.0, -0.55, 0.16)];
            ui.p.outline(&[&mouth], col, col, 0.2);
        }
    }
}
/// The battery at the middle of `r`; `h` is the height of the icons beside it.
pub fn draw(ui: &mut Ui, r: Rect, h: f32, b: &Battery, mode: Option<Mode>, k: Cell) {
    let c = ui.c;
    let v = b.percent as f32 / 100.0;
    let low = b.percent <= 10 && !b.plugged;
    let mut r = r.center(width(h, b, mode, k), h);
    let mode = shown(b, mode);
    let own = mode.map_or(c.text, |m| tint(ui, m));
    let col = if low { c.bad } else { own };
    if b.plugged {
        let q = r.cut_right(h * 0.6);
        ui.p.icon(g::BOLT, rect(q.right() - h * 0.56, q.y, h * 0.56, h), h * 0.66, c.text);
    }
    if let (true, Some(m)) = (beside(k), mode) {
        let at = r.cut_left(h * 1.1);
        sign(ui, m, at.x + h * 0.48, at.cy(), h * 0.46, own);
    }
    let y = r.cy();
    match k {
        Cell::Lado => {
            // A little lower than the sign, as the other icons are.
            let tall = h * 0.76;
            case(ui, rect(r.x + 0.7, y - tall / 2.0, h * 1.44, tall), h, v, col, 0.0);
        }
        Cell::Carinha => {
            // All of it has its colour: half a face is none. The charge stands beside it.
            let tall = h * 1.08;
            let body = rect(r.x + 0.7, y - tall / 2.0, r.w - h * 0.2 - 2.0, tall);
            case(ui, body, h, 1.0, col, 0.0);
            face(ui, mode.unwrap_or(Mode::Balanced), low, body.cx(), y, h * 0.42, ink(col));
        }
        Cell::Dentro => {
            let tall = h * 1.12;
            let body = rect(r.x + 0.7, y - tall / 2.0, r.w - h * 0.2 - 2.0, tall);
            let full = case(ui, body, h, v, col, 0.2);
            let (cx, cy) = (body.cx(), body.cy());
            if let Some(m) = mode {
                twice(ui, body, full, ink(col), col, &|ui, i| sign(ui, m, cx, cy, h * 0.37, i));
            }
        }
        Cell::Pilula => {
            let tall = h * 1.2;
            let mut q = rect(r.x, y - tall / 2.0, r.w, tall);
            ui.p.fill(q, tall / 2.0, col.alpha(0.24));
            ui.p.clip(rect(q.x, q.y, q.w * v, q.h));
            ui.p.fill(q, tall / 2.0, col);
            ui.p.unclip();
            let (all, full) = (q, rect(q.x, q.y, q.w * v, q.h));
            let text = b.percent.to_string();
            let at = mode.map(|m| (m, q.cut_left(h * 1.12)));
            let on = ink(col);
            twice(ui, all, full, on, c.text, &|ui, i| {
                if let Some((m, a)) = at {
                    sign(ui, m, a.x + h * 0.72, y, h * 0.36, i);
                }
                ui.center(&text, rect(q.x, q.y, q.w - if at.is_some() { h * 0.22 } else { 0.0 }, q.h), h * 0.72, 600, i);
            });
        }
        Cell::Anel => {
            let s = h * 0.58;
            ui.p.ring(r.x + h * 0.65, y, s, h * 0.135, v, col, c.text.alpha(0.22));
            if let Some(m) = mode {
                sign(ui, m, r.x + h * 0.65, y, h * 0.31, own);
            }
        }
        Cell::Esfera => {
            let (x, s) = (r.x + h * 0.65, h * 0.6);
            ui.p.circle(x, y, s, col.alpha(0.24));
            let all = rect(x - s, y - s, s * 2.0, s * 2.0);
            let top = all.bottom() - all.h * v;
            let full = rect(all.x, top, all.w, all.bottom() - top);
            ui.p.clip(full);
            ui.p.circle(x, y, s, col);
            ui.p.unclip();
            ui.p.stroke(all, s, 1.2, col);
            if let Some(m) = mode {
                twice(ui, all, full, ink(col), c.text, &|ui, i| sign(ui, m, x, y, h * 0.36, i));
            }
        }
        Cell::EmPe => {
            let line = c.text.alpha(0.8);
            let body = rect(r.x + 0.7, y - h * 0.44, h * 0.62, h * 0.98);
            ui.p.fill(rect(body.cx() - h * 0.12, body.y - h * 0.14, h * 0.24, h * 0.1), h * 0.04, line);
            ui.p.stroke(body, h * 0.2, 1.3, line);
            let room = body.inset(2.1, 2.1);
            let full = (room.h * v).max(h * 0.12);
            ui.p.fill(rect(room.x, room.bottom() - full, room.w, full), (h * 0.1).min(full / 2.0), col);
        }
        Cell::Degraus => {
            let w = h * 0.19;
            for n in 0..5 {
                let tall = h * (0.32 + 0.155 * n as f32);
                let full = b.percent as usize > n * 20 + 4 || n == 0;
                ui.p.fill(rect(r.x + n as f32 * (w + h * 0.085), y + h * 0.47 - tall, w, tall), w * 0.4, if full { col } else { c.text.alpha(0.22) });
            }
        }
        Cell::Ponteiro => {
            // The scale is the charge, the needle is the mode.
            let (x, y, s) = (r.x + h * 0.68, y + h * 0.1, h * 0.6);
            let arc = |from: f32, to: f32, col| ui.p.arc(x, y, s, h * 0.15, from, to, col);
            // From lower left over the top to lower right.
            arc(0.68, 1.32, c.text.alpha(0.22));
            arc(0.68, 0.68 + 0.64 * v, col);
            let turn = match mode {
                Some(Mode::Efficiency) => -0.2,
                Some(Mode::Performance) => 0.2,
                _ => 0.0f32,
            } * std::f32::consts::TAU;
            let (sin, cos) = turn.sin_cos();
            let (tip, side) = (s * 0.72, h * 0.1);
            let needle = [Pen::Line(x + sin * tip, y - cos * tip), Pen::Line(x + cos * side, y + sin * side), Pen::Line(x - cos * side, y - sin * side)];
            ui.p.outline(&[&needle], own, own, 0.8);
            ui.p.circle(x, y, h * 0.14, own);
        }
        Cell::Simbolo => {
            let (x, s, m) = (r.x + h * 0.6, h * 0.6, mode.unwrap_or(Mode::Balanced));
            let all = rect(x - s * 1.1, y - s * 1.1, s * 2.2, s * 2.2);
            let top = all.bottom() - all.h * (0.04 + 0.92 * v);
            twice(ui, all, rect(all.x, top, all.w, all.bottom() - top), col, own.alpha(0.3), &|ui, i| sign(ui, m, x, y, s, i));
        }
        Cell::Liquida => {
            let line = c.text.alpha(0.8);
            let tall = h * 0.92;
            let body = rect(r.x + 0.7, y - tall / 2.0, h * 1.48, tall);
            ui.p.stroke(body, tall * 0.36, 1.3, line);
            ui.p.fill(rect(body.right() + 1.4, y - h * 0.15, h * 0.1, h * 0.3), h * 0.05, line);
            let room = tub(body.inset(2.0, 2.0), tall * 0.26);
            // A paler wave behind the other one.
            let q = body.inset(2.0, 2.0);
            let back = liquid(&room, q.bottom() - q.h * (0.08 + 0.84 * v), h * 0.09, q.w, 0.62);
            if back.len() > 2 {
                ui.p.outline(&[&back], col.alpha(0.45), col.alpha(0.0), 0.1);
            }
            pour(ui, &room, 0.08 + 0.84 * v, h * 0.09, col);
            if v > 0.35 {
                ui.p.circle(q.x + q.w * 0.30, q.bottom() - q.h * 0.24, h * 0.055, ink(col).alpha(0.55));
                ui.p.circle(q.x + q.w * 0.62, q.bottom() - q.h * 0.16, h * 0.04, ink(col).alpha(0.55));
            }
        }
        Cell::Gota | Cell::Coracao => {
            let s = h * 0.54;
            let x = r.x + if k == Cell::Gota { h * 0.46 } else { h * 0.6 };
            let l = |a: f32, b: f32| Pen::Line(x + a * s, y + b * s);
            let q = |a: f32, b: f32, c: f32, d: f32, e: f32, f: f32| Pen::Curve(x + a * s, y + b * s, x + c * s, y + d * s, x + e * s, y + f * s);
            let one = if k == Cell::Gota {
                vec![l(0.0, -1.12), q(0.22, -0.62, 0.8, -0.1, 0.8, 0.34), q(0.8, 0.78, 0.44, 1.08, 0.0, 1.08), q(-0.44, 1.08, -0.8, 0.78, -0.8, 0.34), q(-0.8, -0.1, -0.22, -0.62, 0.0, -1.12)]
            } else {
                vec![l(0.0, 1.0), q(-0.5, 0.62, -1.08, 0.2, -1.08, -0.34), q(-1.08, -0.78, -0.8, -0.98, -0.54, -0.98), q(-0.28, -0.98, -0.08, -0.82, 0.0, -0.58), q(0.08, -0.82, 0.28, -0.98, 0.54, -0.98), q(0.8, -0.98, 1.08, -0.78, 1.08, -0.34), q(1.08, 0.2, 0.5, 0.62, 0.0, 1.0)]
            };
            ui.p.outline(&[&one], col.alpha(0.26), col.alpha(0.0), 0.1);
            pour(ui, &one, 0.06 + 0.9 * v, h * 0.06, col);
        }
        Cell::Frasco => {
            let (x, s, line) = (r.x + h * 0.53, h * 0.54, c.text.alpha(0.8));
            let l = |a: f32, b: f32| Pen::Line(x + a * s, y + b * s);
            let q = |a: f32, b: f32, c: f32, d: f32, e: f32, f: f32| Pen::Curve(x + a * s, y + b * s, x + c * s, y + d * s, x + e * s, y + f * s);
            let one = [l(-0.3, -0.92), l(0.3, -0.92), l(0.3, -0.32), l(0.86, 0.62), q(1.02, 0.9, 0.86, 1.04, 0.64, 1.04), l(-0.64, 1.04), q(-0.86, 1.04, -1.02, 0.9, -0.86, 0.62), l(-0.3, -0.32)];
            // The neck is narrow, so what is in it counts for little.
            pour(ui, &one, 0.1 + 0.72 * v, h * 0.06, col);
            ui.p.outline(&[&one], line.alpha(0.0), line, 1.2);
            ui.p.fill(rect(x - 0.48 * s, y - 1.1 * s, 0.96 * s, 0.2 * s), 0.1 * s, line);
        }
        Cell::Tubo => {
            let line = c.text.alpha(0.8);
            let body = rect(r.x + h * 0.08, y - h * 0.46, h * 0.46, h * 1.02);
            let one = [
                Pen::Line(body.x, body.y),
                Pen::Line(body.right(), body.y),
                Pen::Line(body.right(), body.bottom() - body.w / 2.0),
                Pen::Curve(body.right(), body.bottom() - body.w * 0.22, body.cx() + body.w * 0.28, body.bottom(), body.cx(), body.bottom()),
                Pen::Curve(body.cx() - body.w * 0.28, body.bottom(), body.x, body.bottom() - body.w * 0.22, body.x, body.bottom() - body.w / 2.0),
            ];
            pour(ui, &one, 0.1 + 0.82 * v, h * 0.05, col);
            ui.p.outline(&[&one], line.alpha(0.0), line, 1.2);
            ui.p.fill(rect(body.x - h * 0.08, body.y - h * 0.08, body.w + h * 0.16, h * 0.12), h * 0.05, line);
        }
        Cell::Lava => {
            let (x, line) = (r.x + h * 0.38, c.text.alpha(0.8));
            let l = |a: f32, b: f32| Pen::Line(x + a * h, y + b * h);
            let q = |a: f32, b: f32, c: f32, d: f32, e: f32, f: f32| Pen::Curve(x + a * h, y + b * h, x + c * h, y + d * h, x + e * h, y + f * h);
            let glass = [l(-0.13, -0.42), l(0.13, -0.42), q(0.22, -0.1, 0.3, 0.05, 0.24, 0.28), l(-0.24, 0.28), q(-0.3, 0.05, -0.22, -0.1, -0.13, -0.42)];
            ui.p.outline(&[&glass], col.alpha(0.26), col.alpha(0.0), 0.1);
            pour(ui, &glass, 0.14 + 0.46 * v, h * 0.05, col);
            // The more there is, the higher it rises.
            for (need, dx, dy, s) in [(0.2, 0.03, 0.02, 0.075), (0.5, -0.05, -0.14, 0.07), (0.8, 0.02, -0.3, 0.055)] {
                if v >= need {
                    ui.p.circle(x + dx * h, y + dy * h, s * h, col);
                }
            }
            ui.p.fill(rect(x - 0.12 * h, y - 0.54 * h, 0.24 * h, 0.12 * h), 0.04 * h, line);
            ui.p.outline(&[&[l(-0.24, 0.33), l(0.24, 0.33), l(0.17, 0.55), l(-0.17, 0.55)]], line, line, 0.8);
        }
        Cell::Broto => {
            let (x, line) = (r.x + h * 0.5, c.text.alpha(0.8));
            let l = |a: f32, b: f32| Pen::Line(x + a * h, y + b * h);
            ui.p.outline(&[&[l(-0.27, 0.26), l(0.27, 0.26), l(0.19, 0.56), l(-0.19, 0.56)]], line, line, 1.0);
            let off = c.text.alpha(0.24);
            let up = 0.2 - 0.62 * v.max(0.12);
            ui.p.fill(rect(x - 0.04 * h, y - 0.42 * h, 0.08 * h, 0.64 * h), 0.04 * h, off);
            ui.p.fill(rect(x - 0.04 * h, y + up * h, 0.08 * h, (0.22 - up) * h), 0.04 * h, col);
            // A leaf for each fifth, one side after the other.
            for n in 0..5 {
                let (at, side) = (0.14 - 0.14 * n as f32, if n % 2 == 0 { 1.0 } else { -1.0 });
                let lit = if b.percent as usize > n * 20 + 4 || n == 0 { col } else { off };
                let q = |a: f32, b: f32, c: f32, d: f32, e: f32, f: f32| Pen::Curve(x + side * a * h, y + (at + b) * h, x + side * c * h, y + (at + d) * h, x + side * e * h, y + (at + f) * h);
                let leaf = [Pen::Line(x, y + at * h), q(0.06, -0.2, 0.3, -0.26, 0.44, -0.2), q(0.42, -0.02, 0.2, 0.06, 0.0, 0.0)];
                ui.p.outline(&[&leaf], lit, lit, 0.2);
            }
        }
        Cell::Blocos => {
            let line = c.text.alpha(0.8);
            let tall = h * 0.76;
            let body = rect(r.x + 0.7, y - tall / 2.0, h * 1.44, tall);
            ui.p.stroke(body, tall * 0.26, 1.3, line);
            ui.p.fill(rect(body.right() + 1.4, y - h * 0.13, h * 0.1, h * 0.26), h * 0.05, line);
            for (n, q) in body.inset(2.6, 2.6).columns(4, 1.6).into_iter().enumerate() {
                let full = b.percent as usize > n * 25 + 6 || n == 0;
                ui.p.fill(q, h * 0.07, if full { col } else { c.text.alpha(0.16) });
            }
        }
    }
}
