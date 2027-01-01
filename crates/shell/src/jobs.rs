//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use smooth_core::agents::Agent;
use smooth_core::color::Color;
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Screens(Vec<os::power::Screen>),
    Schemes((Option<os::power::Mode>, Vec<os::power::Plan>, Option<os::power::Answer>)),
    InUse(os::privacy::InUse),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Files(String, Vec<os::files::Hit>),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    Github(Vec<(Date, u8, u32)>),
    Limits(Vec<Plan>, Found),
    /// The window for signing in to one of them was closed.
    Signed(Maker, Live),
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    FolderFile(usize, String),
    /// What is selected on the desktop or in Explorer is to go into a new folder on this screen; whether that was asked for
    /// with the keyboard.
    Selected(Vec<String>, isize, bool),
    /// What takes up memory, how much is in use and how much there is.
    Memory(Vec<smooth_core::memory::Prog>, (u64, u64)),
    /// A file or folder for a corner of the screen.
    CornerFile(u8, String),
    OwnPhoto(u32, String),
    /// Look into this file, with these to go on to; and what was found.
    Peek(String, Vec<String>),
    Peeked(String, u32, crate::peek::Found),
    Arrive(smooth_platform::arrive::Arrive),
    Words(smooth_platform::ocr::Read),
    Filming,
    /// What the next film hears as well: the computer, the microphone.
    Ears(bool, bool),
    /// The user has chosen a picture for the desktop.
    WallChosen(String),
    WallFailed,
    /// Something is dragged out of Explorer or over the desktop of Windows.
    Near(Option<(i32, i32)>),
    Filmed(crate::film::Filmed),
    /// A tool is done: the new file and what to say, or why not.
    Made(Result<(String, String), String>),
    Quotes(Vec<smooth_core::around::Quote>),
    /// Windows shows a notification.
    Banner(()),
    Moment(Option<String>, smooth_core::moment::Moment),
    Swept(crate::state::Swept, Option<(String, String)>),
    /// The pointer rests in a corner of a screen.
    Corner((u8, isize)),
    /// A window or a tab was closed, and what it looked like.
    Parted(os::parting::Parting),
    Snipped(Pixels, Option<Copied>),
    /// So many things on the desktop could not be hidden.
    Tucked(usize),
    Listed(String, Result<Vec<crate::state::Entry>, String>, Vec<os::stats::Disk>),
Heard(os::voice::Heard, f32),
    /// The menu of Windows was used, and that is where a file gets another name.
    Rename(String),
    /// The next window belongs to another program, and ours would be in front of it.
    Elsewhere,
    /// Packed or unpacked: what to say if it went well.
    Packed(Option<String>),
    /// So many hidden things are in sight again.
    Shown(usize),
    /// How loud it is at the microphone.
    Loud(f32),
    Microphones(Vec<os::audio::Device>, String),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<(String, Option<isize>)>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<(String, Option<isize>)>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok((key, window)) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key, window);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String, window: Option<isize>) {
        let _ = self.0.send((key, window));
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(0, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, &from),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), &from),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, from: &str) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            match png {
                Some(b) => smooth_core::store::write_atomic(&path, b).ok()?,
                None => os::image::save_png(&path, p).ok()?,
            }
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

#[derive(Clone, Copy)]
pub struct StatsAsk {
    pub disks: bool,
    pub disk_activity: bool,
    pub top: Option<bool>,
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
pub fn stats(link: &Link) -> Sender<StatsAsk> {
    let (tx, rx) = channel::<StatsAsk>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut ask) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                ask = next;
            }
            let now = s.sample(ask.disks, ask.disk_activity);
            let list = match ask.top {
                Some(m) => Some(s.top(6, m)),
                None => {
                    s.clear_top();
                    None
                }
            };
            link.send(Msg::Stats(now, list));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Keep the Start shortcut and let the manifest supply the game folder.
            if let Some(a) = v.iter_mut().find(|a| smooth_core::tasks::same_steam_game(&a.id, &a.name, &g.id, &g.name)) {
                if a.id == g.id && a.place.is_empty() {
                    a.place = g.place;
                }
            } else {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if current() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        let new = |hits: &[os::files::Hit], h: &os::files::Hit| !hits.iter().any(|x| x.path.eq_ignore_ascii_case(&h.path));
        if hits.len() < MAX && current() {
            let more: Vec<_> = crate::files::walk(MAX * 2, |n| smooth_core::files::fits(n, &query)).into_iter().filter(|h| new(&hits, h)).take(MAX - hits.len()).collect();
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query.clone(), hits.clone()));
            }
        }
        if hits.len() < MAX && current() {
            let more = os::files::elsewhere(&query, MAX - hits.len()).into_iter().filter(|h| new(&hits, h)).collect::<Vec<_>>();
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(&url).ok().and_then(|j| feeds::weather(&j)))));
}
pub fn quotes(link: &Link, codes: &[&str]) {
    let (url, link) = (smooth_core::around::quotes_url(codes), link.clone());
    thread("quotes", move || link.send(Msg::Quotes(os::web::get(&url).map(|j| smooth_core::around::quotes(&j)).unwrap_or_default())));
}
pub fn towns(link: &Link, name: &str) {
    // It knows `zh`, but not `zh-tw`.
    let lang = smooth_core::i18n::language_code().split('-').next().unwrap_or("en");
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::get(u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                    t
                }
                _ => std::fs::read_to_string(&copy).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// A change to local sign-in state can mean a different account.
    pub codex_since: Option<i64>,
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// What came of asking each of them.
    pub live: [Live; 4],
    /// The Claude app writes its limits down here.
    pub claude: bool,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| smooth_core::agents::agents(&r))));
    });
}
/// How it stands with asking Claude Code for the limits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Live {
    #[default]
    Unasked,
    /// It is not on this PC.
    Missing,
    /// From before it could answer.
    Old,
    SignedOut,
    /// It did not say this time.
    Silent,
    Good,
}
impl Live {
    /// The user has to do something first.
    pub fn waits(self) -> bool {
        matches!(self, Live::Missing | Live::Old | Live::SignedOut)
    }
}
/// Whose limits can be asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Maker {
    Claude,
    Codex,
    Gemini,
    Grok,
}
impl Maker {
    pub const ALL: [Maker; 4] = [Maker::Claude, Maker::Codex, Maker::Gemini, Maker::Grok];
    pub fn name(self) -> &'static str {
        ["Claude", "ChatGPT (Codex)", "Gemini (Antigravity)", "Grok"][self as usize]
    }
    pub fn on(self, c: &smooth_core::config::Ai) -> bool {
        [c.claude, c.codex, c.gemini, c.grok][self as usize]
    }
    fn file(self) -> &'static str {
        ["claude", "codex", "gemini", "grok"][self as usize]
    }
}
/// How each stands, with the moment they were last asked.
static LIVE: Mutex<([Live; 4], Option<Instant>)> = Mutex::new(([Live::Unasked; 4], None));
fn live_file(m: Maker) -> PathBuf {
    data_dir().join(format!("{}-ao-vivo.json", m.file()))
}
/// Where the window for connecting found the tool.
fn told_file(m: Maker) -> PathBuf {
    data_dir().join(format!("{}-onde.txt", m.file()))
}
/// Every copy of the tool there may be on this PC.
fn tools(m: Maker) -> Vec<PathBuf> {
    if m == Maker::Claude {
        return claude_tools();
    }
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from).unwrap_or_default();
    let local = dir("LOCALAPPDATA");
    let told = std::fs::read_to_string(told_file(m)).unwrap_or_default();
    let mut v = vec![PathBuf::from(told.trim().trim_start_matches('\u{feff}'))];
    let path: Vec<PathBuf> = std::env::split_paths(&dir("PATH")).filter(|d| d.is_absolute()).collect();
    if m == Maker::Codex {
        v.extend([local.join("Programs\\OpenAI\\Codex\\bin\\codex.exe"), local.join("OpenAI\\Codex\\bin\\codex.exe")]);
        v.extend(path.iter().map(|d| d.join("codex.exe")));
        v.push(dir("APPDATA").join("npm\\codex.cmd"));
    } else if m == Maker::Grok {
        v.push(dir("USERPROFILE").join(".grok\\bin\\grok.exe"));
        v.extend(path.iter().map(|d| d.join("grok.exe")));
        v.push(dir("APPDATA").join("npm\\grok.cmd"));
    } else {
        v.push(local.join("agy\\bin\\agy.exe"));
        v.extend(path.iter().map(|d| d.join("agy.exe")));
    }
    v.retain(|p| p.is_absolute() && p.is_file());
    v
}
/// Every copy of Claude Code there may be, the user's own first; then the one the Claude app brings along.
fn claude_tools() -> Vec<PathBuf> {
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from).unwrap_or_default();
    let mut v = vec![dir("USERPROFILE").join(".local\\bin\\claude.exe"), dir("APPDATA").join("npm\\node_modules\\@anthropic-ai\\claude-code\\bin\\claude.exe"), dir("APPDATA").join("npm\\claude.cmd")];
    v.extend(std::env::split_paths(&dir("PATH")).filter(|d| d.is_absolute()).map(|d| d.join("claude.exe")));
    for d in claude_dirs().unwrap_or_default() {
        let mut own: Vec<PathBuf> = std::fs::read_dir(d.join("claude-code")).into_iter().flatten().flatten().map(|e| e.path().join("claude.exe")).collect();
        own.sort_by_key(|p| std::cmp::Reverse(age(p)));
        v.extend(own);
    }
    v.retain(|p| p.is_file());
    let mut seen = vec![];
    v.retain(|p| !seen.contains(p) && { seen.push(p.clone()); true });
    v
}
/// One of these tools, to be run out of sight in an empty folder, so nothing of a project is looked at.
fn quietly(tool: &std::path::Path, args: &[&str]) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    let at = data_dir().join("vazia");
    let _ = std::fs::create_dir_all(&at);
    let mut c = std::process::Command::new(tool);
    c.args(args).current_dir(at).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000);
    // Asking is no reason to download anything.
    c.env("AGY_CLI_DISABLE_AUTO_UPDATE", "true");
    for (k, _) in std::env::vars_os() {
        let n = k.to_string_lossy().to_uppercase();
        // The plan is asked about, not a key some program has set.
        if (n.starts_with("CLAUDE") && n != "CLAUDE_CONFIG_DIR" && n != "CLAUDE_CODE_GIT_BASH_PATH") || n.starts_with("ANTHROPIC") {
            c.env_remove(&k);
        }
    }
    c
}
/// What it says and how it ends; not for longer than `most` seconds.
fn tool_says(tool: &std::path::Path, args: &[&str], most: u64) -> Option<(String, i32)> {
    use std::io::Read;
    let mut p = quietly(tool, args).spawn().ok()?;
    let mut out = p.stdout.take()?;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut b = vec![];
        let _ = out.read_to_end(&mut b);
        let _ = tx.send(String::from_utf8_lossy(&b).into_owned());
    });
    let said = rx.recv_timeout(Duration::from_secs(most)).ok();
    if said.is_none() {
        let _ = p.kill();
    }
    let code = p.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
    said.map(|s| (s, code))
}
fn claude_says(tool: &std::path::Path, args: &[&str], most: u64) -> Option<String> {
    tool_says(tool, args, most).map(|s| s.0)
}
fn keep(m: Maker, rows: String) -> Live {
    let _ = std::fs::write(live_file(m), rows);
    Live::Good
}
fn signed_out(m: Maker) -> Live {
    // Whoever signed out may come back as someone else.
    let _ = std::fs::remove_file(live_file(m));
    Live::SignedOut
}
fn ask(m: Maker) -> Live {
    match m {
        Maker::Claude => ask_claude(),
        Maker::Codex => ask_codex(),
        Maker::Gemini => ask_gemini(),
        Maker::Grok => ask_grok(),
    }
}
/// Talk to a tool that answers questions line by line: say `hello` (question 1), then `then` (its last question is 2), and hear
/// the answer to that.
fn tool_answers(tool: &std::path::Path, args: &[&str], hello: &str, then: &str) -> Option<String> {
    use std::io::{BufRead, Write};
    let mut p = quietly(tool, args).stdin(std::process::Stdio::piped()).spawn().ok()?;
    let (mut to, from) = (p.stdin.take()?, p.stdout.take()?);
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for l in std::io::BufReader::new(from).lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    let _ = to.write_all(hello.as_bytes());
    let end = Instant::now() + Duration::from_secs(30);
    let mut said = None;
    while let Ok(l) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
        let v: serde_json::Value = serde_json::from_str(&l).unwrap_or_default();
        if v["id"] == 1 {
            let _ = to.write_all(then.as_bytes());
        } else if v["id"] == 2 {
            said = Some(l);
            break;
        }
    }
    // It goes by itself once nobody talks to it.
    drop(to);
    for _ in 0..40 {
        if !matches!(p.try_wait(), Ok(None)) {
            return said;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = p.kill();
    let _ = p.wait();
    said
}
fn trouble(answer: &str) -> (i64, String) {
    let v: serde_json::Value = serde_json::from_str(answer).unwrap_or_default();
    (v["error"]["code"].as_i64().unwrap_or(0), v["error"]["message"].as_str().unwrap_or_default().to_lowercase())
}
/// The app server of Codex is made for other programs to ask such things. It holds the sign-in; we never see it.
fn ask_codex() -> Live {
    let Some(tool) = tools(Maker::Codex).into_iter().next() else { return Live::Missing };
    let hello = concat!(r#"{"id":1,"method":"initialize","params":{"clientInfo":{"name":"charmillion","title":"Charmillion","version":"1"}}}"#, "\n");
    let then = concat!(r#"{"method":"initialized"}"#, "\n", r#"{"id":2,"method":"account/rateLimits/read"}"#, "\n");
    let Some(l) = tool_answers(&tool, &["app-server"], hello, then) else { return Live::Silent };
    match (usage::codex_rows(&l), trouble(&l)) {
        (Some(rows), _) => keep(Maker::Codex, rows),
        (None, (_, t)) if t.contains("authentication") => signed_out(Maker::Codex),
        (None, (n, t)) if n == -32601 || t.contains("unknown") => Live::Old,
        _ => Live::Silent,
    }
}
/// `grok usage --json`; versions where that does not work yet answer through their agent.
fn ask_grok() -> Live {
    let Some(tool) = tools(Maker::Grok).into_iter().next() else { return Live::Missing };
    if let Some(rows) = tool_says(&tool, &["usage", "--json"], 30).and_then(|(s, _)| usage::grok_rows(&s)) {
        return keep(Maker::Grok, rows);
    }
    let hello = concat!(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}"#, "\n");
    let then = concat!(r#"{"jsonrpc":"2.0","id":2,"method":"_x.ai/billing","params":{}}"#, "\n");
    let l = tool_answers(&tool, &["agent", "--no-leader", "stdio"], hello, then).unwrap_or_default();
    match usage::grok_rows(&l) {
        Some(rows) => keep(Maker::Grok, rows),
        None if trouble(&l).1.contains("authentication") => signed_out(Maker::Grok),
        // It does not say why. If it never worked, signing in is the likeliest thing missing.
        None if !live_file(Maker::Grok).exists() => Live::SignedOut,
        None => Live::Silent,
    }
}
fn ask_gemini() -> Live {
    let Some(tool) = tools(Maker::Gemini).into_iter().next() else { return Live::Missing };
    // First whether anyone is signed in: without that it might want to ask.
    match tool_says(&tool, &["login", "--status"], 20) {
        Some((_, 1)) => return signed_out(Maker::Gemini),
        Some((_, 0)) => {}
        Some(_) => return Live::Old,
        None => return Live::Silent,
    }
    match tool_says(&tool, &["usage", "--json"], 30) {
        Some((s, _)) if usage::gemini_rows(&s).is_some() => keep(Maker::Gemini, usage::gemini_rows(&s).unwrap_or_default()),
        Some((_, 2)) => Live::Old,
        _ => Live::Silent,
    }
}
/// Its own `/usage`, off the sign-in it holds itself: no question to the model, nothing used up, and we never see the sign-in.
fn ask_claude() -> Live {
    let tools = claude_tools();
    if tools.is_empty() {
        return Live::Missing;
    }
    let Some(tool) = tools.into_iter().find(|t| claude_says(t, &["--version"], 20).is_some_and(|v| usage::claude_answers(&v))) else { return Live::Old };
    let usage = ["-p", "/usage", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--strict-mcp-config", "--setting-sources", "", "--tools", "", "--no-chrome", "--max-turns", "1"];
    if let Some(rows) = claude_says(&tool, &usage, 45).as_deref().and_then(usage::claude_rows) {
        return keep(Maker::Claude, rows);
    }
    let status = claude_says(&tool, &["auth", "status"], 20).unwrap_or_default();
    if serde_json::from_str::<serde_json::Value>(&status).is_ok_and(|v| v["loggedIn"] == false) {
        return signed_out(Maker::Claude);
    }
    Live::Silent
}
/// Ask again if it has been a while, or at once.
pub fn live_limits(link: &Link, cfg: &smooth_core::config::Ai, at_once: bool) {
    if !Maker::ALL.iter().any(|m| m.on(cfg)) {
        return;
    }
    {
        let mut l = LIVE.lock().unwrap();
        if l.1.is_some_and(|t| t.elapsed().as_secs() < if at_once { 20 } else { 290 }) {
            return;
        }
        l.1 = Some(Instant::now());
    }
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("live limits", move || {
        for m in Maker::ALL.into_iter().filter(|m| m.on(&cfg)) {
            let now = ask(m);
            LIVE.lock().unwrap().0[m as usize] = now;
            // Each as soon as it is there; there is nothing to show from one that is not on this PC.
            if now != Live::Missing || m == Maker::Claude {
                limits(&link, &cfg);
            }
        }
        explain_limits();
    });
}
/// Whatever is still missing, in a window of its own where the user sees what happens: getting the tool of its maker, a newer one,
/// signing in.
pub fn connect(link: &Link, m: Maker) {
    static OPEN: AtomicBool = AtomicBool::new(false);
    if OPEN.swap(true, SeqCst) {
        return;
    }
    let link = link.clone();
    thread("connect", move || {
        use std::os::windows::process::CommandExt;
        let mut now = ask(m);
        if now.waits() {
            let quoted = |p: &std::path::Path| p.display().to_string().replace('\'', "''");
            let (what, page, own, login) = match m {
                Maker::Claude => ("o Claude Code", "https://claude.ai/install.ps1", "$env:USERPROFILE\\.local\\bin\\claude.exe", "auth login"),
                Maker::Codex => ("o Codex, da OpenAI,", "https://chatgpt.com/codex/install.ps1", "$env:LOCALAPPDATA\\Programs\\OpenAI\\Codex\\bin\\codex.exe", "login"),
                Maker::Gemini => ("o Antigravity, do Google,", "https://antigravity.google/cli/install.ps1", "$env:LOCALAPPDATA\\agy\\bin\\agy.exe", "login"),
                Maker::Grok => ("o Grok", "https://x.ai/cli/install.ps1", "$env:USERPROFILE\\.grok\\bin\\grok.exe", "login"),
            };
            let name = ["claude", "codex", "agy", "grok"][m as usize];
            // A process of its own: an installer may end the one it runs in.
            let get = format!("powershell.exe -NoProfile -ExecutionPolicy Bypass -Command 'irm {page} | iex'; ");
            // The installer may have put it on a path this window does not know yet.
            let find = format!(
                "$env:Path = [Environment]::GetEnvironmentVariable('Path','User') + ';' + $env:Path; $c = \"{own}\"; if (!(Test-Path $c)) {{ $c = (Get-Command {name} -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1).Source }}; if ($c) {{ Set-Content -Encoding UTF8 -LiteralPath '{}' $c }}; ",
                quoted(&told_file(m))
            );
            let sign = format!("if ($c) {{ Write-Host ''; Write-Host 'O navegador vai abrir. Entre na sua conta e volte aqui.'; & $c {login} }} else {{ Write-Host 'Nao deu certo baixar. Tente de novo mais tarde.' }}; ");
            let first = tools(m).first().map(|t| format!("$c = '{}'; ", quoted(t)));
            let script = match (first, now) {
                (None, _) => format!("Write-Host 'Baixando {what} do site oficial...'; {get}{find}{sign}"),
                (Some(t), Live::Old) if m != Maker::Codex => format!("{t}Write-Host 'Atualizando {what}...'; & $c update; "),
                (Some(_), Live::Old) => format!("Write-Host 'Atualizando {what}...'; {get}{find}"),
                (Some(t), _) => format!("{t}{sign}"),
            } + "Write-Host ''; Read-Host 'Aperte Enter para fechar'";
            // CREATE_NEW_CONSOLE
            if let Ok(mut p) = std::process::Command::new("powershell.exe").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script]).creation_flags(0x10).spawn() {
                let _ = p.wait();
            }
            now = ask(m);
        }
        LIVE.lock().unwrap().0[m as usize] = now;
        OPEN.store(false, SeqCst);
        explain_limits();
        link.send(Msg::Signed(m, now));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
pub fn limits(link: &Link, cfg: &smooth_core::config::Ai) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let f = claude_file();
        let app = claude_app_file();
        let claude = app.is_some();
        let mut all = vec![];
        if cfg.claude {
            all.extend(std::fs::read_to_string(&f).ok().and_then(|t| usage::claude(&t, age(&f)?)));
            all.extend(app.and_then(claude_app));
        }
        let live = |m: Maker, read: fn(&str, i64) -> Option<Plan>| {
            let f = live_file(m);
            std::fs::read_to_string(&f).ok().and_then(|t| read(&t, age(&f)?))
        };
        if cfg.claude {
            all.extend(live(Maker::Claude, usage::claude_live));
        }
        if cfg.gemini {
            all.extend(live(Maker::Gemini, usage::gemini_live));
        }
        if cfg.grok {
            all.extend(live(Maker::Grok, usage::grok_live));
        }
        let home = cfg.codex.then(codex_home).flatten();
        let codex_since = home.as_ref().and_then(|p| age(&p.join("auth.json")));
        if let Some(home) = &home {
            all.extend(codex(home.join("sessions"), codex_since));
            // Not from before another account signed in.
            all.extend(live(Maker::Codex, usage::codex_live).filter(|p| codex_since.is_some_and(|t| p.seen >= t)));
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&std::fs::read_to_string(f).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let mut found = Found { live: LIVE.lock().unwrap().0, codex_since, t3: files.map(|_| t3.len()), claude, own: vec![] };
        if cfg.t3 {
            all.extend(t3);
        }
        for s in &cfg.sources {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => std::fs::read_to_string(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            "gemini" => 2,
            "grok" => 3,
            _ => 4 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        // A slow custom source may have kept this worker alive across an account switch.
        if home.as_ref().and_then(|p| age(&p.join("auth.json"))) == codex_since {
            link.send(Msg::Limits(all, found));
        }
    });
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
type Dated = (std::time::SystemTime, PathBuf);
/// In the folder of the Claude app: there is one for each edition of it.
fn claude_app_file() -> Option<Dated> {
    claude_dirs()?.into_iter().map(|d| d.join(USAGE)).filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).max_by_key(|f| f.0)
}
const USAGE: &str = "plan-usage-history.json";
/// Which of these files there are, how old they are and what they say last. Written down for whoever wonders why
/// the numbers stand still; only names and percentages.
pub fn explain_limits() {
    thread("explain limits", || {
        let mut out = format!("{}\n", date::stamp(os::util::local_now()));
        let old = |p: &std::path::Path| age(p).map_or("?".into(), |a| format!("{} min", (os::util::now() - a) / 60));
        let stand = LIVE.lock().unwrap().0;
        for m in Maker::ALL {
            let f = live_file(m);
            out += &format!("{} ao vivo: {:?}, {}\n", m.name(), stand[m as usize], if f.exists() { old(&f) } else { "sem leitura".into() });
            for t in tools(m) {
                out += &format!("  {}\n", t.display());
            }
        }
        out += &format!("Claude Code: {}\n", if claude_file().exists() { old(&claude_file()) } else { "nada recebido".into() });
        for d in claude_dirs().unwrap_or_default() {
            if !d.is_dir() {
                continue;
            }
            out += &format!("{}\n", d.display());
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.contains("usage") || name.contains("limit") {
                    out += &format!("  {name}: {}\n", old(&e.path()));
                }
            }
            if let Some(p) = std::fs::read_to_string(d.join(USAGE)).ok().and_then(|t| usage::claude_app(&t, 0)) {
                out += &format!("  leitura de {} min: {:?}\n", (os::util::now() - p.seen) / 60, p.windows.iter().map(|w| w.used).collect::<Vec<_>>());
            }
        }
        let _ = std::fs::write(data_dir().join("limites.txt"), out);
    });
}
/// Everywhere the Claude app may keep its files.
fn claude_dirs() -> Option<Vec<PathBuf>> {
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let editions = std::fs::read_dir(dir("LOCALAPPDATA")?.join("Claude-Data")).into_iter().flatten().flatten().map(|e| e.path());
    // The one from the Store keeps its files in a place of its own.
    let store = std::fs::read_dir(dir("LOCALAPPDATA")?.join("Packages")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("Claude_"));
    let store = store.map(|e| e.path().join("LocalCache")).flat_map(|d| [d.join("Roaming\\Claude"), d.join("Local\\Claude")]);
    let own = ["Claude", "Claude-3p"].map(|n| dir("LOCALAPPDATA").map(|d| d.join(n)));
    Some(editions.chain(store).chain(own.into_iter().flatten()).chain(dir("APPDATA").map(|d| d.join("Claude"))).collect())
}
fn claude_app(f: Dated) -> Option<Plan> {
    // It is written a few times an hour and looked at more often.
    static KEPT: Mutex<Option<(Dated, String)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if kept.as_ref().is_none_or(|k| k.0 != f) {
        let text = std::fs::read_to_string(&f.1).ok()?;
        *kept = Some((f, text));
    }
    usage::claude_app(&kept.as_ref()?.1, os::util::now())
}
fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex")))
}
fn codex(root: PathBuf, since: Option<i64>) -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(5);
    usage::newest_codex(&files, since, |f| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.read_to_end(&mut b).ok()?;
        Some(b)
    })
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>) {
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = smooth_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let mut p = os::wallpaper::pixels(&os::wallpaper::current(x + w / 2, y + h / 2), (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Tell how loud it is at the microphone until what is returned is called, or for that long. That tells the loudest it was.
fn ears(link: &Link, most: Option<Duration>) -> impl FnOnce() -> f32 {
    let (on, top) = (Arc::new(AtomicBool::new(true)), Arc::new(Mutex::new(0f32)));
    let (go, loudest, link) = (on.clone(), top.clone(), link.clone());
    thread("ears", move || {
        let since = Instant::now();
        let mut soft = 0f32;
        let done = os::audio::loudness(|v| {
            let mut t = loudest.lock().unwrap();
            *t = t.max(v);
            // Up at once, down slowly, and what is quiet still shows.
            soft = v.sqrt().max(soft * 0.72);
            link.send(Msg::Loud(soft));
            go.load(SeqCst) && most.is_none_or(|m| since.elapsed() < m)
        });
        if done.is_err() {
            // Nobody knows, which is not the same as silence.
            *loudest.lock().unwrap() = -1.0;
        }
        link.send(Msg::Loud(0.0));
    });
    move || {
        on.store(false, SeqCst);
        *top.lock().unwrap()
    }
}
/// Only show how loud it is, for trying a microphone.
pub fn try_microphone(link: &Link) {
    drop(ears(link, Some(Duration::from_secs(12))));
}
/// Use this microphone from now on, if any is given, and tell which there are.
pub fn microphones(link: &Link, id: Option<String>) {
    let link = link.clone();
    thread("microphones", move || {
        if let Some(id) = id {
            os::audio::use_microphone(&id);
        }
        let (v, now) = os::audio::microphones();
        link.send(Msg::Microphones(v, now));
    });
}
/// Listen for one sentence.
pub fn listen(link: &Link, way: u8, words: Vec<String>) {
    let link = link.clone();
    thread("voice", move || {
        let mut words = words;
        if way == 1 {
            words.extend(NAMES.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned());
        }
        let ears = ears(&link, None);
        let h = smooth_platform::voice::listen(way, &words);
        let loud = ears();
        // Something to look at when it does not work on some computer.
        let line = format!("{} caminho {way}, volume {:.3}: {}\n", date::stamp(os::util::local_now()), loud, if let os::voice::Heard::Text(_) = h { "ok".into() } else { format!("{h:?}") });
        let _ = std::fs::write(data_dir().join("voz.txt"), std::fs::read_to_string(data_dir().join("voz.txt")).unwrap_or_default().lines().rev().take(30).collect::<Vec<_>>().into_iter().rev().map(|l| format!("{l}\n")).collect::<String>() + &line);
        link.send(Msg::Heard(h, loud));
        if way == 1 {
            learn();
        }
    });
}
/// What to say to find the files that are here. Looked up beforehand: nobody should have to wait to be heard.
static NAMES: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn learn_files() {
    thread("learn files", learn);
}
fn learn() {
    let names: Vec<String> = crate::files::walk(1500, |_| true).into_iter().map(|h| h.name).collect();
    let mut v: Vec<String> = smooth_core::files::words(names.iter().map(|n| n.as_str()), 500).into_iter().map(|w| format!("procurar {w}")).collect();
    for n in names.iter().take(250) {
        let stem = n.rsplit_once('.').map_or(n.as_str(), |x| x.0).replace(['_', '-', '(', ')'], " ");
        v.push(format!("procurar {}", stem.split_whitespace().collect::<Vec<_>>().join(" ")));
    }
    *NAMES.lock().unwrap_or_else(|e| e.into_inner()) = v;
}
pub fn choose_file(link: &Link, folder: usize) {
    let link = link.clone();
    thread("folder file", move || {
        if let Some(p) = crate::pick::file(false) {
            link.send(Msg::FolderFile(folder, p));
        }
    });
}
pub fn programs(link: &Link) {
    let link = link.clone();
    thread("programs", move || {
        let v = os::stats::programs();
        link.send(Msg::Memory(v, os::stats::memory()));
    });
}
pub fn choose_corner(link: &Link, n: u8, folder: bool) {
    let link = link.clone();
    thread("corner file", move || {
        if let Some(p) = if folder { crate::pick::folder() } else { crate::pick::file(false) } {
            link.send(Msg::CornerFile(n, p));
        }
    });
}
pub fn choose_photo(link: &Link, id: u32) {
    let link = link.clone();
    thread("photo", move || {
        if let Some(p) = crate::pick::file(true) {
            link.send(Msg::OwnPhoto(id, p));
        }
    });
}
pub fn choose_wall(link: &Link) {
    let link = link.clone();
    thread("wall", move || {
        if let Some(p) = crate::pick::file(true) {
            link.send(Msg::WallChosen(p));
        }
    });
}
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file(true) {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}
