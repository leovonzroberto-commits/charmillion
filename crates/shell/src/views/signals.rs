//! Wi-Fi and volume on the bar, in many ways to draw them.
use super::battery::{pour, tub, twice};
use crate::ui::*;
use smooth_compose::painter::Pen;
use smooth_core::color::{rgb, Color};
use smooth_core::config::{Loud, Waves};
use smooth_core::{rect, Rect};

pub const NET: [(Waves, &str); 18] = [
    (Waves::Padrao, "Windows"),
    (Waves::Barras, "Barras"),
    (Waves::Arcos, "Arcos"),
    (Waves::Leque, "Leque"),
    (Waves::Pontos, "Pontos"),
    (Waves::Anel, "Anel"),
    (Waves::Pilha, "Pilha"),
    (Waves::Antena, "Antena"),
    (Waves::Liquido, "Líquido"),
    (Waves::Triangulo, "Triângulo"),
    (Waves::Radar, "Radar"),
    (Waves::Globo, "Globo"),
    (Waves::Roteador, "Roteador"),
    (Waves::Satelite, "Satélite"),
    (Waves::Onda, "Onda"),
    (Waves::Losango, "Losango"),
    (Waves::Petalas, "Pétalas"),
    (Waves::Setas, "Setas"),
];
pub const SOUND: [(Loud, &str); 18] = [
    (Loud::Padrao, "Windows"),
    (Loud::Ondas, "Ondas"),
    (Loud::Equalizador, "Equalizador"),
    (Loud::Botao, "Botão"),
    (Loud::Nota, "Nota"),
    (Loud::Caixa, "Caixa"),
    (Loud::Coluna, "Coluna"),
    (Loud::Fone, "Fone"),
    (Loud::Liquido, "Líquido"),
    (Loud::Cunha, "Cunha"),
    (Loud::Pulso, "Pulso"),
    (Loud::Disco, "Disco"),
    (Loud::Megafone, "Megafone"),
    (Loud::Teclas, "Teclas"),
    (Loud::Radio, "Rádio"),
    (Loud::Fita, "Fita"),
    (Loud::Linha, "Linha"),
    (Loud::Pontos, "Pontos"),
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
/// A line through points, `w` thick, from left to right.
fn thread(v: &[(f32, f32)], w: f32) -> Vec<Pen> {
    let side = |d: f32| v.iter().map(move |p| Pen::Line(p.0, p.1 + d));
    side(-w / 2.0).chain(side(w / 2.0).rev()).collect()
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
pub fn net(ui: &mut Ui, r: Rect, h: f32, bars: Option<u8>, glyph: char, k: Waves, tinted: bool) {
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
        Waves::Liquido => {
            let q = rect(x - h * 0.47, y - h * 0.47, h * 0.94, h * 0.94);
            ui.p.circle(x, y, h * 0.5, dim);
            pour(ui, &tub(q, q.w), n as f32 * 0.19, h * 0.07, col);
            ui.p.stroke(rect(x - h * 0.5, y - h * 0.5, h, h), h * 0.5, 1.2, if n > 0 { col } else { dim });
        }
        Waves::Triangulo => {
            let (l, w, low) = (x - h * 0.5, h, y + h * 0.44);
            let all = rect(l - 1.0, y - h * 0.6, w + 2.0, h * 1.2);
            let one = [Pen::Line(l, low), Pen::Line(l + w, low), Pen::Line(l + w, y - h * 0.46)];
            twice(ui, all, rect(all.x, all.y, all.w * n as f32 / 4.0, all.h), col, dim, &|ui, i| ui.p.outline(&[&one], i, i.alpha(0.0), 0.1));
        }
        Waves::Radar => {
            let on = if n > 0 { col } else { dim };
            ui.p.stroke(rect(x - h * 0.48, y - h * 0.48, h * 0.96, h * 0.96), h * 0.48, h * 0.08, on);
            // The beam, from the middle to one o'clock.
            let s = h * 0.44;
            let beam = [Pen::Line(x, y), Pen::Line(x, y - s), Pen::Curve(x + s * 0.4, y - s, x + s * 0.76, y - s * 0.76, x + s * 0.92, y - s * 0.34)];
            ui.p.outline(&[&beam], on.alpha(on.a * 0.5), on.alpha(0.0), 0.1);
            for (i, (dx, dy)) in [(0.0, 0.0), (-0.2, 0.12), (0.14, 0.22), (-0.14, -0.22)].into_iter().enumerate() {
                ui.p.circle(x + dx * h, y + dy * h, h * 0.075, lit(i as u8));
            }
        }
        Waves::Globo => {
            let s = h * 0.47;
            let all = rect(x - h * 0.6, y - h * 0.6, h * 1.2, h * 1.2);
            let up = h * (0.12 + 0.24 * n as f32);
            twice(ui, all, rect(all.x, all.bottom() - up, all.w, if n > 0 { up } else { 0.0 }), col, dim, &|ui, i| {
                let w = h * 0.075;
                ui.p.stroke(rect(x - s, y - s, s * 2.0, s * 2.0), s, w, i);
                ui.p.stroke(rect(x - s * 0.42, y - s, s * 0.84, s * 2.0), s * 0.42, w, i);
                ui.p.fill(rect(x - s, y - w / 2.0, s * 2.0, w), 0.0, i);
            });
        }
        Waves::Roteador => {
            let on = if n > 0 { col } else { dim };
            for side in [-1.0f32, 1.0] {
                ui.p.fill(rect(x + side * h * 0.3 - h * 0.045, y - h * 0.46, h * 0.09, h * 0.6), h * 0.045, on);
                ui.p.circle(x + side * h * 0.3, y - h * 0.44, h * 0.085, on);
            }
            let body = rect(x - h * 0.52, y + h * 0.06, h * 1.04, h * 0.4);
            ui.p.stroke(body, h * 0.12, h * 0.08, on);
            (0..4).for_each(|i| ui.p.circle(x - h * 0.27 + i as f32 * h * 0.18, body.cy(), h * 0.055, lit(i)));
        }
        Waves::Satelite => {
            let l = |a: f32, b: f32| Pen::Line(x + a * h, y + b * h);
            let on = if n > 0 { col } else { dim };
            let dish = [l(-0.46, -0.2), l(0.2, 0.46), Pen::Curve(x - h * 0.06, y + h * 0.62, x - h * 0.62, y + h * 0.06, x - h * 0.46, y - h * 0.2)];
            ui.p.outline(&[&dish], on, on, h * 0.05);
            ui.p.circle(x + h * 0.0, y + h * 0.0, h * 0.075, on);
            for i in 1..4u8 {
                ui.p.arc(x, y, h * (0.02 + 0.155 * i as f32), h * 0.085, 0.03, 0.22, lit(i));
            }
        }
        Waves::Onda => {
            let v: Vec<_> = (0..=36).map(|i| i as f32 / 36.0).map(|t| (x + h * (t - 0.5) * 1.12, y - (t * std::f32::consts::TAU * 2.0).sin() * h * (0.14 + 0.26 * t))).collect();
            let one = thread(&v, h * 0.17);
            let all = rect(x - h * 0.6, y - h * 0.6, h * 1.2, h * 1.2);
            twice(ui, all, rect(all.x, all.y, all.w * n as f32 / 4.0, all.h), col, dim, &|ui, i| ui.p.outline(&[&one], i, i, h * 0.03));
        }
        Waves::Losango => {
            for (i, (dx, dy)) in [(0.0, 0.29), (-0.29, 0.0), (0.29, 0.0), (0.0, -0.29)].into_iter().enumerate() {
                let (a, b, s) = (x + dx * h, y + dy * h, h * 0.2);
                let one = [Pen::Line(a, b - s), Pen::Line(a + s, b), Pen::Line(a, b + s), Pen::Line(a - s, b)];
                ui.p.outline(&[&one], lit(i as u8), lit(i as u8), h * 0.05);
            }
        }
        Waves::Petalas => {
            for (i, (dx, dy)) in [(0.0f32, -1.0f32), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)].into_iter().enumerate() {
                // Out along its axis, and round on both sides of it.
                let at = |along: f32, across: f32| (x + (dx * along - dy * across) * h, y + (dy * along + dx * across) * h);
                let (a, b, c1, d) = (at(0.1, 0.0), at(0.56, 0.0), at(0.24, 0.27), at(0.52, 0.23));
                let (e, g) = (at(0.52, -0.23), at(0.24, -0.27));
                let one = [Pen::Line(a.0, a.1), Pen::Curve(c1.0, c1.1, d.0, d.1, b.0, b.1), Pen::Curve(e.0, e.1, g.0, g.1, a.0, a.1)];
                ui.p.outline(&[&one], lit(i as u8), lit(i as u8), h * 0.02);
            }
        }
        Waves::Setas => {
            for i in 0..4u8 {
                let b = y + h * (0.42 - 0.25 * i as f32);
                let one = [Pen::Line(x - h * 0.4, b), Pen::Line(x, b - h * 0.27), Pen::Line(x + h * 0.4, b), Pen::Line(x + h * 0.4, b + h * 0.07), Pen::Line(x, b - h * 0.18), Pen::Line(x - h * 0.4, b + h * 0.07)];
                ui.p.outline(&[&one], lit(i), lit(i), h * 0.05);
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
        Loud::Liquido => {
            let l = at(h * 0.5);
            let q = curve(h * 0.5);
            let glass = [l(-0.74, -0.9), l(0.74, -0.9), l(0.56, 0.72), q(0.52, 0.94, 0.42, 1.0, 0.3, 1.0), l(-0.3, 1.0), q(-0.42, 1.0, -0.52, 0.94, -0.56, 0.72)];
            ui.p.outline(&[&glass], dim.alpha(0.12), dim.alpha(0.0), 0.1);
            pour(ui, &glass, 0.9 * v, h * 0.07, col);
            ui.p.outline(&[&glass], col.alpha(0.0), col, 1.2);
        }
        Loud::Cunha => {
            let (l, w, mid) = (x - h * 0.55, h * 1.1, y);
            let all = rect(l - 1.0, y - h * 0.6, w + 2.0, h * 1.2);
            let one = [Pen::Line(l, mid - h * 0.05), Pen::Line(l + w, mid - h * 0.4), Pen::Line(l + w, mid + h * 0.4), Pen::Line(l, mid + h * 0.05)];
            twice(ui, all, rect(all.x, all.y, all.w * v, all.h), col, dim, &|ui, i| ui.p.outline(&[&one], i, i, h * 0.06));
        }
        Loud::Pulso => {
            let w = h * 0.13;
            for (i, part) in [0.42f32, 0.78, 1.0, 0.62, 0.34].into_iter().enumerate() {
                let left = x - h * 0.49 + i as f32 * h * 0.212;
                let tall = (h * 1.04 * part * (0.2 + 0.8 * v)).max(w);
                ui.p.fill(rect(left, y - tall / 2.0, w, tall), w / 2.0, if v > 0.0 { col } else { dim });
            }
        }
        Loud::Disco => {
            ui.p.circle(x, y, h * 0.42, dim);
            ui.p.ring(x, y, h * 0.47, h * 0.09, v, col, dim);
            ui.p.stroke(rect(x - h * 0.29, y - h * 0.29, h * 0.58, h * 0.58), h * 0.29, 0.8, dim);
            ui.p.circle(x, y, h * 0.15, col);
        }
        Loud::Megafone => {
            let l = at(h * 0.5);
            let horn = [l(-0.92, -0.26), l(-0.5, -0.3), l(0.24, -0.84), l(0.24, 0.84), l(-0.5, 0.3), l(-0.92, 0.26)];
            ui.p.outline(&[&horn], col, col, h * 0.07);
            ui.p.outline(&[&[l(-0.68, 0.3), l(-0.36, 0.38), l(-0.3, 0.94), l(-0.58, 0.94)]], col, col, h * 0.05);
            for i in 0..2 {
                let shade = if v > i as f32 / 2.0 + 0.01 { col } else { dim };
                ui.p.arc(x + h * 0.08, y, h * (0.24 + 0.18 * i as f32), h * 0.09, 0.15, 0.35, shade);
            }
        }
        Loud::Teclas => {
            let (l, w) = (x - h * 0.55, h * 0.2);
            for i in 0..5 {
                let on = v * 5.0 > i as f32 + 0.05;
                ui.p.fill(rect(l + i as f32 * h * 0.225, y - h * 0.45, w, h * 0.9), h * 0.05, if on { col } else { dim });
            }
            let black = if c.dark { rgb(0x14161d) } else { rgb(0xf4f4f7) };
            for i in [0, 1, 3] {
                ui.p.fill(rect(l + (i as f32 + 1.0) * h * 0.225 - h * 0.083, y - h * 0.47, h * 0.14, h * 0.5), h * 0.03, black);
            }
        }
        Loud::Radio => {
            let body = rect(x - h * 0.54, y - h * 0.2, h * 1.08, h * 0.68);
            ui.p.stroke(body, h * 0.12, h * 0.08, col);
            let l = at(h);
            ui.p.outline(&[&[l(-0.36, -0.24), l(0.34, -0.55), l(-0.36, -0.24)]], col, col, h * 0.07);
            ui.p.circle(x - h * 0.24, body.cy(), h * 0.17, col);
            // The needle of its scale.
            let scale = rect(x + h * 0.04, body.cy() - h * 0.15, h * 0.38, h * 0.3);
            ui.p.fill(rect(scale.x, scale.cy() - h * 0.03, scale.w, h * 0.06), h * 0.03, dim);
            ui.p.fill(rect(scale.x + (scale.w - h * 0.08) * v, scale.y, h * 0.08, scale.h), h * 0.03, col);
        }
        Loud::Fita => {
            let body = rect(x - h * 0.58, y - h * 0.4, h * 1.16, h * 0.8);
            ui.p.stroke(body, h * 0.13, h * 0.08, col);
            // The tape goes from one reel to the other.
            for (side, full) in [(-1.0f32, 1.0 - v), (1.0, v)] {
                ui.p.circle(x + side * h * 0.25, y - h * 0.06, h * (0.09 + 0.11 * full), if full > 0.0 { col } else { dim });
                ui.p.circle(x + side * h * 0.25, y - h * 0.06, h * 0.045, if c.dark { rgb(0x14161d) } else { rgb(0xf4f4f7) });
            }
            ui.p.fill(rect(x - h * 0.26, y + h * 0.24, h * 0.52, h * 0.08), h * 0.04, dim);
        }
        Loud::Linha => {
            let line = rect(x - h * 0.55, y - h * 0.06, h * 1.1, h * 0.12);
            ui.p.fill(line, h * 0.06, dim);
            ui.p.fill(rect(line.x, line.y, (line.w * v).max(h * 0.12), line.h), h * 0.06, col);
            ui.p.circle(line.x + h * 0.2 + (line.w - h * 0.4) * v, y, h * 0.22, col);
        }
        Loud::Pontos => {
            for i in 0..8 {
                let t = (-0.36 + 0.72 * i as f32 / 7.0) * std::f32::consts::TAU;
                let on = v * 8.0 > i as f32 + 0.05;
                ui.p.circle(x + t.sin() * h * 0.42, y + h * 0.04 - t.cos() * h * 0.42, h * (0.055 + 0.006 * i as f32), if on { col } else { dim });
            }
            ui.p.circle(x, y + h * 0.04, h * 0.14, col);
        }
    }
    if muted {
        slash(ui, x, y, h / 2.0, if tinted { c.bad } else { rgb(if c.dark { 0xffffff } else { 0x12141a }) });
    }
}
