//! The models of the quick settings: the same switches, laid out in different ways.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use super::quick::{brightness, foot, foot_height, mode_name};
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::{Control, Theme};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::media::Cmd;
use smooth_platform::power::Mode;
use std::rc::Rc;

const PAD: f32 = 16.0;
const GAP: f32 = 10.0;

pub const ALL: [(Control, &str, &str); 8] = [
    (Control::Classico, "Clássico", "O que você já usa"),
    (Control::Mosaico, "Mosaico", "Blocos, como no celular"),
    (Control::Colunas, "Colunas", "Largo, tudo de uma vez"),
    (Control::Medidores, "Medidores", "Som, brilho e energia em anéis"),
    (Control::Orbita, "Órbita", "Botões em volta da energia"),
    (Control::Energia, "Energia", "Bateria e modos em destaque"),
    (Control::Linhas, "Linhas", "Uma lista limpa"),
    (Control::Compacto, "Compacto", "Pequeno e direto"),
];

/// Everything that can be switched or started here.
#[derive(Clone, Copy, PartialEq)]
enum K {
    Net,
    Blue,
    Plane,
    Sound,
    Quiet,
    Focus,
    Dark,
    Night,
    Saver,
    Shot,
    Words,
    Film,
    Color,
    Cast,
    Access,
}
struct Key {
    glyph: char,
    name: String,
    sub: String,
    on: Option<bool>,
    act: Act,
    more: Option<Act>,
}
fn flag(on: bool) -> String {
    if on { tr("On") } else { tr("Off") }.to_string()
}
fn key(ui: &Ui, k: K) -> Key {
    let st = ui.st;
    let n = &st.net;
    let of = |glyph: char, name: &str, sub: String, on: Option<bool>, act: Act, more: Option<Act>| Key { glyph, name: name.into(), sub, on, act, more };
    let page = |q: Quick| Act::Open(What::Quick(q));
    let url = |s: &str| Act::Url(s.into());
    match k {
        K::Net => {
            let name = if n.name.is_empty() { tr("Not connected").to_string() } else { n.name.clone() };
            match n.wifi {
                Some(on) if n.wireless || n.name.is_empty() => of(if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { flag(false) }, Some(on), Act::Wifi(!on), Some(page(Quick::Wifi))),
                Some(_) => of(net_glyph(st), tr("Network"), name, Some(n.online), page(Quick::Wifi), Some(page(Quick::Wifi))),
                None => of(net_glyph(st), tr("Network"), name, Some(n.online), url("ms-settings:network"), None),
            }
        }
        K::Blue => {
            let on = n.bluetooth.unwrap_or(false);
            let sub = match n.devices.iter().find(|d| d.connected) {
                _ if n.bluetooth.is_none() => tr("Not available").to_string(),
                Some(d) if on => d.name.clone(),
                _ => flag(on),
            };
            of(g::BLUETOOTH, "Bluetooth", sub, Some(on), if n.bluetooth.is_some() { Act::Bluetooth(!on) } else { url("ms-settings:bluetooth") }, n.bluetooth.map(|_| page(Quick::Bluetooth)))
        }
        K::Plane => {
            let on = plane(st);
            of('\u{E709}', "Modo avião", flag(on), Some(on), if n.wifi.is_none() && n.bluetooth.is_none() { url("ms-settings:network-airplanemode") } else { Act::Airplane(!on) }, None)
        }
        K::Sound => {
            let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
            let on = out.is_some() && !st.sound.muted;
            of(if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER }, tr("Sound"), out.map_or(tr("No output").to_string(), |d| d.name.clone()), Some(on), Act::Mute, Some(page(Quick::Sound)))
        }
        K::Quiet => {
            let on = st.cfg.alerts.do_not_disturb;
            of(g::BELL, "Não perturbe", flag(on), Some(on), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true)), None)
        }
        K::Focus => {
            let on = st.timer.as_ref().is_some_and(|t| t.focus);
            of(g::FOCUS, tr("Focus"), flag(on), Some(on), if on { Act::TimerStop } else { Act::Focus }, None)
        }
        K::Dark => {
            let on = ui.c.dark;
            of(g::MOON, "Tema escuro", flag(on), Some(on), Act::Set(Rc::new(move |c| c.look.theme = if on { Theme::Light } else { Theme::Dark })), None)
        }
        K::Night => {
            let act = if st.night.is_some() { Act::Night } else { url("ms-settings:nightlight") };
            of(g::NIGHT, tr("Night light"), st.night.map_or(String::new(), flag), st.night, act, Some(url("ms-settings:nightlight")))
        }
        K::Saver => {
            let b = st.battery;
            let on = b.is_some_and(|b| b.saver);
            let free = b.is_some_and(|b| !b.plugged) || on;
            of(g::LEAF, "Economia de bateria", if free { flag(on) } else { "Só fora da tomada".into() }, Some(on), if free { Act::Saver(!on) } else { page(Quick::Power) }, Some(page(Quick::Power)))
        }
        K::Shot => of(g::PICTURE, "Print", String::new(), None, Act::Snip, None),
        K::Words => of(g::COPY, "Copiar texto", String::new(), None, Act::Words, None),
        K::Film => of(if st.filming { g::STOP } else { g::CAMERA }, if st.filming { "Parar" } else { "Gravar" }, String::new(), st.filming.then_some(true), Act::Film, None),
        K::Color => of(g::PICKER, tr("Colour picker"), String::new(), None, Act::ColorPicker, None),
        K::Cast => of(g::CAST, tr("Cast"), String::new(), None, url("ms-settings-connectabledevices:devicediscovery"), None),
        K::Access => of(g::ACCESS, tr("Accessibility"), String::new(), None, url("ms-settings:easeofaccess"), None),
    }
}
/// No radio is on, though there is one.
pub fn plane(st: &State) -> bool {
    let v = [st.net.wifi, st.net.bluetooth];
    v.iter().any(|r| r.is_some()) && v.iter().all(|r| *r != Some(true))
}

struct Way {
    glyph: char,
    name: String,
    sub: &'static str,
    on: bool,
    act: Act,
}
/// How the computer uses its power: the modes of Windows, or where it has none the first of its plans.
fn ways(st: &State) -> Vec<Way> {
    match st.mode {
        Some(m) => [(Mode::Efficiency, g::LEAF, "Dura mais"), (Mode::Balanced, g::SPEED, "Meio-termo"), (Mode::Performance, g::BOLT, "Mais rápido")]
            .into_iter()
            .map(|(x, glyph, sub)| Way { glyph, name: mode_name(x).into(), sub, on: x == m, act: Act::Mode(x) })
            .collect(),
        None => st.plans.iter().take(3).map(|p| Way { glyph: g::SPEED, name: p.name.clone(), sub: "Plano", on: p.active, act: Act::Plan(p.id) }).collect(),
    }
}
fn way_name(st: &State) -> String {
    ways(st).into_iter().find(|w| w.on).map_or(tr("Power").to_string(), |w| w.name)
}
/// What the battery is doing, in a few words.
fn charge(st: &State) -> String {
    match st.battery {
        Some(b) if b.charging => tr("Charging").into(),
        Some(b) if b.plugged => tr("Plugged in").into(),
        Some(b) => b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60))),
        None => "Ligado na tomada".into(),
    }
}
fn juice(ui: &Ui) -> Color {
    match ui.st.battery {
        Some(b) if b.percent <= 15 && !b.plugged => ui.c.bad,
        Some(_) => ui.c.good,
        None => ui.c.accent,
    }
}

/// Text in its place, a little smaller when it would be cut.
fn snug(ui: &Ui, s: &str, r: Rect, size: f32, weight: u16, col: Color) {
    let w = ui.p.measure(s, size, weight);
    ui.center(s, r, if w > r.w { (size * r.w / w).max(size * 0.82) } else { size }, weight, col);
}
/// A round button; with `name` its name is below it.
fn round(ui: &mut Ui, r: Rect, d: f32, k: Key, name: bool) {
    let c = ui.c;
    let lit = k.on == Some(true);
    let q = if name { rect(r.x, r.y, r.w, d) } else { r }.center(d, d);
    ui.p.fill(q, d / 2.0, if lit { c.accent } else { c.track });
    ui.p.icon(k.glyph, q, d * 0.38, if lit { c.on_accent } else { c.text });
    if name {
        // Short enough for its place.
        let name = match k.name.as_str() {
            "Modo avião" => "Avião",
            "Não perturbe" => "Quieto",
            "Tema escuro" => "Escuro",
            n => n,
        };
        snug(ui, name, rect(r.x, q.bottom() + 5.0, r.w, 16.0), 11.0, 400, c.dim);
    }
    press(ui, q, d / 2.0, k);
}
/// Make it work: a click switches, a right click leads further.
fn press(ui: &mut Ui, r: Rect, glow: f32, k: Key) {
    let label = if k.sub.is_empty() { k.name.clone() } else { format!("{}: {}", k.name, k.sub) };
    let s = ui.spot(r, &label, glow, k.act);
    s.tip = Some(label);
    if let Some(m) = k.more {
        s.alt = m;
    }
    if let Some(on) = k.on {
        s.role = Role::Toggle(on);
    }
}
/// Glyph, name and state in a line, and an arrow where there is more.
fn line(ui: &mut Ui, r: Rect, k: Key, ground: bool) {
    let c = ui.c;
    let lit = k.on == Some(true);
    if ground {
        ui.p.fill(r, 15.0, if lit { c.accent.alpha(0.22) } else { c.card });
    }
    let more = k.more.clone();
    let (glyph, name, sub) = (k.glyph, k.name.clone(), k.sub.clone());
    press(ui, r, 15.0, k);
    let mut a = r.inset(10.0, 0.0);
    let i = a.cut_left(34.0).center(34.0, 34.0);
    ui.p.circle(i.cx(), i.cy(), 17.0, if lit { c.accent } else { c.track });
    ui.p.icon(glyph, i, 15.0, if lit { c.on_accent } else { c.text });
    a.cut_left(10.0);
    if let Some(m) = more {
        let b = a.cut_right(20.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        ui.spot(rect(b.x - 6.0, r.y, r.right() - b.x + 6.0, r.h), &format!("{name}: {}", tr("more")), 15.0, m);
    }
    ui.text(&name, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(&sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
}
/// A slider that stands: it fills from below.
fn upright(ui: &mut Ui, r: Rect, v: f32, glyph: char, label: &str, slide: Slide) {
    let c = ui.c;
    let v = v.clamp(0.0, 1.0);
    ui.p.fill(r, 22.0, c.track);
    let h = 44.0 + (r.h - 44.0) * v;
    ui.p.fill(rect(r.x, r.bottom() - h, r.w, h), 22.0, c.accent);
    ui.p.icon(glyph, rect(r.x, r.bottom() - 46.0, r.w, 40.0), 19.0, c.on_accent);
    let s = ui.spot(r, label, 22.0, Act::Slide(slide));
    (s.role, s.glow, s.value) = (Role::Slider, None, v);
}
/// A thin line with a knob, its glyph before it and its value after it.
fn thin(ui: &mut Ui, r: Rect, v: f32, glyph: char, label: &str, slide: Slide) {
    let c = ui.c;
    let mut a = r;
    ui.p.icon(glyph, a.cut_left(26.0), 16.0, c.text);
    a.cut_left(8.0);
    ui.right(&percent(v), a.cut_right(40.0), 11.5, 600, c.dim);
    a.cut_right(6.0);
    let q = a.center(a.w, 24.0);
    let b = rect(q.x, q.cy() - 3.0, q.w, 6.0);
    ui.p.fill(b, 3.0, c.track);
    ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
    ui.p.circle(b.x + 7.0 + (b.w - 14.0) * v, b.cy(), 8.0, c.accent.mix(c.text, 0.35));
    let s = ui.spot(q, label, 0.0, Act::Slide(slide));
    (s.role, s.glow, s.value) = (Role::Slider, None, v);
}
#[derive(Clone, Copy, PartialEq)]
enum How {
    Thick,
    Thin,
}
/// Brightness, where the screen has one, and volume. Each `h` tall.
fn sliders(ui: &mut Ui, a: &mut Rect, h: f32, how: How) {
    let st = ui.st;
    let v = if st.sound.muted { 0.0 } else { st.sound.volume };
    let light = brightness(st, ui.ctx).map(|s| (s.level, g::SUN, tr("Brightness"), Slide::Brightness(s.monitor)));
    for (v, glyph, label, s) in light.into_iter().chain([(v, volume_glyph(st), tr("Volume"), Slide::Volume)]) {
        let r = a.cut_top(h);
        match how {
            How::Thick => ui.slider(r, v, Some(glyph), label, s),
            How::Thin => thin(ui, r, v, glyph, label, s),
        }
        a.cut_top(GAP);
    }
}
fn slider_count(st: &State, ctx: Ctx) -> f32 {
    1.0 + brightness(st, ctx).is_some() as u8 as f32
}
/// The power modes side by side.
fn modes(ui: &mut Ui, r: Rect, words: bool) {
    let c = ui.c;
    let v = ways(ui.st);
    if v.is_empty() {
        return;
    }
    ui.p.fill(r, 15.0, c.well);
    let cells = r.inset(3.0, 3.0).columns(v.len(), 3.0);
    for (w, q) in v.into_iter().zip(cells) {
        if w.on {
            ui.p.fill(q, 12.0, c.accent);
        }
        let col = if w.on { c.on_accent } else { c.text };
        if words {
            ui.p.icon(w.glyph, rect(q.x, q.y + 5.0, q.w, 20.0), 15.0, col);
            snug(ui, &w.name, rect(q.x + 3.0, q.bottom() - 21.0, q.w - 6.0, 16.0), 11.0, 600, col);
        } else {
            ui.p.icon(w.glyph, q, 16.0, col);
        }
        let s = ui.spot(q, &w.name, 12.0, w.act);
        s.role = Role::Radio(w.on);
        s.tip = (!words).then(|| w.name.clone());
    }
}
/// What is playing, with its keys. `tall`: the picture above the words.
fn music(ui: &mut Ui, r: Rect, tall: bool) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 22.0, c.card);
    let mut a = r.inset(12.0, 12.0);
    // Where it is narrow the title matters more than going back.
    let narrow = !tall && r.w < 260.0;
    let keys = if tall { a.cut_bottom(32.0) } else { a.cut_right(if narrow { 66.0 } else { 108.0 }).center(108.0, 32.0) };
    let keys = if narrow { rect(keys.right() - 87.0, keys.y, 66.0, 32.0) } else { keys };
    let on = st.track.is_some();
    let side = if tall { 46.0 } else { a.h.min(44.0) };
    let pic = if tall { rect(a.x, a.y, side, side) } else { a.cut_left(side).center(side, side) };
    match &st.cover {
        Some((_, b, _)) if on => ui.p.image(b, pic, 11.0, 1.0),
        _ => {
            ui.p.fill(pic, 11.0, c.track);
            ui.p.icon('\u{E8D6}', pic, 17.0, c.dim);
        }
    }
    let t = if tall { rect(a.x, pic.bottom() + 6.0, a.w, 36.0) } else { rect(a.x + 10.0, r.cy() - 18.0, a.w - 14.0, 36.0) };
    let (title, artist) = st.track.as_ref().map_or(("Nada tocando", ""), |t| (t.title.as_str(), t.artist.as_str()));
    ui.text(title, rect(t.x, t.y, t.w, 18.0), 13.0, 600, if on { c.text } else { c.dim });
    ui.text(artist, rect(t.x, t.y + 18.0, t.w, 16.0), 11.5, 400, c.dim);
    let (playing, prev, next) = st.track.as_ref().map_or((false, false, false), |t| (t.playing, t.can_prev, t.can_next));
    let all = [(g::PREV, tr("Previous"), Cmd::Prev, prev), (if playing { g::PAUSE } else { g::PLAY }, if playing { tr("Pause") } else { tr("Play") }, Cmd::Toggle, on), (g::NEXT, tr("Next"), Cmd::Next, next)];
    for ((glyph, name, cmd, can), q) in all.into_iter().skip(narrow as usize).zip(keys.columns(if narrow { 2 } else { 3 }, 4.0)) {
        ui.p.icon(glyph, q, 15.0, if can { c.text } else { c.faint });
        if can {
            ui.spot(q.center(32.0, 32.0), name, 16.0, Act::Media(cmd));
        }
    }
}
/// A battery as large as `r`, with its charge in it. Without one, a plug.
fn cell(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let v = ui.st.battery.map_or(1.0, |b| b.percent as f32 / 100.0);
    let body = rect(r.x, r.y, r.w - 8.0, r.h);
    ui.p.fill(rect(body.right() + 2.0, r.cy() - r.h * 0.16, 5.0, r.h * 0.32), 2.5, c.track);
    ui.p.fill(body, r.h * 0.3, c.track);
    let q = body.inset(4.0, 4.0);
    let col = juice(ui);
    ui.p.fill(rect(q.x, q.y, (q.w * v).max(q.h * 0.5), q.h), q.h * 0.28, col);
    if ui.st.battery.is_none_or(|b| b.plugged) {
        ui.p.icon(g::BOLT, body, r.h * 0.42, if col.contrast(Color::WHITE) > 3.0 { Color::WHITE } else { Color::BLACK.alpha(0.75) });
    }
}
fn dial(ui: &Ui, r: Rect, w: f32, v: f32, col: Color, big: &str, glyph: char) {
    let c = ui.c;
    let rad = (r.w.min(r.h) - w) / 2.0;
    ui.p.ring(r.cx(), r.cy(), rad, w, v, col, c.track);
    ui.p.icon(glyph, rect(r.x, r.cy() - r.h * 0.27, r.w, r.h * 0.24), r.h * 0.17, c.dim);
    ui.center(big, rect(r.x, r.cy() - r.h * 0.05, r.w, r.h * 0.26), r.h * 0.2, 650, c.text);
}
fn energy_dial(ui: &Ui, r: Rect, w: f32) {
    let st = ui.st;
    match &st.battery {
        Some(b) => dial(ui, r, w, b.percent as f32 / 100.0, juice(ui), &smooth_core::i18n::percent(b.percent), if b.plugged { g::BOLT } else { battery_glyph(b) }),
        // How much of its strength the computer may use.
        None => {
            let v = match st.mode {
                Some(Mode::Efficiency) => 0.34,
                Some(Mode::Performance) => 1.0,
                _ => 0.67,
            };
            dial(ui, r, w, v, ui.c.accent, "", g::BOLT);
            let name = way_name(st);
            snug(ui, &name, rect(r.x + w * 2.0, r.cy(), r.w - w * 4.0, 18.0), r.h * 0.115, 600, ui.c.text);
        }
    }
}
fn shorts(ui: &mut Ui, r: Rect, d: f32, names: bool, v: &[K]) {
    for (k, q) in v.iter().zip(r.columns(v.len(), 6.0)) {
        let k = key(ui, *k);
        round(ui, q, d, k, names);
    }
}
fn has_ways(st: &State) -> bool {
    !ways(st).is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = slider_count(st, ctx);
    let way = |h: f32| if has_ways(st) { h } else { 0.0 };
    let (w, h) = match st.cfg.look.control {
        Control::Classico => return (0.0, 0.0),
        Control::Mosaico => (372.0, 160.0 * 2.0 + 2.0 * 12.0 + 2.0 * 80.0),
        Control::Colunas => (780.0, 268.0 + 12.0 + 82.0),
        Control::Medidores => (420.0, 122.0 + 8.0 + 24.0 + 14.0 + way(62.0) + 2.0 * 58.0 + GAP + 12.0 + 80.0),
        Control::Orbita => (400.0, 340.0 + 12.0 + way(62.0) + n * 40.0),
        Control::Energia => (400.0, 92.0 + 12.0 + way(100.0) + if st.battery.is_some() { 64.0 } else { 0.0 } + n * 46.0 + 80.0),
        Control::Linhas => (340.0, 8.0 * 44.0 + 8.0 + way(50.0) + n * 40.0),
        Control::Compacto => (292.0, 2.0 * 58.0 + n * 40.0 + way(48.0)),
    };
    (w, h + PAD * 2.0 + foot_height(st, w - PAD * 2.0))
}

pub fn draw(ui: &mut Ui) {
    let mut a = ui.p.area().inset(PAD, PAD);
    let st = ui.st;
    let c = ui.c;
    let gauge = |m: &mut Rect, h: f32| if has_ways(st) { Some(m.cut_top(h)) } else { None };
    match st.cfg.look.control {
        Control::Classico => {}
        Control::Mosaico => {
            let mut top = a.cut_top(160.0);
            a.cut_top(12.0);
            let q = top.cut_left(164.0);
            top.cut_left(12.0);
            ui.p.fill(q, 22.0, c.card);
            let q = q.inset(12.0, 10.0);
            for (row, ks) in [[K::Net, K::Blue], [K::Plane, K::Quiet]].iter().enumerate() {
                shorts(ui, rect(q.x, q.y + row as f32 * 72.0, q.w, 68.0), 48.0, true, ks);
            }
            music(ui, top, true);
            let mut mid = a.cut_top(160.0);
            a.cut_top(12.0);
            let bright = mid.cut_left(76.0);
            mid.cut_left(12.0);
            let vol = mid.cut_left(76.0);
            mid.cut_left(12.0);
            match brightness(st, ui.ctx) {
                Some(s) => upright(ui, bright, s.level, g::SUN, tr("Brightness"), Slide::Brightness(s.monitor)),
                None => {
                    // This screen takes no brightness: two switches instead.
                    ui.p.fill(bright, 22.0, c.card);
                    for (n, k) in [K::Cast, K::Access].into_iter().enumerate() {
                        let k = key(ui, k);
                        round(ui, rect(bright.x, bright.y + n as f32 * 80.0, bright.w, 80.0), 52.0, k, false);
                    }
                }
            }
            upright(ui, vol, if st.sound.muted { 0.0 } else { st.sound.volume }, volume_glyph(st), tr("Volume"), Slide::Volume);
            ui.p.fill(mid, 22.0, c.card);
            let mut q = mid.inset(12.0, 12.0);
            let ring = rect(q.x, q.y, 52.0, 52.0);
            let v = st.battery.map_or(1.0, |b| b.percent as f32 / 100.0);
            ui.p.ring(ring.cx(), ring.cy(), 22.0, 5.0, v, juice(ui), c.track);
            ui.p.icon(if st.battery.is_none_or(|b| b.plugged) { g::BOLT } else { g::LEAF }, ring, 17.0, c.text);
            let t = rect(ring.right() + 9.0, q.y, q.right() - ring.right() - 9.0, 52.0);
            match &st.battery {
                Some(b) => ui.text(&smooth_core::i18n::percent(b.percent), rect(t.x, t.y + 5.0, t.w, 22.0), 17.0, 650, c.text),
                None => ui.text(tr("Power"), rect(t.x, t.y + 6.0, t.w, 20.0), 14.0, 600, c.text),
            }
            ui.text(&way_name(st), rect(t.x, t.y + 27.0, t.w, 16.0), 11.0, 400, c.dim);
            ui.spot(rect(q.x, q.y, q.w, 52.0), tr("Power"), 14.0, Act::Open(What::Quick(Quick::Power)));
            let q = q.cut_bottom(66.0);
            modes(ui, rect(q.x - 4.0, q.y + 16.0, q.w + 8.0, 50.0), false);
            shorts(ui, a.cut_top(80.0), 54.0, true, &[K::Focus, K::Night, K::Dark, K::Sound]);
            shorts(ui, a.cut_top(80.0), 54.0, true, &[K::Shot, K::Words, K::Film, K::Color]);
        }
        Control::Colunas => {
            let cols = a.cut_top(268.0).columns(3, 12.0);
            for q in &cols {
                ui.p.fill(*q, 20.0, c.card);
            }
            let title = |ui: &Ui, q: &mut Rect, s: &str| ui.text(s, q.cut_top(30.0).inset(4.0, 0.0), 12.5, 600, ui.c.dim);
            let mut q = cols[0].inset(12.0, 10.0);
            title(ui, &mut q, "Conexões");
            for k in [K::Net, K::Blue, K::Plane, K::Quiet] {
                let k = key(ui, k);
                line(ui, q.cut_top(54.0).inset(0.0, 2.0), k, false);
            }
            let mut q = cols[1].inset(12.0, 10.0);
            title(ui, &mut q, tr("Power"));
            let v = ways(st);
            let mut top = q.cut_top(if v.is_empty() { 200.0 } else { 76.0 });
            let dial = top.cut_left(76.0).center(72.0, 72.0);
            let pct = st.battery.map_or(1.0, |b| b.percent as f32 / 100.0);
            ui.p.ring(dial.cx(), dial.cy(), 31.0, 7.0, pct, juice(ui), c.track);
            ui.p.icon(if st.battery.is_none_or(|b| b.plugged) { g::BOLT } else { g::LEAF }, dial, 22.0, c.text);
            top.cut_left(12.0);
            ui.text(&st.battery.map_or(way_name(st), |b| smooth_core::i18n::percent(b.percent)), rect(top.x, top.cy() - 24.0, top.w, 26.0), if st.battery.is_some() { 22.0 } else { 15.0 }, 650, c.text);
            ui.text(&charge(st), rect(top.x, top.cy() + 4.0, top.w, 16.0), 11.5, 400, c.dim);
            ui.spot(rect(q.x, dial.y, q.w, 72.0), tr("Power"), 14.0, Act::Open(What::Quick(Quick::Power)));
            q.cut_top(6.0);
            for w in v {
                let r = q.cut_top(44.0).inset(0.0, 2.0);
                ui.p.fill(r, 12.0, if w.on { c.accent } else { c.track });
                let col = if w.on { c.on_accent } else { c.text };
                let mut t = r.inset(12.0, 0.0);
                ui.p.icon(w.glyph, t.cut_left(20.0), 15.0, col);
                t.cut_left(9.0);
                ui.right(w.sub, t.cut_right(76.0), 11.0, 400, col.alpha(0.75));
                ui.text(&w.name, t, 13.0, 600, col);
                ui.spot(r, &w.name, 12.0, w.act).role = Role::Radio(w.on);
            }
            let mut q = cols[2].inset(12.0, 10.0);
            title(ui, &mut q, "Som e tela");
            sliders(ui, &mut q, 36.0, How::Thick);
            let k = key(ui, K::Sound);
            line(ui, q.cut_top(52.0), k, false);
            let m = q.cut_bottom(if brightness(st, ui.ctx).is_some() { 66.0 } else { 72.0 });
            music(ui, rect(m.x - 6.0, m.y, m.w + 12.0, m.h), false);
            a.cut_top(16.0);
            shorts(ui, a.cut_top(78.0), 50.0, true, &[K::Focus, K::Night, K::Dark, K::Shot, K::Words, K::Film, K::Color, K::Cast]);
        }
        Control::Medidores => {
            let light = brightness(st, ui.ctx);
            let vol = if st.sound.muted { 0.0 } else { st.sound.volume };
            let mut top = a.cut_top(154.0);
            a.cut_top(14.0);
            let cols = top.columns(3, 12.0);
            top = cols[1];
            for (q, v, glyph, name, slide) in [
                Some((cols[0], vol, volume_glyph(st), tr("Volume"), Slide::Volume)),
                light.map(|s| (cols[2], s.level, g::SUN, tr("Brightness"), Slide::Brightness(s.monitor))),
            ]
            .into_iter()
            .flatten()
            {
                let r = rect(q.x, q.y + 8.0, q.w, 106.0).center(106.0, 106.0);
                dial(ui, r, 10.0, v, c.accent, &percent(v), glyph);
                let b = rect(q.x + 8.0, q.y + 130.0, q.w - 16.0, 24.0);
                let bar = rect(b.x, b.cy() - 3.0, b.w, 6.0);
                ui.p.fill(bar, 3.0, c.track);
                ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(6.0), 6.0), 3.0, c.accent);
                ui.p.circle(bar.x + 7.0 + (bar.w - 14.0) * v, bar.cy(), 8.0, c.accent.mix(c.text, 0.35));
                let s = ui.spot(b, name, 0.0, Act::Slide(slide));
                (s.role, s.glow, s.value) = (Role::Slider, None, v);
            }
            if light.is_none() {
                let s = st.stats.cpu;
                let r = rect(cols[2].x, cols[2].y + 8.0, cols[2].w, 106.0).center(106.0, 106.0);
                dial(ui, r, 10.0, s, c.accent, &percent(s), g::CPU);
                ui.center(tr("Processor"), rect(cols[2].x, cols[2].y + 132.0, cols[2].w, 18.0), 11.5, 400, c.dim);
            }
            let r = rect(top.x, top.y, top.w, 122.0).center(122.0, 122.0);
            energy_dial(ui, r, 13.0);
            snug(ui, &charge(st), rect(top.x, top.y + 132.0, top.w, 18.0), 11.5, 400, c.dim);
            ui.spot(r, tr("Power"), 61.0, Act::Open(What::Quick(Quick::Power)));
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            for ks in [[K::Net, K::Blue], [K::Plane, K::Sound]] {
                for (k, q) in ks.into_iter().zip(a.cut_top(58.0).columns(2, GAP)) {
                    let k = key(ui, k);
                    line(ui, q, k, true);
                }
                a.cut_top(if ks[0] == K::Net { GAP } else { 12.0 });
            }
            shorts(ui, a.cut_top(80.0), 48.0, true, &[K::Quiet, K::Dark, K::Night, K::Shot, K::Words, K::Film]);
        }
        Control::Orbita => {
            let q = a.cut_top(340.0);
            a.cut_top(12.0);
            let (x, y) = (q.cx(), q.cy() - 6.0);
            let far = 134.0;
            ui.p.ring(x, y, far, 1.5, 0.0, c.line, c.line);
            let hub = rect(x - 72.0, y - 72.0, 144.0, 144.0);
            ui.p.circle(x, y, 84.0, c.card);
            energy_dial(ui, hub, 11.0);
            ui.center(&if st.battery.is_some() { way_name(st) } else { String::new() }, rect(hub.x + 24.0, y + 30.0, 96.0, 16.0), 11.0, 400, c.dim);
            ui.spot(hub, tr("Power"), 72.0, Act::Open(What::Quick(Quick::Power)));
            let v = [K::Net, K::Blue, K::Quiet, K::Night, K::Dark, K::Shot, K::Focus, K::Plane];
            for (n, k) in v.into_iter().enumerate() {
                let t = std::f32::consts::TAU * (n as f32 / v.len() as f32) - std::f32::consts::FRAC_PI_2;
                let (px, py) = (x + far * t.cos(), y + far * t.sin());
                // The line ends where a button is.
                ui.p.circle(px, py, 31.0, if c.dark { c.solid } else { c.raised });
                let k = key(ui, k);
                round(ui, rect(px - 27.0, py - 27.0, 54.0, 54.0), 54.0, k, false);
            }
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Energia => {
            let mut top = a.cut_top(92.0);
            a.cut_top(12.0);
            ui.p.fill(top, 22.0, c.card);
            ui.spot(top, tr("Power"), 22.0, Act::Open(What::Quick(Quick::Power)));
            top = top.inset(18.0, 0.0);
            let pic = top.cut_right(124.0).center(124.0, 56.0);
            cell(ui, pic);
            top.cut_right(12.0);
            match &st.battery {
                Some(b) => ui.text(&smooth_core::i18n::percent(b.percent), rect(top.x, top.cy() - 32.0, top.w, 40.0), 34.0, 650, c.text),
                None => ui.text(&way_name(st), rect(top.x, top.cy() - 26.0, top.w, 28.0), 20.0, 650, c.text),
            }
            ui.text(&charge(st), rect(top.x, top.cy() + 11.0, top.w, 18.0), 12.5, 400, c.dim);
            if let Some(mut r) = gauge(&mut a, 100.0) {
                r.cut_bottom(12.0);
                let v = ways(st);
                let n = v.len();
                for (w, q) in v.into_iter().zip(r.columns(n, GAP)) {
                    ui.p.fill(q, 18.0, if w.on { c.accent } else { c.card });
                    let col = if w.on { c.on_accent } else { c.text };
                    ui.p.icon(w.glyph, rect(q.x, q.y + 12.0, q.w, 26.0), 21.0, col);
                    snug(ui, &w.name, rect(q.x + 5.0, q.y + 44.0, q.w - 10.0, 18.0), 12.5, 600, col);
                    ui.center(w.sub, rect(q.x + 5.0, q.y + 62.0, q.w - 10.0, 16.0), 11.0, 400, col.alpha(0.75));
                    ui.spot(q, &w.name, 18.0, w.act).role = Role::Radio(w.on);
                }
            }
            if st.battery.is_some() {
                let mut r = a.cut_top(64.0);
                r.cut_bottom(12.0);
                let k = key(ui, K::Saver);
                switch(ui, r, k, true);
            }
            sliders(ui, &mut a, 36.0, How::Thick);
            shorts(ui, a.cut_top(80.0), 48.0, true, &[K::Net, K::Blue, K::Plane, K::Quiet, K::Dark, K::Night]);
        }
        Control::Linhas => {
            let last = if st.battery.is_some() { K::Saver } else { K::Focus };
            for k in [K::Net, K::Blue, K::Sound, K::Plane, K::Quiet, K::Dark, K::Night, last] {
                let r = a.cut_top(44.0);
                let k = key(ui, k);
                switch(ui, r, k, false);
                ui.p.fill(rect(r.x + 40.0, r.bottom() - 1.0, r.w - 44.0, 1.0), 0.0, c.line);
            }
            a.cut_top(8.0);
            if let Some(mut r) = gauge(&mut a, 50.0) {
                r.cut_bottom(10.0);
                let v: Vec<_> = ways(st).into_iter().map(|w| (w.name, w.on, w.act)).collect();
                ui.segments(r, &v);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Compacto => {
            for ks in [[K::Net, K::Blue, K::Plane, K::Quiet, K::Night], [K::Dark, K::Shot, K::Words, K::Film, K::Focus]] {
                shorts(ui, a.cut_top(48.0), 46.0, false, &ks);
                a.cut_top(GAP);
            }
            if let Some(mut r) = gauge(&mut a, 48.0) {
                r.cut_bottom(8.0);
                modes(ui, r, false);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
    }
    foot(ui, &mut a);
}
/// A line with a switch at its end.
fn switch(ui: &mut Ui, r: Rect, k: Key, ground: bool) {
    let c = ui.c;
    let on = k.on == Some(true);
    if ground {
        ui.p.fill(r, 16.0, c.card);
    }
    let mut a = r.inset(if ground { 14.0 } else { 6.0 }, 0.0);
    ui.p.icon(k.glyph, a.cut_left(22.0), 16.0, if on { c.accent } else { c.text });
    a.cut_left(12.0);
    let t = a.cut_right(40.0).center(40.0, 22.0);
    ui.p.fill(t, 11.0, if on { c.accent } else { c.track });
    ui.p.circle(if on { t.right() - 11.0 } else { t.x + 11.0 }, t.cy(), 8.0, if on { c.on_accent } else { c.dim });
    a.cut_right(10.0);
    let more = k.more.clone();
    let (name, sub) = (k.name.clone(), k.sub.clone());
    press(ui, r, if ground { 16.0 } else { 11.0 }, k);
    if let Some(m) = more {
        let b = a.cut_right(22.0);
        ui.p.icon(g::RIGHT, b, 10.0, c.dim);
        ui.spot(b.center(30.0, 32.0), &format!("{name}: {}", tr("more")), 11.0, m);
    }
    let w = (ui.p.measure(&name, 13.0, 600) + 10.0).min(a.w);
    ui.text(&name, a.cut_left(w), 13.0, 600, c.text);
    // Whether it is on the switch says already.
    if sub != tr("On") && sub != tr("Off") {
        ui.right(&sub, a, 11.5, 400, c.dim);
    }
}

/// A small sketch of a model, for the gallery.
pub fn sketch(ui: &Ui, pic: Rect, m: Control) {
    let (glass, dim, hot) = (Color::BLACK.alpha(0.55), Color::WHITE.alpha(0.30), ui.c.accent);
    let f = |r: Rect, q: f32, k: Color| ui.p.fill(r, q, k);
    let dots = |x: f32, y: f32, n: usize, step: f32, r: f32| (0..n).for_each(|i| ui.p.circle(x + i as f32 * step, y, r, if i == 0 { hot } else { dim }));
    let h = pic.h - 14.0;
    let at = |w: f32| rect(pic.cx() - w / 2.0, pic.y + 7.0, w, h);
    let (w, q) = match m {
        Control::Colunas => (pic.w - 18.0, 8.0),
        Control::Compacto => (h * 0.78, 8.0),
        Control::Linhas => (h * 0.8, 8.0),
        _ => (h * 0.92, 8.0),
    };
    let mut a = at(w);
    if m == Control::Compacto {
        a = rect(a.x, a.y + h * 0.16, a.w, h * 0.7);
    }
    f(a, q, glass);
    let mut b = a.inset(6.0, 6.0);
    let row = |b: &mut Rect, h: f32| {
        let r = b.cut_top(h);
        b.cut_top(4.0);
        r
    };
    match m {
        Control::Classico => {
            for n in 0..2 {
                for (i, r) in row(&mut b, h * 0.15).columns(2, 4.0).into_iter().enumerate() {
                    f(r, 4.0, if n + i == 0 { hot } else { dim });
                }
            }
            f(row(&mut b, h * 0.1), 4.0, hot);
            for r in row(&mut b, h * 0.15).columns(4, 3.0) {
                f(r, 3.0, dim);
            }
        }
        Control::Mosaico => {
            let u = (b.h - 4.0) / 2.0;
            for r in row(&mut b, u).columns(2, 4.0) {
                f(r, 5.0, dim);
            }
            let c = b.columns(4, 4.0);
            f(c[0], 5.0, hot);
            f(c[1], 5.0, hot);
            f(rect(c[2].x, c[2].y, c[3].right() - c[2].x, c[2].h), 5.0, dim);
        }
        Control::Colunas => {
            for r in row(&mut b, h * 0.52).columns(3, 4.0) {
                f(r, 4.0, dim);
            }
            dots(b.x + 6.0, b.y + 6.0, 8, (b.w - 12.0) / 7.0, 3.5);
        }
        Control::Medidores => {
            for (i, r) in row(&mut b, h * 0.36).columns(3, 4.0).into_iter().enumerate() {
                ui.p.ring(r.cx(), r.cy(), r.w * 0.38, 3.0, [0.6, 0.8, 0.4][i], hot, dim);
            }
            for r in row(&mut b, h * 0.16).columns(2, 4.0) {
                f(r, 4.0, dim);
            }
            f(row(&mut b, h * 0.12), 4.0, dim);
        }
        Control::Orbita => {
            let (x, y, r) = (b.cx(), b.cy(), b.w * 0.36);
            ui.p.ring(x, y, r * 0.5, 3.5, 0.75, hot, dim);
            for i in 0..8 {
                let t = std::f32::consts::TAU * i as f32 / 8.0;
                ui.p.circle(x + r * 1.12 * t.cos(), y + r * 1.12 * t.sin(), 4.0, if i % 3 == 0 { hot } else { dim });
            }
        }
        Control::Energia => {
            let r = row(&mut b, h * 0.3);
            f(r, 6.0, dim);
            f(rect(r.x, r.y, r.w * 0.7, r.h), 6.0, hot);
            for (i, r) in row(&mut b, h * 0.24).columns(3, 4.0).into_iter().enumerate() {
                f(r, 4.0, if i == 1 { hot } else { dim });
            }
            f(row(&mut b, h * 0.1), 4.0, dim);
        }
        Control::Linhas => {
            for i in 0..5 {
                let r = row(&mut b, (h - 30.0) / 5.0);
                f(rect(r.x, r.cy() - 1.5, r.w * 0.55, 3.0), 1.5, dim);
                f(rect(r.right() - 11.0, r.cy() - 3.0, 11.0, 6.0), 3.0, if i % 2 == 0 { hot } else { dim });
            }
        }
        Control::Compacto => {
            let s = (b.w - 8.0) / 4.0;
            dots(b.x + 4.0, b.y + 4.0, 5, s, 3.6);
            dots(b.x + 4.0, b.y + 15.0, 5, s, 3.6);
            f(rect(b.x, b.y + 25.0, b.w, 4.0), 2.0, dim);
            f(rect(b.x, b.y + 25.0, b.w * 0.6, 4.0), 2.0, hot);
        }
    }
}
