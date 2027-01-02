//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg, StatsAsk};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP, STEP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Config, DeskItem, DiskShows, Edge, Glass, Hide, Hue, Island, Model, MotionSpeed, MotionStyle, Seat, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, clipboard, keys, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    /// What can wait until the computer has calmed down after signing in.
    Late,
    Minute,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// The drawer goes on under a pointer at one of its ends.
    Drift,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Was there a click outside the open folder?
    Outside,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    /// What is carried hangs straight again.
    Sway,
    /// The next step of an example of how things are taken in.
    Play,
    Doom,
    /// What came with the update.
    News,
    /// Offer to go on where one was.
    Resume,
    /// Behind its cover a window may come now; after that they fly again as they did.
    Bring,
    Calm,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    /// What takes up memory now?
    Memory,
    /// What colour should the chameleon have?
    Camo,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<StatsAsk>,
    pub clips: Sender<()>,
    pub loader: Loader,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
    /// By Windows itself, right after signing in.
    pub boot: bool,
}

pub struct App {
    /// The pointer is on an edge of one of our windows.
    pub on_side: bool,
    /// When and where one was last taken by its head.
    pub headed: Option<(Instant, (i32, i32))>,
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    /// How much of the desktop Windows did not let us hide.
    refused: usize,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    /// Since when the pointer is at an end of the drawer, which one, and when it last went on.
    pub drift: Option<(bool, Instant, Instant)>,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    /// How often the chameleon has looked for a colour that was not known yet.
    camo_tries: u8,
    /// How many symbols were missing when that was last written down.
    lacks: Option<usize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    pub game: bool,
    visible: bool,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    used: (String, i64),
    /// When each window was last in front, and since when that is known.
    pub last_used: HashMap<isize, i64>,
    pub begun: i64,
    /// For how many minutes the memory has been nearly full, and when that was said last.
    pub full_for: u32,
    pub full_told: i64,
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// What Windows shows the volume in, and whether the pill does it instead.
    /// Where every window was seen last, and whether it was maximised.
    frames: HashMap<isize, (Rect, bool)>,
    level_at: Option<Instant>,
    /// Windows that are being opened again, and where they belong.
    pub seats: Vec<crate::moments::Seat>,
    pub noted: Vec<(isize, smooth_core::moment::Seen)>,
    /// The hour the downloads were looked at last, and the day.
    pub swept_at: (i64, i64),
    /// Windows that have just appeared.
    /// Windows that came together, or do right now.
    landed: Vec<(isize, Instant)>,
    /// To be brought to the front in a moment, and which one was last.
    bringing: Vec<isize>,
    /// To be minimised in a moment, with what they look like.
    sending: Vec<smooth_platform::parting::Parting>,
    brought: isize,
    /// What minimised windows looked like, half as large.
    faces: HashMap<isize, (Rect, Vec<u8>)>,
    /// Windows let them fly before.
    flew: bool,
    /// The window whose picture fell to dust last.
    pub parted: Option<(isize, Instant)>,
    poured: (isize, Instant),
    /// Which money was asked for last, and when.
    quoted: (Vec<&'static str>, Instant),
    /// Where on the desktop something was started from.
    pub origin: Option<(Rect, Instant)>,
    /// To be done when the menu it was chosen from is out of the way.
    pub doomed: Vec<(Act, crate::acts::At)>,
    /// Where an app that is carried along the bar was last, and how fast it goes.
    pub sway: (f32, f32),
    bubble: (isize, smooth_core::bubble::Bubble),
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Since when it is shown how things are taken in.
    pub playing: Option<Instant>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        if run.boot && !run.trial && cfg.general.replace_taskbar {
            // Out of sight before ours is even built.
            taskbar::hide();
            smooth_platform::logon::keep_covered();
        }
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        st.full = !run.trial;
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            refused: 0,
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            key_used: false,
            turned: 0,
            drift: None,
            grab: crate::input::Grab::None,
            on_side: false,
            headed: None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            camo_tries: 0,
            lacks: None,
            reached: vec![],
            revealed: None,
            game: false,
            visible: true,
            listening: None,
            used: (String::new(), util::now()),
            last_used: Default::default(),
            begun: util::now(),
            full_for: 0,
            full_told: 0,
            said: (String::new(), Instant::now()),
            failed: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            frames: HashMap::new(),
            level_at: None,
            seats: vec![],
            noted: vec![],
            swept_at: (0, 0),
            landed: vec![],
            bringing: vec![],
            sending: vec![],
            brought: 0,
            faces: HashMap::new(),
            flew: false,
            parted: None,
            poured: (0, Instant::now()),
            quoted: (vec![], Instant::now()),
            origin: None,
            doomed: vec![],
            sway: (0.0, 0.0),
            bubble: Default::default(),
            sketch: None,
            taking: None,
            playing: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            quit: false,
        };
        a.tidy();
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        a.look();
        a.windows();
        a.build()?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        smooth_platform::parting::watch(a.link.post(Msg::Parted));
        smooth_platform::banners::watch(a.link.post(Msg::Banner));
        crate::puff::HOST.store(a.host, Relaxed);
        smooth_platform::arrive::watch(a.link.post(Msg::Arrive));
        smooth_platform::corners::watch(a.link.post(Msg::Corner));
        smooth_platform::drags::watch(a.link.post(Msg::Near));
        a.wake_moments();
        a.mind_front();
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.wallpaper();
        a.tuck();
        a.hotkeys();
        a.after(Tick::Late, if run.boot { 15_000 } else { 0 });
        a.power();
        // None of these is worth a second of waiting for the bar, and so early there is no network yet.
        let now = Instant::now() + Duration::from_secs(if run.boot { 6 } else { 0 });
        a.at(Tick::Minute, Instant::now());
        for t in [Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        } else if !run.hands_off && !run.boot {
            // Show at once what the island does.
            a.say("Ilha ligada", "Clique aqui para abrir o painel");
        }
        Ok(a)
    }

    /// The heavy things: reading files, unpacking pictures.
    fn late(&mut self) {
        jobs::explain_limits();
        jobs::learn_files();
        util::thread("themes", crate::themes::unpack);
        if self.run.boot {
            smooth_platform::logon::hurry(false);
        }
    }
    /// For the report about errors: on what it runs, and what this Windows lacks.
    fn note_system(&mut self) {
        let lacking = self.gfx.shared.lacking();
        if self.lacks == Some(lacking.len()) {
            return;
        }
        self.lacks = Some(lacking.len());
        let yes = |b: bool| if b { "sim" } else { "nao" };
        let mut t = format!("Charmillion {}\r\nWindows {} (11: {})\r\n", smooth_core::release::VERSION, util::build(), yes(util::win11()));
        for n in ["Segoe UI Variable Text", "Segoe Fluent Icons", "Segoe MDL2 Assets"] {
            t += &format!("Fonte {n}: {}\r\n", yes(self.gfx.shared.has_family(n)));
        }
        t += &format!("Transparencia: {}   Vidro com o papel de parede: {}   Animacoes: {}\r\n", yes(self.st.look.transparency), yes(self.wallpaper_glass()), yes(self.st.look.animations));
        for s in &self.screens {
            t += &format!("Tela {} x {}, escala {:.2}\r\n", s.m.w, s.m.h, s.scale);
        }
        let v: Vec<String> = lacking.iter().map(|(c, i)| if c == i { format!("{:X} (vazio)", *c as u32) } else { format!("{:X}", *c as u32) }).collect();
        t += &format!("Desenhos que faltam: {}\r\n", if v.is_empty() { "nenhum".into() } else { v.join(" ") });
        let f = file("sistema.txt");
        util::thread("system", move || {
            let _ = std::fs::write(f, t);
        });
    }
    /// The bar is there. Write down how long that took.
    fn on_stage(&mut self) {
        let Some(s) = smooth_platform::logon::since().filter(|s| *s < 900.0) else { return };
        let line = format!("{}   {s:.1} s depois de entrar no Windows", smooth_core::date::stamp(util::local_now())).replace('.', ",");
        util::thread("diary", move || {
            let f = file("inicio.txt");
            let old = std::fs::read_to_string(&f).unwrap_or_default();
            let _ = std::fs::write(&f, smooth_core::logon::diary(&old, &line));
        });
        self.st.booted = Some(s);
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        if self.run.boot {
            self.settle();
            self.on_stage();
        }
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
            // It has just opened, or made room: what is held still there without moving counts as well.
            if self.panel() == Some(&What::Drawer) {
                self.hang_on();
                if self.dirty != 0 {
                    let dirty = std::mem::take(&mut self.dirty);
                    self.refresh(dirty);
                }
            }
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        // On the desktop a look every now and then is enough.
        let desk = self.visible && !self.game && (self.st.cfg.desk.shows(DeskItem::System) || self.st.cfg.desk.on && self.st.cfg.desk.own.iter().any(|o| o.kind == smooth_core::own::Kind::Desempenho));
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network);
        let bar_stats = bar && self.st.cfg.bar.order.iter().any(measured) || bar && self.st.cfg.bar.model == Model::Console;
        let stats = widget.is_some_and(|i| measured(&i)) || bar_stats || desk;
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else if desk && !bar_stats {
                    4000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing {
            self.after(Tick::Second, 1000);
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Late => self.late(),
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.tidy_new();
                self.note_moment(None);
                self.note_system();
                self.memory_mind();
                self.mind_camo(0);
                self.sweep_clock();
                self.quote();
                // Some programs save by writing a new file, which is in sight again.
                self.tuck();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |= topic::TIMER | if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home) { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
                let disk_bar = bar && self.st.cfg.bar.order.contains(&Island::Disk);
                let ask = StatsAsk {
                    disks: widget == Some(Island::Disk) || disk_bar || self.st.cfg.desk.shows(DeskItem::System),
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity,
                    top: match widget {
                        Some(Island::Memory) => Some(true),
                        Some(Island::Cpu) => Some(false),
                        _ => None,
                    },
                };
                let _ = self.to.stats.send(ask);
            }
            Tick::Outside => {
                // Not every click outside takes the keyboard away from us, so nobody would say.
                let stays = |w: &What| in_the_middle(w) && !matches!(w, What::Folder(_));
                let panel = !self.soft && self.panel().is_some_and(|w| !stays(w));
                if panel || self.shown.menu.is_some() {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LBUTTON, VK_RBUTTON};
                    let down = util::pressed(VK_LBUTTON) | util::pressed(VK_RBUTTON);
                    let (sx, sy) = util::cursor();
                    // Clicks on our own glass, on the bar or on the desktop, are told to us by themselves.
                    let ours = self.screens.iter().any(|s| {
                        let (x, y) = s.desktop_point(sx, sy);
                        s.hit(&self.st, x, y).is_some() || s.desk.as_ref().is_some_and(|d| d.covers(x, y) && win::at(sx, sy) == d.input)
                    });
                    let busy = self.tray_menu.is_some() || self.tray_click.is_some() || crate::snip::busy() || !matches!(self.grab, crate::input::Grab::None) || self.taking.is_some();
                    if down && !ours && !busy {
                        self.close_menu();
                        if panel {
                            self.close(false);
                        }
                    }
                    self.after(Tick::Outside, 50);
                }
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Play => self.play_catch(),
            Tick::Look => {
                self.look_around();
                self.resized();
                self.mind_parting();
                self.mind_front();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Drift => self.drift_on(),
            Tick::Unhover => {
                if self.at_drawer() {
                    self.after(Tick::Unhover, 260);
                } else if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Doom => {
                for (a, at) in std::mem::take(&mut self.doomed) {
                    self.dust(at.monitor, at.from);
                    self.carry_out(a, at);
                }
            }
            Tick::Resume => self.offer_moment(),
            Tick::Bring => {
                if !self.bringing.is_empty() || !self.sending.is_empty() {
                    self.flew |= wins::flying(false);
                }
                for p in std::mem::take(&mut self.sending) {
                    wins::minimize(p.window.unwrap_or(0));
                    self.parted(p);
                }
                for h in std::mem::take(&mut self.bringing) {
                    self.brought = h;
                    wins::activate(h);
                }
                self.cancel(Tick::Calm);
                self.later(Tick::Calm, 450);
            }
            Tick::Calm => {
                if std::mem::take(&mut self.flew) {
                    wins::flying(true);
                }
            }
            Tick::Sway => {
                if let crate::input::Grab::App(id, _) = &self.grab {
                    let id = id.clone();
                    self.sway.1 = 0.0;
                    self.poke(&id, Poke::Lean(0.0));
                }
            }
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = smooth_core::voice::subject(self.st.draft(Field::Search).trim());
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                jobs::live_limits(&self.link, &self.st.cfg.ai, false);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) || self.st.cfg.desk.shows(DeskItem::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {
                if self.st.cfg.general.updates && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            // After an update its notes open by themselves, once. Whoever is in the middle of something gets a word instead.
            Tick::News => {
                if self.st.update.release.is_none() {
                    self.st.update.release = smooth_core::release::Release::here();
                }
                if self.panel().is_some() || self.quiet() || self.game {
                    let own = Version::own().to_string();
                    self.say_update(&tr("Charmillion is now {}").replace("{}", &own), tr("Click to see what is new"));
                } else {
                    self.open(What::Update, None, None);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Camo => self.camouflage(),
            Tick::Memory => self.memory_again(),
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                // The keys go elsewhere now, so no shortcut can be chosen.
                if !on && self.st.recording.take().is_some() {
                    self.hotkeys();
                    self.dirty |= topic::VIEW;
                }
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen is a window of its own, and stays next to the others.
                if !on && !self.soft && here(&self.shown.panel) && !crate::snip::busy() && !self.panel().is_some_and(|w| in_the_middle(w) && !matches!(w, What::Folder(_))) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_) | What::Files)) {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                }
            }
            Ev::Hotkey(n) => {
                if n == win::WORDS {
                    self.close(false);
                    self.mark(false, crate::snip::For::Words);
                } else if n == win::FILM {
                    self.film(false);
                } else if n == win::FOLDER {
                    self.folder_of_selected(self.here(), true);
                } else if n == win::MAP {
                    let there = self.panel() == Some(&What::Map);
                    if there { self.close(true) } else { self.open(What::Map, Some(self.here()), None) }
                } else if n == win::SPEAK {
                    let at = self.keyboard();
                    self.act(Act::Voice, at);
                } else {
                    // By the keys everything stays as it is, so that our own panels can be cut out too.
                    self.snip(false);
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                if on && !self.visible && self.motion.rich() {
                    for s in &mut self.screens {
                        s.again(&self.st, self.motion);
                    }
                }
                self.visible = on;
                self.dirty |= topic::CLOCK;
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
                if !self.run.hands_off {
                    crate::tuck::release();
                }
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => {
                self.reach_out(at);
                self.dragged(h, at)
            }
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        // "Show desktop" lifts the desktop over everything that was not minimised.
        let bare = wins::is_desktop(h) && self.st.wins.iter().all(|w| w.minimized);
        for s in &mut self.screens {
            if s.desk.as_mut().is_some_and(|d| d.come_forward(bare)) {
                // The bar and its panels stay above it.
                s.raise();
            }
        }
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        if self.st.active != h {
            self.screen_time();
            let was = std::mem::replace(&mut self.st.active, h);
            // Both the one that was left and the one that is there now.
            self.last_used.extend([(was, util::now()), (h, util::now())]);
            if self.last_used.len() > 400 {
                let wins = &self.st.wins;
                self.last_used.retain(|k, _| *k == h || wins.iter().any(|w| w.hwnd == *k));
            }
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
            self.mind_camo(200);
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                st.track = t;
                self.dirty |= topic::MEDIA;
                self.mind_camo(300);
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if turned {
                        let v = if self.st.sound.muted { 0.0 } else { self.st.sound.volume };
                        self.pulse(v, false);
                    }
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    let turned = v.iter().find(|x| st.screens.iter().any(|o| o.monitor == x.monitor && (o.level - x.level).abs() > 0.004)).map(|x| x.level);
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                    if let Some(l) = turned {
                        self.pulse(l, true);
                    }
                }
            }
            Msg::Schemes((mode, plans, told)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
                match told {
                    Some(power::Answer::On(m, left)) => {
                        let what = match m {
                            power::Mode::Efficiency => "Gasta menos energia. O PC pode ficar um pouco mais lento",
                            power::Mode::Balanced => "O Windows acelera quando precisa e economiza no resto",
                            power::Mode::Performance => "Mais velocidade. Gasta mais energia e pode esquentar",
                        };
                        let body = left.map_or(what.to_string(), |p| format!("{what}. O plano \"{p}\" deu lugar ao Equilibrado, que aceita os modos"));
                        self.say(&format!("{} ligado", crate::views::quick::mode_name(m)), &body);
                    }
                    Some(power::Answer::Saving(m)) => {
                        self.say(&format!("{} escolhido, mas a economia está ligada", crate::views::quick::mode_name(m)), "O Windows está economizando energia, e isso vem antes. Desligue a economia para valer");
                    }
                    Some(power::Answer::Refused(_, e)) => {
                        self.say("O Windows não aceitou trocar o modo", &format!("O programa do fabricante do PC pode estar cuidando disso. Código {e}"));
                    }
                    None => {}
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.mind_front();
                self.tray_foreground(false);
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(mut t) = top {
                    // Under the pointer nobody changes places, or the wrong one would be closed.
                    if self.hover.is_some_and(|h| h.1 == Slot::Pop) {
                        t.sort_by_key(|p| st.top.iter().position(|o| o.exe == p.exe).unwrap_or(usize::MAX));
                    }
                    st.top = t;
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                let front = st.cfg.look.camo.on && st.owner.get(&st.active) == Some(&k);
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
                if front {
                    self.mind_camo(30);
                }
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                // Only now the shortcuts of apps go by a name.
                self.tuck();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if smooth_core::voice::subject(st.draft(Field::Search).trim()) == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    // A new account's lower usage is not a reset of the previous plan.
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Signed(m, how) => {
                match how {
                    jobs::Live::Good => self.say(&format!("Conectado: {}", m.name()), "Os limites agora são lidos ao vivo, a cada 5 minutos"),
                    jobs::Live::Silent => self.say(&format!("{} não informou os limites", m.name()), "Vou tentar de novo em 5 minutos"),
                    _ => self.say(&format!("Ainda não conectado: {}", m.name()), "Clique em Conectar para tentar de novo"),
                }
                self.after(Tick::Limits, 0);
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::Tucked(n) => {
                // Said once, not every minute.
                if n > self.refused {
                    self.say("Alguns atalhos ficaram na tela", "São de todos os usuários e o Windows não deixa esconder");
                }
                self.refused = n;
            }
            Msg::Snipped(p, c) => {
                self.light(smooth_core::color::Color::WHITE.alpha(0.30), self.motion.sweep().mul_f32(0.6));
                let done = clipboard::write(self.link_host(), &clipboard::Clip::Image(p));
                match c {
                    Some(c) if self.st.cfg.feeds.clipboard && self.st.cfg.alerts.shots => self.copied(c),
                    Some(_) => self.say("Captura salva", "Em Imagens, na pasta Capturas Charmillion"),
                    None if done => self.say("Captura copiada", "Não consegui salvar o arquivo, mas dá para colar"),
                    None => self.say("A captura não funcionou", "Tente de novo"),
                }
            }
            Msg::Listed(dir, v, disks) => self.listed(dir, v, disks),
            Msg::Heard(h, loud) => self.heard(h, loud),
            Msg::Loud(v) => {
                let on = if self.st.listening { v } else { 0.0 };
                self.screens.iter().for_each(|s| s.breathe(self.motion, on));
                self.st.loud = v;
                self.dirty |= topic::VOICE;
                if self.st.listening {
                    // The message stays for as long as somebody may speak.
                    if let Some(t) = &mut self.st.toast {
                        t.until = Instant::now() + Duration::from_secs(3);
                    }
                    self.dirty |= topic::NOTES;
                }
            }
            Msg::Elsewhere => self.close(false),
            Msg::Rename(p) => self.rename(p),
            Msg::Packed(Some(what)) => self.say(&what, "Está na mesma pasta"),
            Msg::Packed(None) => self.say("Não deu certo", "Tente pelo menu Mais opções do Windows"),
            Msg::Microphones(v, now) => {
                (self.st.mics, self.st.mic) = (v, now);
                self.dirty |= topic::VIEW;
            }
            Msg::Shown(n) => self.say(
                "Tudo de volta na tela",
                &if n == 0 { "Nada estava escondido".to_string() } else { format!("{n} itens. As pastas continuam aqui também") },
            ),
            Msg::OwnPhoto(id, path) => self.set(|c| c.desk.own.iter_mut().filter(|o| o.id == id).for_each(|o| o.text.clone_from(&path))),
            Msg::Parted(p) => self.parted(p),
            Msg::Arrive(a) => self.arrive(a),
            Msg::Words(w) => {
                use smooth_platform::ocr::Read;
                match w {
                    Read::Text(t) => {
                        let short: String = t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(90).collect();
                        if self.copy(&t) { self.say("Texto copiado", &short) } else { self.say("Não consegui copiar", "Tente de novo") }
                    }
                    Read::Nothing => self.say("Não achei texto aí", "Tente marcar uma área maior"),
                    Read::Language => self.say("Falta o leitor de texto do Windows", "Instale o idioma português em Configurações, Hora e idioma"),
                    Read::Failed(e) => self.say("Não consegui ler o texto", &format!("Código {e}")),
                }
            }
            Msg::Filming => {
                self.st.filming = true;
                self.dirty |= topic::VIEW | topic::UPDATE;
            }
            Msg::WallChosen(p) => self.take_wall(p),
            Msg::WallFailed => self.say("O Windows não aceitou esta imagem", "Tente outra, em JPG ou PNG"),
            Msg::Near(at) => self.reach_out(at),
            Msg::Ears(sound, voice) => {
                if (self.st.cfg.general.film_sound, self.st.cfg.general.film_voice) != (sound, voice) {
                    self.set(|c| (c.general.film_sound, c.general.film_voice) = (sound, voice));
                }
            }
            Msg::Filmed(f) => {
                use crate::film::Filmed;
                self.st.filming = false;
                self.dirty |= topic::VIEW | topic::UPDATE;
                // It can be pasted at once, and is in the list of what was copied.
                let mut there = false;
                if let Filmed::Saved(p, _) = &f {
                    there = clipboard::write(self.link_host(), &clipboard::Clip::Files(vec![p.clone()]));
                    if self.st.cfg.feeds.clipboard {
                        self.keep(smooth_core::stash::StashKind::Files(vec![p.clone()]));
                    }
                }
                let hint = if there { "Já dá para colar com Ctrl+V. Clique para assistir" } else { "Clique para assistir" };
                match f {
                    Filmed::Saved(p, true) => self.say_to("Gravação salva", hint, To::Play(p)),
                    Filmed::Saved(p, false) => self.say_to("Gravação salva, mas faltou um dos sons", hint, To::Play(p)),
                    Filmed::Unable => self.say("Este Windows não grava vídeo", "Falta o Media Feature Pack, em Recursos opcionais"),
                    Filmed::Failed(e) => self.say("A gravação não funcionou", &format!("Código {e}")),
                }
            }
            Msg::Made(m) => self.made(m),
            Msg::Quotes(v) => {
                // Without a network the last ones stay.
                if !v.is_empty() && self.st.quotes != v {
                    self.st.quotes = v;
                    self.dirty |= topic::WEATHER;
                }
            }
            Msg::Banner(()) => self.to.notes(notify::Cmd::Look),
            Msg::Peek(p, all) => self.peek(p, all),
            Msg::Peeked(p, n, f) => self.peeked(p, n, f),
            Msg::Moment(n, m) => self.moment_noted(n, m),
            Msg::Swept(s, said) => self.swept(s, said),
            Msg::Corner((n, m)) => self.corner(n, m),
            Msg::Selected(v, monitor, keys) => self.selected_folder(v, monitor, keys),
            Msg::Memory(v, all) => self.memory_found(v, all),
            Msg::CornerFile(n, path) => {
                self.corner_to(n, self.app_of(&path).unwrap_or(path));
                // The settings may have closed when the dialog came.
                let does = self.st.corner_does(n as usize & 3);
                self.say("Canto guardado", &does);
            }
            Msg::FolderFile(n, path) => self.set(|c| c.desk.add(n, [path])),
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        // With a picture for the hour comes the glass that goes with it.
        let dark = if cfg.look.camo.paints() { smooth_core::camo::scene(smooth_core::date::minutes(self.st.now)).1 } else { dark };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            c => Color::parse(c),
        };
        let camo = self.st.camo.as_ref().map(|c| c.0);
        let accent = camo.or(accent).unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
            lively: cfg.look.lively,
        };
        let mut pal = Palette::new(dark, accent, cfg.look.tint);
        // The glass itself may have some of the accent in it.
        let share = match cfg.look.hue {
            _ if camo.is_some() => 0.0,
            Hue::Neutral => 0.0,
            Hue::Light => 0.16,
            Hue::Strong => 0.34,
        };
        let dye = |c: Color| c.mix(accent, share).alpha(c.a);
        (pal.tint, pal.solid) = ((dye(pal.tint.0), dye(pal.tint.1)), dye(pal.solid));
        if let Some(c) = camo {
            smooth_core::camo::dye(&mut pal, c, cfg.look.camo.dye);
        }
        if cfg.look.rim {
            pal.rim = pal.accent.alpha(0.85);
        }
        self.st.pal = pal;
    }
    /// Something the chameleon looks at may have changed.
    pub fn mind_camo(&mut self, ms: u64) {
        if self.st.cfg.look.camo.on {
            self.camo_tries = 0;
            self.later(Tick::Camo, ms);
        }
    }
    /// What it takes its colour from now, if there is anything. `Err`: that is not known yet.
    fn camo_from(&mut self) -> std::result::Result<Option<(Color, String)>, ()> {
        use smooth_core::config::Follow;
        let st = &self.st;
        let by = st.cfg.look.camo.by;
        if matches!(by, Follow::Musica | Follow::Tudo) && st.track.as_ref().is_some_and(|t| t.playing) {
            if let Some(c) = st.cover.as_ref().and_then(|c| c.2) {
                return Ok(Some((c, st.track.as_ref().map_or(String::new(), |t| t.title.clone()))));
            }
        }
        if matches!(by, Follow::App | Follow::Tudo) && st.active != 0 && !wins::is_desktop(st.active) {
            let id = st.owner.get(&st.active).ok_or(())?;
            let icon = st.icon(id);
            if icon.is_none() && !st.icons.borrow().contains_key(id) {
                return Err(());
            }
            // One in black and white leaves the colours of the theme.
            let px = |b: &Bitmap| b.bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect::<Vec<u8>>();
            if let Some(c) = icon.and_then(|b| smooth_core::color::accent(&px(&b))) {
                return Ok(Some((c, st.app_name(id))));
            }
        }
        if matches!(by, Follow::Hora | Follow::Tudo) {
            // In steps of ten minutes, each too small to be seen.
            let m = smooth_core::date::minutes(st.now) / 10 * 10;
            return Ok(Some((smooth_core::color::vivid(smooth_core::camo::day(m)), "hora do dia".into())));
        }
        Ok(None)
    }
    /// The colour of now.
    fn camouflage(&mut self) {
        if !matches!(self.grab, crate::input::Grab::None) || self.game {
            self.after(Tick::Camo, 600);
            return;
        }
        self.camo_wall();
        let to = if self.st.cfg.look.camo.on {
            match self.camo_from() {
                Ok(c) => c,
                // It keeps the one it has, and looks again a few times.
                Err(()) if self.camo_tries < 6 => {
                    self.camo_tries += 1;
                    self.after(Tick::Camo, 350);
                    return;
                }
                Err(()) => None,
            }
        } else {
            None
        };
        if self.st.camo != to {
            self.st.camo = to;
            self.dirty |= topic::EDIT;
        }
        let pal = self.st.pal;
        self.look();
        if pal == self.st.pal {
            return;
        }
        if pal.dark != self.st.pal.dark {
            self.restyle();
            return;
        }
        let time = if self.motion.reduced { Duration::ZERO } else { Duration::from_millis(520) };
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.recolor(&self.st, self.motion, time).is_err();
        }
        if failed {
            self.restyle();
        }
    }
    /// The picture for the hour, and the one of the user again when that is over.
    fn camo_wall(&mut self) {
        let camo = &self.st.cfg.look.camo;
        let want = if camo.paints() { smooth_core::camo::scene(smooth_core::date::minutes(self.st.now)).0 } else { "" };
        if camo.scene == want {
            return;
        }
        let first = camo.scene.is_empty();
        let picture = match crate::themes::ALL.iter().find(|l| l.id == want) {
            Some(l) => l.file().to_string_lossy().into_owned(),
            None => camo.before.clone(),
        };
        let at = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        let before = if first { crate::themes::picture(at, "antes-do-camaleao.jpg") } else if want.is_empty() { String::new() } else { camo.before.clone() };
        self.set(|c| (c.look.camo.scene, c.look.camo.before) = (want.into(), before));
        if !self.run.hands_off {
            util::thread("set wallpaper", move || {
                crate::themes::unpack();
                smooth_platform::wallpaper::set(&picture);
            });
        }
    }
    /// The user chose a picture: that one stays.
    pub fn own_wall(&mut self) {
        if !self.st.cfg.look.camo.scene.is_empty() {
            self.set(|c| {
                let k = &mut c.look.camo;
                (k.walls, k.scene, k.before) = (false, String::new(), String::new());
            });
        }
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let mut all = util::monitors();
        if self.run.trial {
            // The taskbar of Windows is still there, so the line goes above it instead of over it.
            for m in &mut all {
                if let Some((l, t, r, b)) = smooth_platform::taskbar::work_area(m.id) {
                    (m.x, m.y, m.w, m.h) = (l, t, r - l, b - t);
                }
            }
        }
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
            }
            return;
        }
        self.start_over();
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        let names: Vec<String> = if on { self.st.cfg.texts.iter().map(|t| t.name.clone()).collect() } else { vec![] };
        let texts = !names.is_empty();
        *keys::NAMES.write().unwrap_or_else(|e| e.into_inner()) = names;
        if win_only || alt_tab || on && (g.win_key || g.media_keys || clips || g.peek || texts) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered, Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial;
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        // A document that is known goes where it belongs; anything else that opens belongs to what is being worked on.
        let new: Vec<isize> = list.iter().map(|w| w.hwnd).filter(|h| !st.wins.iter().any(|w| w.hwnd == *h)).collect();
        for w in &list {
            let fresh = new.contains(&w.hwnd);
            let renamed = !st.wins.iter().any(|o| o.hwnd == w.hwnd && o.title == w.title);
            if st.subject.contains_key(&w.hwnd) || !(fresh || renamed) {
                continue;
            }
            let known = smooth_core::map::key(&w.exe, &w.title).and_then(|k| st.cfg.map.iter().position(|s| s.windows.contains(&k)));
            if let Some(n) = known.or(st.here.filter(|_| fresh)) {
                st.subject.insert(w.hwnd, n);
            }
        }
        st.subject.retain(|h, _| owner.contains_key(h));
        let (before, owned) = (std::mem::replace(&mut st.wins, list), std::mem::replace(&mut st.owner, owner));
        st.tasks = tasks;
        self.stream(&before, &owned);
        self.seat(&new);
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close(false);
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            let drawer = panel.is_some() && self.panel() == Some(&What::Drawer);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot && !drawer || panel.is_none() && menu,
                middle: panel == Some(true) || drawer || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now) || !full && (shot || st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            let on = |b: &Option<power::Battery>| b.as_ref().is_some_and(|b| b.plugged);
            if on(&self.st.battery) && !on(&before) && before.is_some() {
                // Power goes in: green light from the pill.
                let (motion, col) = (self.motion, smooth_core::color::rgb(0x7be495));
                self.screens.iter_mut().for_each(|s| s.level(motion, 1.0, true, col));
            }
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        if self.st.parked.as_ref().is_some_and(|p| std::mem::discriminant(p) == std::mem::discriminant(&what)) {
            self.st.parked = None;
        }
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => *i,
            What::Weather | What::Quick(_) => Island::Status,
            What::Start => Island::Apps,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !crate::overlay::floats(&self.st, &what) || crate::overlay::panel_owner(&what).is_none() {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        if self.game && matches!(what, What::Start | What::Switcher) {
            if let Some(screen) = self.screen(monitor) {
                screen.vanish(false);
            }
        }
        // What was typed belongs to the panel that is still there.
        self.set_field(None);
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        self.watch_outside();
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.st.mixer = false;
        let desk = self.st.cfg.look.control == smooth_core::config::Control::Estudio;
        let watch = matches!(w, What::Quick(Quick::Sound)) || desk && matches!(w, What::Quick(Quick::Main));
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                self.st.night = power::night();
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) | What::Settings(crate::state::Page::Themes) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                if matches!(w, What::Widget(Island::Memory | Island::Cpu)) {
                    // Who can be closed from there.
                    self.memory_look();
                }
                self.later(Tick::Stats, 0);
            }
            What::Folder(n) => {
                self.st.choosing = false;
                self.st.sorting = false;
                self.st.drafts.remove(&Field::Find);
                let name = self.st.cfg.desk.folders.get(*n).map_or("", |f| f.name.as_str());
                self.st.drafts.insert(Field::Folder, TextBox::new(name));
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.corner_draft();
                jobs::microphones(&self.link, None);
                self.st.autostart = crate::install::autostart();
                self.st.no_bin = crate::tuck::bin_hidden();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        if self.st.recording.take().is_some() {
            self.hotkeys();
        }
        // The name of a folder belongs to the one that is still open.
        self.commit_field();
        let Some(p) = self.shown.panel.take() else { return };
        if let What::Folder(n) = p.what {
            self.name_folder(n);
        }
        if p.what == What::Switcher {
            self.clear_switch();
        }
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
        if self.game {
            if let Some(screen) = self.screen(p.monitor) {
                screen.vanish(true);
            }
        }
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    /// From now on a click anywhere else closes what is open. The one that opened it does not count.
    fn watch_outside(&mut self) {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LBUTTON, VK_RBUTTON};
        let _ = (util::pressed(VK_LBUTTON), util::pressed(VK_RBUTTON));
        self.later(Tick::Outside, 50);
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.watch_outside();
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                if fresh.iter().any(|n| n.urgent) {
                    smooth_platform::banners::let_through(Duration::from_secs(60));
                }
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.knock();
            self.dirty |= topic::NOTES;
        }
    }
    /// Remember where the windows are, and let glass flow for what has become of them: into the icon when they
    /// are put away, out of it when they come, to nothing when they are closed.
    fn stream(&mut self, before: &[wins::Win], owned: &HashMap<isize, String>) {
        let was = std::mem::take(&mut self.frames);
        self.landed.retain(|l| l.1.elapsed() < Duration::from_secs(3));
        self.faces.retain(|h, _| wins::exists(*h));
        for w in &self.st.wins {
            if let Some(f) = wins::frame(w.hwnd).or(was.get(&w.hwnd).copied()) {
                self.frames.insert(w.hwnd, f);
            }
        }
        // On another virtual desktop, or put away by its program: not on the list, but not gone either.
        for (h, f) in &was {
            if !self.frames.contains_key(h) && wins::exists(*h) {
                self.frames.insert(*h, *f);
            }
        }
        if !self.motion.rich() || self.game || before.is_empty() || self.run.hands_off {
            return;
        }
        // Where from, where to, and whose; at most a few, or nothing can be made out.
        enum Way { In, Out, Gone }
        let mut ways = vec![];
        for o in before {
            match self.st.wins.iter().find(|w| w.hwnd == o.hwnd) {
                None if !o.minimized && !wins::exists(o.hwnd) => ways.push((o.hwnd, owned.get(&o.hwnd).cloned(), Way::Gone)),
                None => {}
                Some(w) if w.minimized && !o.minimized => ways.push((o.hwnd, owned.get(&o.hwnd).cloned(), Way::In)),
                Some(w) if !w.minimized && o.minimized => ways.push((o.hwnd, owned.get(&o.hwnd).cloned(), Way::Out)),
                _ => {}
            }
        }
        for w in self.st.wins.iter().filter(|w| !w.minimized && !was.contains_key(&w.hwnd) && !before.iter().any(|o| o.hwnd == w.hwnd)) {
            ways.push((w.hwnd, self.st.owner.get(&w.hwnd).cloned(), Way::Out));
        }
        let mut origin = if ways.iter().any(|w| matches!(w.2, Way::Out)) { self.origin.take().filter(|o| o.1.elapsed() < Duration::from_secs(8)).map(|o| o.0) } else { None };
        let (motion, col) = (self.motion, self.st.pal.accent);
        let dusty = self.st.cfg.look.dust != smooth_core::config::Dust::Nada;
        for (h, id, way) in ways.into_iter().take(6) {
            let Some((r, _)) = self.frames.get(&h).or(was.get(&h)).copied() else { continue };
            let Some(s) = self.screens.iter_mut().find(|s| r.cx() >= s.m.x as f32 && r.cx() < (s.m.x + s.m.w) as f32 && r.cy() >= s.m.y as f32 && r.cy() < (s.m.y + s.m.h) as f32) else { continue };
            let icon = id.as_ref().and_then(|i| s.icon(i)).map(|q| q.offset(s.m.x as f32, s.m.y as f32));
            // Opened from a folder or from Start, it comes out of there.
            let icon = if matches!(way, Way::Out) { origin.take().or(icon) } else { icon };
            let face = id.as_ref().and_then(|i| self.st.icons.borrow().get(i).cloned().flatten().or_else(|| s.icon_picture(i)));
            let away = !matches!(way, Way::Out);
            match (way, icon) {
                (Way::In, _) if self.parted.take_if(|p| p.0 == h && p.1.elapsed() < Duration::from_secs(3)).is_some() => {}
                (Way::In, Some(q)) => {
                    if !dusty || !s.pour(motion, r, None, q, col) {
                        s.flow(motion, (r, 10.0), (q, 12.0), face.as_deref(), col);
                    }
                }
                (Way::Out, _) if self.landed.iter().any(|l| l.0 == h) => {}
                (Way::Out, Some(q)) => s.flow(motion, (q, 12.0), (r, 10.0), face.as_deref(), col),
                (Way::Gone, icon) => {
                    // With a picture of it that is done already.
                    if self.parted.is_none_or(|p| p.0 != h || p.1.elapsed() > Duration::from_secs(3)) && self.st.cfg.look.dust != smooth_core::config::Dust::Nada {
                        s.shatter(motion, r, col);
                    }
                    // Its icon leaves the bar with it.
                    if let Some(q) = icon.filter(|_| self.st.cfg.look.dust != smooth_core::config::Dust::Nada && id.as_ref().is_some_and(|i| !self.st.tasks.iter().any(|t| t.id == *i))) {
                        let k = s.scale;
                        s.dust(motion, rect((q.x - s.m.x as f32) / k, (q.y - s.m.y as f32) / k, q.w / k, q.h / k));
                    }
                }
                _ => {}
            }
            if let Some(i) = id {
                self.poke(&i, if away { Poke::Dip } else { Poke::Hop(STEP) });
            }
        }
    }
    /// Something was closed that there is a picture of.
    fn parted(&mut self, p: smooth_platform::parting::Parting) {
        let Some(s) = self.screens.iter_mut().find(|s| p.r.cx() >= s.m.x as f32 && p.r.cx() < (s.m.x + s.m.w) as f32 && p.r.cy() >= s.m.y as f32 && p.r.cy() < (s.m.y + s.m.h) as f32) else { return };
        if self.game || s.side == Side::Gone || crate::snip::busy() {
            return;
        }
        if let (Some(h), true) = (p.window, p.hold) {
            // Without the animation of Windows, and with nothing to be seen of what happens behind it.
            if self.motion.rich() {
                self.flew |= wins::flying(false);
                s.keep(h, p.r, &p.px);
                self.later(Tick::Calm, 700);
            }
            return;
        }
        if let Some(h) = p.window {
            // Told twice: by us and by the one who watches.
            if p.away && self.poured.0 == h && self.poured.1.elapsed() < Duration::from_millis(500) {
                return;
            }
            self.poured = (h, Instant::now());
            s.release(h);
            self.parted = Some((h, Instant::now()));
        }
        if p.away {
            let icon = p.window.and_then(|h| self.st.owner.get(&h)).and_then(|i| s.icon(i)).map(|q| q.offset(s.m.x as f32, s.m.y as f32));
            // Without a bar it goes where the bar would be.
            let icon = icon.unwrap_or_else(|| rect(s.m.x as f32 + s.m.w as f32 / 2.0, (s.m.y + s.m.h) as f32 - 20.0, 1.0, 1.0));
            if let Some(h) = p.window.filter(|_| s.holds(p.r) && p.px.len() == (p.r.w * p.r.h) as usize * 4 && self.faces.len() < 12) {
                let mut px = p.px.clone();
                crate::puff::round(&mut px, p.r.w as usize, p.r.h as usize, 8.0 * s.scale);
                self.faces.insert(h, (p.r, crate::puff::half(&px, p.r.w as usize, p.r.h as usize)));
            }
            s.pour(self.motion, p.r, Some(p.px), icon, self.st.pal.accent);
            return;
        }
        let (corner, slow) = if p.window.is_some() { (8.0, 0.85) } else { (7.0, 0.7) };
        let how = if p.window.is_some() { self.st.cfg.look.fx_close } else { smooth_core::config::Effect::Poeira };
        s.part(self.motion, how, p.r, p.px, corner * s.scale, slow);
    }
    /// What depends on the window in front, and on the settings.
    fn mind_front(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        let g = &self.st.cfg.general;
        let on = !self.run.hands_off && !self.game;
        let l = &self.st.cfg.alerts;
        smooth_platform::banners::ON.store(on && l.only_ours && l.in_pill && self.to.notes.is_some() && !self.st.notes_denied, Relaxed);
        keys::PEEK.store(on && g.peek && wins::has_files(wins::foreground()), Relaxed);
        let bits = g.corners.iter().enumerate().filter(|c| *c.1 != smooth_core::config::Corner::Nada).fold(0, |b, c| b | 1 << c.0);
        smooth_platform::corners::ON.store(if on { bits } else { 0 }, Relaxed);
        let d = &self.st.cfg.drawer;
        smooth_platform::corners::strip((on && d.on).then(|| smooth_platform::corners::Strip { left: d.left, span: d.reach.span(), rest: d.patience.millis() }));
    }
    /// The pointer rests at the side the drawer is in, or something is dragged there.
    pub fn draw_out(&mut self, monitor: isize) {
        let (x, y) = self.pointer();
        let Some(s) = self.screen(monitor) else { return };
        let (_, y) = s.point(x - s.m.x, y - s.m.y);
        self.st.drawer_from = 0;
        self.st.drawer_rest = (false, true);
        self.st.drawer_ghost = None;
        self.open_soft(What::Drawer, monitor, rect(0.0, y, 0.0, 0.0));
        self.later(Tick::Unhover, 700);
    }
    /// Something was started: what is open goes, except for the drawer while the pointer is still on it.
    pub fn make_room(&mut self) {
        if self.at_drawer() {
            self.close_menu();
            self.shown.tip = None;
            self.dirty |= topic::VIEW;
        } else { self.close(false) }
    }
    /// At which end of the drawer the pointer is, if it goes on there. True: the lower one.
    fn at_end(&self) -> Option<bool> {
        let p = self.shown.panel.as_ref().filter(|p| p.what == What::Drawer && self.shown.menu.is_none())?;
        let s = self.screen(p.monitor)?;
        let r = s.surface(crate::overlay::Slot::Pop).filter(|f| f.what == What::Drawer)?.rect;
        let (x, y) = self.pointer();
        let (x, y) = s.point(x - s.m.x, y - s.m.y);
        if self.st.drawer_ghost.is_some() {
            // With something in hand it goes on until its place is to be seen.
            let seen = match crate::views::drawer::ghost(&self.st, s.ctx) {
                Some(g) => crate::views::drawer::bare(&self.st) || s.surface(crate::overlay::Slot::Pop).is_some_and(|f| f.page.sees(g)),
                None => false,
            };
            return if seen { None } else { self.held_at_end() };
        }
        let (ends, _, rest) = crate::views::drawer::ends(&self.st, s.ctx);
        let rest = if crate::views::drawer::bare(&self.st) { rest } else { self.st.drawer_rest };
        let [up, down] = ends?;
        let on = |e: Rect| e.offset(r.x, r.y).inset(-10.0, -4.0).contains(x, y);
        if on(up) && rest.0 { Some(false) } else if on(down) && rest.1 { Some(true) } else { None }
    }
    /// The same for something held, which is larger than the pointer: `true` at the lower one.
    pub fn held_at_end(&self) -> Option<bool> {
        let p = self.shown.panel.as_ref().filter(|p| p.what == What::Drawer)?;
        let s = self.screen(p.monitor)?;
        let r = s.surface(crate::overlay::Slot::Pop).filter(|f| f.what == What::Drawer)?.rect;
        let (x, y) = s.point(self.last.0 - s.m.x, self.last.1 - s.m.y);
        if !r.contains(x, y) {
            return None;
        }
        let [up, down] = crate::views::drawer::ends(&self.st, s.ctx).0?.map(|e| e.offset(r.x, r.y).inset(-12.0, -14.0));
        // Those of the fan are in its middle; elsewhere all that is beyond them counts too.
        let fan = self.st.cfg.drawer.look == smooth_core::config::Tray::Leque;
        if up.contains(x, y) || !fan && y < up.bottom() {
            Some(false)
        } else if down.contains(x, y) || !fan && y > down.y {
            Some(true)
        } else {
            None
        }
    }
    /// The pointer moved: is it at one of the ends?
    pub fn mind_ends(&mut self) {
        if self.panel() == Some(&What::Drawer) && self.at_end().is_some() && !self.waiting(Tick::Drift) {
            self.after(Tick::Drift, 90);
        }
    }
    /// Slowly at first, and faster the longer it lasts.
    fn drift_on(&mut self) {
        let Some(down) = self.at_end() else {
            self.drift = None;
            return;
        };
        let now = Instant::now();
        let (since, last) = match self.drift {
            Some((d, a, b)) if d == down && now - b < Duration::from_millis(500) => (a, b),
            _ => (now, now),
        };
        let long = (now - since).as_secs_f32().min(1.6) / 1.6;
        if crate::views::drawer::bare(&self.st) {
            self.drift_by(down, 1.0);
            self.drift = Some((down, since, now));
            self.after(Tick::Drift, 280 - (170.0 * long) as u64);
        } else {
            let dt = (now - last).as_secs_f32().clamp(0.008, 0.05);
            self.drift_by(down, (240.0 + 760.0 * long) * dt);
            self.drift = Some((down, since, now));
            self.after(Tick::Drift, 14);
        }
    }
    /// Go on by so many units, or by so many things where there is no list to scroll.
    pub fn drift_by(&mut self, down: bool, by: f32) {
        let Some(n) = self.shown.panel.as_ref().filter(|p| p.what == What::Drawer).and_then(|p| self.screens.iter().position(|s| s.m.id == p.monitor)) else { return };
        if crate::views::drawer::bare(&self.st) {
            let from = crate::views::drawer::ends(&self.st, self.screens[n].ctx).1;
            self.st.drawer_from = if down { from + by as usize } else { from.saturating_sub(by as usize) };
            self.dirty |= topic::VIEW;
        } else {
            let _ = self.screens[n].with(&self.st, self.motion, crate::overlay::Slot::Pop, |cx, s| {
                let what = s.what.clone();
                s.page.scroll(cx, &what, if down { by } else { -by })
            });
            self.mind_rest();
        }
    }
    /// The arrows at its ends show whether there is more that way.
    pub fn mind_rest(&mut self) {
        let Some(p) = self.shown.panel.as_ref().filter(|p| p.what == What::Drawer) else { return };
        let Some(rest) = self.screen(p.monitor).and_then(|s| s.surface(crate::overlay::Slot::Pop)).map(|f| f.page.rest()) else { return };
        if self.st.drawer_rest != rest && !crate::views::drawer::bare(&self.st) {
            self.st.drawer_rest = rest;
            self.dirty |= topic::VIEW;
        }
    }
    /// The pointer is on the drawer or between it and the edge, or is still busy with something.
    fn at_drawer(&self) -> bool {
        let Some(p) = self.shown.panel.as_ref().filter(|p| p.what == What::Drawer) else { return false };
        if !matches!(self.grab, crate::input::Grab::None) || self.shown.menu.is_some() {
            return true;
        }
        let (x, y) = self.pointer();
        let Some(s) = self.screen(p.monitor).filter(|s| util::monitor_at(x, y) == s.m.id) else { return false };
        let (x, y) = s.point(x - s.m.x, y - s.m.y);
        s.surface(crate::overlay::Slot::Pop).is_some_and(|f| {
            let r = f.rect;
            let (l, e) = if self.st.cfg.drawer.left { (0.0, r.right() + 22.0) } else { (r.x - 22.0, s.ctx.w) };
            rect(l, r.y - 22.0, e - l, r.h + 44.0).contains(x, y)
        })
    }
    /// The pointer was pushed into a corner.
    fn corner(&mut self, n: u8, monitor: isize) {
        use smooth_core::config::Corner;
        if n == smooth_platform::corners::SIDE {
            let free = self.shown.panel.is_none() && self.shown.menu.is_none() && matches!(self.grab, crate::input::Grab::None);
            if free && !self.game && !crate::snip::busy() && (self.st.cfg.drawer.full || wins::fullscreen(wins::foreground()).is_none()) {
                self.draw_out(monitor);
            }
            return;
        }
        if self.game || crate::snip::busy() || !matches!(self.grab, crate::input::Grab::None) || wins::fullscreen(wins::foreground()).is_some() {
            return;
        }
        let what = match self.st.cfg.general.corners[n as usize & 3] {
            Corner::Nada => return,
            Corner::Tela => return self.show_desktop(),
            Corner::Mapa => What::Map,
            Corner::Arquivos if self.panel() != Some(&What::Files) => return self.files_at(None, false),
            Corner::Arquivos => What::Files,
            Corner::Iniciar => What::Start,
            Corner::Continuar => What::Settings(crate::state::Page::Moments),
            Corner::Copiados => What::Clips,
            does => {
                use smooth_core::config::Spot;
                let act = match does {
                    Corner::Print => Act::Snip,
                    Corner::Texto => Act::Words,
                    Corner::Gravar => Act::Film,
                    Corner::Musica => Act::Media(smooth_platform::media::Cmd::Toggle),
                    Corner::Bloquear => Act::Session(crate::state::Session::Lock),
                    _ => match Spot::of(&self.st.cfg.general.spots[n as usize & 3]) {
                        Spot::Nothing => return,
                        // Whoever is in front gets them, just as from the keyboard.
                        Spot::Keys(c) => return util::thread("corner keys", move || smooth_platform::keys::strike(c)),
                        Spot::System(k) => {
                            let Some(w) = crate::state::WINDOWS.iter().find(|w| w.0 == k) else { return };
                            let what = match k {
                                // Only on a cable there is no list to show.
                                "wifi" if self.st.net.wifi.is_none() => return self.act(Act::Url("ms-settings:network".into()), self.keyboard()),
                                "wifi" => What::Quick(Quick::Wifi),
                                "bluetooth" => What::Quick(Quick::Bluetooth),
                                "central" => What::Quick(Quick::Main),
                                "night" => return self.act(Act::Night, self.keyboard()),
                                _ => return self.act(Act::Url(w.3.into()), self.keyboard()),
                            };
                            // The second time it goes away again.
                            return if self.panel() == Some(&what) { self.close(true) } else { self.open(what, Some(monitor), None) };
                        }
                        Spot::Site(s) | Spot::File(s) => Act::Url(s.into()),
                        Spot::App(id) => Act::App(id.into()),
                    },
                };
                let at = self.keyboard();
                return self.act(act, at);
            }
        };
        if self.panel() == Some(&what) { self.close(true) } else { self.open(what, Some(monitor), None) }
    }
    /// Away with a window, as dust. What it looks like is in front of it before it goes.
    pub fn send_away(&mut self, h: isize) {
        let dusty = self.motion.rich() && !self.game && !self.run.hands_off && self.st.cfg.look.fx_away != smooth_core::config::Effect::Nenhum && self.st.cfg.look.dust != smooth_core::config::Dust::Nada;
        if dusty && self.st.active == h && self.sending.is_empty() {
            let shot = wins::frame(h).and_then(|(r, _)| self.screens.iter().position(|s| s.holds(r)).map(|n| (n, r))).and_then(|(n, r)| Some((n, r, self.screens[n].behind(r)?)));
            if let Some((n, r, px)) = shot {
                self.screens[n].keep(h, r, &px);
                self.sending.push(smooth_platform::parting::Parting { window: Some(h), away: true, hold: false, r, px });
                return self.later(Tick::Bring, 24);
            }
        }
        wins::minimize(h);
    }
    /// Ask what foreign money is worth, if a widget shows it: every ten minutes, or because it is about something else now.
    pub fn quote(&mut self) {
        use smooth_core::own::Kind;
        let mut codes: Vec<&'static str> = self.st.cfg.desk.own.iter().filter(|o| o.kind == Kind::Cotacao).flat_map(|o| smooth_core::around::currencies(&o.text)).collect();
        codes.sort_unstable();
        codes.dedup();
        if codes.is_empty() || self.game || self.quoted.0 == codes && self.quoted.1.elapsed() < Duration::from_secs(if self.st.quotes.is_empty() { 55 } else { 595 }) {
            return;
        }
        crate::jobs::quotes(&self.link, &codes);
        self.quoted = (codes, Instant::now());
    }
    fn forms(&self) -> bool {
        let l = &self.st.cfg.look;
        self.motion.rich() && !self.game && !self.run.hands_off && l.fx_open != smooth_core::config::Effect::Nenhum && l.dust != smooth_core::config::Dust::Nada
    }
    /// To the front with a window. One that is minimised comes together out of its icon first: what is behind it stays
    /// in front of it until then.
    pub fn bring(&mut self, h: isize) {
        if self.forms() && self.bringing.is_empty() && self.st.wins.iter().any(|w| w.hwnd == h && w.minimized) {
            let (motion, saved) = (self.motion, self.faces.remove(&h));
            let r = saved.as_ref().map(|f| f.0).or_else(|| self.frames.get(&h).map(|f| f.0));
            let id = self.st.owner.get(&h).cloned();
            let place = r.and_then(|r| self.screens.iter().position(|s| s.holds(r)).map(|n| (n, r)));
            if let Some((n, r)) = place {
                let s = &mut self.screens[n];
                let icon = id.and_then(|i| s.icon(&i)).map(|q| q.offset(s.m.x as f32, s.m.y as f32));
                if s.behind(r).is_some_and(|px| s.cover(motion, h, r, &px)) {
                    self.landed.push((h, Instant::now()));
                    match saved {
                        Some((r, px)) => s.form(motion, h, r, px, icon),
                        None => {
                            let link = self.link.clone();
                            smooth_platform::arrive::ask(h, Duration::from_millis(130), move |a| link.send(Msg::Arrive(a)));
                        }
                    }
                    // Not on its way before the cover is there, and not flying around it.
                    self.bringing.push(h);
                    self.later(Tick::Bring, 34);
                    return;
                }
            }
        }
        wins::activate(h);
    }
    fn arrive(&mut self, a: smooth_platform::arrive::Arrive) {
        use smooth_platform::arrive::Arrive;
        let motion = self.motion;
        match a {
            Arrive::Place(h, r, px) => {
                if !self.forms() || self.st.wins.iter().any(|w| w.hwnd == h) {
                    return;
                }
                if self.screens.iter_mut().any(|s| s.cover(motion, h, r, &px)) {
                    self.landed.push((h, Instant::now()));
                }
            }
            Arrive::Face(h, None) => self.screens.iter_mut().for_each(|s| s.uncover(h)),
            Arrive::Face(h, Some((r, mut px))) => {
                let known = self.st.owner.get(&h).filter(|_| self.frames.contains_key(&h) && self.brought == h).cloned();
                for s in &mut self.screens {
                    if !s.holds(r) {
                        s.uncover(h);
                        continue;
                    }
                    let (w, t) = (r.w as usize, r.h as usize);
                    crate::puff::round(&mut px, w, t, 8.0 * s.scale);
                    let icon = known.as_ref().and_then(|i| s.icon(i)).map(|q| q.offset(s.m.x as f32, s.m.y as f32));
                    s.form(motion, h, r, crate::puff::half(&px, w, t), icon);
                    break;
                }
            }
        }
    }
    /// A picture of the user's own on the desktop.
    pub fn take_wall(&mut self, p: String) {
        self.own_wall();
        let to = p.clone();
        self.set(|c| {
            c.look.walls.retain(|w| *w != to);
            c.look.walls.insert(0, to);
            c.look.walls.truncate(12);
        });
        self.light(self.st.pal.accent.alpha(0.42), self.motion.sweep());
        let fit = self.st.cfg.look.fit as u8;
        if !self.run.hands_off {
            let link = self.link.clone();
            util::thread("set wallpaper", move || {
                wallpaper::fit(fit);
                if !wallpaper::set(&p) {
                    link.send(Msg::WallFailed);
                }
            });
        }
    }
    /// An icon that is not there comes to the bar, waits before it, and goes in.
    fn play_catch(&mut self) {
        let Some(from) = self.playing else { return };
        let t = from.elapsed().as_secs_f32();
        let here = self.here();
        let Some(s) = self.screens.iter_mut().find(|s| s.m.id == here) else { return };
        let Some(r) = s.surface(Slot::Bar(Island::Apps)).map(|b| b.rect) else { return };
        let k = s.scale;
        let up = r.cy() > s.ctx.h / 2.0;
        // Down in a second, a little back and forth, and in.
        let u = (t / 0.9).min(1.0);
        let far = 190.0 - 128.0 * u * u * (3.0 - 2.0 * u) + if t > 0.9 { ((t - 0.9) * 6.0).sin() * 7.0 } else { 0.0 };
        let y = if up { r.y - far } else { r.bottom() + far };
        let at = (s.m.x as f32 + r.cx() * k, s.m.y as f32 + y * k);
        s.reach_for(&self.st, self.motion, Some(at), 34.0, false);
        if t > 1.7 {
            self.playing = None;
            return s.gulp(self.motion);
        }
        self.after(Tick::Play, 8);
    }
    /// A file from Windows is on its way over the screens.
    fn reach_out(&mut self, at: Option<(i32, i32)>) {
        for s in &mut self.screens {
            s.reach_for(&self.st, self.motion, at.map(|(x, y)| (x as f32, y as f32)), 40.0, false);
        }
        if let Some(at) = at {
            self.last = at;
            self.call_drawer();
            if self.panel() == Some(&What::Drawer) {
                smooth_platform::drags::lift();
            }
        }
    }
    /// Pictures of what may be closed are only taken when somebody will see them.
    fn mind_parting(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        let on = self.motion.rich() && !self.game && !self.run.hands_off && self.st.cfg.look.dust != smooth_core::config::Dust::Nada;
        smooth_platform::parting::ON.store(on, Relaxed);
        smooth_platform::arrive::ON.store(self.forms(), Relaxed);
        let reach = (self.motion.rich() || self.st.cfg.drawer.on) && !self.game && !self.run.hands_off && (self.st.cfg.desk.on && self.st.cfg.look.catch != smooth_core::config::Catch::Nenhum || self.st.cfg.drawer.on);
        smooth_platform::drags::ON.store(reach, Relaxed);
    }
    /// A window that was made larger or smaller at one go leaves a trace of glass.
    fn resized(&mut self) {
        let (motion, col) = (self.motion, self.st.pal.accent);
        for h in self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect::<Vec<_>>() {
            let Some(now) = wins::frame(h) else { continue };
            let Some(old) = self.frames.insert(h, now).filter(|o| o.1 != now.1 && !self.game) else { continue };
            let (x, y) = (now.0.cx(), now.0.cy());
            if let Some(s) = self.screens.iter_mut().find(|s| x >= s.m.x as f32 && x < (s.m.x + s.m.w) as f32 && y >= s.m.y as f32 && y < (s.m.y + s.m.h) as f32) {
                s.flow(motion, (old.0, 10.0), (now.0, 10.0), None, col);
            }
        }
    }
    /// What is on this place of a screen is gone for good and turns into dust. Call it while it is still to be seen.
    pub fn dust(&mut self, monitor: isize, r: Rect) {
        let motion = self.motion;
        if let Some(s) = self.screens.iter_mut().find(|s| s.m.id == monitor).filter(|_| !self.run.hands_off) {
            s.dust(motion, r);
        }
    }
    /// The volume or the brightness was changed: shown at the pill, but not more often than can be seen.
    pub fn pulse(&mut self, v: f32, light: bool) {
        if self.level_at.is_some_and(|t| t.elapsed() < Duration::from_millis(110)) || self.game {
            return;
        }
        self.level_at = Some(Instant::now());
        let col = if light { smooth_core::color::rgb(0xffd58a) } else { self.st.pal.accent };
        let motion = self.motion;
        self.screens.iter_mut().for_each(|s| s.level(motion, v, light, col));
    }
    /// Light from the pointer over the screen it is on.
    pub fn light(&mut self, col: smooth_core::color::Color, time: Duration) {
        let (x, y) = util::cursor();
        let (motion, m) = (self.motion, util::monitor_at(x, y));
        if let Some(s) = self.screens.iter_mut().find(|s| s.m.id == m) {
            s.light(motion, (x, y), col, time);
        }
    }
    /// The pill gives way for a moment: there is news.
    fn knock(&self) {
        if self.motion.rich() {
            self.screens.iter().for_each(|s| s.land(Island::Pill, self.motion));
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        self.say_to(title, body, To::Sender)
    }
    /// The same, and a click on it leads somewhere.
    pub fn say_to(&mut self, title: &str, body: &str, to: To) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None, urgent: false };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None, urgent: false });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => self.say(
                        &format!("{name}: {}", tr("limit nearly used up")),
                        &format!("{what}: {}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))),
                    ),
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.after(Tick::News, 2500),
            Some(News::Failed(v)) => self.say_update(&tr("Charmillion {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            // Ahead of what is published, as while it is being made.
            Answer::Newest(r) if r.version < Version::own() => (u.release, u.looked) = (smooth_core::release::Release::here(), Some(util::local_now())),
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            // Nothing has been published yet: what is known is what came with the program.
            Answer::Nothing => (u.release, u.looked) = (smooth_core::release::Release::here(), Some(util::local_now())),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Charmillion {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
            if was.look.camo != now.look.camo {
                self.later(Tick::Camo, 30);
            }
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.model != now.bar.model || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide, c.bar.align)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.desk.folders.iter().map(|f| &f.items).ne(now.desk.folders.iter().map(|f| &f.items)) {
            // What has changed since is not to be lost by going back.
            self.st.unsorted = None;
        }
        if was.desk.folders != now.desk.folders || was.desk.on != now.desk.on || was.desk.tuck != now.desk.tuck {
            if now.desk.tuck && !was.desk.tuck && crate::tuck::sees_hidden() {
                self.say("Eles vão ficar só mais claros", "O Windows está mostrando arquivos ocultos");
            }
            self.tuck();
        }
        if was.drawer != now.drawer || was.general.corners != now.general.corners {
            self.mind_front();
        }
        if was.general.print_key != now.general.print_key {
            self.hotkeys();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if (was.bar.order != now.bar.order || was.bar.disk != now.bar.disk) && now.bar.order.contains(&Island::Disk) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || (was.bar.magnify, was.bar.growth) != (now.bar.magnify, now.bar.growth) || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    /// Out of sight on the desktop is what is in a folder there, except for documents that are open.
    pub fn tuck(&mut self) {
        if self.run.hands_off {
            return;
        }
        let wins = &self.st.wins;
        self.st.using.retain(|(p, since)| since.elapsed() < Duration::from_secs(60) || smooth_core::tuck::is_open(p, wins.iter().map(|w| w.title.as_str())));
        let desk = &self.st.cfg.desk;
        let (mut files, mut apps) = (vec![], vec![]);
        if desk.on && desk.tuck {
            for id in desk.folders.iter().flat_map(|f| &f.items) {
                if !crate::views::folder::is_file(id) {
                    apps.push(self.st.app_name(id));
                } else if !self.st.using.iter().any(|u| u.0 == *id) {
                    files.push(id.clone());
                }
            }
        }
        let tell = self.link.post(Msg::Tucked);
        crate::tuck::start(files, apps, move |n| tell(n));
    }
    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        crate::film::finish();
        self.screen_time();
        self.save();
        if !self.run.hands_off {
            crate::tuck::release();
        }
        audio::stop_listening();
        keys::stop();
        smooth_platform::banners::release();
        tray::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_files(&self) -> impl Fn(Msg) + Send + 'static {
        let link = self.link.clone();
        move |m| link.send(m)
    }
    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Whether Charmillion should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening Charmillion's bar and Start menu underneath it.
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
