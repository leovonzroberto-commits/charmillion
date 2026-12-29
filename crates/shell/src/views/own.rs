//! The widgets of the user's own, as they lie on the desktop and as the library shows them.
use super::bar::percent;
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{rgb, Color};
use smooth_core::date::minutes;
use smooth_core::i18n::{capital, month, weekday_short};
use smooth_core::own::{passed, phrase, Ground, Kind, Own};
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;

pub fn get(st: &State, id: u32) -> Option<&Own> {
    st.cfg.desk.own.iter().find(|o| o.id == id)
}
/// Its colours: what it stands on, what is written on it, and what is less important.
struct Look {
    tint: Color,
    ink: Color,
    dim: Color,
    track: Color,
    /// On the tint.
    on: Color,
}
pub fn tint(ui: &Ui, n: u8) -> Color {
    if n == 0 { ui.c.accent } else { super::map::color(n as usize - 1) }
}
fn look(ui: &Ui, o: &Own) -> Look {
    let (c, mut tint, dark) = (ui.c, tint(ui, o.tint), rgb(0x14161c));
    // On light glass the soft colours could not be read.
    while !c.dark && o.ground != Ground::Cor && tint.contrast(Color::WHITE) < 3.4 {
        tint = tint.mix(Color::BLACK, 0.06);
    }
    match o.ground {
        // Full colour under dark writing.
        Ground::Cor => {
            let ink = if tint.luminance() > 0.22 { dark } else { Color::WHITE };
            Look { tint: ink, ink, dim: ink.alpha(0.70), track: ink.alpha(0.18), on: tint }
        }
        _ => Look { tint, ink: c.text, dim: c.dim, track: c.track, on: if tint.luminance() > 0.3 { dark } else { Color::WHITE } },
    }
}
/// On the desktop.
pub fn draw(ui: &mut Ui, id: u32) {
    let Some(o) = get(ui.st, id) else { return };
    let all = ui.p.area();
    let act = match o.kind {
        Kind::Agua | Kind::Frase => Act::OwnBump(id, 1),
        Kind::Site => o.address().map_or(Act::OwnEdit(id), Act::Url),
        Kind::Foto if o.text.is_empty() => Act::OwnPhoto(id),
        Kind::Foco => match &ui.st.timer {
            Some(_) => Act::TimerPause,
            None => Act::OwnFocus(o.goal),
        },
        Kind::Calendario => Act::Open(What::Home),
        _ => Act::None,
    };
    let name = if o.name.is_empty() { o.kind.title() } else { &o.name };
    let still = matches!(act, Act::None);
    let s = ui.spot(all, name, 22.0, act);
    s.alt = Act::Open(What::Menu(Menu::Own(id)));
    if still {
        s.glow = None;
    }
    paint(ui, o, all, true);
}

/// `live`: its buttons work.
pub fn paint(ui: &mut Ui, o: &Own, all: Rect, live: bool) {
    let st = ui.st;
    let k = look(ui, o);
    let today = st.today();
    let raw = tint(ui, o.tint);
    match o.ground {
        Ground::Cor => ui.p.fill_gradient(all, 22.0, &[(0.0, raw.mix(Color::WHITE, 0.16)), (1.0, raw)], false),
        Ground::Brilho => ui.p.fill_gradient(all, 22.0, &[(0.0, raw.alpha(0.42)), (0.6, raw.alpha(0.10)), (1.0, raw.alpha(0.03))], false),
        Ground::Vidro => {}
    }
    let (small, big) = (all.w < 200.0, all.h > 200.0);
    let mut a = all.inset(PAD, PAD);
    let bold = |ui: &Ui, s: &str, r: Rect, size: f32| ui.text(s, r, size, 600, k.ink);
    let words = |ui: &Ui, s: &str, r: Rect, size: f32, col: Color| ui.p.text(s, r, TextStyle { size, weight: 600, align: Align::Left, color: col, wrap: true });
    match o.kind {
        Kind::Ponteiros => {
            let face = if small || big { a } else { a.cut_left(a.h) };
            hands(ui, &k, face, minutes(st.now));
            if !small && !big {
                a.cut_left(18.0);
                bold(ui, &st.clock(minutes(st.now)), rect(a.x, a.cy() - 30.0, a.w, 38.0), 30.0);
                ui.text(if o.name.is_empty() { capital(weekday_short(today.weekday())) } else { o.name.clone() }.as_str(), rect(a.x, a.cy() + 8.0, a.w, 20.0), 13.0, 400, k.dim);
            }
        }
        Kind::Calendario => sheet(ui, &k, a, small, big),
        Kind::Contagem => {
            let (n, under) = match o.days(today) {
                None => ("?".to_string(), "Escolha a data".to_string()),
                Some(0) => ("Hoje".into(), "é o dia".into()),
                Some(d) if d > 0 => (d.to_string(), if d == 1 { "falta 1 dia".into() } else { "dias para chegar".into() }),
                Some(d) => ((-d).to_string(), if d == -1 { "dia que passou".into() } else { "dias que passaram".into() }),
            };
            ui.text(if o.name.is_empty() { "Contagem" } else { &o.name }, a.cut_top(20.0), 13.0, 600, k.tint);
            let size = if big { 96.0 } else { 46.0 };
            ui.text(&under, a.cut_bottom(18.0), 12.5, 400, k.dim);
            bold(ui, &n, rect(a.x, a.cy() - size * 0.66, a.w, size * 1.32), size);
        }
        Kind::Recado => {
            if !o.name.is_empty() {
                ui.text(&o.name, a.cut_top(22.0), 13.0, 600, k.tint);
            }
            words(ui, if o.text.is_empty() { "Escreva seu recado" } else { &o.text }, a, if big { 19.0 } else if small { 13.0 } else { 15.5 }, k.ink);
        }
        Kind::Foto => match (!o.text.is_empty()).then(|| st.icon(&format!("{}{}", crate::icons::PHOTO, o.text))).flatten() {
            Some(b) => {
                ui.p.image(&b, all, 22.0, 1.0);
                if !o.name.is_empty() {
                    ui.p.fill_gradient(all, 22.0, &[(0.0, Color::BLACK.alpha(0.0)), (0.55, Color::BLACK.alpha(0.0)), (1.0, Color::BLACK.alpha(0.62))], false);
                    ui.text(&o.name, rect(a.x, a.bottom() - 20.0, a.w, 20.0), 14.0, 600, Color::WHITE);
                }
            }
            None => hint(ui, &k, a, g::PICTURE, if o.text.is_empty() { "Escolher foto" } else { "Abrindo a foto…" }),
        },
        Kind::Foco => {
            let t = st.timer.as_ref().filter(|_| live);
            let (left, part, on) = t.map_or((o.goal * 60, 1.0, false), |t| {
                let s = t.left().as_secs_f32().ceil() as i64;
                (s, s as f32 / t.total.max(1) as f32, t.paused.is_none())
            });
            let under = if t.is_none() { "Clique e comece" } else if on { "Em foco" } else { "Parado" };
            let face = if small || big { a } else { a.cut_left(a.h) };
            let r = face.w.min(face.h) / 2.0 - 5.0;
            ui.p.ring(face.cx(), face.cy(), r, if big { 12.0 } else { 8.0 }, part, k.tint, k.track);
            let size = if big { 48.0 } else { 23.0 };
            ui.center(&smooth_core::date::countdown(left), rect(face.x, face.cy() - size * 0.75, face.w, size * 1.4), size, 600, k.ink);
            if small || big {
                ui.center(if t.is_none() { "começar" } else if on { "em foco" } else { "parado" }, rect(face.x, face.cy() + size * 0.62, face.w, 16.0), 11.0, 400, k.dim);
            } else {
                a.cut_left(18.0);
                bold(ui, if o.name.is_empty() { "Foco" } else { &o.name }, rect(a.x, a.y + 8.0, a.w, 22.0), 16.0);
                ui.text(under, rect(a.x, a.y + 31.0, a.w, 18.0), 12.5, 400, k.dim);
                if t.is_some() {
                    key(ui, &k, rect(a.x, a.bottom() - 42.0, 38.0, 38.0), g::STOP, "Parar", Act::TimerStop, live);
                }
            }
        }
        Kind::Meta => {
            let n = o.counted(today);
            let part = o.part(today);
            ui.text(if o.name.is_empty() { "Meta" } else { &o.name }, a.cut_top(20.0), 13.0, 600, k.tint);
            let keys = a.cut_bottom(36.0);
            let mut line = a.cut_bottom(16.0);
            line.h = 8.0;
            ui.p.fill(line, 4.0, k.track);
            if part > 0.0 {
                ui.p.fill(rect(line.x, line.y, (line.w * part).max(8.0), 8.0), 4.0, k.tint);
            }
            let size = if big { 64.0 } else { 27.0 };
            let s = n.to_string();
            let r = rect(a.x, a.cy() - size * 0.72, a.w, size * 1.4);
            bold(ui, &s, r, size);
            let x = ui.p.measure(&s, size, 600) + 8.0;
            ui.text(&if part >= 1.0 { "feito!".to_string() } else { format!("de {}", o.goal) }, rect(r.x + x, r.cy() - 4.0 + size * 0.1, (r.w - x).max(0.0), 18.0), 13.0, 400, k.dim);
            key(ui, &k, rect(keys.right() - 36.0, keys.y, 36.0, 36.0), g::ADD, "Somar 1", Act::OwnBump(o.id, 1), live);
            key(ui, &k, rect(keys.right() - 80.0, keys.y, 36.0, 36.0), '\u{E738}', "Tirar 1", Act::OwnBump(o.id, -1), live);
            if !small {
                ui.text(&percent(part), rect(keys.x, keys.y, 60.0, keys.h), 15.0, 600, k.ink);
            }
        }
        Kind::Agua => {
            let (n, all) = (o.counted(today), o.goal.clamp(1, 24));
            ui.text(if o.name.is_empty() { "Água" } else { &o.name }, a.cut_top(20.0), 13.0, 600, k.tint);
            ui.text(if n >= all { "Meta do dia feita" } else { "Clique a cada copo" }, a.cut_bottom(18.0), 11.5, 400, k.dim);
            let top = a.cut_top(if big { 80.0 } else { 38.0 });
            bold(ui, &format!("{n}/{all}"), rect(top.x, top.y, top.w, top.h), if big { 54.0 } else { 27.0 });
            let gap = 4.0;
            let cols = if all > 12 { (all + 1) / 2 } else { all };
            let rows = (all + cols - 1) / cols;
            let (w, h) = ((a.w - gap * (cols - 1) as f32) / cols as f32, ((a.h - 6.0) / rows as f32 - 3.0).clamp(5.0, 130.0));
            for i in 0..all {
                let r = rect(a.x + (i % cols) as f32 * (w + gap), a.y + 4.0 + (i / cols) as f32 * (h + 3.0), w, h);
                ui.p.fill(r, (w / 2.0).min(5.0), if i < n { k.tint } else { k.track });
            }
        }
        Kind::Frase => {
            let size = if big { 23.0 } else if small { 14.0 } else { 17.0 };
            ui.p.icon(g::TEXT, a.cut_top(20.0).cut_left(16.0), 14.0, k.tint);
            a.cut_top(4.0);
            words(ui, phrase(today, o.count), a, size, k.ink);
        }
        Kind::Progresso => {
            let v = passed(st.now);
            let names = ["Hoje", capital(month(today.m)).as_str(), &today.y.to_string()].map(str::to_string);
            let ring = |ui: &Ui, r: Rect, n: usize| {
                let q = r.w.min(r.h - 22.0) / 2.0 - 5.0;
                let cy = r.y + q + 5.0;
                ui.p.ring(r.cx(), cy, q, 6.0, v[n], k.tint, k.track);
                ui.center(&percent(v[n]), rect(r.x, cy - 12.0, r.w, 24.0), if q > 34.0 { 18.0 } else { 14.0 }, 600, k.ink);
                ui.center(&names[n], rect(r.x, cy + q + 9.0, r.w, 17.0), 12.0, 400, k.dim);
            };
            if small {
                ring(ui, a, 0);
            } else if big {
                for (n, name) in names.iter().enumerate() {
                    let r = rect(a.x, a.y + n as f32 * (a.h / 3.0), a.w, a.h / 3.0);
                    ui.text(name, rect(r.x, r.y + 16.0, r.w, 22.0), 15.0, 600, k.ink);
                    ui.right(&percent(v[n]), rect(r.x, r.y + 16.0, r.w, 22.0), 15.0, 600, k.dim);
                    let b = rect(r.x, r.y + 46.0, r.w, 10.0);
                    ui.p.fill(b, 5.0, k.track);
                    ui.p.fill(rect(b.x, b.y, (b.w * v[n]).max(10.0), 10.0), 5.0, k.tint);
                }
            } else {
                let w = a.w / 3.0;
                (0..3).for_each(|n| ring(ui, rect(a.x + n as f32 * w, a.y + 4.0, w, a.h - 4.0), n));
            }
        }
        Kind::Bateria => match &st.battery {
            None => hint(ui, &k, a, g::BOLT, if live { "Este PC não tem bateria" } else { "Bateria" }),
            Some(b) => {
                let v = b.percent as f32 / 100.0;
                let face = if small || big { a } else { a.cut_left(a.h) };
                ui.p.ring(face.cx(), face.cy(), face.w.min(face.h) / 2.0 - 5.0, if big { 14.0 } else { 9.0 }, v, if v < 0.2 && !b.plugged { ui.c.bad } else { k.tint }, k.track);
                let size = if big { 52.0 } else { 25.0 };
                ui.center(&percent(v), rect(face.x, face.cy() - size * 0.72, face.w, size * 1.4), size, 600, k.ink);
                let state = if b.charging { "carregando" } else if b.plugged { "na tomada" } else { "na bateria" };
                if small || big {
                    ui.center(state, rect(face.x, face.cy() + size * 0.6, face.w, 16.0), 11.0, 400, k.dim);
                } else {
                    a.cut_left(18.0);
                    bold(ui, if o.name.is_empty() { "Bateria" } else { &o.name }, rect(a.x, a.cy() - 24.0, a.w, 24.0), 17.0);
                    ui.text(state, rect(a.x, a.cy() + 2.0, a.w, 18.0), 12.5, 400, k.dim);
                }
            }
        },
        Kind::Site => {
            let b = a.cut_top(if big { 84.0 } else { 46.0 }).cut_left(if big { 84.0 } else { 46.0 });
            ui.p.fill(b, b.w * 0.3, k.tint);
            ui.p.icon(g::GLOBE, b, b.w * 0.46, k.on);
            ui.text(&o.host(), a.cut_bottom(18.0), 12.0, 400, k.dim);
            ui.text(if o.name.is_empty() { "Meu site" } else { &o.name }, a.cut_bottom(24.0), if big { 22.0 } else { 15.0 }, 600, k.ink);
        }
    }
}

fn key(ui: &mut Ui, k: &Look, r: Rect, glyph: char, label: &str, act: Act, live: bool) {
    ui.p.fill(r, r.w / 2.0, k.track);
    ui.p.icon(glyph, r, 14.0, k.ink);
    if live {
        ui.spot(r, label, r.w / 2.0, act);
    }
}
fn hint(ui: &Ui, k: &Look, a: Rect, glyph: char, s: &str) {
    ui.p.icon(glyph, rect(a.x, a.cy() - 32.0, a.w, 34.0), 26.0, k.tint);
    ui.center(s, rect(a.x - 8.0, a.cy() + 10.0, a.w + 16.0, 18.0), 12.0, 400, k.dim);
}
fn hands(ui: &Ui, k: &Look, a: Rect, at: i64) {
    let (x, y, r) = (a.cx(), a.cy(), a.w.min(a.h) / 2.0);
    let line = |t: f32, from: f32, to: f32, w: f32, col: Color| {
        let (s, c) = (t * std::f32::consts::TAU).sin_cos();
        let pen = [smooth_compose::Pen::Line(x + s * from, y - c * from), smooth_compose::Pen::Line(x + s * to, y - c * to)];
        ui.p.outline(&[&pen], col.alpha(0.0), col, w);
    };
    ui.p.circle(x, y, r, k.track);
    for n in 0..12 {
        let main = n % 3 == 0;
        line(n as f32 / 12.0, r * if main { 0.78 } else { 0.84 }, r * 0.91, if main { 2.6 } else { 1.4 }, if main { k.ink } else { k.dim });
    }
    let t = at.rem_euclid(720) as f32;
    line(t / 720.0, 0.0, r * 0.48, r * 0.085, k.ink);
    line(at.rem_euclid(60) as f32 / 60.0, 0.0, r * 0.72, r * 0.055, k.tint);
    ui.p.circle(x, y, r * 0.07, k.tint);
}
fn sheet(ui: &Ui, k: &Look, mut a: Rect, small: bool, big: bool) {
    let t = ui.st.today();
    let name = capital(month(t.m));
    if small {
        ui.text(&capital(weekday_short(t.weekday())), a.cut_top(20.0), 13.0, 600, k.tint);
        ui.text(&name, a.cut_bottom(18.0), 12.5, 400, k.dim);
        return ui.text(&t.d.to_string(), rect(a.x, a.cy() - 34.0, a.w, 68.0), 50.0, 600, k.ink);
    }
    if big {
        ui.text(&format!("{name} {}", t.y), a.cut_top(30.0), 16.0, 600, k.tint);
        a.cut_top(4.0);
    } else {
        let left = a.cut_left(78.0);
        ui.text(&capital(weekday_short(t.weekday())), rect(left.x, left.y + 6.0, left.w, 18.0), 12.5, 600, k.tint);
        ui.text(&t.d.to_string(), rect(left.x, left.y + 24.0, left.w, 54.0), 42.0, 600, k.ink);
        ui.text(&name, rect(left.x, left.y + 82.0, left.w, 18.0), 12.0, 400, k.dim);
    }
    let first = smooth_core::date::Date::new(t.y, t.m, 1);
    let start = first.week_start(ui.st.cfg.general.week_starts_monday);
    let lines = (first.days() - start.days() + t.month_len() as i64 + 6) / 7;
    let (w, h) = (a.w / 7.0, a.h / (lines + 1) as f32);
    let size = if big { 14.0 } else { 10.5 };
    for n in 0..7 {
        let d = start.add(n);
        let l: String = weekday_short(d.weekday()).chars().take(1).collect::<String>().to_uppercase();
        ui.center(&l, rect(a.x + n as f32 * w, a.y, w, h), size - 1.0, 600, k.dim);
    }
    for n in 0..lines * 7 {
        let d = start.add(n);
        if d.m != t.m {
            continue;
        }
        let r = rect(a.x + (n % 7) as f32 * w, a.y + (n / 7 + 1) as f32 * h, w, h);
        if d == t {
            let q = w.min(h + 3.0);
            ui.p.fill(r.center(q, q.min(h + 2.0)), q / 2.0, k.tint);
        }
        ui.center(&d.d.to_string(), r, size, if d == t { 600 } else { 400 }, if d == t { k.on } else { k.ink });
    }
}
