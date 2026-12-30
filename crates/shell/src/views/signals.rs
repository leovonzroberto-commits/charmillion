//! Wi-Fi and volume on the bar, in many ways to draw them.
use super::battery::twice;
use crate::ui::*;
use smooth_compose::painter::Pen;
use smooth_core::color::{rgb, Color};
use smooth_core::config::{Loud, Waves};
use smooth_core::{rect, Rect};

pub const NET: [(Waves, &str); 8] = [
    (Waves::Padrao, "Do Windows"),
    (Waves::Barras, "Barras"),
    (Waves::Arcos, "Arcos"),
    (Waves::Leque, "Leque"),
    (Waves::Pontos, "Pontos"),
    (Waves::Anel, "Anel"),
    (Waves::Pilha, "Pilha"),
    (Waves::Antena, "Antena"),
];
pub const SOUND: [(Loud, &str); 8] = [
    (Loud::Padrao, "Do Windows"),
    (Loud::Ondas, "Ondas"),
    (Loud::Equalizador, "Equalizador"),
    (Loud::Botao, "Botão"),
    (Loud::Nota, "Nota"),
    (Loud::Caixa, "Caixa"),
    (Loud::Coluna, "Coluna"),
    (Loud::Fone, "Fone"),
];

/// An arc around noon, `half` of a turn to each side.
fn bow(ui: &Ui, x: f32, y: f32, r: f32, w: f32, half: f32, col: Color) {
    ui.p.arc(x, y, r, w, 1.0 - half, 1.0 + half, col);
}
/// Part of a scale that goes from lower left over noon to lower right.
fn scale(ui: &Ui, x: f32, y: f32, r: f32, w: f32, v: f32, col: Color) {
    ui.p.arc(x, y, r, w, 0.62, 0.62 + 0.76 * v, col);
}
fn slash(ui: &Ui, x: f32, y: f32, s: f32, col: Color) {
    let (a, b) = (s * 0.92, s * 0.08);
    let line = [Pen::Line(x - a - b, y - a + b), Pen::Line(x - a + b, y - a - b), Pen::Line(x + a + b, y + a - b), Pen::Line(x + a - b, y + a + b)];
    ui.p.outline(&[&line], col, col, 0.3);
}
/// How good it is, as a colour.
fn grade(ui: &Ui, bars: u8) -> Color {
    match bars {
        0 | 1 => ui.c.bad,
        2 => ui.c.warn,
        _ => ui.c.good,
    }
}

/// `bars`: 0 to 4, or `None` without a connection. `glyph` is that of Windows.
pub fn net(ui: &Ui, r: Rect, h: f32, bars: Option<u8>, glyph: char, k: Waves, tinted: bool) {
    let c = ui.c;
    let n = bars.unwrap_or(0).min(4);
    let (dim, col) = (c.text.alpha(0.24), if tinted { grade(ui, n) } else { c.text });
    let (x, y, s) = (r.cx(), r.cy(), h / 2.0);
    let lit = |at: u8| if at < n { col } else { dim };
    match k {
        Waves::Padrao => return ui.p.icon(glyph, r, h * 0.94, if bars.is_none() { c.dim } else { col }),
        Waves::Barras => {
            let w = h * 0.19;
            for i in 0..4 {
                let tall = h * (0.34 + 0.2 * i as f32);
                ui.p.fill(rect(x - h * 0.47 + i as f32 * h * 0.25, y + h * 0.46 - tall, w, tall), w * 0.4, lit(i));
            }
        }
        Waves::Arcos => {
            let low = y + h * 0.36;
            ui.p.circle(x, low, h * 0.11, lit(0));
            for i in 1..4 {
                bow(ui, x, low, h * (0.02 + 0.25 * i as f32), h * 0.13, 0.125, lit(i));
            }
        }
        Waves::Leque => {
            let fan = |k: f32, col| {
                let low = y + h * 0.42;
                let (w, t) = (h * 0.62 * k, h * 0.62 * k);
                let one = [Pen::Line(x, low), Pen::Line(x - w, low - t), Pen::Curve(x - w * 0.5, low - t * 1.52, x + w * 0.5, low - t * 1.52, x + w, low - t)];
                ui.p.outline(&[&one], col, col, 0.6);
            };
            fan(1.0, dim);
            if n > 0 {
                fan(n as f32 / 4.0, col);
            }
        }
        Waves::Pontos => {
            for i in 0..4 {
                ui.p.circle(x - h * 0.42 + i as f32 * h * 0.28, y, h * (0.075 + 0.022 * i as f32), lit(i));
            }
        }
        Waves::Anel => {
            ui.p.ring(x, y, h * 0.44, h * 0.12, n as f32 / 4.0, col, dim);
            ui.p.circle(x, y, h * 0.16, if n > 0 { col } else { dim });
        }
        Waves::Pilha => {
            for i in 0..4 {
                let w = h * (0.34 + 0.2 * i as f32);
                ui.p.fill(rect(x - w / 2.0, y + h * (0.33 - 0.25 * i as f32), w, h * 0.15), h * 0.075, lit(i));
            }
        }
        Waves::Antena => {
            let top = y - h * 0.12;
            ui.p.fill(rect(x - h * 0.05, top, h * 0.1, h * 0.58), h * 0.05, if n > 0 { col } else { dim });
            ui.p.circle(x, top, h * 0.12, if n > 0 { col } else { dim });
            // Two waves to each side: the inner one first.
            for (i, need) in [(1.0f32, 1u8), (2.0, 3)] {
                let shade = if n > need { col } else { dim };
                let radius = h * (0.08 + 0.18 * i);
                ui.p.arc(x, top, radius, h * 0.1, 0.13, 0.37, shade);
                ui.p.arc(x, top, radius, h * 0.1, 0.63, 0.87, shade);
            }
        }
    }
    if bars.is_none() {
        slash(ui, x, y, s, c.dim);
    }
}

/// `v` from 0 to 1. `glyph` is that of Windows.
pub fn sound(ui: &mut Ui, r: Rect, h: f32, v: f32, muted: bool, glyph: char, k: Loud, tinted: bool) {
    let c = ui.c;
    let (dim, col) = (c.text.alpha(0.24), if muted { c.dim } else if tinted { c.accent } else { c.text });
    let v = if muted { 0.0 } else { v.clamp(0.0, 1.0) };
    let (x, y) = (r.cx(), r.cy());
    let at = |s: f32| move |a: f32, b: f32| Pen::Line(x + a * s, y + b * s);
    let curve = |s: f32| move |a: f32, b: f32, c: f32, d: f32, e: f32, f: f32| Pen::Curve(x + a * s, y + b * s, x + c * s, y + d * s, x + e * s, y + f * s);
    match k {
        Loud::Padrao => return ui.p.icon(glyph, r, h * 0.94, col),
        Loud::Ondas => {
            let l = at(h * 0.5);
            let body = [l(-1.0, -0.36), l(-0.62, -0.36), l(-0.12, -0.82), l(-0.12, 0.82), l(-0.62, 0.36), l(-1.0, 0.36)];
            ui.p.outline(&[&body], col, col, h * 0.07);
            for i in 0..3 {
                let shade = if v > i as f32 / 3.0 + 0.01 { col } else { dim };
                ui.p.arc(x - h * 0.02, y, h * (0.15 + 0.165 * i as f32), h * 0.09, 0.14, 0.36, shade);
            }
        }
        Loud::Equalizador => {
            let w = h * 0.17;
            for (i, part) in [0.55f32, 1.0, 0.72, 0.88].into_iter().enumerate() {
                let (left, all) = (x - h * 0.47 + i as f32 * h * 0.26, h * 0.96);
                ui.p.fill(rect(left, y - all / 2.0, w, all), w / 2.0, dim.alpha(0.13));
                let tall = (all * part * v).max(w);
                ui.p.fill(rect(left, y + all / 2.0 - tall, w, tall), w / 2.0, col);
            }
        }
        Loud::Botao => {
            let low = y + h * 0.04;
            scale(ui, x, low, h * 0.46, h * 0.12, 1.0, dim);
            scale(ui, x, low, h * 0.46, h * 0.12, v, col);
            ui.p.circle(x, low, h * 0.28, col.alpha(0.3));
            let turn = (-0.38 + 0.76 * v) * std::f32::consts::TAU;
            let (sin, cos) = turn.sin_cos();
            ui.p.circle(x + sin * h * 0.16, low - cos * h * 0.16, h * 0.08, col);
        }
        Loud::Nota => {
            let (l, q) = (at(h * 0.5), curve(h * 0.5));
            let all = rect(x - h * 0.6, y - h * 0.56, h * 1.2, h * 1.12);
            let top = all.bottom() - all.h * (0.06 + 0.88 * v);
            let full = rect(all.x, top, all.w, all.bottom() - top);
            let stem = [l(-0.06, -1.0), l(0.14, -1.0), q(0.2, -0.6, 0.85, -0.55, 0.72, 0.12), q(0.6, -0.25, 0.3, -0.3, 0.14, -0.32), l(0.14, 0.62), l(-0.06, 0.62)];
            twice(ui, all, full, col, dim.alpha(0.34), &|ui, i| {
                ui.p.outline(&[&stem], i, i.alpha(0.0), 0.1);
                ui.p.circle(x - h * 0.16, y + h * 0.31, h * 0.2, i);
            });
        }
        Loud::Caixa => {
            let body = rect(x - h * 0.35, y - h * 0.49, h * 0.7, h * 0.98);
            ui.p.stroke(body, h * 0.16, h * 0.085, col);
            ui.p.circle(x, y - h * 0.26, h * 0.075, col);
            ui.p.circle(x, y + h * 0.13, h * 0.22, dim);
            ui.p.circle(x, y + h * 0.13, h * (0.06 + 0.16 * v), col);
        }
        Loud::Coluna => {
            let body = rect(x - h * 0.2, y - h * 0.5, h * 0.4, h);
            ui.p.fill(body, h * 0.2, dim);
            let tall = h * v;
            ui.p.clip(rect(body.x, body.bottom() - tall, body.w, tall));
            ui.p.fill(body, h * 0.2, col);
            ui.p.unclip();
        }
        Loud::Fone => {
            let low = y + h * 0.1;
            bow(ui, x, low, h * 0.42, h * 0.11, 0.25, dim);
            // The band fills from the left ear to the right one.
            ui.p.arc(x, low, h * 0.42, h * 0.11, 0.75, 0.75 + 0.5 * v, col);
            for side in [-1.0, 1.0] {
                ui.p.fill(rect(x + side * h * 0.4 - h * 0.12, low - h * 0.02, h * 0.24, h * 0.42), h * 0.1, col);
            }
        }
    }
    if muted {
        slash(ui, x, y, h / 2.0, if tinted { c.bad } else { rgb(if c.dark { 0xffffff } else { 0x12141a }) });
    }
}
