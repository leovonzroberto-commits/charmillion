//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use crate::layout::{FOOT, LINE};
use smooth_core::config::{Ai, Count, Detail, DiskShows, Edge, Island, Mark, Model};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::swell::Swell;
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 46.0;
/// The island when there is nothing to say: only a stroke at the edge.
const REST: (f32, f32) = (116.0, 8.0);
/// The most the name of the window in use takes, with the space around it.
pub const LABEL: f32 = 172.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
/// The line in the dock, with the room around it.
const RULE: f32 = 16.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

/// An upright bar: how wide it is, and how high each app in it.
pub const WIDE: f32 = 64.0;
pub const TALL: f32 = 52.0;

/// The room one app takes in the row.
pub fn slot(st: &State) -> f32 {
    match st.cfg.bar.model {
        Model::Bolhas => 52.0,
        Model::Classica => 44.0,
        Model::Console => 82.0,
        Model::Letras => 120.0,
        Model::Pomar => (st.cfg.bar.icon_size + 26.0).clamp(48.0, 62.0),
        _ => SLOT,
    }
}
/// How large the icon in such a place is.
fn icon(st: &State) -> f32 {
    match st.cfg.bar.model {
        Model::Pomar => slot(st) - 12.0,
        Model::Console => (st.cfg.bar.icon_size + 10.0).min(44.0),
        _ => st.cfg.bar.icon_size,
    }
}
/// How the icons grow under the pointer, if they do.
pub fn swell(st: &State) -> Option<Swell> {
    let place = if st.cfg.bar.model == Model::Lateral { TALL } else { slot(st) };
    (st.cfg.bar.magnify && st.cfg.bar.model != Model::Letras).then(|| smooth_core::swell::fit(icon(st), place, st.cfg.bar.growth.more()))
}
/// How far a grown icon comes out of the bar.
pub fn rise(st: &State) -> f32 {
    swell(st).map_or(0.0, |s| (icon(st) * (1.0 + s.grow) - (rest(st, Island::Apps) + icon(st)) / 2.0).max(0.0))
}
/// What the row of apps needs besides the apps: Start, and the name of the window in use.
pub fn first(st: &State) -> f32 {
    // Behind the apps of `Pomar` are two more things, and a line before them.
    let more = if st.cfg.bar.model == Model::Pomar { 2.0 * slot(st) + RULE } else { 0.0 };
    10.0 + slot(st) + more + if titled(st.cfg.bar.model) { LABEL } else { 0.0 }
}
/// The window in use has its name next to its icon.
fn titled(m: Model) -> bool {
    !matches!(m, Model::Classica | Model::Horizonte | Model::Console | Model::Letras | Model::Lateral | Model::Canto | Model::Pomar | Model::Sobrado)
}
/// The pill shows the time by itself, so the status does not say it again.
fn timed(m: Model) -> bool {
    matches!(m, Model::Degrau | Model::Topo | Model::Console | Model::Canto | Model::Sobrado | Model::Onda | Model::Berco | Model::Arco | Model::Cockpit | Model::Escada)
}
/// How high an island is when nothing has grown out of it.
pub fn rest(st: &State, i: Island) -> f32 {
    match (st.cfg.bar.model, i) {
        (Model::Horizonte, Island::Pill) => REST.1,
        (Model::Degrau | Model::Onda | Model::Arco | Model::Cockpit | Model::Escada, Island::Pill) => 64.0,
        (Model::Berco, Island::Pill) => 62.0,
        (Model::Canto | Model::Sobrado, Island::Pill) => 50.0,
        (Model::Console, Island::Pill | Island::Status | Island::Ai) => 70.0,
        (Model::Console, Island::Apps) => 78.0,
        (Model::Pomar, Island::Pill) => 32.0,
        (Model::Pomar, Island::Apps) => 54.0,
        (Model::Pomar, _) => 30.0,
        (_, Island::Pill) => PILL_H,
        _ => H,
    }
}
pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    if stands(st, i) {
        return (WIDE, tall(None, st, ctx, i));
    }
    let h = if i == Island::Pill { pill_height(st) } else { rest(st, i) };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 62.0,
        Pill::Idle => rest(st, Island::Pill),
        _ => PILL_H,
    }
}
/// Drawn upright. The pill lies down as soon as it has something to say.
fn stands(st: &State, i: Island) -> bool {
    st.cfg.bar.model == Model::Lateral && (i != Island::Pill || st.pill() == Pill::Idle)
}
/// Whether an island has no glass of its own.
pub fn bare(st: &State, i: Island) -> bool {
    match st.cfg.bar.model {
        Model::Horizonte | Model::Livre => i != Island::Pill,
        Model::Bolhas => i == Island::Apps,
        // It floats above its hollow.
        Model::Berco => i != Island::Pill,
        Model::Pomar => i != Island::Pill || st.pill() == Pill::Idle,
        Model::Letras => i != Island::Pill || st.pill() == Pill::Idle,
        Model::Lateral => i != Island::Pill || st.pill() == Pill::Idle,
        // A notification rises out of the bar and needs glass of its own.
        m => m.one_piece() && (i != Island::Pill || pill_height(st) <= rest(st, Island::Pill).max(PILL_H)),
    }
}

/// The islands of an upright bar, from the top down. Without `ui` it only measures.
fn tall(mut ui: Option<&mut Ui>, st: &State, ctx: Ctx, i: Island) -> f32 {
    let c = st.pal;
    let icon = st.cfg.bar.icon_size;
    let mut y = 0.0;
    match i {
        Island::Apps => {
            let tasks = st.tasks_on(ctx.monitor);
            let n = tasks.len().min(ctx.apps);
            if let Some(ui) = &mut ui {
                let r = rect(0.0, 0.0, WIDE, TALL);
                ui.out.sprites.push(Sprite { key: START.into(), r: r.center(icon, icon), draw: Drawn::Mark, magnify: true });
                let s = ui.spot(r.center(44.0, 42.0), tr("Start"), 13.0, Act::Toggle(What::Start));
                s.alt = Act::Open(What::Menu(Menu::Power));
                s.pic = Some(START.into());
            }
            y += TALL;
            for t in &tasks[..n] {
                if let Some(ui) = &mut ui {
                    app(ui, st, t, rect(0.0, y, WIDE, TALL), rect(0.0, y, WIDE, TALL).center(44.0, 42.0), icon, true);
                    if !t.windows.is_empty() {
                        let on = t.windows.contains(&st.active);
                        let h = if on { 20.0 } else { 6.0 };
                        let x = if crate::layout::column(st) == Some(true) { 3.0 } else { WIDE - 7.0 };
                        let col = if st.alert(t) { c.bad } else if on { c.accent } else { c.dim };
                        ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(x, y + (TALL - h) / 2.0, 4.0, h), draw: Drawn::Dot(col), magnify: false });
                    }
                }
                y += TALL;
            }
            if n < tasks.len() {
                if let Some(ui) = &mut ui {
                    let r = rect(0.0, y, WIDE, TALL);
                    ui.p.icon(g::MORE, r, 16.0, c.dim);
                    ui.spot(r.center(44.0, 42.0), tr("More apps"), 13.0, Act::Toggle(What::Widget(Island::Apps)));
                }
                y += TALL;
            }
        }
        Island::Pill => {
            if let Some(ui) = &mut ui {
                let r = rect(0.0, 0.0, WIDE, TALL - 4.0);
                ui.p.circle(r.cx(), r.cy(), 5.0, c.accent);
                ui.p.arc(r.cx(), r.cy(), 11.0, 1.5, 0.0, 1.0, c.accent.alpha(0.4));
            }
            y = TALL - 4.0;
        }
        _ => {
            let mut part = |h: f32, label: &str, act: Act, draw: &mut dyn FnMut(&mut Ui, Rect)| {
                if let Some(ui) = &mut ui {
                    let r = rect(0.0, y, WIDE, h);
                    ui.spot(r.center(52.0, h - 2.0), label, 15.0, act).alt = Act::Open(What::Menu(Menu::Bar));
                    draw(ui, r);
                }
                y += h;
            };
            if let Some(w) = &st.weather {
                part(50.0, tr("Weather"), Act::Toggle(What::Weather), &mut |ui, r| {
                    ui.p.text(sky_glyph(w.sky, w.day), rect(r.x, r.y + 4.0, r.w, 22.0), Ui::style(15.0, 400, c.text, Align::Center));
                    ui.center(&degrees(st, w.temp), rect(r.x, r.y + 27.0, r.w, 17.0), 12.5, 600, c.text);
                });
            }
            let power = st.battery.is_some() || lively(st).is_some();
            part((2 + power as usize) as f32 * 28.0 + 10.0, tr("Quick settings"), Act::Toggle(What::Quick(Quick::Main)), &mut |ui, r| {
                net_sign(ui, rect(r.x, r.y + 5.0, r.w, 28.0), 17.0);
                sound_sign(ui, rect(r.x, r.y + 33.0, r.w, 28.0), 17.0);
                let last = rect(r.x, r.y + 61.0, r.w, 28.0);
                match (&st.battery, lively(st)) {
                    (Some(b), _) => super::battery::draw(ui, last, 16.0, b, st.mode, st.cfg.bar.battery),
                    (None, Some(m)) => super::battery::sign(ui, m, last.cx(), last.cy(), 7.5, super::battery::tint(ui, m)),
                    _ => {}
                }
            });
            let time = st.clock(minutes(st.now));
            let day = Date::of(st.now);
            part(76.0, tr("Home"), Act::Toggle(What::Home), &mut |ui, r| {
                let (h, m) = time.split_once(':').unwrap_or((&time, ""));
                ui.center(h, rect(r.x, r.y + 5.0, r.w, 23.0), 20.0, 600, c.text);
                ui.center(m, rect(r.x, r.y + 27.0, r.w, 23.0), 20.0, 600, c.text);
                ui.center(&format!("{} {}", weekday_short(day.weekday()).trim_end_matches('.'), day.d), rect(r.x, r.y + 53.0, r.w, 16.0), 11.5, 600, c.accent);
            });
        }
    }
    y
}
/// The icon of an app at the middle of `r`, and what happens where `hit` is clicked.
fn app(ui: &mut Ui, st: &State, t: &smooth_core::tasks::Task, r: Rect, hit: Rect, icon: f32, magnify: bool) {
    let name = st.app_name(&t.id);
    let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
    let s = ui.spot(hit, &format!("{name}{open}"), 15.0, Act::App(t.id.clone()));
    s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
    s.tip = Some(name.clone());
    s.pic = Some(t.id.clone());
    s.drag = (!st.cfg.bar.model.fixed()).then(|| t.id.clone());
    let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
    let draw = match ui.st.icon(key) {
        Some(b) => Drawn::Icon(b, 1.0),
        None => Drawn::Letter(name),
    };
    ui.out.sprites.push(Sprite { key: t.id.clone(), r: r.center(icon, icon), draw, magnify });
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    if stands(st, i) {
        if i == Island::Pill {
            let a = ui.p.area();
            ui.spot(a.center(48.0, 44.0), tr("Home"), 15.0, Act::Toggle(What::Home)).alt = Act::Open(What::Menu(Menu::Bar));
        }
        tall(Some(ui), st, ctx, i);
        return;
    }
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, if matches!(st.cfg.bar.model, Model::Blocos | Model::Classica) { 8.0 } else { (a.h / 2.0).min(23.0) }, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::ShowDesktop => Some(s.label.clone()),
            _ => None,
        };
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                        To::Moment => Act::MomentOpen(None),
                        To::Show(p) => Act::Reveal(p.clone()),
                        To::Play(p) => Act::Url(p.clone()),
                        To::Sweep => Act::Open(What::Settings(Page::Sweep)),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Front => Some((front(st), Act::Toggle(What::Start))),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// What the app in use is called.
fn front(st: &State) -> String {
    let id = st.owner.get(&st.active).filter(|_| st.wins.iter().any(|w| w.hwnd == st.active && !w.minimized));
    match id {
        Some(id) if id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) => "Arquivos".into(),
        Some(id) => smooth_core::voice::short(&st.app_name(id)),
        None => smooth_core::APP.into(),
    }
}
/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
/// The connection as the user wants it drawn. A cable has no waves, so it stays as Windows shows it.
pub(super) fn net_sign(ui: &mut Ui, r: Rect, h: f32) {
    let st = ui.st;
    let (n, b) = (&st.net, &st.cfg.bar);
    let glyph = net_glyph(st);
    if n.online && !n.wireless {
        return ui.p.icon(glyph, r, h * 0.94, ui.c.text);
    }
    super::signals::net(ui, r, h, n.online.then_some(n.bars), glyph, b.wifi, b.tinted);
}
pub(super) fn sound_sign(ui: &mut Ui, r: Rect, h: f32) {
    let (s, b) = (&ui.st.sound, &ui.st.cfg.bar);
    super::signals::sound(ui, r, h, s.volume, s.muted, volume_glyph(ui.st), b.volume, b.tinted);
}
/// A mode other than the usual one.
fn lively(st: &State) -> Option<smooth_platform::power::Mode> {
    st.mode.filter(|m| *m != smooth_platform::power::Mode::Balanced)
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Front => {
            f.gap(12.0);
            f.add(17.0, |ui, r| super::welcome::mark(ui, r.center(17.0, 17.0)));
            f.gap(11.0);
            let name = front(st);
            let w = f.sh.measure(&name, 13.5, 600, None).0.ceil().min(220.0) + 2.0;
            f.add(w, |ui, r| ui.text(&name, r, 13.5, 600, c.text));
            return f.gap(14.0);
        }
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status => {
            f.gap(6.0);
            if st.cfg.bar.model == Model::Console {
                console(f, st);
            }
            // The screen is being filmed: this ends it, wherever the box with the button is.
            if st.filming {
                f.add(34.0, |ui, r| {
                    let b = r.center(28.0, 28.0);
                    ui.p.fill(b, 14.0, smooth_core::color::rgb(0xff3b44));
                    ui.p.fill(b.center(10.0, 10.0), 2.5, Color::WHITE);
                    ui.spot(b, "Parar gravação", 14.0, Act::Film).tip = Some("Gravando a tela. Clique para parar".into());
                });
            }
            // A new version: it stays there until it is installed.
            if let Some(v) = st.update.newer().map(|r| r.version.to_string()) {
                f.add(34.0, |ui, r| {
                    let b = r.center(28.0, 28.0);
                    ui.p.fill(b, 14.0, c.accent);
                    ui.p.icon(g::DOWNLOAD, b, 15.0, if c.accent.luminance() > 0.35 { Color::BLACK } else { Color::WHITE });
                    let s = ui.spot(b, &format!("Atualizar para a versão {v}"), 14.0, Act::Open(What::Update));
                    s.tip = Some(format!("Versão {v} disponível. Clique para ver e atualizar"));
                });
            }
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            if let Some(w) = st.weather.as_ref().filter(|_| !matches!(st.cfg.bar.model, Model::Topo | Model::Classica)) {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            let mut now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            if let Some(m) = st.mode {
                now += &format!(", {}", super::quick::mode_name(m));
            }
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                f.add(18.0, |ui, r| net_sign(ui, r, 16.0));
                f.gap(7.0);
                f.add(18.0, |ui, r| sound_sign(ui, r, 16.0));
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    let k = st.cfg.bar.battery;
                    f.add(super::battery::width(16.0, b, st.mode, k), |ui, r| super::battery::draw(ui, r, 16.0, b, st.mode, k));
                    if !super::battery::tells(k) {
                        f.gap(5.0);
                        f.sized(&smooth_core::i18n::percent(b.percent), "88%", 12.5, 400, c.dim);
                    }
                } else if let Some(m) = lively(st) {
                    // Without a battery only the sign, and only when there is something to tell.
                    f.gap(8.0);
                    f.add(16.0, |ui, r| super::battery::sign(ui, m, r.cx(), r.cy(), 7.5, super::battery::tint(ui, m)));
                }
            });
            if timed(st.cfg.bar.model) {
                f.gap(6.0);
                return;
            }
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            if st.cfg.bar.model == Model::Classica {
                // The time above the date, both at the right.
                let (time, date) = (st.clock(minutes(st.now)), format!("{:02}/{:02}/{}", day.d, day.m, day.y));
                let w = f.sh.measure(&date, 12.0, 400, None).0.max(f.sh.measure("20:00", 12.5, 600, None).0).ceil() + 2.0;
                chunk(f, tr("Home"), now, Act::Toggle(What::Home), &mut |f| {
                    f.add(w, |ui, r| {
                        ui.right(&time, rect(r.x, r.cy() - 17.0, r.w, 17.0), 12.5, 600, c.text);
                        ui.right(&date, rect(r.x, r.cy(), r.w, 16.0), 12.0, 400, c.text);
                    });
                });
                return f.gap(4.0);
            }
            chunk(f, tr("Home"), now, Act::Toggle(What::Home), &mut |f| {
                f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                f.gap(7.0);
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai if st.cfg.bar.model == Model::Console && on_bar(st).next().is_some() => {
            // Like the gauges beside it.
            f.gap(4.0);
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = st.cfg.ai.shown(v);
                f.add(56.0, |ui, r| {
                    ui.p.ring(r.cx(), r.y + 25.0, 19.0, 4.0, shown, load_color(&c, v), load_track(&c, v));
                    ui.center(&format!("{:.0}", shown * 100.0), rect(r.x, r.y + 16.0, r.w, 18.0), 12.0, 600, c.text);
                    ui.center(&p.name, rect(r.x, r.y + 50.0, r.w, 16.0), 11.0, 400, c.dim);
                });
            }
            f.gap(4.0);
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    match st.cfg.bar.model {
        Model::Letras => return names(f, st, ctx),
        Model::Console => return shelf(f, st, ctx),
        _ => {}
    }
    let c = f.c;
    let slot = slot(st);
    let large = st.cfg.bar.model == Model::Pomar;
    let icon = icon(st);
    // What takes the click around an icon.
    let hit = move |r: Rect, w: f32, h: f32| if large { r.center(slot - 4.0, r.h - 6.0) } else { r.center(w, h) };
    let bubbles = st.cfg.bar.model == Model::Bolhas;
    f.gap(5.0);
    f.add(slot, |ui, r| {
        let a = hit(r, 36.0, 32.0);
        if bubbles {
            bubble(ui, r.center(H, H), false);
        }
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    let glass = st.cfg.bar.model != Model::Horizonte;
    let (titled, mark) = (titled(st.cfg.bar.model), st.cfg.bar.mark);
    for t in &tasks[..n] {
        // The window in use says what it is.
        let title = st.wins.iter().find(|w| titled && w.hwnd == st.active && t.windows.contains(&w.hwnd)).map(|w| w.title.clone()).filter(|t| !t.is_empty());
        let label = title.as_ref().map_or(0.0, |s| (f.sh.measure(s, 13.0, 600, None).0.ceil() + 2.0).min(LABEL - 14.0));
        let wide = if label > 0.0 { label + 14.0 } else { 0.0 };
        f.add(slot + wide, |ui, all| {
            let r = rect(all.x, all.y, slot, all.h);
            let used = t.windows.contains(&st.active);
            if bubbles {
                bubble(ui, all.inset(6.0, 0.0), used);
            } else if mark == Mark::Glow && !t.windows.is_empty() && title.is_none() {
                ui.p.fill(r.center(40.0, 36.0), 12.0, if used { c.accent.alpha(0.30) } else { c.raised.alpha(c.raised.a * 0.6) });
            }
            if used && st.cfg.bar.model == Model::Classica {
                ui.p.fill(r.center(40.0, 38.0), 7.0, c.raised);
            }
            if let Some(s) = &title {
                if !bubbles {
                    ui.p.fill(all.inset(2.0, 3.0), 17.0, if mark == Mark::Glow { c.accent.alpha(0.28) } else { c.raised });
                }
                ui.text(s, rect(r.right() - 4.0, r.y, label, r.h), 13.0, 600, c.text);
            }
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(if wide > 0.0 { all.inset(2.0, 3.0) } else { hit(r, 38.0, 34.0) }, &format!("{name}{open}"), 17.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.pic = Some(t.id.clone());
            s.drag = (!st.cfg.bar.model.fixed()).then(|| t.id.clone());
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() && !bubbles && mark != Mark::Glow {
                let w = if mark == Mark::Line {
                    if on { 26.0 } else { 14.0 }
                } else if large {
                    4.0
                } else if on {
                    if glass { 14.0 } else { 24.0 }
                } else if t.windows.len() > 1 {
                    11.0
                } else {
                    5.0
                };
                let col = if alert {
                    c.bad
                } else if on {
                    c.accent
                } else {
                    c.text
                };
                // It lies on the line, which runs past below the island.
                let y = match st.cfg.bar.edge {
                    _ if glass => r.h - 5.0,
                    Edge::Bottom => r.h + FOOT - LINE,
                    Edge::Top => LINE - FOOT,
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, y - if glass { 1.5 } else { 2.0 }, w, if glass { 3.0 } else { 4.0 }), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(slot, |ui, r| {
            if bubbles {
                bubble(ui, r.center(H, H), false);
            }
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    if large {
        f.add(RULE, |ui, r| ui.p.fill(r.center(1.0, r.h - 16.0), 0.0, c.text.alpha(0.22)));
        for (glyph, name, to) in [(g::DOWNLOAD, "Downloads", "shell:Downloads"), (g::DELETE, "Lixeira", "shell:RecycleBinFolder")] {
            f.add(slot, |ui, r| {
                let q = r.center(icon, icon);
                let q = rect(q.x, q.y - 1.0, q.w, q.h);
                let key = format!("sign:{name}");
                ui.out.sprites.push(Sprite { key: key.clone(), r: q, draw: Drawn::Sign(glyph), magnify: true });
                let s = ui.spot(hit(r, 38.0, 34.0), name, 13.0, Act::Url(to.into()));
                s.tip = Some(name.into());
                s.pic = Some(key);
            });
        }
    }
    f.gap(5.0);
}

/// The glass of a single app.
fn bubble(ui: &mut Ui, r: Rect, used: bool) {
    let c = ui.c;
    ui.p.fill(r, r.h / 2.0, c.solid.alpha(0.78));
    let edge = Rect { x: r.x + 0.75, y: r.y + 0.75, w: r.w - 1.5, h: r.h - 1.5 };
    ui.p.stroke(edge, edge.h / 2.0, if used { 2.0 } else { 1.0 }, if used { c.accent } else { c.rim });
}
/// `Letras`: the names of the apps.
fn names(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let w = f.sh.measure(smooth_core::APP, 15.0, 600, None).0.ceil() + 24.0;
    f.add(w, |ui, r| {
        ui.center(smooth_core::APP, r, 15.0, 600, c.text);
        let s = ui.spot(r.inset(1.0, 4.0), tr("Start"), 12.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
    });
    f.gap(14.0);
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        let name = st.app_name(&t.id);
        let on = t.windows.contains(&st.active);
        // As wide as in bold, so that nothing moves when another one is used.
        let w = f.sh.measure(&name, 14.0, 600, None).0.ceil().min(94.0) + 26.0;
        f.add(w, |ui, r| {
            let col = if st.alert(t) { c.bad } else if on { c.text } else if t.windows.is_empty() { c.faint } else { c.dim };
            ui.center(&name, r.inset(12.0, 0.0), 14.0, if on { 600 } else { 400 }, col);
            let s = ui.spot(r.inset(1.0, 4.0), &name, 12.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            if !t.windows.is_empty() {
                // It lies on the line above the names.
                let w = if on { r.w - 24.0 } else { 6.0 };
                let y = if st.cfg.bar.edge == Edge::Bottom { -11.0 } else { r.h + 8.0 };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, y, w, 3.0), draw: Drawn::Dot(if on { c.accent } else { c.dim }), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            ui.p.icon(g::MORE, r, 16.0, c.dim);
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
}
/// `Console`: icons with their names below.
fn shelf(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let (icon, slot) = (icon(st), slot(st));
    let under = |ui: &Ui, r: Rect, s: &str, on: bool| ui.center(s, rect(r.x + 3.0, r.bottom() - 21.0, r.w - 6.0, 17.0), 11.5, if on { 600 } else { 400 }, if on { c.accent } else { c.dim });
    let place = |r: Rect| rect(r.x, r.y + 4.0, r.w, r.h - 26.0);
    f.add(slot, |ui, r| {
        ui.out.sprites.push(Sprite { key: START.into(), r: place(r).center(icon, icon), draw: Drawn::Mark, magnify: true });
        under(ui, r, tr("Start"), false);
        let s = ui.spot(r.inset(3.0, 0.0), tr("Start"), 16.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        let on = t.windows.contains(&st.active);
        f.add(slot, |ui, r| {
            if on {
                ui.p.fill(r.inset(3.0, 0.0), 16.0, c.raised.alpha(c.raised.a * 0.55));
            }
            app(ui, st, t, place(r), r.inset(3.0, 0.0), icon, true);
            let name = if t.id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) { "Arquivos".to_string() } else { smooth_core::voice::short(&st.app_name(&t.id)) };
            under(ui, r, &name, on);
            if !t.windows.is_empty() {
                let w = if on { 16.0 } else { 5.0 };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 3.0, w, 3.0), draw: Drawn::Dot(if st.alert(t) { c.bad } else if on { c.accent } else { c.dim }), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            ui.p.icon(g::MORE, r, 18.0, c.dim);
            ui.spot(r.center(40.0, 44.0), tr("More apps"), 13.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
}
/// `Console`: music and gauges in front of the status.
fn console(f: &mut Flow, st: &State) {
    use smooth_platform::media::Cmd;
    let c = f.c;
    if let Some(t) = &st.track {
        f.gap(4.0);
        f.add(58.0, |ui, r| {
            let r = r.center(58.0, 58.0);
            match &st.cover {
                Some(k) => ui.p.image(&k.1, r, 14.0, 1.0),
                None => {
                    ui.p.fill(r, 14.0, c.track);
                    ui.picture(&IconRef::App(t.app.clone()), r.center(30.0, 30.0));
                }
            }
            ui.spot(r, tr("Home"), 14.0, Act::Toggle(What::Home));
        });
        f.gap(12.0);
        f.add(132.0, |ui, r| {
            ui.text(&t.title, rect(r.x, r.y + 1.0, r.w, 18.0), 13.0, 600, c.text);
            ui.text(&t.artist, rect(r.x, r.y + 19.0, r.w, 16.0), 11.5, 400, c.dim);
            super::home::transport_keys(ui, rect(r.x - 7.0, r.y + 38.0, 128.0, 32.0), t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
        });
        f.gap(12.0);
    }
    let s = &st.stats;
    let memory = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
    for (name, v, to) in [("CPU", s.cpu, Island::Cpu), ("Memória", memory, Island::Memory)] {
        f.add(56.0, |ui, r| {
            ui.p.ring(r.cx(), r.y + 25.0, 19.0, 4.0, v, load_color(&c, v), c.track);
            ui.center(&format!("{:.0}", v * 100.0), rect(r.x, r.y + 16.0, r.w, 18.0), 12.0, 600, c.text);
            ui.center(name, rect(r.x, r.y + 50.0, r.w, 16.0), 11.0, 400, c.dim);
            ui.spot(r.inset(1.0, 0.0), name, 14.0, Act::Toggle(What::Widget(to)));
        });
    }
    f.gap(4.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    match st.pill() {
        Pill::Idle if timed(st.cfg.bar.model) => {
            let time = st.clock(minutes(st.now));
            let day = Date::of(st.now);
            let date = smooth_core::i18n::capital(&smooth_core::i18n::long_date(day));
            match st.cfg.bar.model {
                Model::Topo => {
                    f.gap(18.0);
                    if let Some(w) = &st.weather {
                        f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                        f.gap(5.0);
                        f.text(&degrees(st, w.temp), 13.0, 400, c.dim);
                        f.gap(18.0);
                    }
                    f.sized(&time, "20:00", 18.0, 600, c.text);
                    f.gap(16.0);
                    f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                    f.gap(18.0);
                }
                Model::Canto | Model::Sobrado => {
                    f.sized(&time, "20:00", 36.0, 600, c.text);
                    f.gap(12.0);
                    let name = smooth_core::i18n::capital(smooth_core::i18n::weekday(day.weekday()));
                    let rest = smooth_core::i18n::capital(&smooth_core::i18n::month_year(day));
                    let w = f.sh.measure(&name, 13.5, 600, None).0.max(f.sh.measure(&format!("{} {rest}", day.d), 12.5, 600, None).0).ceil() + 2.0;
                    f.add(w, |ui, r| {
                        ui.text(&name, rect(r.x, 6.0, r.w, 19.0), 13.5, 600, c.text);
                        ui.text(&format!("{} {rest}", day.d), rect(r.x, 25.0, r.w, 18.0), 12.5, 600, c.accent);
                    });
                    f.gap(8.0);
                }
                m => {
                    // The time above, the date below.
                    let (size, top) = if m == Model::Console { (40.0, 46.0) } else { (31.0, 38.0) };
                    let w = f.sh.measure("20:00", size, 600, None).0.max(f.sh.measure(&date, 12.5, 600, None).0).ceil() + 4.0;
                    f.gap(10.0);
                    f.add(w, |ui, r| {
                        let put = |s: &str, r: Rect, z: f32, col: Color| if m == Model::Console { ui.text(s, r, z, 600, col) } else { ui.center(s, r, z, 600, col) };
                        put(&time, rect(r.x, r.y - 1.0, r.w, top), size, c.text);
                        put(&date, rect(r.x, r.y + top, r.w, 18.0), 12.5, c.accent);
                    });
                    f.gap(10.0);
                }
            }
        }
        Pill::Idle if st.cfg.bar.model == Model::Pomar => {
            f.add(188.0, |ui, r| {
                // Its other corners lie beyond the edge.
                let up = crate::layout::edge(st, Island::Pill) == Edge::Top;
                ui.p.fill(rect(r.x, if up { r.y - 20.0 } else { r.y }, r.w, r.h + 20.0), 12.0, Color::BLACK);
                ui.p.circle(r.cx(), r.cy(), 4.5, smooth_core::color::rgb(0x10161f));
                ui.p.circle(r.cx(), r.cy(), 2.0, smooth_core::color::rgb(0x2b4a78));
            });
        }
        Pill::Idle if st.cfg.bar.model == Model::Classica && st.weather.is_some() => {
            let Some(w) = &st.weather else { return };
            f.gap(12.0);
            f.text(sky_glyph(w.sky, w.day), 21.0, 400, c.accent);
            f.gap(9.0);
            let hello = greeting(st);
            let (temp, wide) = (degrees(st, w.temp), f.sh.measure(&hello, 12.0, 400, None).0.ceil().min(200.0) + 2.0);
            f.add(wide.max(44.0), |ui, r| {
                ui.text(&temp, rect(r.x, r.cy() - 17.0, r.w, 17.0), 12.5, 600, c.text);
                ui.text(&hello, rect(r.x, r.cy(), r.w, 16.0), 12.0, 400, c.dim);
            });
            f.gap(12.0);
        }
        Pill::Idle if st.cfg.bar.model != Model::Horizonte => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 4.0, c.accent));
            f.gap(10.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Idle => {
            f.add(REST.0, |ui, r| ui.p.fill(r.center(30.0, 2.0), 1.0, c.accent));
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0, 210.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, 11.5, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if st.listening => {
                    ui.p.ring(r.cx(), r.cy(), 15.0, 3.0, st.loud, c.accent, c.track);
                    ui.p.icon(g::MIC, r, 14.0, c.text);
                }
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
