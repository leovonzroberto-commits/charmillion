//! A look into a file without opening it.
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::{rect, Rect};

const LINE: f32 = 27.0;
const NUMBER: f32 = 42.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (980.0f32.min(ctx.w - 40.0), 720.0f32.min(ctx.h - 110.0))
}
/// How wide each column has to be.
fn columns(ui: &Ui, t: &smooth_core::office::Table) -> Vec<f32> {
    let n = t.rows.iter().map(Vec::len).max().unwrap_or(0);
    (0..n).map(|c| t.rows.iter().take(60).filter_map(|r| r.get(c)).map(|s| if s.is_empty() { 0.0 } else { ui.p.measure(s, 12.5, 600) }).fold(0.0, f32::max).clamp(34.0, 250.0) + 20.0).collect()
}
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(p) = &st.peek else { return };
    let mut a = ui.p.area().inset(20.0, 16.0);
    let mut head = a.cut_top(38.0);
    ui.frame_keys(&mut head, What::Peek);
    head.cut_right(8.0);
    ui.button(head.cut_right(96.0).inset(0.0, 2.0), None, "Abrir", Kind::Primary, if p.folder { Act::Files(p.path.clone()) } else { Act::Url(p.path.clone()) });
    head.cut_right(12.0);
    ui.picture(&IconRef::File(p.path.clone()), head.cut_left(34.0).center(32.0, 32.0));
    head.cut_left(12.0);
    ui.text(&p.name, rect(head.x, head.y, head.w, 21.0), 15.0, 600, c.text);
    let mut about = vec![smooth_core::files::kind(&p.name, p.folder).to_string()];
    if !p.folder {
        about.push(bytes(p.size));
    }
    if p.time > 0 {
        let d = smooth_core::date::Date::of(p.time);
        about.push(format!("{:02}/{:02}/{} {}", d.d, d.m, d.y, st.clock(smooth_core::date::minutes(p.time))));
    }
    ui.text(&about.join("  ·  "), rect(head.x, head.y + 21.0, head.w, 17.0), 12.0, 400, c.dim);
    a.cut_top(12.0);
    let mut foot = a.cut_bottom(34.0);
    a.cut_bottom(10.0);
    if p.all.len() > 1 {
        let at = p.all.iter().position(|x| *x == p.path).unwrap_or(0);
        ui.icon_button(foot.cut_right(36.0).center(34.0, 34.0), g::RIGHT, "Próximo arquivo", Act::PeekNext(1));
        ui.icon_button(foot.cut_right(36.0).center(34.0, 34.0), g::LEFT, "Arquivo anterior", Act::PeekNext(-1));
        ui.right(&format!("{} de {}", at + 1, p.all.len()), foot.cut_right(100.0).inset(8.0, 0.0), 12.5, 400, c.dim);
    }
    match &p.look {
        Look::Sheet(t) if t.names.len() > 1 => {
            // The sheets, like at the foot of Excel.
            for (n, name) in t.names.iter().enumerate() {
                let w = ui.p.measure(name, 12.5, 600).min(170.0) + 26.0;
                if w + 6.0 > foot.w {
                    break;
                }
                ui.button(foot.cut_left(w).inset(0.0, 2.0), None, name, if n == t.at { Kind::Primary } else { Kind::Normal }, Act::PeekPage(n as u32));
                foot.cut_left(6.0);
            }
        }
        _ if p.pages > 1 => {
            ui.icon_button(foot.cut_left(36.0).center(34.0, 34.0), g::UP, "Página anterior", Act::PeekPage(p.page.saturating_sub(1)));
            ui.icon_button(foot.cut_left(36.0).center(34.0, 34.0), g::DOWN, "Próxima página", Act::PeekPage((p.page + 1).min(p.pages - 1)));
            ui.text(&format!("Página {} de {}", p.page + 1, p.pages), foot.inset(8.0, 0.0), 12.5, 400, c.dim);
        }
        _ => ui.text("Espaço ou Esc fecha. Enter abre", foot, 12.5, 400, c.faint),
    }
    ui.p.fill(a, 16.0, c.card);
    match &p.look {
        Look::Wait => ui.center("Abrindo…", a, 14.0, 400, c.dim),
        Look::Nothing(why) => {
            ui.picture(&IconRef::File(p.path.clone()), rect(a.cx() - 48.0, a.cy() - 80.0, 96.0, 96.0));
            ui.center(why, rect(a.x, a.cy() + 34.0, a.w, 22.0), 14.0, 400, c.dim);
        }
        Look::Picture(b) => ui.p.image_fit(b, a.inset(8.0, 8.0), 1.0),
        Look::Text(s) => {
            let q = a.inset(18.0, 10.0);
            let h = ui.p.shared().measure(s, 13.5, 400, Some(q.w - 8.0)).1;
            ui.out.body = Some((q, h + 12.0));
        }
        Look::Sheet(t) => {
            if t.rows.is_empty() {
                return ui.center("Esta aba está vazia", a, 14.0, 400, c.dim);
            }
            let q = a.inset(8.0, 8.0);
            let more = if t.more { 30.0 } else { 0.0 };
            ui.out.body = Some((q, t.rows.len() as f32 * LINE + more));
        }
        Look::List(v) => {
            let q = a.inset(14.0, 8.0);
            ui.out.body = Some((q, v.len() as f32 * LINE));
        }
    }
}
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(p) = &st.peek else { return };
    let a = ui.p.area();
    match &p.look {
        Look::Text(s) => ui.p.text(s, rect(a.x, a.y, a.w - 8.0, a.h + 4.0), TextStyle { size: 13.5, weight: 400, align: Align::Left, color: c.text, wrap: true }),
        Look::List(v) => {
            for (n, s) in v.iter().enumerate() {
                let r = rect(a.x, a.y + n as f32 * LINE, a.w, LINE);
                if ui.p.sees(r) {
                    ui.text(s, r, 13.0, 400, c.text);
                }
            }
        }
        Look::Sheet(t) => {
            let wide = columns(ui, t);
            let figure = |s: &str| s.bytes().any(|b| b.is_ascii_digit()) && s.bytes().all(|b| b.is_ascii_digit() || b" .,%-/:R$".contains(&b));
            for (n, row) in t.rows.iter().enumerate() {
                let r = rect(a.x, a.y + n as f32 * LINE, a.w - 10.0, LINE);
                if !ui.p.sees(r) {
                    continue;
                }
                if n == 0 {
                    ui.p.fill(r, 7.0, c.accent.alpha(0.16));
                } else if n % 2 == 0 {
                    ui.p.fill(r, 7.0, c.track.alpha(c.track.a * 0.45));
                }
                ui.center(&(n + 1).to_string(), rect(r.x, r.y, NUMBER - 8.0, r.h), 11.0, 400, c.faint);
                let mut x = r.x + NUMBER;
                for (k, w) in wide.iter().enumerate() {
                    if x + 40.0 > r.right() {
                        break;
                    }
                    let q: Rect = rect(x + 6.0, r.y, (w - 12.0).min(r.right() - x - 10.0), r.h);
                    if let Some(s) = row.get(k).filter(|s| !s.is_empty()) {
                        let weight = if n == 0 { 600 } else { 400 };
                        if figure(s) && n > 0 { ui.right(s, q, 12.5, weight, c.text) } else { ui.text(s, q, 12.5, weight, c.text) }
                    }
                    x += w;
                }
            }
            if t.more {
                ui.text("Tem mais. Abra o arquivo para ver tudo", rect(a.x + NUMBER, a.y + t.rows.len() as f32 * LINE, a.w - NUMBER, 30.0), 12.5, 400, c.dim);
            }
        }
        _ => {}
    }
}
