//! The widgets of the user's own, as they lie on the desktop and as the library shows them.
use super::bar::{degrees, percent, sky_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::around;
use smooth_core::color::{rgb, Color};
use smooth_core::feeds::Sky;
use smooth_core::date::{minutes, Date};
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
        Kind::Habito => Act::OwnMark(id),
        // Nobody knows the minute somebody clicks in.
        Kind::Sorteio => Act::OwnBump(id, 1 + ui.st.now.rem_euclid(9973)),
        Kind::Clima if ui.st.weather.is_some() => Act::Open(What::Weather),
        Kind::Clima | Kind::Sol if ui.st.cfg.weather.town.is_none() => Act::Open(What::Settings(Page::Feeds)),
        Kind::Vinil => Act::Open(What::Home),
        Kind::Mundo | Kind::Expediente | Kind::Cotacao | Kind::Cofre => Act::OwnEdit(id),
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
    let mut k = k;
    // Some bring a sky of their own, as long as nobody has chosen something else.
    if o.ground == Ground::Vidro {
        if let Some((top, end)) = heaven(st, o.kind) {
            ui.p.fill_gradient(all, 22.0, &[(0.0, top), (1.0, end)], false);
            k = Look { tint: rgb(0xffe2a6), ink: Color::WHITE, dim: Color::WHITE.alpha(0.78), track: Color::WHITE.alpha(0.22), on: rgb(0x14161c) };
        }
    }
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
                    let state = ui.st.mode.map_or(state.to_string(), |m| format!("{state} · {}", super::quick::mode_name(m)));
                    ui.text(&state, rect(a.x, a.cy() + 2.0, a.w, 18.0), 12.5, 400, k.dim);
                }
            }
        },
        Kind::Digital => {
            let m = minutes(st.now);
            let date = format!("{}, {} de {}", capital(weekday_short(today.weekday()).trim_end_matches('.')), today.d, month(today.m).to_lowercase());
            let foot = if small { rect(0.0, 0.0, 0.0, 0.0) } else { a.cut_bottom(if big { 40.0 } else { 22.0 }) };
            let text = st.clock(m);
            let (h, rest) = text.split_once(':').unwrap_or((&text, "00"));
            let min: String = rest.chars().take(2).collect();
            let cards: Vec<Rect> = if big || small {
                let h = (a.h - 8.0) / 2.0;
                vec![rect(a.x, a.y, a.w, h), rect(a.x, a.y + h + 8.0, a.w, h)]
            } else {
                a.columns(2, 10.0)
            };
            for (r, s) in cards.into_iter().zip([h, &min]) {
                ui.p.fill(r, 14.0, k.track);
                let size = (r.h * 0.80).min(r.w * 0.62);
                ui.center(s, rect(r.x, r.cy() - size * 0.7, r.w, size * 1.4), size, 600, k.ink);
                // Where the card folds.
                ui.p.fill(rect(r.x, r.cy() - 0.75, r.w, 1.5), 0.0, Color::BLACK.alpha(0.20));
            }
            if !small {
                ui.center(&date, rect(foot.x, foot.bottom() - 18.0, foot.w, 18.0), 13.0, 600, k.dim);
            }
        }
        Kind::Mundo => {
            let v = around::cities(&o.text);
            if v.is_empty() {
                return hint(ui, &k, a, g::GLOBE, "Escolha as cidades");
            }
            let now = smooth_platform::util::now();
            let time = |c: &around::City| now + c.ahead(now);
            let when = |c: &around::City| match Date::of(time(c)).days() - today.days() {
                0 => "hoje",
                d if d > 0 => "amanhã",
                _ => "ontem",
            };
            if small {
                ui.text(v[0].name, a.cut_top(20.0), 13.0, 600, k.tint);
                let l = v.get(1).map_or(when(v[0]).to_string(), |c| format!("{} {}", st.clock(minutes(time(c))), c.name));
                ui.text(&l, a.cut_bottom(18.0), 12.0, 400, k.dim);
                return bold(ui, &st.clock(minutes(time(v[0]))), rect(a.x, a.cy() - 24.0, a.w, 48.0), 34.0);
            }
            let n = v.len().min(if big { 5 } else { 3 });
            let h = a.h / n as f32;
            for (i, c) in v.iter().take(n).enumerate() {
                let r = rect(a.x, a.y + i as f32 * h, a.w, h);
                let m = minutes(time(c));
                let day = (360..1080).contains(&m);
                ui.p.circle(r.x + 6.0, r.cy(), 5.0, if day { rgb(0xffc75e) } else { rgb(0x6c7bd0) });
                ui.text(c.name, rect(r.x + 22.0, r.cy() - 11.0, r.w - 142.0, 22.0), 14.0, 600, k.ink);
                ui.right(when(c), rect(r.right() - 130.0, r.cy() - 9.0, 58.0, 18.0), 11.5, 400, k.dim);
                ui.right(&st.clock(m), rect(r.right() - 70.0, r.cy() - 13.0, 70.0, 26.0), 18.0, 600, k.ink);
            }
        }
        Kind::Clima => {
            let Some(w) = &st.weather else { return hint(ui, &k, a, g::SUN, if st.cfg.weather.town.is_some() { "Buscando o clima…" } else { "Escolha sua cidade" }) };
            let glyph = |ui: &Ui, s: Sky, day: bool, r: Rect, z: f32| ui.p.text(sky_glyph(s, day), r, TextStyle { size: z, weight: 400, align: Align::Center, color: k.ink, wrap: false });
            let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
            let ends = w.days.first().map_or(String::new(), |d| format!("{} / {}", degrees(st, d.2), degrees(st, d.1)));
            let mut top = a.cut_top(if small { 62.0 } else { 54.0 });
            glyph(ui, w.sky, w.day, rect(top.right() - if small { 38.0 } else { 46.0 }, top.y, 46.0, 44.0), if small { 27.0 } else { 34.0 });
            bold(ui, &degrees(st, w.temp), rect(top.x, top.y - 4.0, 90.0, 52.0), if small { 36.0 } else { 42.0 });
            if small {
                ui.text(&ends, a.cut_bottom(17.0), 12.5, 400, k.dim);
                return ui.text(town, a.cut_bottom(20.0), 13.5, 600, k.ink);
            }
            top.cut_left(94.0);
            ui.text(town, rect(top.x, top.y + 4.0, top.w - 48.0, 19.0), 14.0, 600, k.ink);
            ui.text(&ends, rect(top.x, top.y + 24.0, top.w - 48.0, 17.0), 12.0, 400, k.dim);
            let hours = if big { a.cut_top(76.0) } else { a };
            for (r, (h, t, s, _)) in hours.columns(5, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
                ui.center(&format!("{h}h"), rect(r.x, r.bottom() - 58.0, r.w, 14.0), 11.0, 400, k.dim);
                glyph(ui, *s, (6..19).contains(h), rect(r.x, r.bottom() - 42.0, r.w, 22.0), 15.0);
                ui.center(&degrees(st, *t), rect(r.x, r.bottom() - 18.0, r.w, 17.0), 13.0, 600, k.ink);
            }
            if big {
                a.cut_top(12.0);
                let days: Vec<_> = w.days.iter().skip(1).take(4).collect();
                let (lo, hi) = days.iter().fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
                let h = a.h / days.len().max(1) as f32;
                for (i, (d, l, t, s)) in days.into_iter().enumerate() {
                    let r = rect(a.x, a.y + i as f32 * h, a.w, h);
                    ui.text(&capital(weekday_short(d.weekday()).trim_end_matches('.')), rect(r.x, r.y, 44.0, r.h), 13.0, 600, k.ink);
                    glyph(ui, *s, true, rect(r.x + 46.0, r.y, 26.0, r.h), 15.0);
                    ui.right(&degrees(st, *l), rect(r.x + 74.0, r.y, 34.0, r.h), 12.5, 400, k.dim);
                    let b = rect(r.x + 118.0, r.cy() - 3.0, r.w - 118.0 - 40.0, 6.0);
                    let at = |v: f32| (v - lo) / (hi - lo).max(1.0) * b.w;
                    ui.p.fill(b, 3.0, k.track);
                    ui.p.fill(rect(b.x + at(*l), b.y, (at(*t) - at(*l)).max(6.0), 6.0), 3.0, k.tint);
                    ui.right(&degrees(st, *t), rect(r.right() - 34.0, r.y, 34.0, r.h), 12.5, 600, k.ink);
                }
            }
        }
        Kind::Sol => {
            let Some(t) = &st.cfg.weather.town else { return hint(ui, &k, a, g::SUN, "Escolha sua cidade") };
            let ahead = st.now - smooth_platform::util::now();
            let Some((rise, set)) = around::sun(t.lat, t.lon, today, ahead) else { return hint(ui, &k, a, g::SUN, "Hoje ele não nasce nem se põe") };
            let now = minutes(st.now);
            let left = if now < rise { format!("Nasce em {}", around::long(rise - now)) } else if now < set { format!("{} de luz", around::long(set - now)) } else { "Já se pôs".into() };
            if small {
                ui.text("Pôr do sol", a.cut_top(20.0), 13.0, 600, k.tint);
                ui.text(&left, a.cut_bottom(18.0), 12.0, 400, k.dim);
                return bold(ui, &st.clock(set), rect(a.x, a.cy() - 24.0, a.w, 48.0), 34.0);
            }
            let foot = a.cut_bottom(20.0);
            ui.text(&format!("↑ {}", st.clock(rise)), foot, 13.0, 600, k.ink);
            ui.right(&format!("↓ {}", st.clock(set)), foot, 13.0, 600, k.ink);
            ui.center(&left, foot, 12.0, 400, k.dim);
            a.cut_bottom(8.0);
            // From midnight to midnight, high at noon.
            let (mid, half) = ((rise + set) as f32 / 2.0, (set - rise) as f32 / 2.0);
            let edge = (half / 720.0 * std::f32::consts::PI).cos();
            let base = a.y + a.h * 0.74;
            let y = |m: f32| {
                let v = ((m - mid) / 720.0 * std::f32::consts::PI).cos() - edge;
                base - if v > 0.0 { v / (1.0 - edge) * a.h * 0.64 } else { v / (1.0 + edge) * a.h * 0.22 }
            };
            let x = |m: f32| a.x + a.w * m / 1440.0;
            let part = |from: f32, to: f32| (0..=36).map(|i| from + (to - from) * i as f32 / 36.0).map(|m| (x(m), y(m).min(a.bottom()))).collect::<Vec<_>>();
            let day = part(rise as f32, set as f32);
            dot(ui, &day, k.tint.alpha(0.16), k.tint.alpha(0.0), 0.0);
            trail(ui, &part(0.0, rise as f32), k.track, 2.0);
            trail(ui, &part(set as f32, 1440.0), k.track, 2.0);
            trail(ui, &day, k.tint, 2.6);
            ui.p.fill(rect(a.x, base - 0.5, a.w, 1.0), 0.0, k.track);
            let (sx, sy, up) = (x(now as f32), y(now as f32).min(a.bottom()), (rise..set).contains(&now));
            ui.p.circle(sx, sy, 13.0, k.tint.alpha(if up { 0.28 } else { 0.10 }));
            ui.p.circle(sx, sy, 7.0, if up { k.tint } else { k.dim });
        }
        Kind::Lua => {
            let phase = around::moon(smooth_platform::util::now());
            // Without a town it is that of Brazil.
            let south = st.cfg.weather.town.as_ref().is_none_or(|t| t.lat < 0.0);
            let name = around::moon_name(phase);
            let full = match around::to_full(phase) {
                0 => "Cheia hoje".to_string(),
                1 => "Cheia amanhã".into(),
                n => format!("Cheia em {n} dias"),
            };
            if small || big {
                let foot = a.cut_bottom(if big { 48.0 } else { 20.0 });
                moon(ui, a.cx(), a.cy(), a.w.min(a.h) / 2.0 - if big { 14.0 } else { 6.0 }, phase, south);
                ui.center(name, rect(foot.x - 8.0, foot.bottom() - if big { 40.0 } else { 17.0 }, foot.w + 16.0, 20.0), if big { 17.0 } else { 12.0 }, 600, k.ink);
                if big {
                    ui.center(&full, rect(foot.x, foot.bottom() - 18.0, foot.w, 18.0), 12.5, 400, k.dim);
                }
            } else {
                let r = a.cut_left(a.h);
                moon(ui, r.cx(), r.cy(), r.h / 2.0 - 6.0, phase, south);
                a.cut_left(18.0);
                bold(ui, name, rect(a.x, a.cy() - 34.0, a.w, 24.0), 16.0);
                ui.text(&format!("{} iluminada", percent(around::lit(phase))), rect(a.x, a.cy() - 8.0, a.w, 18.0), 12.5, 400, k.dim);
                ui.text(&full, rect(a.x, a.cy() + 11.0, a.w, 18.0), 12.5, 400, k.dim);
            }
        }
        Kind::Habito => {
            let (run, done) = (o.streak(today), o.marks.contains(&today.days()));
            let mut top = a.cut_top(22.0);
            if !small {
                ui.right(&if run == 1 { "1 dia seguido".to_string() } else { format!("{run} dias seguidos") }, top.cut_right(120.0), 12.0, 400, k.dim);
            }
            ui.text(if o.name.is_empty() { "Hábito" } else { &o.name }, top, 14.0, 600, k.tint);
            ui.text(if done { "Feito hoje" } else { "Clique quando fizer" }, a.cut_bottom(18.0), 11.5, 400, k.dim);
            a.cut_top(4.0);
            a.cut_bottom(6.0);
            // A column for every week; today is in the last one.
            const GAP: f32 = 4.0;
            let rows = if big { 7 } else { 4 };
            let q = (a.h - GAP * (rows - 1) as f32) / rows as f32;
            let cols = ((a.w + GAP) / (q + GAP)).floor() as i64;
            let wide = (a.w - GAP * (cols - 1) as f32) / cols as f32;
            let start = if rows == 7 { today.week_start(st.cfg.general.week_starts_monday).days() - (cols - 1) * 7 } else { today.days() - cols * rows as i64 + 1 };
            for n in 0..cols * rows as i64 {
                let d = start + n;
                if d > today.days() {
                    break;
                }
                let r = rect(a.x + (n / rows as i64) as f32 * (wide + GAP), a.y + (n % rows as i64) as f32 * (q + GAP), wide, q);
                let on = o.marks.contains(&d);
                ui.p.fill(r, (q * 0.30).min(7.0), if on { k.tint } else { k.track });
                if d == today.days() && !on {
                    ui.p.stroke(r.inset(0.75, 0.75), (q * 0.30).min(6.0), 1.5, k.tint);
                }
            }
        }
        Kind::Desempenho => {
            let v: Vec<f32> = st.cpu.iter().copied().collect();
            let now = st.stats.cpu;
            let mem = if st.stats.mem_total > 0 { st.stats.mem_used as f32 / st.stats.mem_total as f32 } else { 0.0 };
            let mut top = a.cut_top(if big { 44.0 } else { 26.0 });
            if !small {
                ui.right(&format!("Memória {}", percent(mem)), top.cut_right(110.0), 12.0, 400, k.dim);
            }
            let s = percent(now);
            let size = if big { 36.0 } else { 22.0 };
            bold(ui, &s, rect(top.x, top.y - 4.0, top.w, top.h + 4.0), size);
            let w = ui.p.measure(&s, size, 600) + 12.0;
            ui.text(if small { "" } else { "processador" }, rect(top.x + w, top.y + 2.0, (top.w - w).max(0.0), top.h), 12.0, 400, k.dim);
            a.cut_top(6.0);
            let n = v.len().max(2);
            let at = |i: usize, p: f32| (a.x + a.w * i as f32 / (n - 1) as f32, a.bottom() - 2.0 - (a.h - 4.0) * p.clamp(0.0, 1.0));
            for q in 1..4 {
                ui.p.fill(rect(a.x, a.y + a.h * q as f32 / 4.0, a.w, 1.0), 0.0, k.track.alpha(k.track.a * 0.6));
            }
            if v.len() > 1 {
                let line: Vec<(f32, f32)> = v.iter().enumerate().map(|(i, p)| at(i, *p)).collect();
                let mut under = line.clone();
                under.extend([(a.right(), a.bottom()), (a.x, a.bottom())]);
                dot(ui, &under, k.tint.alpha(0.24), k.tint.alpha(0.0), 0.0);
                trail(ui, &line, k.tint, 2.2);
                let e = line[line.len() - 1];
                ui.p.circle(e.0 - 2.0, e.1, 3.6, k.tint);
            } else {
                ui.center("Medindo…", a, 12.0, 400, k.dim);
            }
        }
        Kind::Cofre => {
            let part = o.part(today);
            let mut keys = a.cut_bottom(32.0);
            a.cut_bottom(8.0);
            let jar = if small { rect(0.0, 0.0, 0.0, 0.0) } else { a.cut_right(if big { 120.0 } else { 62.0 }) };
            ui.text(if o.name.is_empty() { "Cofrinho" } else { &o.name }, a.cut_top(20.0), 13.0, 600, k.tint);
            let size = if big { 30.0 } else if small { 20.0 } else { 25.0 };
            bold(ui, &around::money(o.count), a.cut_top(size * 1.4), size);
            ui.text(&if part >= 1.0 { "Objetivo alcançado!".to_string() } else { format!("de {}", around::money(o.goal)) }, a.cut_top(17.0), 12.0, 400, k.dim);
            if !small {
                // It fills up from below.
                let j = if big { rect(jar.x, jar.y, jar.w, jar.h) } else { jar };
                let q = j.w * 0.26;
                ui.p.fill(j, q, k.track);
                let h = j.h * part;
                if h > 2.0 * q {
                    ui.p.fill(rect(j.x, j.bottom() - h, j.w, h), q, k.tint);
                } else if part > 0.0 {
                    let h = h.max(10.0);
                    ui.p.fill(rect(j.x + q * 0.4, j.bottom() - h - 3.0, j.w - q * 0.8, h), h / 2.0, k.tint);
                }
                ui.center(&percent(part), rect(j.x, j.cy() - 12.0, j.w, 24.0), if big { 20.0 } else { 14.0 }, 600, if part > 0.55 { k.on } else { k.ink });
            }
            let steps: &[i64] = if small { &[10, 50] } else { &[-10, 10, 50, 100] };
            let w = if small { (keys.w - 6.0) / 2.0 } else { 58.0 };
            for by in steps {
                let r = keys.cut_left(w);
                keys.cut_left(6.0);
                ui.p.fill(r, 16.0, k.track);
                let s = if *by > 0 { format!("+{by}") } else { format!("−{}", -by) };
                ui.center(&s, r, 13.0, 600, k.ink);
                if live {
                    ui.spot(r, &format!("{} {}", if *by > 0 { "Guardar" } else { "Tirar" }, around::money(by.abs())), 16.0, Act::OwnBump(o.id, *by));
                }
            }
        }
        Kind::Sorteio => {
            let most = o.goal.max(2);
            let n = (o.count > 0).then(|| around::roll(o.count.wrapping_mul(7919) + o.id as i64, most));
            let what = if most == 2 { "Cara ou coroa" } else if most == 6 { "Dado" } else { "Sorteio" };
            let said = match n {
                None => "Clique para sortear".to_string(),
                Some(_) if most == 2 => "Clique de novo".into(),
                Some(_) => format!("de 1 a {most}"),
            };
            let face = if small || big { a.cut_bottom(18.0) } else { a };
            let r = if small || big { a.center(a.w, a.h - 6.0) } else { a.cut_left(a.h) };
            let q = r.w.min(r.h) * if big { 0.82 } else { 0.92 };
            let r = r.center(q, q);
            match most {
                6 => die(ui, &k, r, n.unwrap_or(5)),
                2 => {
                    ui.p.circle(r.cx(), r.cy(), q / 2.0, k.tint);
                    ui.p.ring(r.cx(), r.cy(), q / 2.0 - 6.0, 2.0, 1.0, k.on.alpha(0.35), k.on.alpha(0.35));
                    ui.center(match n { None => "?", Some(1) => "Cara", _ => "Coroa" }, r, q * 0.23, 600, k.on);
                }
                _ => {
                    ui.p.fill(r, q * 0.22, k.tint);
                    ui.center(&n.map_or("?".into(), |n| n.to_string()), rect(r.x, r.cy() - q * 0.34, r.w, q * 0.68), q * if most > 999 { 0.26 } else if most > 99 { 0.36 } else { 0.48 }, 600, k.on);
                }
            }
            if small || big {
                ui.center(&said, rect(face.x - 8.0, face.y, face.w + 16.0, 18.0), 11.5, 400, k.dim);
            } else {
                a.cut_left(18.0);
                bold(ui, if o.name.is_empty() { what } else { &o.name }, rect(a.x, a.cy() - 24.0, a.w, 24.0), 17.0);
                ui.text(&said, rect(a.x, a.cy() + 2.0, a.w, 18.0), 12.5, 400, k.dim);
            }
        }
        Kind::Expediente => {
            let Some(h) = around::hours(&o.text) else { return hint(ui, &k, a, g::BOLT, "Escolha o horário") };
            let s = around::shift(h, minutes(st.now));
            let (big_text, under, part) = match s {
                around::Shift::Before(m) => (around::long(m), "para começar", 0.0),
                around::Shift::Now(m, p) => (around::long(m), "para encerrar", p),
                around::Shift::Over => ("Encerrado".to_string(), "Bom descanso", 1.0),
            };
            ui.text(if o.name.is_empty() { "Expediente" } else { &o.name }, a.cut_top(20.0), 13.0, 600, k.tint);
            if !small {
                let foot = a.cut_bottom(18.0);
                ui.text(&st.clock(h.0), foot, 12.0, 400, k.dim);
                ui.right(&st.clock(h.1 % 1440), foot, 12.0, 400, k.dim);
            }
            // The day in small pieces, those that are over in colour.
            let line = a.cut_bottom(if big { 34.0 } else { 16.0 });
            let n = if small { 14 } else { 30 };
            let w = line.w / n as f32;
            for i in 0..n {
                let on = (i as f32 + 0.5) / n as f32 <= part;
                ui.p.fill(rect(line.x + i as f32 * w, line.y + 2.0, (w - 3.0).max(2.0), line.h - 8.0), 2.0, if on { k.tint } else { k.track });
            }
            let size = if big { 52.0 } else if small { 24.0 } else { 30.0 };
            let y = a.cy() - if big { 44.0 } else { size * 0.95 };
            if small || big {
                bold(ui, &big_text, rect(a.x, y, a.w, size * 1.35), size);
                ui.text(under, rect(a.x, y + size * 1.3, a.w, 18.0), 12.5, 400, k.dim);
            } else {
                bold(ui, &big_text, rect(a.x, a.cy() - 21.0, a.w, 42.0), size);
                let x = ui.p.measure(&big_text, size, 600) + 10.0;
                ui.text(under, rect(a.x + x, a.cy() - 5.0, (a.w - x).max(0.0), 20.0), 13.0, 400, k.dim);
            }
        }
        Kind::Vinil => {
            let face = if small { a } else if big { a.cut_top(a.h - 84.0) } else { a.cut_left(a.h) };
            let r = face.w.min(face.h) / 2.0;
            let (x, y) = (face.cx(), face.cy());
            ui.p.circle(x, y, r, rgb(0x0d0e12));
            for q in [0.93f32, 0.85, 0.77, 0.69] {
                ui.p.ring(x, y, r * q, 0.8, 1.0, Color::WHITE.alpha(0.10), Color::WHITE.alpha(0.10));
            }
            let b = rect(x - r * 0.58, y - r * 0.58, r * 1.16, r * 1.16);
            match st.cover.as_ref().filter(|_| st.track.is_some()) {
                Some(c) => ui.p.image(&c.1, b, r * 0.58, 1.0),
                None => ui.p.circle(x, y, r * 0.58, k.tint),
            }
            ui.p.circle(x, y, r * 0.10, rgb(0x0d0e12));
            ui.p.circle(x, y, r * 0.035, Color::WHITE.alpha(0.55));
            if small {
                return;
            }
            let t = st.track.as_ref();
            let keys = if big {
                a.cut_top(10.0);
                ui.center(t.map_or("Nada tocando", |t| t.title.as_str()), a.cut_top(21.0), 15.0, 600, k.ink);
                ui.center(t.map_or("", |t| t.artist.as_str()), a.cut_top(17.0), 12.5, 400, k.dim);
                rect(a.cx() - 61.0, a.bottom() - 32.0, 122.0, 34.0)
            } else {
                a.cut_left(16.0);
                ui.text(t.map_or("Nada tocando", |t| t.title.as_str()), rect(a.x, a.y + 8.0, a.w, 20.0), 14.5, 600, k.ink);
                ui.text(t.map_or("Toque algo", |t| t.artist.as_str()), rect(a.x, a.y + 29.0, a.w, 17.0), 12.5, 400, k.dim);
                rect(a.x, a.bottom() - 38.0, 122.0, 34.0)
            };
            if let Some(t) = t {
                use smooth_platform::media::Cmd;
                let (playing, prev, next) = (t.playing, t.can_prev, t.can_next);
                for (n, (glyph, label, cmd, can)) in [(g::PREV, "Anterior", Cmd::Prev, prev), (if playing { g::PAUSE } else { g::PLAY }, if playing { "Pausar" } else { "Tocar" }, Cmd::Toggle, true), (g::NEXT, "Próxima", Cmd::Next, next)].into_iter().enumerate() {
                    if can {
                        key(ui, &k, rect(keys.x + n as f32 * 44.0, keys.y, 34.0, 34.0), glyph, label, Act::Media(cmd), live);
                    }
                }
            }
        }
        Kind::Cotacao => {
            let codes = around::currencies(&o.text);
            if codes.is_empty() {
                return hint(ui, &k, a, g::GLOBE, "Escolha as moedas");
            }
            let (good, bad) = (if o.ground == Ground::Cor { k.ink } else { ui.c.good }, if o.ground == Ground::Cor { k.ink } else { ui.c.bad });
            let n = codes.len().min(if small { 1 } else if big { 4 } else { 2 });
            if small || big {
                ui.text(if o.name.is_empty() { "Cotação" } else { &o.name }, a.cut_top(20.0), 13.0, 600, k.tint);
            }
            let put = |ui: &Ui, r: Rect, code: &str, size: f32| {
                let q = st.quotes.iter().find(|q| q.code == code);
                ui.text(around::currency(code), rect(r.x, r.y, r.w, 18.0), 12.5, 600, k.dim);
                bold(ui, &q.map_or("…".into(), |q| format!("R$ {}", around::price(q.value))), rect(r.x, r.y + 18.0, r.w, size * 1.4), size);
                if let Some(q) = q {
                    let up = q.change >= 0.0;
                    ui.text(&format!("{} {}%", if up { "▲" } else { "▼" }, around::price(q.change.abs())), rect(r.x, r.y + 20.0 + size * 1.4, r.w, 17.0), 12.0, 600, if up { good } else { bad });
                }
            };
            if small {
                put(ui, rect(a.x, a.y + 4.0, a.w, a.h), codes[0], 24.0);
            } else if big {
                let h = a.h / n as f32;
                for (i, c) in codes.iter().take(n).enumerate() {
                    let r = rect(a.x, a.y + i as f32 * h, a.w, h);
                    let q = st.quotes.iter().find(|q| q.code == *c);
                    ui.text(around::currency(c), rect(r.x, r.cy() - 11.0, r.w * 0.4, 22.0), 14.5, 600, k.ink);
                    ui.right(&q.map_or("…".into(), |q| format!("R$ {}", around::price(q.value))), rect(r.x, r.cy() - 20.0, r.w, 24.0), 17.0, 600, k.ink);
                    if let Some(q) = q {
                        let up = q.change >= 0.0;
                        ui.right(&format!("{} {}%", if up { "▲" } else { "▼" }, around::price(q.change.abs())), rect(r.x, r.cy() + 4.0, r.w, 16.0), 11.5, 600, if up { good } else { bad });
                    }
                }
            } else {
                let w = a.w / n as f32;
                for (i, c) in codes.iter().take(n).enumerate() {
                    if i > 0 {
                        ui.p.fill(rect(a.x + i as f32 * w - 12.0, a.y + 16.0, 1.0, a.h - 32.0), 0.0, k.track);
                    }
                    put(ui, rect(a.x + i as f32 * w, a.cy() - 40.0, w - 14.0, 80.0), c, 26.0);
                }
            }
        }
        Kind::Site => {
            let b = a.cut_top(if big { 84.0 } else { 46.0 }).cut_left(if big { 84.0 } else { 46.0 });
            ui.p.fill(b, b.w * 0.3, k.tint);
            ui.p.icon(g::GLOBE, b, b.w * 0.46, k.on);
            ui.text(&o.host(), a.cut_bottom(18.0), 12.0, 400, k.dim);
            ui.text(if o.name.is_empty() { "Meu site" } else { &o.name }, a.cut_bottom(24.0), if big { 22.0 } else { 15.0 }, 600, k.ink);
        }
    }
}

/// The colours of the sky right now.
fn heaven(st: &State, k: Kind) -> Option<(Color, Color)> {
    let c = |a: u32, b: u32| Some((rgb(a), rgb(b)));
    let hour = minutes(st.now) / 60;
    match k {
        Kind::Clima => {
            let w = st.weather.as_ref()?;
            match (w.sky, w.day) {
                (Sky::Clear, true) => c(0x2f80e0, 0x7cc0f5),
                (Sky::Clear, false) => c(0x0d1533, 0x33407e),
                (Sky::Partly, true) => c(0x3f7fc4, 0x94b9da),
                (Sky::Partly, false) => c(0x151d38, 0x3f4a70),
                (Sky::Storm, _) => c(0x23273c, 0x565c80),
                (Sky::Rain, true) => c(0x3a566f, 0x6f8ea6),
                (Sky::Snow, true) => c(0x5d7f9f, 0xa3bdd1),
                (_, true) => c(0x5a6f85, 0x8fa3b5),
                (_, false) => c(0x1a2130, 0x3c475c),
            }
        }
        Kind::Sol => match hour {
            5..=7 => c(0x3b3f80, 0xe88f6c),
            8..=15 => c(0x2872cc, 0x79b8ee),
            16..=18 => c(0x5a3a7e, 0xf08a55),
            _ => c(0x0c1230, 0x2f3a72),
        },
        Kind::Lua => c(0x0a0e22, 0x262f5c),
        _ => None,
    }
}
fn dot(ui: &Ui, pts: &[(f32, f32)], fill: Color, line: Color, w: f32) {
    let v: Vec<smooth_compose::Pen> = pts.iter().map(|p| smooth_compose::Pen::Line(p.0, p.1)).collect();
    ui.p.outline(&[&v], fill, line, w);
}
/// A line through these points, and nothing between its ends.
fn trail(ui: &Ui, pts: &[(f32, f32)], col: Color, w: f32) {
    // There and back again, because every shape is closed.
    let mut v = pts.to_vec();
    v.extend(pts.iter().rev().skip(1).copied());
    dot(ui, &v, col.alpha(0.0), col, w);
}
/// The moon as it stands in the sky; from the south it is lit from the other side.
fn moon(ui: &Ui, x: f32, y: f32, r: f32, phase: f32, south: bool) {
    let (dark, light) = (rgb(0x2b3357), rgb(0xf4efdf));
    ui.p.circle(x, y, r * 1.16, light.alpha(0.05 + 0.09 * around::lit(phase)));
    ui.p.circle(x, y, r, dark);
    let (c, waxing) = ((phase * std::f32::consts::TAU).cos(), phase < 0.5);
    let side = if waxing != south { 1.0 } else { -1.0 };
    let n = 40;
    let mut v = vec![];
    for i in 0..=n {
        let t = std::f32::consts::PI * (i as f32 / n as f32 - 0.5);
        v.push((x + side * r * t.cos(), y + r * t.sin()));
    }
    for i in (0..=n).rev() {
        let t = std::f32::consts::PI * (i as f32 / n as f32 - 0.5);
        v.push((x + side * r * c * t.cos(), y + r * t.sin()));
    }
    if around::lit(phase) > 0.02 {
        dot(ui, &v, light, light.alpha(0.0), 0.0);
    }
    for (cx, cy, q) in [(-0.34f32, -0.30f32, 0.20f32), (0.26, -0.42, 0.12), (0.12, 0.10, 0.24), (-0.42, 0.34, 0.13), (0.42, 0.40, 0.15)] {
        ui.p.circle(x + cx * r, y + cy * r, q * r, rgb(0x6d6a72).alpha(0.16));
    }
}
/// The spots of a die.
fn die(ui: &Ui, k: &Look, r: Rect, n: i64) {
    ui.p.fill(r, r.w * 0.22, k.tint);
    let at = |x: f32, y: f32| ui.p.circle(r.cx() + x * r.w * 0.27, r.cy() + y * r.h * 0.27, r.w * 0.085, k.on);
    if n % 2 == 1 {
        at(0.0, 0.0);
    }
    if n > 1 {
        at(-1.0, -1.0);
        at(1.0, 1.0);
    }
    if n > 3 {
        at(1.0, -1.0);
        at(-1.0, 1.0);
    }
    if n == 6 {
        at(-1.0, 0.0);
        at(1.0, 0.0);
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
