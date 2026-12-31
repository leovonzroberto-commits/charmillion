//! The models of the quick settings: the same switches, laid out in different ways.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use super::battery::{liquid, tub};
use super::quick::{brightness, foot, foot_height, mode_name};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Pen;
use smooth_core::color::{rgb, Color};
use smooth_core::config::{Control, Theme};
use smooth_core::date::minutes;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::media::Cmd;
use smooth_platform::power::Mode;
use std::rc::Rc;

const PAD: f32 = 16.0;
const GAP: f32 = 10.0;

pub const ALL: [(Control, &str, &str); 32] = [
    (Control::Classico, "Clássico", "O que você já usa"),
    (Control::Janela, "Janela", "Como a do Windows"),
    (Control::Mosaico, "Mosaico", "Blocos, como no celular"),
    (Control::Colunas, "Colunas", "Largo, tudo de uma vez"),
    (Control::Medidores, "Medidores", "Som, brilho e energia em anéis"),
    (Control::Orbita, "Órbita", "Botões em volta da energia"),
    (Control::Energia, "Energia", "Bateria e modos em destaque"),
    (Control::Linhas, "Linhas", "Uma lista limpa"),
    (Control::Compacto, "Compacto", "Pequeno e direto"),
    (Control::Regua, "Régua", "Uma faixa baixa e comprida"),
    (Control::Colmeia, "Colmeia", "Botões que se encaixam"),
    (Control::Estudio, "Estúdio", "Mesa de som, um volume por app"),
    (Control::Velocimetro, "Velocímetro", "O ponteiro mostra o modo"),
    (Control::Vinil, "Vinil", "A música em primeiro lugar"),
    (Control::Interruptores, "Interruptores", "Como os da parede"),
    (Control::Letras, "Letras", "Só palavras, sem ícones"),
    (Control::Relogio, "Relógio", "Hora grande e o resto embaixo"),
    (Control::Holograma, "Holograma", "Só linhas, como numa nave"),
    (Control::Teclado, "Teclado", "Teclas, e o volume no espaço"),
    (Control::Radio, "Rádio", "Botões de girar e sintonia"),
    (Control::Metro, "Metrô", "Cada função é uma estação"),
    (Control::Paisagem, "Paisagem", "O sol é o brilho, o mar é o som"),
    (Control::Controle, "Videogame", "Controle com direcional"),
    (Control::RaioX, "Raio-X", "O que o PC está fazendo"),
    (Control::Bilhetes, "Bilhetes", "Papéis colados num mural"),
    (Control::Aquario, "Aquário", "Som, brilho e bateria líquidos"),
    (Control::Cassete, "Cassete", "A fita anda com o volume"),
    (Control::Calculadora, "Calculadora", "Visor em cima, teclas embaixo"),
    (Control::Jornal, "Jornal", "As notícias do seu PC"),
    (Control::Constelacao, "Constelação", "O que está ligado brilha"),
    (Control::Cidade, "Cidade", "Prédios que acendem as luzes"),
    (Control::Aneis, "Anéis", "Três anéis, um dentro do outro"),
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
impl Key {
    /// A click on it switches something here, so that its list needs a place of its own.
    fn act_is_switch(&self) -> bool {
        matches!(self.act, Act::Wifi(_) | Act::Bluetooth(_))
    }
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
/// A name for narrow places.
fn short(s: &str) -> &str {
    match s {
        "Modo avião" => "Avião",
        "Não perturbe" => "Quieto",
        "Tema escuro" => "Escuro",
        s => s,
    }
}
/// A round button; with `name` its name is below it.
fn round(ui: &mut Ui, r: Rect, d: f32, k: Key, name: bool) {
    let c = ui.c;
    let lit = k.on == Some(true);
    let q = if name { rect(r.x, r.y, r.w, d) } else { r }.center(d, d);
    ui.p.fill(q, d / 2.0, if lit { c.accent } else { c.track });
    ui.p.icon(k.glyph, q, d * 0.38, if lit { c.on_accent } else { c.text });
    if name {
        snug(ui, short(&k.name), rect(r.x, q.bottom() + 5.0, r.w, 16.0), 11.0, 400, c.dim);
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
/// The songs' keys in the middle of `r`.
fn song_keys(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let on = st.track.is_some();
    let (playing, prev, next) = st.track.as_ref().map_or((false, false, false), |t| (t.playing, t.can_prev, t.can_next));
    let all = [(g::PREV, tr("Previous"), Cmd::Prev, prev), (if playing { g::PAUSE } else { g::PLAY }, if playing { tr("Pause") } else { tr("Play") }, Cmd::Toggle, on), (g::NEXT, tr("Next"), Cmd::Next, next)];
    for (n, ((glyph, name, cmd, can), q)) in all.into_iter().zip(r.columns(3, 4.0)).enumerate() {
        let q = q.center(40.0, 40.0);
        if n == 1 {
            ui.p.circle(q.cx(), q.cy(), 20.0, if on { c.accent } else { c.track });
        }
        ui.p.icon(glyph, q, 16.0, match (n, can) { (_, false) => c.faint, (1, _) => c.on_accent, _ => c.text });
        if can {
            ui.spot(q, name, 20.0, Act::Media(cmd));
        }
    }
}
/// One channel of a mixing desk: its value, a slot with a knob, what it is.
fn fader(ui: &mut Ui, r: Rect, v: f32, label: &str, slide: Slide) -> Rect {
    let c = ui.c;
    let v = v.clamp(0.0, 1.0);
    ui.center(&percent(v), rect(r.x, r.y, r.w, 16.0), 11.0, 600, c.dim);
    let q = rect(r.x, r.y + 18.0, r.w, r.h - 18.0 - 46.0);
    let (top, low) = (q.y + 22.0, q.bottom() - 22.0);
    for n in 0..=10 {
        let y = top + (low - top) * n as f32 / 10.0;
        let w = if n % 5 == 0 { 9.0 } else { 5.0 };
        ui.p.fill(rect(q.cx() - 11.0 - w, y - 0.5, w, 1.0), 0.0, c.line);
        ui.p.fill(rect(q.cx() + 11.0, y - 0.5, w, 1.0), 0.0, c.line);
    }
    let y = low - (low - top) * v;
    ui.p.fill(rect(q.cx() - 3.0, q.y + 8.0, 6.0, q.h - 16.0), 3.0, c.track);
    ui.p.fill(rect(q.cx() - 3.0, y, 6.0, q.bottom() - 8.0 - y), 3.0, c.accent);
    let k = rect(q.cx() - 17.0, y - 11.0, 34.0, 22.0);
    ui.p.fill(k, 7.0, c.accent.mix(c.text, 0.25));
    ui.p.fill(rect(k.x + 7.0, y - 1.0, k.w - 14.0, 2.0), 1.0, c.on_accent.alpha(0.7));
    let s = ui.spot(q, label, 0.0, Act::Slide(slide));
    (s.role, s.glow, s.value, s.tip) = (Role::Slider, None, v, Some(label.into()));
    rect(r.x, r.bottom() - 42.0, r.w, 42.0)
}
/// A six-cornered button, standing on a corner.
fn comb(ui: &mut Ui, x: f32, y: f32, rad: f32, k: Key) {
    let c = ui.c;
    let lit = k.on == Some(true);
    let at = |n: usize, r: f32| {
        let t = std::f32::consts::TAU * (n as f32 / 6.0) - std::f32::consts::FRAC_PI_2;
        (x + r * t.cos(), y + r * t.sin())
    };
    let v: Vec<Pen> = (0..6).map(|n| at(n, if lit { rad } else { rad + 3.5 })).map(|(x, y)| Pen::Line(x, y)).collect();
    let col = if lit { c.accent } else { c.track };
    // The line is round at the corners, and so are they.
    ui.p.outline(&[&v], col, col, if lit { 7.0 } else { 0.5 });
    let ink = if lit { c.on_accent } else { c.text };
    ui.p.icon(k.glyph, rect(x - 20.0, y - 24.0, 40.0, 30.0), 19.0, ink);
    let name = short(&k.name).to_string();
    snug(ui, &name, rect(x - 33.0, y + 8.0, 66.0, 16.0), 10.8, 500, ink);
    press(ui, rect(x - 34.0, y - 33.0, 68.0, 66.0), 22.0, k);
}
/// A switch as in a wall: up is on.
fn rocker(ui: &mut Ui, r: Rect, k: Key) {
    let c = ui.c;
    let lit = k.on == Some(true);
    ui.p.fill(r, 18.0, c.card);
    let s = rect(r.cx() - 19.0, r.y + 10.0, 38.0, 66.0);
    ui.p.fill(s, 13.0, if lit { c.accent.alpha(0.35) } else { c.well });
    ui.p.stroke(s, 13.0, 1.0, c.line);
    let b = rect(s.x + 4.0, if lit { s.y + 4.0 } else { s.cy() + 1.0 }, 30.0, 28.0);
    ui.p.fill(b, 10.0, if lit { c.accent } else { c.track });
    ui.p.icon(k.glyph, b, 14.0, if lit { c.on_accent } else { c.text });
    let dot = if lit { s.bottom() - 14.0 } else { s.y + 14.0 };
    ui.p.circle(s.cx(), dot, 2.5, if lit { c.accent } else { c.faint });
    let name = short(&k.name).to_string();
    snug(ui, &name, rect(r.x + 3.0, r.bottom() - 23.0, r.w - 6.0, 16.0), 11.0, 500, if lit { c.text } else { c.dim });
    press(ui, r, 18.0, k);
}
fn volume_now(st: &State) -> f32 {
    if st.sound.muted { 0.0 } else { st.sound.volume }
}
fn corners(v: &[(f32, f32)]) -> Vec<Pen> {
    v.iter().map(|(x, y)| Pen::Line(*x, *y)).collect()
}
/// A plate with two corners cut off, drawn as a line.
fn plate(ui: &Ui, r: Rect, on: bool) {
    let c = ui.c;
    let q = 11.0;
    let v = corners(&[(r.x + q, r.y), (r.right(), r.y), (r.right(), r.bottom() - q), (r.right() - q, r.bottom()), (r.x, r.bottom()), (r.x, r.y + q)]);
    ui.p.outline(&[&v], c.accent.alpha(if on { 0.26 } else { 0.03 }), c.accent.alpha(if on { 0.95 } else { 0.34 }), if on { 1.6 } else { 1.0 });
    if on {
        ui.p.fill(rect(r.right() - 20.0, r.y + 4.0, 15.0, 2.0), 0.0, c.accent);
    }
}
/// A slider of single lights.
fn lights(ui: &mut Ui, r: Rect, v: f32, glyph: char, label: &str, slide: Slide) {
    let c = ui.c;
    let mut a = r;
    ui.p.icon(glyph, a.cut_left(26.0), 15.0, c.accent);
    a.cut_left(6.0);
    ui.right(&percent(v), a.cut_right(42.0), 12.0, 600, c.accent);
    let q = a.center(a.w, 24.0);
    const N: usize = 30;
    for (n, b) in q.columns(N, 3.0).into_iter().enumerate() {
        let lit = (n as f32 + 0.5) / N as f32 <= v;
        ui.p.fill(b.inset(0.0, 4.0), 1.0, if lit { c.accent } else { c.accent.alpha(0.16) });
    }
    let s = ui.spot(q, label, 0.0, Act::Slide(slide));
    (s.role, s.glow, s.value) = (Role::Slider, None, v);
}
/// A key of a keyboard: a cap on a base.
fn cap(ui: &Ui, r: Rect, lit: bool) -> Rect {
    let c = ui.c;
    let base = if lit { c.accent.mix(Color::BLACK, 0.35) } else if c.dark { Color::BLACK.alpha(0.45) } else { Color::BLACK.alpha(0.16) };
    ui.p.fill(r, 10.0, base);
    let top = rect(r.x + 3.0, r.y + 2.0, r.w - 6.0, r.h - 8.0);
    ui.p.fill(top, 8.0, if lit { c.accent } else { c.solid.mix(Color::WHITE, if c.dark { 0.16 } else { 0.7 }) });
    top
}
/// A knob that turns; it is dragged up and down.
fn knob(ui: &mut Ui, r: Rect, v: f32, name: &str, slide: Slide) {
    let c = ui.c;
    let (x, y, rad) = (r.cx(), r.y + 56.0, 38.0);
    let turn = |v: f32| -0.375 + 0.75 * v;
    for n in 0..=10 {
        let t = turn(n as f32 / 10.0) * std::f32::consts::TAU;
        let lit = n as f32 / 10.0 <= v + 0.001;
        ui.p.circle(x + (rad + 11.0) * t.sin(), y - (rad + 11.0) * t.cos(), if lit { 2.6 } else { 1.8 }, if lit { c.accent } else { c.faint });
    }
    ui.p.circle(x, y + 2.0, rad + 1.0, Color::BLACK.alpha(0.35));
    ui.p.circle(x, y, rad, c.solid.mix(Color::WHITE, if c.dark { 0.24 } else { 0.55 }));
    ui.p.circle(x, y, rad - 7.0, c.solid.mix(Color::WHITE, if c.dark { 0.14 } else { 0.85 }));
    let t = turn(v) * std::f32::consts::TAU;
    let at = |q: f32| (x + q * t.sin(), y - q * t.cos());
    let mark = corners(&[at(rad - 22.0), at(rad - 5.0), at(rad - 22.0)]);
    ui.p.outline(&[&mark], c.accent, c.accent, 4.5);
    ui.center(name, rect(r.x, r.y + 108.0, r.w, 16.0), 11.5, 600, c.text);
    ui.center(&percent(v), rect(r.x, r.y + 124.0, r.w, 16.0), 11.0, 400, c.dim);
    let s = ui.spot(r, name, 0.0, Act::Slide(slide));
    (s.role, s.glow, s.value, s.tip) = (Role::Slider, None, v, Some(format!("{name}: arraste para cima ou para baixo")));
}
/// The colours of the notes on the board.
const PAPER: [u32; 8] = [0xffe58a, 0xffb3c1, 0xa8e6cf, 0xa9d4ff, 0xffcf9f, 0xd5c1ff, 0xc9ee9a, 0xffd1f0];
fn note(ui: &mut Ui, r: Rect, n: usize, on: Option<bool>, glyph: char, name: &str) {
    let ink = Color::BLACK.alpha(0.82);
    let paper = rgb(PAPER[n % 8]);
    let off = on == Some(false);
    ui.p.fill(rect(r.x + 1.0, r.y + 4.0, r.w - 2.0, r.h), 4.0, Color::BLACK.alpha(0.22));
    ui.p.fill(r, 3.0, if off { paper.mix(rgb(0x8d8a86), 0.62) } else { paper });
    // The corner that is turned up.
    let v = corners(&[(r.right() - 13.0, r.bottom()), (r.right(), r.bottom() - 13.0), (r.right() - 13.0, r.bottom() - 13.0)]);
    ui.p.outline(&[&v], Color::BLACK.alpha(0.16), Color::BLACK.alpha(0.05), 0.5);
    ui.p.circle(r.cx(), r.y + 6.0, 4.0, if on == Some(true) { rgb(0xe5484d) } else { Color::BLACK.alpha(0.28) });
    ui.p.icon(glyph, rect(r.x, r.y + 16.0, r.w, 28.0), 20.0, if off { ink.alpha(0.55) } else { ink });
    snug(ui, name, rect(r.x + 4.0, r.y + 46.0, r.w - 8.0, 17.0), 11.5, if on == Some(true) { 700 } else { 500 }, if off { ink.alpha(0.6) } else { ink });
}
/// A glass with something in it that moves up and down. Without `slide` it only tells.
fn tank(ui: &mut Ui, r: Rect, v: f32, col: Color, glyph: char, label: &str, slide: Option<Slide>) {
    let c = ui.c;
    let v = v.clamp(0.0, 1.0);
    ui.p.fill(r, 24.0, c.well);
    let glass = tub(r.inset(3.0, 3.0), 21.0);
    let y = r.bottom() - 34.0 - (r.h - 62.0) * v;
    let none = col.alpha(0.0);
    ui.p.outline(&[&liquid(&glass, y - 3.0, 5.0, r.w * 0.9, 0.55)], col.alpha(0.38), none, 0.1);
    ui.p.outline(&[&liquid(&glass, y, 4.5, r.w * 0.8, 0.1)], col, none, 0.1);
    let ink = if col.luminance() > 0.3 { Color::BLACK.alpha(0.78) } else { Color::WHITE };
    for (dx, dy, s) in [(0.24, 0.30, 3.2), (0.72, 0.42, 2.4), (0.62, 0.70, 3.6), (0.34, 0.62, 2.0)] {
        let at = y + 10.0 + (r.bottom() - 40.0 - y) * dy;
        if r.bottom() - y > 70.0 {
            ui.p.circle(r.x + r.w * dx, at, s, Color::WHITE.alpha(0.34));
        }
    }
    // Light on the glass.
    ui.p.fill(rect(r.x + 9.0, r.y + 20.0, 3.5, r.h * 0.34), 1.7, Color::WHITE.alpha(0.20));
    ui.p.stroke(r, 24.0, 1.2, c.text.alpha(0.22));
    ui.center(&percent(v), rect(r.x, r.y + 9.0, r.w, 18.0), 13.0, 650, if y < r.y + 26.0 { ink } else { c.text });
    ui.p.icon(glyph, rect(r.x, r.bottom() - 32.0, r.w, 24.0), 17.0, ink);
    match slide {
        Some(to) => {
            let s = ui.spot(r, label, 24.0, Act::Slide(to));
            (s.role, s.glow, s.value, s.tip) = (Role::Slider, None, v, Some(label.into()));
        }
        None => ui.spot(r, label, 24.0, Act::Open(What::Quick(Quick::Power))).tip = Some(label.into()),
    }
}
/// How much is left to go on with; without a battery how busy the computer is.
fn third(ui: &Ui) -> (f32, char, &'static str, Color) {
    match ui.st.battery {
        Some(b) => (b.percent as f32 / 100.0, if b.plugged { g::BOLT } else { g::LEAF }, "Bateria", juice(ui)),
        None => (ui.st.stats.cpu, g::CPU, tr("Processor"), ui.c.good),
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
        Control::Janela => (372.0, 3.0 * 80.0 + 4.0 + n * 40.0 + way(50.0)),
        Control::Mosaico => (372.0, 160.0 * 2.0 + 2.0 * 12.0 + 2.0 * 80.0),
        Control::Colunas => (780.0, 268.0 + 12.0 + 82.0),
        Control::Medidores => (420.0, 122.0 + 8.0 + 24.0 + 14.0 + way(62.0) + 2.0 * 58.0 + GAP + 12.0 + 80.0),
        Control::Orbita => (400.0, 340.0 + 12.0 + way(62.0) + n * 40.0),
        Control::Energia => (400.0, 92.0 + 12.0 + way(100.0) + if st.battery.is_some() { 64.0 } else { 0.0 } + n * 46.0 + 80.0),
        Control::Linhas => (340.0, 8.0 * 44.0 + 8.0 + way(50.0) + n * 40.0),
        Control::Compacto => (292.0, 2.0 * 58.0 + n * 40.0 + way(48.0)),
        Control::Regua => (1010.0, 82.0),
        Control::Colmeia => (384.0, 256.0 + 8.0 + way(62.0) + n * 40.0),
        Control::Estudio => (430.0, 262.0 + 12.0 + way(62.0) + 80.0),
        Control::Velocimetro => (400.0, 284.0 + 12.0 + 2.0 * (54.0 + GAP) + n * 40.0),
        Control::Vinil => (390.0, 164.0 + 12.0 + n * 46.0 + way(62.0) + 80.0),
        Control::Interruptores => (384.0, 2.0 * (104.0 + GAP) + way(62.0) + n * 46.0),
        Control::Letras => (400.0, 5.0 * 40.0 + 10.0 + way(52.0) + n * 40.0),
        Control::Holograma => (400.0, 34.0 + 2.0 * (64.0 + GAP) + way(60.0) + n * 40.0),
        Control::Teclado => (420.0, 3.0 * 58.0 + way(58.0) + n * 58.0),
        Control::Radio => (430.0, 150.0 + 12.0 + way(72.0) + 2.0 * 54.0),
        Control::Metro => (430.0, 2.0 * 104.0 + way(92.0) + n * 40.0),
        Control::Paisagem => (400.0, 214.0 + 12.0 + way(62.0) + 2.0 * 80.0),
        Control::Controle => (420.0, 196.0 + 12.0 + way(62.0) + n * 40.0 + 80.0),
        Control::RaioX => (420.0, 116.0 + GAP + 84.0 + 12.0 + way(62.0) + 54.0 + GAP + n * 40.0),
        Control::Bilhetes => (400.0, 2.0 * 84.0 + 6.0 + way(82.0) + n * 46.0),
        Control::Aquario => (400.0, 184.0 + 14.0 + way(62.0) + 2.0 * 80.0),
        Control::Cassete => (420.0, 196.0 + 12.0 + way(62.0) + n * 40.0 + 80.0),
        Control::Calculadora => (344.0, 82.0 + 12.0 + 3.0 * 66.0 + way(56.0) + n * 40.0),
        Control::Jornal => (430.0, 112.0 + 4.0 * 44.0 + 14.0 + 12.0 + way(62.0) + n * 40.0),
        Control::Constelacao => (410.0, 246.0 + 12.0 + way(62.0) + n * 40.0),
        Control::Cidade => (420.0, 224.0 + 12.0 + way(62.0) + n * 40.0),
        Control::Aneis => (410.0, 176.0 + 14.0 + way(62.0) + 58.0 + 12.0 + n * 40.0 + 80.0),
        Control::Relogio => (384.0, 104.0 + 2.0 * (54.0 + GAP) + way(62.0) + n * 40.0 + 80.0),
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
        Control::Janela => {
            let last = if st.battery.is_some() { K::Saver } else { K::Focus };
            for ks in [[K::Net, K::Blue, K::Plane], [last, K::Night, K::Dark], [K::Shot, K::Film, K::Quiet]] {
                let r = a.cut_top(80.0);
                for (k, q) in ks.into_iter().zip(r.columns(3, 12.0)) {
                    let k = key(ui, k);
                    let on = k.on == Some(true);
                    let b = rect(q.x, q.y, q.w, 46.0);
                    let ink = if on { c.on_accent } else { c.text };
                    ui.p.fill(b, 7.0, if on { c.accent } else { c.raised });
                    ui.p.stroke(b, 7.0, 1.0, c.line);
                    let name = match k.name.as_str() {
                        "Economia de bateria" => "Economia".to_string(),
                        _ if k.sub.is_empty() || k.on != Some(true) || k.sub == tr("On") => k.name.clone(),
                        _ => k.sub.clone(),
                    };
                    let (glyph, more) = (k.glyph, k.more.clone().filter(|_| k.act_is_switch()));
                    press(ui, b, 7.0, k);
                    let mut i = b;
                    if let Some(m) = more {
                        // The right part leads to the list, as there.
                        let e = i.cut_right(b.w * 0.42);
                        ui.p.fill(rect(e.x, e.y + 9.0, 1.0, e.h - 18.0), 0.0, ink.alpha(0.25));
                        ui.p.icon(g::RIGHT, e, 11.0, ink);
                        ui.spot(e, &format!("{name}: {}", tr("more")), 7.0, m);
                    }
                    ui.p.icon(glyph, i, 17.0, ink);
                    snug(ui, &name, rect(q.x, b.bottom() + 6.0, q.w, 17.0), 12.0, 400, c.text);
                }
            }
            a.cut_top(4.0);
            sliders(ui, &mut a, 30.0, How::Thin);
            if let Some(mut r) = gauge(&mut a, 50.0) {
                r.cut_bottom(10.0);
                let v: Vec<_> = ways(st).into_iter().map(|w| (w.name, w.on, w.act)).collect();
                ui.segments(r, &v);
            }
        }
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
        Control::Regua => {
            let mut q = a.cut_top(82.0);
            shorts(ui, q.cut_left(420.0).inset(0.0, 2.0), 48.0, true, &[K::Net, K::Blue, K::Plane, K::Quiet, K::Night, K::Shot, K::Film]);
            q.cut_left(14.0);
            q.cut_bottom(8.0);
            if has_ways(st) {
                modes(ui, q.cut_left(256.0).center(256.0, 56.0), true);
                q.cut_left(16.0);
            }
            let n = slider_count(st, ui.ctx);
            let song = q.cut_right(if has_ways(st) { 0.0 } else { 220.0 });
            if song.w > 0.0 {
                music(ui, rect(song.x + 10.0, song.y, song.w - 10.0, song.h), false);
            }
            let mut q = q.center(q.w, n * 34.0);
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            if let Some(s) = brightness(st, ui.ctx) {
                thin(ui, q.cut_top(34.0), s.level, g::SUN, tr("Brightness"), Slide::Brightness(s.monitor));
            }
            thin(ui, q.cut_top(34.0), v, volume_glyph(st), tr("Volume"), Slide::Volume);
        }
        Control::Colmeia => {
            let q = a.cut_top(256.0);
            a.cut_top(8.0);
            let (dx, dy) = (86.0, 76.0);
            let rows: [&[K]; 3] = [&[K::Net, K::Blue, K::Plane], &[K::Quiet, K::Night, K::Dark, K::Focus], &[K::Shot, K::Words, K::Film]];
            for (n, ks) in rows.into_iter().enumerate() {
                let left = q.cx() - dx * (ks.len() - 1) as f32 / 2.0;
                for (i, k) in ks.iter().enumerate() {
                    let k = key(ui, *k);
                    comb(ui, left + i as f32 * dx, q.y + 50.0 + n as f32 * dy, 42.0, k);
                }
            }
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Estudio => {
            let q = a.cut_top(262.0);
            a.cut_top(12.0);
            ui.p.fill(q, 22.0, c.card);
            let light = brightness(st, ui.ctx);
            let apps: Vec<_> = st.sound.sessions.iter().filter(|s| !s.exe.is_empty()).take(if light.is_some() { 4 } else { 5 }).collect();
            let mut cols = q.inset(12.0, 12.0).columns((1 + light.is_some() as usize + apps.len()).clamp(4, 6), 4.0).into_iter();
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            if let Some(r) = cols.next() {
                let b = fader(ui, r, v, tr("Volume"), Slide::Volume);
                ui.p.icon(volume_glyph(st), rect(b.x, b.y, b.w, 26.0), 17.0, if st.sound.muted { c.bad } else { c.text });
                ui.center("Geral", rect(b.x, b.y + 26.0, b.w, 15.0), 10.8, 600, c.text);
                ui.spot(b, tr("Mute"), 10.0, Act::Mute).role = Role::Toggle(st.sound.muted);
            }
            if let (Some(s), Some(r)) = (light, if light.is_some() { cols.next() } else { None }) {
                let b = fader(ui, r, s.level, tr("Brightness"), Slide::Brightness(s.monitor));
                ui.p.icon(g::SUN, rect(b.x, b.y, b.w, 26.0), 17.0, c.text);
                ui.center("Brilho", rect(b.x, b.y + 26.0, b.w, 15.0), 10.8, 600, c.text);
            }
            let quiet = apps.is_empty();
            let mut rest = cols.clone();
            for (s, r) in apps.into_iter().zip(cols) {
                let name = st.app_name(&s.exe);
                let b = fader(ui, r, if s.muted { 0.0 } else { s.volume }, &name, Slide::App(s.exe.clone()));
                ui.picture(&IconRef::App(s.exe.clone()), rect(b.x, b.y, b.w, 26.0).center(22.0, 22.0));
                snug(ui, &name, rect(b.x, b.y + 26.0, b.w, 15.0), 10.8, 400, if s.muted { c.faint } else { c.dim });
                ui.spot(b, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 10.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
            }
            if let (true, Some(x)) = (quiet, rest.next()) {
                let r = rect(x.x, q.y, q.right() - x.x - 12.0, q.h);
                ui.p.icon('\u{E8D6}', rect(r.x, r.cy() - 34.0, r.w, 28.0), 22.0, c.faint);
                ui.center("Os apps com som", rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 600, c.dim);
                ui.center("aparecem aqui", rect(r.x, r.cy() + 20.0, r.w, 18.0), 12.0, 400, c.faint);
            }
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            shorts(ui, a.cut_top(80.0), 48.0, true, &[K::Sound, K::Net, K::Blue, K::Quiet, K::Night, K::Film]);
        }
        Control::Velocimetro => {
            let q = a.cut_top(284.0);
            a.cut_top(12.0);
            let (x, y, rad) = (q.cx(), q.y + 178.0, 112.0);
            // From eight o'clock over the top to four o'clock.
            let turn = |v: f32| -0.32 + 0.64 * v;
            let at = |v: f32, r: f32| {
                let t = turn(v) * std::f32::consts::TAU;
                (x + r * t.sin(), y - r * t.cos())
            };
            let load = st.stats.cpu.clamp(0.0, 1.0);
            ui.p.arc(x, y, rad, 12.0, turn(0.0), turn(1.0), c.track);
            ui.p.arc(x, y, rad, 12.0, turn(0.0), turn(load.max(0.01)), if load > 0.85 { c.bad } else { c.accent });
            for n in 0..=20 {
                let (px, py) = at(n as f32 / 20.0, rad - 17.0);
                ui.p.circle(px, py, if n % 5 == 0 { 2.0 } else { 1.1 }, if n % 5 == 0 { c.dim } else { c.faint });
            }
            let v = ways(st);
            let count = v.len();
            let place = |n: usize| if count > 1 { 0.14 + 0.72 * n as f32 / (count - 1) as f32 } else { 0.5 };
            if let Some(n) = v.iter().position(|w| w.on) {
                let ((ax, ay), (bx, by)) = (at(place(n), 24.0), at(place(n), rad - 26.0));
                ui.p.outline(&[&[Pen::Line(ax, ay), Pen::Line(bx, by), Pen::Line(ax, ay)]], c.accent, c.accent, 4.0);
            }
            ui.p.circle(x, y, 27.0, c.accent);
            ui.p.icon(v.iter().find(|w| w.on).map_or(g::BOLT, |w| w.glyph), rect(x - 20.0, y - 20.0, 40.0, 40.0), 20.0, c.on_accent);
            ui.center(&percent(load), rect(x - 60.0, y + 38.0, 120.0, 28.0), 22.0, 650, c.text);
            ui.center("processador", rect(x - 60.0, y + 63.0, 120.0, 16.0), 11.0, 400, c.dim);
            // Where the needle can point to.
            for (n, w) in v.into_iter().enumerate() {
                let wide = 104.0;
                let r = match (count, n) {
                    (3, 0) => rect(q.x, y + 72.0, wide, 34.0),
                    (3, 2) => rect(q.right() - wide, y + 72.0, wide, 34.0),
                    (3, _) => rect(x - wide / 2.0, y - rad - 50.0, wide, 34.0),
                    _ => rect(q.x + n as f32 * (q.w - wide), y + 72.0, wide, 34.0),
                };
                ui.p.fill(r, r.h / 2.0, if w.on { c.accent } else { c.track });
                snug(ui, &w.name, r.inset(8.0, 0.0), 12.5, 600, if w.on { c.on_accent } else { c.text });
                ui.spot(r, &w.name, r.h / 2.0, w.act).role = Role::Radio(w.on);
            }
            for ks in [[K::Net, K::Blue], [K::Sound, K::Quiet]] {
                for (k, q) in ks.into_iter().zip(a.cut_top(54.0).columns(2, GAP)) {
                    let k = key(ui, k);
                    line(ui, q, k, true);
                }
                a.cut_top(GAP);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Vinil => {
            let mut q = a.cut_top(164.0);
            a.cut_top(12.0);
            ui.p.fill(q, 24.0, c.card);
            q = q.inset(12.0, 12.0);
            let d = q.cut_left(140.0);
            q.cut_left(14.0);
            let (x, y) = (d.cx(), d.cy());
            let black = Color::BLACK.mix(Color::WHITE, 0.06);
            ui.p.circle(x, y, 70.0, black);
            for n in 0..6 {
                let r = 41.0 + n as f32 * 5.0;
                ui.p.arc(x, y, r, 1.0, 0.0, 1.0, Color::WHITE.alpha(0.09));
                // The light on the grooves.
                ui.p.arc(x, y, r, 1.6, 0.04, 0.14, Color::WHITE.alpha(0.22));
                ui.p.arc(x, y, r, 1.6, 0.54, 0.64, Color::WHITE.alpha(0.16));
            }
            let hub = rect(x - 33.0, y - 33.0, 66.0, 66.0);
            match (&st.cover, &st.track) {
                (Some((_, b, _)), Some(_)) => ui.p.image(b, hub, 33.0, 1.0),
                _ => ui.p.circle(x, y, 33.0, c.accent),
            }
            ui.p.circle(x, y, 4.0, black);
            let (title, artist) = st.track.as_ref().map_or(("Nada tocando", "Abra uma música"), |t| (t.title.as_str(), t.artist.as_str()));
            ui.text(title, rect(q.x, q.y + 14.0, q.w, 22.0), 16.0, 650, c.text);
            ui.text(artist, rect(q.x, q.y + 38.0, q.w, 18.0), 12.5, 400, c.dim);
            song_keys(ui, rect(q.x, q.bottom() - 52.0, q.w, 44.0));
            sliders(ui, &mut a, 36.0, How::Thick);
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            shorts(ui, a.cut_top(80.0), 48.0, true, &[K::Net, K::Blue, K::Sound, K::Quiet, K::Dark, K::Night]);
        }
        Control::Interruptores => {
            for ks in [[K::Net, K::Blue, K::Sound, K::Plane], [K::Quiet, K::Focus, K::Dark, K::Night]] {
                for (k, q) in ks.into_iter().zip(a.cut_top(104.0).columns(4, GAP)) {
                    let k = key(ui, k);
                    rocker(ui, q, k);
                }
                a.cut_top(GAP);
            }
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            sliders(ui, &mut a, 36.0, How::Thick);
        }
        Control::Letras => {
            let all = [K::Net, K::Blue, K::Sound, K::Plane, K::Quiet, K::Focus, K::Dark, K::Night, K::Shot, K::Film];
            for ks in all.chunks(2) {
                for (k, r) in ks.iter().zip(a.cut_top(40.0).columns(2, 8.0)) {
                    let k = key(ui, *k);
                    let on = k.on == Some(true);
                    // What can be on is bright when it is; what only starts something always is.
                    let col = if on { c.accent } else if k.on.is_none() { c.text } else { c.faint };
                    let name = short(&k.name).to_string();
                    ui.text(&name, r.inset(8.0, 0.0), 21.0, if on { 700 } else { 400 }, col);
                    press(ui, r, 12.0, k);
                }
            }
            a.cut_top(10.0);
            if let Some(r) = gauge(&mut a, 52.0) {
                ui.p.fill(rect(r.x + 8.0, r.y, r.w - 16.0, 1.0), 0.0, c.line);
                let v = ways(st);
                let n = v.len();
                for (w, q) in v.into_iter().zip(rect(r.x, r.y + 8.0, r.w, 36.0).columns(n, 4.0)) {
                    snug(ui, &w.name, q.inset(4.0, 0.0), 14.5, if w.on { 700 } else { 400 }, if w.on { c.accent } else { c.faint });
                    ui.spot(q, &w.name, 12.0, w.act).role = Role::Radio(w.on);
                }
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Relogio => {
            let q = a.cut_top(104.0);
            ui.center(&st.clock(minutes(st.now)), rect(q.x, q.y - 4.0, q.w, 70.0), 60.0, 650, c.text);
            ui.center(&smooth_core::i18n::capital(&smooth_core::i18n::long_date(st.today())), rect(q.x, q.y + 66.0, q.w, 20.0), 13.5, 500, c.accent);
            for ks in [[K::Net, K::Blue], [K::Sound, K::Quiet]] {
                for (k, q) in ks.into_iter().zip(a.cut_top(54.0).columns(2, GAP)) {
                    let k = key(ui, k);
                    line(ui, q, k, true);
                }
                a.cut_top(GAP);
            }
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
            shorts(ui, a.cut_top(80.0), 48.0, true, &[K::Plane, K::Dark, K::Night, K::Shot, K::Words, K::Film]);
        }
        Control::Holograma => {
            let h = a.cut_top(34.0);
            ui.text("SISTEMA", rect(h.x, h.y, 120.0, 22.0), 12.5, 700, c.accent);
            let power = st.battery.map_or(String::new(), |b| format!("   BATERIA {}", smooth_core::i18n::percent(b.percent)));
            ui.right(&format!("CPU {}{power}", percent(st.stats.cpu)), rect(h.x + 120.0, h.y, h.w - 120.0, 22.0), 11.5, 600, c.accent.alpha(0.8));
            ui.p.fill(rect(h.x, h.y + 24.0, h.w, 1.0), 0.0, c.accent.alpha(0.3));
            ui.p.fill(rect(h.x, h.y + 23.0, 46.0, 3.0), 0.0, c.accent);
            for ks in [[K::Net, K::Blue, K::Sound, K::Plane], [K::Quiet, K::Night, K::Shot, K::Film]] {
                for (k, q) in ks.into_iter().zip(a.cut_top(64.0).columns(4, GAP)) {
                    let k = key(ui, k);
                    let on = k.on == Some(true);
                    plate(ui, q, on);
                    let col = if on { c.text } else { c.accent.alpha(0.75) };
                    ui.p.icon(k.glyph, rect(q.x, q.y + 9.0, q.w, 26.0), 18.0, col);
                    let name = short(&k.name).to_uppercase();
                    snug(ui, &name, rect(q.x + 4.0, q.bottom() - 24.0, q.w - 8.0, 15.0), 10.0, 600, col);
                    press(ui, q, 6.0, k);
                }
                a.cut_top(GAP);
            }
            if let Some(mut r) = gauge(&mut a, 60.0) {
                r.cut_bottom(16.0);
                let v = ways(st);
                let n = v.len();
                for (w, q) in v.into_iter().zip(r.columns(n, GAP)) {
                    plate(ui, q, w.on);
                    snug(ui, &w.name.to_uppercase(), q.inset(10.0, 0.0), 11.5, 700, if w.on { c.text } else { c.accent.alpha(0.75) });
                    ui.spot(q, &w.name, 6.0, w.act).role = Role::Radio(w.on);
                }
            }
            if let Some(s) = brightness(st, ui.ctx) {
                lights(ui, a.cut_top(30.0), s.level, g::SUN, tr("Brightness"), Slide::Brightness(s.monitor));
                a.cut_top(GAP);
            }
            lights(ui, a.cut_top(30.0), volume_now(st), volume_glyph(st), tr("Volume"), Slide::Volume);
            a.cut_top(GAP);
        }
        Control::Teclado => {
            let all: [&[K]; 3] = [&[K::Net, K::Blue, K::Sound, K::Plane, K::Quiet, K::Focus], &[K::Dark, K::Night, K::Shot, K::Film, K::Words], &[]];
            for (n, ks) in all.into_iter().enumerate() {
                let r = a.cut_top(58.0);
                let r = rect(r.x, r.y, r.w, 53.0);
                let u = (r.w - 5.0 * 5.0) / 6.0;
                if n < 2 {
                    // As on a real one, each row begins a little further in.
                    let left = if n == 1 { u / 2.0 + 2.5 } else { 0.0 };
                    for (i, k) in ks.iter().enumerate() {
                        let q = rect(r.x + left + i as f32 * (u + 5.0), r.y, u, r.h);
                        let k = key(ui, *k);
                        let on = k.on == Some(true);
                        let t = cap(ui, q, on);
                        let ink = if on { c.on_accent } else { c.text };
                        ui.p.icon(k.glyph, rect(t.x, t.y + 3.0, t.w, 22.0), 15.0, ink);
                        let name = short(&k.name).to_string();
                        snug(ui, &name, rect(t.x + 2.0, t.bottom() - 18.0, t.w - 4.0, 14.0), 9.8, 500, ink);
                        press(ui, q, 10.0, k);
                    }
                    if n == 1 {
                        cap(ui, rect(r.x, r.y, left - 5.0, r.h), false);
                        cap(ui, rect(r.right() - left + 5.0, r.y, left - 5.0, r.h), false);
                    }
                } else {
                    // What the song's keys are on many keyboards.
                    let (on, playing) = (st.track.is_some(), st.track.as_ref().is_some_and(|t| t.playing));
                    let q = r.columns(6, 5.0);
                    for (i, (glyph, name, cmd)) in [(g::PREV, tr("Previous"), Cmd::Prev), (if playing { g::PAUSE } else { g::PLAY }, if playing { tr("Pause") } else { tr("Play") }, Cmd::Toggle), (g::NEXT, tr("Next"), Cmd::Next)].into_iter().enumerate() {
                        let t = cap(ui, q[i], false);
                        ui.p.icon(glyph, t, 16.0, if on { c.text } else { c.faint });
                        if on {
                            ui.spot(q[i], name, 10.0, Act::Media(cmd));
                        }
                    }
                    let t = cap(ui, rect(q[3].x, r.y, r.right() - q[3].x, r.h), false);
                    let title = st.track.as_ref().map_or("Nada tocando", |t| t.title.as_str());
                    ui.text(title, t.inset(12.0, 0.0), 12.0, 600, if on { c.text } else { c.dim });
                }
            }
            if let Some(r) = gauge(&mut a, 58.0) {
                let v = ways(st);
                let n = v.len();
                for (w, q) in v.into_iter().zip(rect(r.x, r.y, r.w, 53.0).columns(n, 5.0)) {
                    let t = cap(ui, q, w.on);
                    let ink = if w.on { c.on_accent } else { c.text };
                    let mut b = t.center((ui.p.measure(&w.name, 12.5, 600) + 42.0).min(t.w - 6.0), t.h);
                    ui.p.icon(w.glyph, b.cut_left(18.0), 14.0, ink);
                    b.cut_left(6.0);
                    ui.text(&w.name, b, if b.w < 78.0 { 12.0 } else { 12.5 }, 600, ink);
                    ui.spot(q, &w.name, 10.0, w.act).role = Role::Radio(w.on);
                }
            }
            // The space bar is long enough to be a slider.
            let light = brightness(st, ui.ctx).map(|s| (s.level, g::SUN, tr("Brightness"), Slide::Brightness(s.monitor)));
            for (v, glyph, label, slide) in light.into_iter().chain([(volume_now(st), volume_glyph(st), tr("Volume"), Slide::Volume)]) {
                let r = a.cut_top(58.0);
                let r = rect(r.x, r.y, r.w, 53.0);
                let t = cap(ui, r, false);
                let q = rect(t.x, t.y, (t.h + (t.w - t.h) * v).max(t.h), t.h);
                ui.p.fill(q, 8.0, c.accent);
                ui.p.icon(glyph, rect(t.x, t.y, t.h, t.h), 17.0, c.on_accent);
                ui.right(&percent(v), rect(t.right() - 62.0, t.y, 50.0, t.h), 12.0, 600, if v > 0.86 { c.on_accent } else { c.dim });
                let s = ui.spot(t, label, 0.0, Act::Slide(slide));
                (s.role, s.glow, s.value) = (Role::Slider, None, v);
            }
        }
        Control::Radio => {
            let q = a.cut_top(150.0);
            a.cut_top(12.0);
            ui.p.fill(q, 22.0, c.card);
            let left = rect(q.x + 6.0, q.y + 6.0, 112.0, 142.0);
            let right = rect(q.right() - 118.0, q.y + 6.0, 112.0, 142.0);
            knob(ui, left, volume_now(st), tr("Volume"), Slide::Volume);
            match brightness(st, ui.ctx) {
                Some(s) => knob(ui, right, s.level, tr("Brightness"), Slide::Brightness(s.monitor)),
                // The place of the loudspeaker.
                None => {
                    for i in 0..9 {
                        for j in 0..9 {
                            let (dx, dy) = ((i as f32 - 4.0) * 11.0, (j as f32 - 4.0) * 11.0);
                            if dx.hypot(dy) < 50.0 {
                                ui.p.circle(right.cx() + dx, q.cy() + dy, 2.6, c.faint);
                            }
                        }
                    }
                }
            }
            let m = rect(left.right() + 6.0, q.y + 14.0, right.x - left.right() - 12.0, 122.0);
            ui.p.fill(m, 12.0, c.accent.mix(Color::BLACK, 0.78));
            let glow = c.accent.mix(Color::WHITE, 0.25);
            ui.center(&st.clock(minutes(st.now)), rect(m.x, m.y + 8.0, m.w, 36.0), 28.0, 650, glow);
            let title = st.track.as_ref().map_or("Nada tocando", |t| t.title.as_str());
            ui.center(title, rect(m.x + 8.0, m.y + 46.0, m.w - 16.0, 18.0), 11.5, 500, glow.alpha(0.85));
            if let Some(t) = &st.track {
                for ((glyph, name, cmd), q) in [(g::PREV, tr("Previous"), Cmd::Prev), (if t.playing { g::PAUSE } else { g::PLAY }, if t.playing { tr("Pause") } else { tr("Play") }, Cmd::Toggle), (g::NEXT, tr("Next"), Cmd::Next)].into_iter().zip(rect(m.x + 8.0, m.bottom() - 46.0, m.w - 16.0, 36.0).columns(3, 2.0)) {
                    ui.p.icon(glyph, q, 15.0, glow);
                    ui.spot(q, name, 10.0, Act::Media(cmd));
                }
            }
            // The scale of stations: its needle stands at the mode.
            if let Some(mut r) = gauge(&mut a, 72.0) {
                r.cut_bottom(12.0);
                ui.p.fill(r, 14.0, c.well);
                let q = r.inset(16.0, 0.0);
                for n in 0..=48 {
                    let h = if n % 8 == 0 { 13.0 } else { 7.0 };
                    ui.p.fill(rect(q.x + q.w * n as f32 / 48.0, r.y + 6.0, 1.0, h), 0.0, if n % 8 == 0 { c.dim } else { c.faint });
                }
                let v = ways(st);
                let n = v.len();
                for (w, q) in v.into_iter().zip(r.columns(n, 0.0)) {
                    if w.on {
                        ui.p.fill(rect(q.cx() - 1.5, r.y + 3.0, 3.0, 27.0), 1.5, c.bad);
                    }
                    snug(ui, &w.name, rect(q.x + 4.0, r.bottom() - 27.0, q.w - 8.0, 20.0), 12.5, if w.on { 700 } else { 400 }, if w.on { c.text } else { c.dim });
                    ui.spot(q, &w.name, 14.0, w.act).role = Role::Radio(w.on);
                }
            }
            for ks in [[K::Net, K::Blue, K::Sound, K::Plane, K::Quiet], [K::Dark, K::Night, K::Shot, K::Words, K::Film]] {
                let r = a.cut_top(54.0);
                for (k, q) in ks.into_iter().zip(rect(r.x, r.y, r.w, 48.0).columns(5, 5.0)) {
                    let k = key(ui, k);
                    let on = k.on == Some(true);
                    let t = cap(ui, q, false);
                    ui.p.icon(k.glyph, rect(t.x, t.y + 1.0, t.w, 22.0), 15.0, if on { c.accent } else { c.text });
                    let name = short(&k.name).to_string();
                    snug(ui, &name, rect(t.x + 3.0, t.bottom() - 17.0, t.w - 6.0, 14.0), 10.0, 500, if on { c.text } else { c.dim });
                    if on {
                        ui.p.circle(t.right() - 8.0, t.y + 8.0, 3.0, c.accent);
                    }
                    press(ui, q, 10.0, k);
                }
            }
        }
        Control::Metro => {
            let tint = [c.accent, c.good, c.warn];
            let ways = ways(st);
            let rows: [(&str, &[K]); 2] = [("Linha 1  ·  Conexões", &[K::Net, K::Blue, K::Sound, K::Plane]), ("Linha 2  ·  Tela", &[K::Dark, K::Night, K::Shot, K::Film])];
            // A station, and its name below.
            let stop = |ui: &Ui, x: f32, y: f32, wide: f32, on: bool, glyph: char, name: &str, col: Color| {
                let ground = if c.dark { c.solid } else { Color::WHITE };
                ui.p.circle(x, y, 19.0, col);
                ui.p.circle(x, y, 15.5, if on { col } else { ground });
                ui.p.icon(glyph, rect(x - 15.0, y - 15.0, 30.0, 30.0), 14.0, if !on { c.text } else if col.contrast(Color::WHITE) > 3.0 { Color::WHITE } else { Color::BLACK.alpha(0.85) });
                snug(ui, name, rect(x - wide / 2.0, y + 23.0, wide, 16.0), 11.5, if on { 700 } else { 400 }, if on { c.text } else { c.dim });
            };
            let track = |ui: &Ui, v: &[(f32, f32)], col: Color| {
                let there = v.iter().chain(v.iter().rev().skip(1)).copied().collect::<Vec<_>>();
                ui.p.outline(&[&corners(&there)], col, col, 7.0);
            };
            for (n, (name, ks)) in rows.into_iter().enumerate() {
                let r = a.cut_top(104.0);
                let col = tint[n];
                ui.p.circle(r.x + 8.0, r.y + 10.0, 5.0, col);
                ui.text(name, rect(r.x + 20.0, r.y, r.w, 20.0), 11.5, 600, c.dim);
                let u = r.w / 4.0;
                let x = |i: usize| r.x + u * (i as f32 + 0.5);
                let (hi, lo) = (r.y + 40.0, r.y + 56.0);
                // Up in the one half, down in the other; the second line the other way round.
                let (p, q) = if n == 0 { (hi, lo) } else { (lo, hi) };
                let mid = (x(1) + x(2)) / 2.0;
                track(ui, &[(r.x + 6.0, p), (mid - 8.0, p), (mid + 8.0, q), (r.right() - 6.0, q)], col);
                for (i, k) in ks.iter().enumerate() {
                    let y = if i < 2 { p } else { q };
                    let k = key(ui, *k);
                    stop(ui, x(i), y, u - 6.0, k.on == Some(true), k.glyph, short(&k.name), col);
                    press(ui, rect(x(i) - u / 2.0 + 4.0, y - 20.0, u - 8.0, 60.0), 14.0, k);
                }
            }
            if let Some(r) = gauge(&mut a, 92.0) {
                let col = tint[2];
                ui.p.circle(r.x + 8.0, r.y + 10.0, 5.0, col);
                ui.text("Linha 3  ·  Energia", rect(r.x + 20.0, r.y, r.w, 20.0), 11.5, 600, c.dim);
                let u = r.w / ways.len() as f32;
                let y = r.y + 44.0;
                track(ui, &[(r.x + 6.0, y), (r.right() - 6.0, y)], col);
                for (i, w) in ways.into_iter().enumerate() {
                    let x = r.x + u * (i as f32 + 0.5);
                    stop(ui, x, y, u - 8.0, w.on, w.glyph, &w.name, col);
                    ui.spot(rect(x - u / 2.0 + 6.0, y - 20.0, u - 12.0, 60.0), &w.name, 14.0, w.act).role = Role::Radio(w.on);
                }
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Paisagem => {
            let r = a.cut_top(214.0);
            a.cut_top(12.0);
            let v = volume_now(st);
            let light = brightness(st, ui.ctx);
            let l = light.map_or(0.62, |s| s.level);
            // The lower the sun, the later the day.
            let (noon, dusk) = ([rgb(0x3f8fd6), rgb(0xa9d8f2)], [rgb(0x1b1840), rgb(0xf0855c)]);
            ui.p.fill_gradient(r, 14.0, &[(0.0, dusk[0].mix(noon[0], l)), (0.85, dusk[1].mix(noon[1], l))], false);
            let (top, low) = (r.y + 34.0, r.bottom() - 116.0);
            let (sx, sy) = (r.x + r.w * 0.27, low - (low - top) * l);
            for (q, o) in [(52.0, 0.10), (38.0, 0.18)] {
                let q: f32 = if sy - q < r.y { sy - r.y } else { q };
                ui.p.circle(sx, sy, q, rgb(0xfff2c4).alpha(o));
            }
            ui.p.circle(sx, sy, 24.0, rgb(0xffb066).mix(rgb(0xfff3c0), l));
            let hill = |ui: &Ui, v: &[(f32, f32)], col: Color| {
                let v: Vec<_> = v.iter().map(|(x, y)| (r.x + r.w * x, r.bottom() - y)).collect();
                ui.p.outline(&[&corners(&v)], col, col, 0.5);
            };
            let shade = rgb(0x2b2350).mix(rgb(0x3d6c86), l);
            hill(ui, &[(0.40, 14.0), (0.57, 128.0), (0.66, 96.0), (0.81, 172.0), (0.998, 92.0), (0.998, 14.0)], shade.alpha(0.75));
            hill(ui, &[(0.002, 14.0), (0.002, 84.0), (0.13, 104.0), (0.36, 70.0), (0.60, 14.0)], shade);
            // The sea rises with the sound.
            let h = 30.0 + 66.0 * v;
            let y = r.bottom() - h;
            let deep = rgb(0x1d4f7c).mix(rgb(0x2b8fb5), l);
            let (w, x) = (r.w / 4.0, r.x);
            for (dy, col) in [(-5.0, deep.mix(Color::WHITE, 0.25).alpha(0.6)), (0.0, deep)] {
                let mut wave = vec![Pen::Line(x, y + 14.0), Pen::Line(x, y + 4.0 + dy)];
                for n in 0..4 {
                    let a = x + n as f32 * w;
                    let up = if (n % 2 == 0) == (dy < 0.0) { -9.0 } else { 9.0 };
                    wave.push(Pen::Curve(a + w * 0.33, y + 4.0 + dy + up, a + w * 0.66, y + 4.0 + dy + up, a + w, y + 4.0 + dy));
                }
                wave.push(Pen::Line(r.right(), y + 14.0));
                ui.p.outline(&[&wave], col, col.alpha(0.0), 0.0);
            }
            let sea = rect(r.x, y + 14.0, r.w, h - 14.0);
            ui.p.fill(sea, (sea.h / 2.0).min(14.0), deep);
            ui.p.fill(rect(sea.x, sea.y, sea.w, sea.h / 2.0), 0.0, deep);
            if light.is_some() {
                ui.center(&percent(l), rect(sx - 30.0, sy - 10.0, 60.0, 20.0), 11.5, 700, Color::BLACK.alpha(0.65));
            }
            let t = rect(r.right() - 76.0, r.bottom() - 27.0, 66.0, 20.0);
            ui.p.icon(volume_glyph(st), rect(t.x, t.y, 20.0, 20.0), 14.0, Color::WHITE);
            ui.right(&percent(v), t, 12.5, 700, Color::WHITE);
            let mut b = r;
            if let Some(s) = light {
                let z = ui.spot(b.cut_left(r.w / 2.0), tr("Brightness"), 0.0, Act::Slide(Slide::Brightness(s.monitor)));
                (z.role, z.glow, z.value, z.tip) = (Role::Slider, None, l, Some("Arraste o sol para mudar o brilho".into()));
            } else {
                b.cut_left(r.w / 2.0);
            }
            let z = ui.spot(b, tr("Volume"), 0.0, Act::Slide(Slide::Volume));
            (z.role, z.glow, z.value, z.tip) = (Role::Slider, None, v, Some("Arraste o mar para mudar o som".into()));
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            shorts(ui, a.cut_top(80.0), 50.0, true, &[K::Net, K::Blue, K::Sound, K::Plane, K::Quiet]);
            shorts(ui, a.cut_top(80.0), 50.0, true, &[K::Dark, K::Night, K::Shot, K::Words, K::Film]);
        }
        Control::Controle => {
            let q = a.cut_top(196.0);
            a.cut_top(12.0);
            let body = c.solid.mix(Color::WHITE, if c.dark { 0.12 } else { 0.8 });
            // Two grips and what is between them.
            for r in [rect(q.x, q.y + 6.0, 156.0, 188.0), rect(q.right() - 156.0, q.y + 6.0, 156.0, 188.0)] {
                ui.p.fill(r, 72.0, body);
            }
            ui.p.fill(rect(q.x + 60.0, q.y + 6.0, q.w - 120.0, 128.0), 26.0, body);
            let (x, y) = (q.x + 82.0, q.y + 88.0);
            let pad = c.track;
            ui.p.circle(x, y, 60.0, c.well);
            ui.p.fill(rect(x - 17.0, y - 52.0, 34.0, 104.0), 9.0, pad);
            ui.p.fill(rect(x - 52.0, y - 17.0, 35.0, 34.0), 9.0, pad);
            ui.p.fill(rect(x + 17.0, y - 17.0, 35.0, 34.0), 9.0, pad);
            let on = st.track.is_some();
            let ways = [(0.0, -35.0, g::VOLUME[3], "Mais volume", Act::Louder(10), true), (0.0, 35.0, g::VOLUME[1], "Menos volume", Act::Louder(-10), true), (-35.0, 0.0, g::PREV, tr("Previous"), Act::Media(Cmd::Prev), on), (35.0, 0.0, g::NEXT, tr("Next"), Act::Media(Cmd::Next), on)];
            for (dx, dy, glyph, name, act, can) in ways {
                let r = rect(x + dx - 17.0, y + dy - 17.0, 34.0, 34.0);
                ui.p.icon(glyph, r, 15.0, if can { c.text } else { c.faint });
                if can {
                    ui.spot(r, name, 9.0, act).tip = Some(name.into());
                }
            }
            let (x, y) = (q.right() - 82.0, q.y + 88.0);
            ui.p.circle(x, y, 60.0, c.well);
            for (k, dx, dy) in [(K::Net, 0.0, -34.0), (K::Blue, 34.0, 0.0), (K::Quiet, 0.0, 34.0), (K::Night, -34.0, 0.0)] {
                let k = key(ui, k);
                round(ui, rect(x + dx - 21.0, y + dy - 21.0, 42.0, 42.0), 42.0, k, false);
            }
            // In the middle what a picture is taken with, and the song.
            let m = q.cx();
            for (k, x) in [(K::Shot, m - 34.0), (K::Film, m + 34.0)] {
                let k = key(ui, k);
                round(ui, rect(x - 15.0, q.y + 22.0, 30.0, 30.0), 30.0, k, false);
            }
            let playing = st.track.as_ref().is_some_and(|t| t.playing);
            let r = rect(m - 24.0, q.y + 62.0, 48.0, 48.0);
            ui.p.circle(m, r.cy(), 24.0, if on { c.accent } else { c.track });
            ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, r, 19.0, if on { c.on_accent } else { c.faint });
            if on {
                ui.spot(r, if playing { tr("Pause") } else { tr("Play") }, 24.0, Act::Media(Cmd::Toggle));
            }
            let title = st.track.as_ref().map_or("Nada tocando", |t| t.title.as_str());
            ui.center(title, rect(m - 50.0, q.y + 114.0, 100.0, 18.0), 10.8, 600, if on { c.text } else { c.dim });
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
            shorts(ui, a.cut_top(80.0), 48.0, true, &[K::Sound, K::Plane, K::Dark, K::Focus, K::Words, K::Color]);
        }
        Control::RaioX => {
            let q = a.cut_top(116.0);
            a.cut_top(GAP);
            ui.p.fill(q, 20.0, c.card);
            let load = st.stats.cpu;
            ui.text(tr("Processor"), rect(q.x + 16.0, q.y + 10.0, 160.0, 18.0), 12.5, 600, c.dim);
            ui.right(&percent(load), rect(q.right() - 116.0, q.y + 8.0, 100.0, 24.0), 19.0, 650, c.text);
            let v: Vec<f32> = st.cpu.iter().copied().collect();
            ui.p.chart(rect(q.x + 12.0, q.y + 38.0, q.w - 24.0, 66.0), &v, 2.2, if load > 0.85 { c.bad } else { c.accent }, true);
            let v = a.cut_top(84.0).columns(2, GAP);
            a.cut_top(12.0);
            let bar = |ui: &Ui, r: Rect, title: &str, big: &str, sub: &str, v: f32, col: Color| {
                ui.p.fill(r, 20.0, c.card);
                ui.text(title, rect(r.x + 16.0, r.y + 10.0, r.w * 0.55, 18.0), 12.5, 600, c.dim);
                ui.right(big, rect(r.x + r.w * 0.45, r.y + 9.0, r.w * 0.55 - 16.0, 20.0), 15.0, 650, c.text);
                let b = rect(r.x + 16.0, r.y + 38.0, r.w - 32.0, 9.0);
                ui.p.fill(b, 4.5, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(9.0), 9.0), 4.5, col);
                ui.text(sub, rect(r.x + 16.0, r.y + 56.0, r.w - 32.0, 16.0), 11.5, 400, c.dim);
            };
            let s = &st.stats;
            let full = s.mem_used as f32 / (s.mem_total as f32).max(1.0);
            bar(ui, v[0], tr("Memory"), &percent(full), &format!("{} de {}", bytes(s.mem_used), bytes(s.mem_total)), full, if full > 0.9 { c.bad } else { c.accent });
            match &st.battery {
                Some(b) => bar(ui, v[1], "Bateria", &smooth_core::i18n::percent(b.percent), &charge(st), b.percent as f32 / 100.0, juice(ui)),
                None => bar(ui, v[1], tr("Sound"), &percent(volume_now(st)), &key(ui, K::Sound).sub, volume_now(st), c.accent),
            }
            ui.spot(v[1], tr("Power"), 20.0, Act::Open(What::Quick(if st.battery.is_some() { Quick::Power } else { Quick::Sound })));
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            shorts(ui, a.cut_top(54.0), 48.0, false, &[K::Net, K::Blue, K::Plane, K::Quiet, K::Night, K::Shot, K::Film]);
            a.cut_top(GAP);
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Bilhetes => {
            let all = [K::Net, K::Blue, K::Sound, K::Plane, K::Quiet, K::Dark, K::Night, K::Shot];
            for (n, ks) in all.chunks(4).enumerate() {
                for (i, (k, q)) in ks.iter().zip(a.cut_top(84.0).columns(4, 12.0)).enumerate() {
                    // Nobody pins them up in a straight line.
                    let q = rect(q.x, q.y + [0.0, 5.0, 2.0, 6.0][(i + n) % 4], q.w, 70.0);
                    let k = key(ui, *k);
                    let name = short(&k.name).to_string();
                    note(ui, q, n * 4 + i, k.on, k.glyph, &name);
                    press(ui, q, 3.0, k);
                }
            }
            a.cut_top(6.0);
            if let Some(r) = gauge(&mut a, 82.0) {
                let v = ways(st);
                let n = v.len();
                for (i, (w, q)) in v.into_iter().zip(rect(r.x, r.y, r.w, 68.0).columns(n, 12.0)).enumerate() {
                    note(ui, q, i + 2, Some(w.on), w.glyph, &w.name);
                    ui.spot(q, &w.name, 3.0, w.act).role = Role::Radio(w.on);
                }
            }
            sliders(ui, &mut a, 36.0, How::Thick);
        }
        Control::Aquario => {
            let q = a.cut_top(184.0).columns(3, 12.0);
            a.cut_top(14.0);
            tank(ui, q[0], volume_now(st), c.accent, volume_glyph(st), tr("Volume"), Some(Slide::Volume));
            match brightness(st, ui.ctx) {
                Some(s) => tank(ui, q[1], s.level, rgb(0xffc65c), g::SUN, tr("Brightness"), Some(Slide::Brightness(s.monitor))),
                None => {
                    let s = &st.stats;
                    tank(ui, q[1], s.mem_used as f32 / (s.mem_total as f32).max(1.0), rgb(0xffc65c), g::MEMORY, tr("Memory"), None)
                }
            }
            let (v, glyph, name, col) = third(ui);
            tank(ui, q[2], v, col, glyph, name, None);
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            shorts(ui, a.cut_top(80.0), 50.0, true, &[K::Net, K::Blue, K::Sound, K::Plane, K::Quiet]);
            shorts(ui, a.cut_top(80.0), 50.0, true, &[K::Dark, K::Night, K::Shot, K::Words, K::Film]);
        }
        Control::Cassete => {
            let q = a.cut_top(196.0);
            a.cut_top(12.0);
            let v = volume_now(st);
            let shell = c.solid.mix(Color::WHITE, if c.dark { 0.15 } else { 0.72 });
            ui.p.fill(q, 16.0, shell);
            ui.p.stroke(q, 16.0, 1.0, c.line);
            for (x, y) in [(q.x + 11.0, q.y + 11.0), (q.right() - 11.0, q.y + 11.0), (q.x + 11.0, q.bottom() - 11.0), (q.right() - 11.0, q.bottom() - 11.0)] {
                ui.p.circle(x, y, 3.0, Color::BLACK.alpha(0.35));
            }
            // The label: what is playing, on two lines.
            let l = rect(q.x + 26.0, q.y + 14.0, q.w - 52.0, 126.0);
            ui.p.fill(l, 9.0, rgb(0xf4ecdc));
            let ink = rgb(0x2a2420);
            let on = st.track.is_some();
            let (title, artist) = st.track.as_ref().map_or(("Nada tocando", "Lado A"), |t| (t.title.as_str(), t.artist.as_str()));
            ui.text(title, rect(l.x + 14.0, l.y + 7.0, l.w - 28.0, 20.0), 14.0, 700, ink);
            ui.text(artist, rect(l.x + 14.0, l.y + 26.0, l.w - 28.0, 17.0), 11.5, 500, ink.alpha(0.65));
            for (n, k) in [c.accent, c.accent.mix(rgb(0xffb454), 0.6), rgb(0xe5484d)].into_iter().enumerate() {
                ui.p.fill(rect(l.x, l.y + 48.0 + n as f32 * 5.0, l.w, 5.0), 0.0, k);
            }
            // The tape goes from one reel to the other with the sound.
            let w = rect(l.cx() - 92.0, l.y + 58.0, 184.0, 56.0);
            ui.p.fill(w, 28.0, rgb(0x1b1a1f));
            for (side, full) in [(-1.0f32, 1.0 - v), (1.0, v)] {
                let x = w.cx() + side * 58.0;
                ui.p.circle(x, w.cy(), 15.0 + 11.0 * full, rgb(0x5b3a2a));
                ui.p.circle(x, w.cy(), 13.0, rgb(0xefe9dd));
                ui.p.circle(x, w.cy(), 6.0, rgb(0x1b1a1f));
                for n in 0..6 {
                    let t = (n as f32 / 6.0 + v) * std::f32::consts::TAU;
                    ui.p.circle(x + 9.5 * t.cos(), w.cy() + 9.5 * t.sin(), 1.9, rgb(0x1b1a1f));
                }
            }
            ui.center(&percent(v), rect(w.cx() - 26.0, w.cy() - 9.0, 52.0, 18.0), 11.5, 650, Color::WHITE.alpha(0.85));
            let z = ui.spot(rect(w.x, w.y, w.w, w.h), tr("Volume"), 0.0, Act::Slide(Slide::Volume));
            (z.role, z.glow, z.value, z.tip) = (Role::Slider, None, v, Some("Arraste a fita para mudar o som".into()));
            // The keys are where the heads of a player go in.
            let k = rect(q.cx() - 108.0, q.bottom() - 48.0, 216.0, 48.0);
            ui.p.outline(&[&corners(&[(k.x, k.bottom() - 1.0), (k.x + 14.0, k.y), (k.right() - 14.0, k.y), (k.right(), k.bottom() - 1.0)])], Color::BLACK.alpha(0.22), Color::BLACK.alpha(0.22), 1.0);
            song_keys(ui, rect(k.x + 30.0, k.y + 2.0, k.w - 60.0, 44.0));
            if !on {
                ui.p.fill(rect(l.x + 14.0, l.y + 43.0, l.w - 28.0, 1.0), 0.0, ink.alpha(0.18));
            }
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
            shorts(ui, a.cut_top(80.0), 48.0, true, &[K::Net, K::Blue, K::Plane, K::Quiet, K::Night, K::Film]);
        }
        Control::Calculadora => {
            let q = a.cut_top(82.0);
            a.cut_top(12.0);
            // A display of its own colour, as they have it.
            let (back, ink) = if c.dark { (rgb(0x20302a), rgb(0xb9f5d0)) } else { (rgb(0xcfdcc4), rgb(0x1f2c22)) };
            ui.p.fill(q, 14.0, back);
            ui.p.stroke(q, 14.0, 1.0, c.line);
            ui.text(&way_name(st), rect(q.x + 16.0, q.y + 9.0, q.w * 0.5, 16.0), 11.5, 600, ink.alpha(0.75));
            let left = st.battery.map_or(charge(st), |b| format!("{} · {}", smooth_core::i18n::percent(b.percent), charge(st)));
            ui.right(&left, rect(q.x + q.w * 0.35, q.y + 9.0, q.w * 0.65 - 16.0, 16.0), 11.5, 600, ink.alpha(0.75));
            ui.right(&st.clock(minutes(st.now)), rect(q.x + 16.0, q.y + 25.0, q.w - 32.0, 50.0), 40.0, 600, ink);
            for ks in [[K::Net, K::Blue, K::Plane, K::Sound], [K::Quiet, K::Dark, K::Night, K::Focus], [K::Shot, K::Words, K::Film, K::Color]] {
                for (i, (k, q)) in ks.into_iter().zip(rect(a.x, a.y, a.w, 58.0).columns(4, 8.0)).enumerate() {
                    let k = key(ui, k);
                    let lit = k.on == Some(true);
                    let last = i == 3;
                    ui.p.fill(q, 15.0, if lit { c.accent } else if last { c.accent.alpha(0.22) } else { c.track });
                    let ink = if lit { c.on_accent } else { c.text };
                    ui.p.icon(k.glyph, rect(q.x, q.y + 7.0, q.w, 26.0), 18.0, ink);
                    let name = short(&k.name).to_string();
                    snug(ui, &name, rect(q.x + 3.0, q.bottom() - 22.0, q.w - 6.0, 15.0), 10.8, 500, ink.alpha(0.85));
                    press(ui, q, 15.0, k);
                }
                a.cut_top(66.0);
            }
            if let Some(mut r) = gauge(&mut a, 56.0) {
                r.cut_bottom(10.0);
                modes(ui, r, false);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Jornal => {
            let r = a.cut_top(112.0 + 4.0 * 44.0 + 14.0);
            a.cut_top(12.0);
            let (paper, ink) = (rgb(0xf3ead6), rgb(0x24201b));
            ui.p.fill(rect(r.x + 2.0, r.y + 4.0, r.w - 4.0, r.h), 5.0, Color::BLACK.alpha(0.25));
            ui.p.fill(r, 4.0, paper);
            let q = r.inset(18.0, 0.0);
            let rule = |ui: &Ui, y: f32, h: f32| ui.p.fill(rect(q.x, y, q.w, h), 0.0, ink.alpha(0.75));
            let day = st.today();
            ui.text(&smooth_core::i18n::capital(&smooth_core::i18n::long_date(day)), rect(q.x, r.y + 9.0, q.w * 0.7, 15.0), 10.5, 500, ink.alpha(0.7));
            ui.right(&st.clock(minutes(st.now)), rect(q.x + q.w * 0.6, r.y + 9.0, q.w * 0.4, 15.0), 10.5, 700, ink.alpha(0.8));
            ui.center("Diário do PC", rect(q.x, r.y + 22.0, q.w, 34.0), 25.0, 800, ink);
            rule(ui, r.y + 59.0, 2.0);
            rule(ui, r.y + 62.5, 0.8);
            // The first page is about power.
            let (big, sub) = match &st.battery {
                Some(b) if b.plugged => (format!("Bateria chega a {}", smooth_core::i18n::percent(b.percent)), charge(st)),
                Some(b) if b.percent <= 15 => (format!("Restam só {} de bateria", smooth_core::i18n::percent(b.percent)), charge(st)),
                Some(b) => (format!("Bateria segue em {}", smooth_core::i18n::percent(b.percent)), charge(st)),
                None => ("PC firme na tomada".to_string(), format!("{} em uso no processador", percent(st.stats.cpu))),
            };
            ui.text(&big, rect(q.x, r.y + 67.0, q.w, 24.0), 17.0, 750, ink);
            ui.text(&sub, rect(q.x, r.y + 90.0, q.w, 16.0), 11.5, 400, ink.alpha(0.7));
            ui.spot(rect(q.x - 6.0, r.y + 66.0, q.w + 12.0, 42.0), tr("Power"), 6.0, Act::Open(What::Quick(Quick::Power)));
            let mut b = rect(q.x, r.y + 112.0, q.w, 4.0 * 44.0);
            rule(ui, b.y - 1.0, 0.8);
            ui.p.fill(rect(b.cx() - 0.4, b.y + 7.0, 0.8, b.h - 8.0), 0.0, ink.alpha(0.4));
            for ks in [[K::Net, K::Blue], [K::Sound, K::Quiet], [K::Plane, K::Night], [K::Dark, K::Shot]] {
                for (k, s) in ks.into_iter().zip(b.cut_top(44.0).columns(2, 22.0)) {
                    let k = key(ui, k);
                    let on = k.on == Some(true);
                    let (name, sub) = (k.name.clone(), if k.on.is_none() { "Recorte a tela".to_string() } else { k.sub.clone() });
                    // What is on is printed darker, with a red mark.
                    ui.p.fill(rect(s.x, s.y + 11.0, 3.0, 25.0), 0.0, if on { rgb(0xc4302b) } else { ink.alpha(0.16) });
                    ui.p.icon(k.glyph, rect(s.right() - 20.0, s.y + 12.0, 20.0, 22.0), 15.0, ink.alpha(if on { 0.9 } else { 0.4 }));
                    ui.text(&name, rect(s.x + 10.0, s.y + 7.0, s.w - 34.0, 17.0), 12.5, if on { 750 } else { 500 }, ink.alpha(if on { 1.0 } else { 0.72 }));
                    ui.text(&sub, rect(s.x + 10.0, s.y + 23.0, s.w - 34.0, 15.0), 10.5, 400, ink.alpha(0.62));
                    press(ui, rect(s.x - 4.0, s.y + 3.0, s.w + 8.0, 40.0), 6.0, k);
                }
            }
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Constelacao => {
            let r = a.cut_top(246.0);
            a.cut_top(12.0);
            ui.p.fill_gradient(r, 20.0, &[(0.0, rgb(0x070b1f)), (0.65, rgb(0x182252)), (1.0, rgb(0x3a2a63))], false);
            // Far away, and always the same.
            for n in 0..46u32 {
                let (x, y) = ((n * 73 % 101) as f32 / 101.0, (n * 47 % 89) as f32 / 89.0);
                ui.p.circle(r.x + 6.0 + (r.w - 12.0) * x, r.y + 6.0 + (r.h - 12.0) * y, 0.5 + (n % 3) as f32 * 0.35, Color::WHITE.alpha(0.20 + (n % 4) as f32 * 0.10));
            }
            let sky = [(K::Net, 0.10, 0.25), (K::Blue, 0.31, 0.14), (K::Sound, 0.50, 0.33), (K::Quiet, 0.71, 0.17), (K::Night, 0.90, 0.33), (K::Dark, 0.80, 0.70), (K::Shot, 0.55, 0.76), (K::Plane, 0.28, 0.66)];
            let at = |n: usize| (r.x + r.w * sky[n].1, r.y + r.h * sky[n].2);
            let all: Vec<Key> = sky.iter().map(|s| key(ui, s.0)).collect();
            for (m, n) in [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 2), (6, 7), (7, 0)] {
                let both = all[m].on == Some(true) && all[n].on == Some(true);
                let (p, q) = (at(m), at(n));
                let w = if both { rgb(0xffe9b0).alpha(0.85) } else { Color::WHITE.alpha(0.22) };
                ui.p.outline(&[&corners(&[p, q, p])], w, w, if both { 1.6 } else { 1.0 });
            }
            for (n, k) in all.into_iter().enumerate() {
                let (x, y) = at(n);
                let on = k.on == Some(true);
                if on {
                    for (s, o) in [(30.0, 0.10), (24.0, 0.18)] {
                        ui.p.circle(x, y, s, rgb(0xffe3a0).alpha(o));
                    }
                }
                ui.p.circle(x, y, 18.0, if on { rgb(0xffefc4) } else { rgb(0x2b3566) });
                ui.p.icon(k.glyph, rect(x - 18.0, y - 18.0, 36.0, 36.0), 15.0, if on { rgb(0x2a2140) } else { Color::WHITE.alpha(0.85) });
                let name = short(&k.name).to_string();
                ui.center(&name, rect(x - 40.0, y + 21.0, 80.0, 16.0), 10.8, 500, Color::WHITE.alpha(if on { 0.95 } else { 0.65 }));
                press(ui, rect(x - 22.0, y - 22.0, 44.0, 44.0), 22.0, k);
            }
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Cidade => {
            let r = a.cut_top(224.0);
            a.cut_top(12.0);
            ui.p.fill_gradient(r, 20.0, &[(0.0, rgb(0x131a3d)), (0.55, rgb(0x5a3a78)), (1.0, rgb(0xe08a63))], false);
            // The moon is as full as the battery.
            let (v, ..) = third(ui);
            let (x, y) = (r.right() - 42.0, r.y + 38.0);
            ui.p.circle(x, y, 17.0, Color::WHITE.alpha(0.14));
            ui.p.clip(rect(x - 17.0, y + 17.0 - 34.0 * v, 34.0, 34.0 * v));
            ui.p.circle(x, y, 17.0, rgb(0xfff4d2));
            ui.p.unclip();
            ui.right(&percent(v), rect(x - 78.0, y - 9.0, 54.0, 18.0), 12.0, 650, Color::WHITE.alpha(0.9));
            ui.text(&st.clock(minutes(st.now)), rect(r.x + 18.0, r.y + 12.0, 120.0, 36.0), 26.0, 650, Color::WHITE);
            let street = r.bottom() - 28.0;
            let far = rgb(0x3a2a5e);
            for (n, h) in [70.0, 96.0, 58.0, 104.0, 80.0, 62.0, 92.0, 74.0, 100.0].into_iter().enumerate() {
                let w = (r.w - 24.0) / 9.0;
                ui.p.fill(rect(r.x + 12.0 + n as f32 * w, street - h, w - 6.0, h), 2.0, far.alpha(0.7));
            }
            let ks = [K::Net, K::Blue, K::Sound, K::Quiet, K::Plane, K::Night, K::Dark, K::Film];
            for (n, (k, q)) in ks.into_iter().zip(rect(r.x + 10.0, r.y, r.w - 20.0, r.h).columns(8, 5.0)).enumerate() {
                let k = key(ui, k);
                let on = k.on == Some(true);
                let h = [104.0, 128.0, 92.0, 118.0, 134.0, 98.0, 122.0, 88.0][n];
                let b = rect(q.x, street - h, q.w, h);
                ui.p.fill(b, 4.0, if on { rgb(0x2b2350) } else { rgb(0x181633) });
                ui.p.fill(rect(b.x, b.bottom() - 6.0, b.w, 6.0), 0.0, if on { rgb(0x2b2350) } else { rgb(0x181633) });
                ui.p.icon(k.glyph, rect(b.x, b.y + 5.0, b.w, 26.0), 16.0, if on { rgb(0xffe08a) } else { Color::WHITE.alpha(0.6) });
                let rows = ((h - 42.0) / 15.0) as usize;
                for i in 0..rows {
                    for (j, w) in rect(b.x + 6.0, b.y + 36.0 + i as f32 * 15.0, b.w - 12.0, 9.0).columns(3, 4.0).into_iter().enumerate() {
                        // Somebody is always out.
                        let light = on && (i * 5 + j * 3 + n) % 7 != 0;
                        ui.p.fill(w, 1.2, if light { rgb(0xffd977) } else { Color::WHITE.alpha(0.08) });
                    }
                }
                // Houses are narrow.
                let name = if ks[n] == K::Night { "Noite".to_string() } else { short(&k.name).to_string() };
                snug(ui, &name, rect(q.x - 2.0, street + 6.0, q.w + 4.0, 16.0), 10.5, 600, Color::WHITE.alpha(if on { 1.0 } else { 0.8 }));
                press(ui, rect(q.x, b.y, q.w, h + 24.0), 6.0, k);
            }
            ui.p.fill(rect(r.x, street, r.w, 2.0), 0.0, rgb(0x181633));
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            sliders(ui, &mut a, 30.0, How::Thin);
        }
        Control::Aneis => {
            let mut q = a.cut_top(176.0);
            a.cut_top(14.0);
            ui.p.fill(q, 24.0, c.card);
            let ring = q.cut_left(180.0);
            let (x, y) = (ring.cx(), ring.cy());
            let light = brightness(st, ui.ctx);
            let s = &st.stats;
            let mid = light.map_or((s.mem_used as f32 / (s.mem_total as f32).max(1.0), g::MEMORY, tr("Memory")), |s| (s.level, g::SUN, tr("Brightness")));
            let end = third(ui);
            let sun = rgb(if c.dark { 0xffc65c } else { 0xe08a00 });
            let all = [(volume_now(st), volume_glyph(st), tr("Volume"), c.accent), (mid.0, mid.1, mid.2, sun), end];
            for (n, (v, _, _, col)) in all.iter().enumerate() {
                ui.p.ring(x, y, 69.0 - 20.0 * n as f32, 15.0, *v, *col, col.alpha(0.18));
            }
            ui.p.icon(end.1, rect(x - 14.0, y - 14.0, 28.0, 28.0), 16.0, c.text);
            for (n, ((v, glyph, name, col), r)) in all.into_iter().zip([0.0, 1.0, 2.0].map(|n| rect(q.x + 6.0, q.y + 16.0 + n * 48.0, q.w - 20.0, 48.0))).enumerate() {
                ui.p.fill(rect(r.x, r.cy() - 15.0, 30.0, 30.0), 10.0, col.alpha(0.20));
                ui.p.icon(glyph, rect(r.x, r.cy() - 15.0, 30.0, 30.0), 15.0, col);
                ui.text(&percent(v), rect(r.x + 41.0, r.y + 4.0, r.w - 41.0, 23.0), 17.0, 700, c.text);
                ui.text(name, rect(r.x + 41.0, r.y + 26.0, r.w - 41.0, 16.0), 11.5, 400, c.dim);
                let act = if n == 0 { Act::Mute } else { Act::Open(What::Quick(Quick::Power)) };
                if n != 1 {
                    ui.spot(rect(r.x - 6.0, r.y + 2.0, r.w + 12.0, 44.0), if n == 0 { "Tirar ou pôr o som" } else { name }, 14.0, act);
                }
            }
            if let Some(mut r) = gauge(&mut a, 62.0) {
                r.cut_bottom(12.0);
                modes(ui, r, true);
            }
            for (k, q) in [K::Net, K::Blue].into_iter().zip(a.cut_top(58.0).columns(2, GAP)) {
                let k = key(ui, k);
                line(ui, q, k, true);
            }
            a.cut_top(12.0);
            sliders(ui, &mut a, 30.0, How::Thin);
            shorts(ui, a.cut_top(80.0), 48.0, true, &[K::Plane, K::Quiet, K::Dark, K::Night, K::Shot, K::Film]);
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
        Control::Regua => (pic.w - 14.0, 8.0),
        Control::Colunas => (pic.w - 18.0, 8.0),
        Control::Compacto => (h * 0.78, 8.0),
        Control::Linhas => (h * 0.8, 8.0),
        _ => (h * 0.92, 8.0),
    };
    let mut a = at(w);
    if m == Control::Compacto {
        a = rect(a.x, a.y + h * 0.16, a.w, h * 0.7);
    }
    if m == Control::Regua {
        a = rect(a.x, a.cy() - 13.0, a.w, 26.0);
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
        Control::Janela => {
            for n in 0..3 {
                for (i, q) in row(&mut b, h * 0.17).columns(3, 4.0).into_iter().enumerate() {
                    f(q, 2.0, if n == 0 && i < 2 { hot } else { dim });
                }
            }
            f(row(&mut b, 4.0), 2.0, hot);
            f(row(&mut b, 4.0), 2.0, dim);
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
        Control::Regua => {
            dots(b.x + 4.0, b.cy(), 5, 10.0, 3.4);
            let r = rect(b.x + 54.0, b.cy() - 4.0, b.w * 0.24, 8.0);
            f(r, 3.0, dim);
            f(rect(r.x + r.w / 3.0, r.y, r.w / 3.0, r.h), 3.0, hot);
            f(rect(r.right() + 6.0, b.cy() - 1.5, b.right() - r.right() - 6.0, 3.0), 1.5, dim);
        }
        Control::Colmeia => {
            for (n, k) in [2, 3, 2].into_iter().enumerate() {
                for i in 0..k {
                    let (x, y) = (b.cx() + (i as f32 - (k - 1) as f32 / 2.0) * 18.0, b.y + 10.0 + n as f32 * 16.0);
                    let v: Vec<Pen> = (0..6)
                        .map(|j| std::f32::consts::TAU * j as f32 / 6.0 + std::f32::consts::FRAC_PI_6)
                        .map(|t| Pen::Line(x + 8.5 * t.cos(), y + 8.5 * t.sin()))
                        .collect();
                    let k = if (n + i) % 3 == 0 { hot } else { dim };
                    ui.p.outline(&[&v], k, k, 0.5);
                }
            }
            f(rect(b.x, b.bottom() - 5.0, b.w, 4.0), 2.0, dim);
        }
        Control::Estudio => {
            let r = row(&mut b, h * 0.56);
            for (i, q) in r.columns(5, 3.0).into_iter().enumerate() {
                f(rect(q.cx() - 1.0, q.y, 2.0, q.h), 1.0, dim);
                f(rect(q.cx() - 4.5, q.y + q.h * [0.2, 0.5, 0.35, 0.65, 0.1][i], 9.0, 5.0), 2.0, hot);
            }
            dots(b.x + 5.0, b.y + 6.0, 5, (b.w - 10.0) / 4.0, 3.5);
        }
        Control::Velocimetro => {
            let (x, y, r) = (b.cx(), b.y + b.h * 0.42, b.w * 0.38);
            ui.p.arc(x, y, r, 4.0, -0.32, 0.32, dim);
            ui.p.arc(x, y, r, 4.0, -0.32, 0.08, hot);
            let pen = Pen::Line;
            ui.p.outline(&[&[pen(x, y), pen(x + r * 0.45, y - r * 0.55), pen(x, y)]], hot, hot, 2.0);
            ui.p.circle(x, y, 4.0, hot);
            for r in rect(b.x, b.bottom() - 11.0, b.w, 10.0).columns(2, 4.0) {
                f(r, 4.0, dim);
            }
        }
        Control::Vinil => {
            let r = row(&mut b, h * 0.46);
            let s = r.h / 2.0;
            ui.p.circle(r.x + s, r.cy(), s, Color::BLACK);
            ui.p.circle(r.x + s, r.cy(), s * 0.42, hot);
            f(rect(r.x + r.h + 5.0, r.y + 6.0, r.w - r.h - 6.0, 4.0), 2.0, dim);
            dots(r.x + r.h + 8.0, r.bottom() - 8.0, 3, 9.0, 3.0);
            f(row(&mut b, 7.0), 3.5, hot);
            f(row(&mut b, 7.0), 3.5, dim);
        }
        Control::Interruptores => {
            for n in 0..2 {
                for (i, q) in row(&mut b, (h - 24.0) / 2.0).columns(4, 4.0).into_iter().enumerate() {
                    f(q, 4.0, dim);
                    let on = (n + i) % 2 == 0;
                    f(rect(q.x + 2.0, if on { q.y + 2.0 } else { q.cy() }, q.w - 4.0, q.h / 2.0 - 2.0), 3.0, if on { hot } else { Color::BLACK.alpha(0.4) });
                }
            }
        }
        Control::Letras => {
            for i in 0..4 {
                for (j, q) in row(&mut b, (h - 26.0) / 4.0).columns(2, 6.0).into_iter().enumerate() {
                    f(rect(q.x, q.cy() - 2.0, q.w * [0.7, 0.95, 0.55, 0.8][(i + j) % 4], 4.0), 2.0, if (i * 2 + j) % 3 == 0 { hot } else { dim });
                }
            }
        }
        Control::Relogio => {
            ui.center("10:09", row(&mut b, h * 0.32), h * 0.24, 700, Color::WHITE);
            for _ in 0..2 {
                for r in row(&mut b, h * 0.14).columns(2, 4.0) {
                    f(r, 4.0, dim);
                }
            }
            f(row(&mut b, 5.0), 2.5, hot);
        }
        Control::Holograma => {
            for n in 0..2 {
                for (i, q) in row(&mut b, h * 0.22).columns(3, 4.0).into_iter().enumerate() {
                    ui.p.stroke(q, 1.0, 1.2, if (n + i) % 3 == 0 { hot } else { dim });
                }
            }
            for (i, q) in row(&mut b, 8.0).columns(12, 1.5).into_iter().enumerate() {
                f(q, 0.5, if i < 8 { hot } else { dim });
            }
        }
        Control::Teclado => {
            for n in 0..3 {
                let r = row(&mut b, (h - 24.0) / 4.0);
                for (i, q) in rect(r.x + n as f32 * 2.0, r.y, r.w - 4.0, r.h).columns(5, 3.0).into_iter().enumerate() {
                    f(q, 3.0, if (n * 2 + i) % 5 == 0 { hot } else { dim });
                }
            }
            f(rect(b.x + 8.0, b.y, b.w - 16.0, (h - 24.0) / 4.0), 3.0, hot);
        }
        Control::Radio => {
            let r = row(&mut b, h * 0.4);
            for x in [r.x + r.h * 0.42, r.right() - r.h * 0.42] {
                ui.p.circle(x, r.cy(), r.h * 0.4, dim);
                f(rect(x - 1.0, r.y + 4.0, 2.0, r.h * 0.3), 1.0, hot);
            }
            let r = row(&mut b, h * 0.16);
            f(r, 3.0, dim);
            f(rect(r.cx(), r.y, 2.0, r.h), 0.0, hot);
            for r in row(&mut b, h * 0.16).columns(5, 3.0) {
                f(r, 2.0, dim);
            }
        }
        Control::Metro => {
            for (n, k) in [hot, Color::WHITE.alpha(0.55), dim].into_iter().enumerate() {
                let y = b.y + b.h * (0.18 + 0.32 * n as f32);
                f(rect(b.x, y - 1.5, b.w, 3.0), 1.5, k);
                (0..4 - (n == 2) as usize).for_each(|i| ui.p.circle(b.x + b.w * (0.12 + i as f32 * 0.25), y, 4.5, if (n + i) % 2 == 0 { k } else { Color::BLACK.mix(k, 0.35) }));
            }
        }
        Control::Paisagem => {
            let r = row(&mut b, h * 0.52);
            ui.p.fill_gradient(r, 4.0, &[(0.0, hot.mix(Color::BLACK, 0.4)), (1.0, hot)], false);
            ui.p.circle(r.x + r.w * 0.3, r.y + r.h * 0.38, 6.0, Color::WHITE.alpha(0.9));
            f(rect(r.x, r.bottom() - r.h * 0.35, r.w, r.h * 0.35), 3.0, Color::BLACK.alpha(0.4));
            dots(b.x + 5.0, b.y + 6.0, 5, (b.w - 10.0) / 4.0, 3.5);
        }
        Control::Controle => {
            let r = row(&mut b, h * 0.5);
            f(rect(r.x, r.y, r.w * 0.44, r.h), r.h * 0.4, dim);
            f(rect(r.right() - r.w * 0.44, r.y, r.w * 0.44, r.h), r.h * 0.4, dim);
            let (x, y) = (r.x + r.w * 0.22, r.cy());
            f(rect(x - 2.0, y - 8.0, 4.0, 16.0), 1.0, hot);
            f(rect(x - 8.0, y - 2.0, 16.0, 4.0), 1.0, hot);
            let x = r.right() - r.w * 0.22;
            for (dx, dy) in [(0.0, -6.0), (6.0, 0.0), (0.0, 6.0), (-6.0, 0.0)] {
                ui.p.circle(x + dx, y + dy, 2.6, hot);
            }
            f(row(&mut b, h * 0.12), 4.0, dim);
        }
        Control::RaioX => {
            let r = row(&mut b, h * 0.38);
            f(r, 4.0, dim);
            for (i, q) in r.inset(4.0, 4.0).columns(9, 1.5).into_iter().enumerate() {
                let k = [0.3, 0.5, 0.4, 0.8, 0.6, 0.9, 0.5, 0.35, 0.6][i];
                f(rect(q.x, q.bottom() - q.h * k, q.w, q.h * k), 0.5, hot);
            }
            for r in row(&mut b, h * 0.2).columns(2, 4.0) {
                f(r, 4.0, dim);
            }
            f(row(&mut b, 5.0), 2.5, dim);
        }
        Control::Bilhetes => {
            for n in 0..2 {
                for (i, q) in row(&mut b, h * 0.32).columns(3, 5.0).into_iter().enumerate() {
                    f(rect(q.x, q.y + (i % 2) as f32 * 2.0, q.w, q.h - 2.0), 1.5, rgb(PAPER[n * 3 + i]));
                }
            }
            f(row(&mut b, 5.0), 2.5, hot);
        }
        Control::Aquario => {
            for (i, q) in row(&mut b, h * 0.52).columns(3, 4.0).into_iter().enumerate() {
                f(q, 5.0, dim.alpha(0.18));
                let k = [hot, rgb(0xffc65c), rgb(0x5fd59a)][i];
                let one = liquid(&tub(q, 5.0), q.y + q.h * [0.4, 0.25, 0.55][i], 1.6, q.w, 0.1);
                ui.p.outline(&[&one], k, k.alpha(0.0), 0.1);
            }
            dots(b.x + 5.0, b.y + 6.0, 5, (b.w - 10.0) / 4.0, 3.5);
        }
        Control::Cassete => {
            let r = row(&mut b, h * 0.52);
            f(r, 4.0, rgb(0xf4ecdc));
            f(rect(r.x, r.y + 5.0, r.w, 4.0), 0.0, hot);
            let w = rect(r.x + 8.0, r.cy() - 4.0, r.w - 16.0, r.h * 0.42);
            f(w, w.h / 2.0, rgb(0x1b1a1f));
            for (x, s) in [(w.x + w.h * 0.6, 0.42), (w.right() - w.h * 0.6, 0.3)] {
                ui.p.circle(x, w.cy(), w.h * s, rgb(0xefe9dd));
                ui.p.circle(x, w.cy(), w.h * 0.12, rgb(0x1b1a1f));
            }
            f(row(&mut b, 5.0), 2.5, hot);
            f(row(&mut b, 5.0), 2.5, dim);
        }
        Control::Calculadora => {
            f(row(&mut b, h * 0.22), 3.0, rgb(0xb9f5d0).alpha(0.8));
            for n in 0..3 {
                for (i, q) in row(&mut b, (h * 0.78 - 28.0) / 3.0).columns(4, 3.0).into_iter().enumerate() {
                    f(q, 2.5, if i == 3 || n + i == 0 { hot } else { dim });
                }
            }
        }
        Control::Jornal => {
            let (paper, ink) = (rgb(0xf3ead6), rgb(0x24201b));
            let r = row(&mut b, h * 0.78);
            f(r, 2.0, paper);
            f(rect(r.x + 10.0, r.y + 5.0, r.w - 20.0, 5.0), 0.0, ink);
            f(rect(r.x + 5.0, r.y + 13.0, r.w - 10.0, 1.0), 0.0, ink);
            for n in 0..4 {
                for (i, q) in rect(r.x + 5.0, r.y + 18.0 + n as f32 * 7.0, r.w - 10.0, 2.5).columns(2, 5.0).into_iter().enumerate() {
                    if q.bottom() < r.bottom() - 3.0 {
                        f(rect(q.x, q.y, q.w * [1.0, 0.8, 0.9][(n + i) % 3], q.h), 0.0, if (n + i) % 3 == 0 { rgb(0xc4302b) } else { ink.alpha(0.45) });
                    }
                }
            }
        }
        Control::Constelacao => {
            let v = [(0.08, 0.3), (0.34, 0.12), (0.52, 0.42), (0.86, 0.22), (0.76, 0.72), (0.3, 0.76)].map(|(x, y)| (b.x + b.w * x, b.y + b.h * y));
            let k = Color::WHITE.alpha(0.4);
            ui.p.outline(&[&corners(&v)], k.alpha(0.0), k, 1.0);
            for (i, (x, y)) in v.into_iter().enumerate() {
                ui.p.circle(x, y, if i % 2 == 0 { 5.0 } else { 3.5 }, if i % 2 == 0 { rgb(0xffe9b0) } else { hot });
            }
        }
        Control::Cidade => {
            for (i, q) in b.columns(5, 3.0).into_iter().enumerate() {
                let tall = b.h * [0.6, 0.9, 0.5, 0.78, 0.66][i];
                let t = rect(q.x, b.bottom() - tall, q.w, tall);
                f(t, 1.5, dim.alpha(0.35));
                for n in 0..((tall - 4.0) / 7.0) as usize {
                    for (j, w) in rect(t.x + 2.0, t.y + 4.0 + n as f32 * 7.0, t.w - 4.0, 3.5).columns(2, 2.0).into_iter().enumerate() {
                        f(w, 0.5, if i % 2 == 0 && (n + j) % 3 != 0 { rgb(0xffd977) } else { dim });
                    }
                }
            }
        }
        Control::Aneis => {
            let r = row(&mut b, h * 0.6);
            let s = r.h / 2.0;
            for (n, k) in [hot, rgb(0xffc65c), rgb(0x5fd59a)].into_iter().enumerate() {
                ui.p.ring(r.cx(), r.cy(), s - 3.0 - 6.5 * n as f32, 4.5, [0.7, 0.55, 0.85][n], k, dim.alpha(0.18));
            }
            dots(b.x + 5.0, b.y + 6.0, 5, (b.w - 10.0) / 4.0, 3.5);
        }
    }
}
