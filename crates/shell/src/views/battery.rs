//! The battery, in many ways to draw it. Each has a sign that tells how the computer runs: a leaf saves, two bars are
//! balanced, a flame is fast.
use crate::ui::*;
use smooth_compose::painter::Pen;
use smooth_core::color::{rgb, Color};
use smooth_core::config::Cell;
use smooth_core::{rect, Rect};
use smooth_platform::power::{Battery, Mode};

pub const ALL: [(Cell, &str); 10] = [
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
];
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
    if let (Cell::Lado | Cell::EmPe | Cell::Degraus, Some(m)) = (k, mode) {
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
    }
}
