//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{DeskItem, Agents, AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    /// Every subject with its windows.
    Map,
    /// What is in a file.
    Peek,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// A widget on the desktop, and a folder there.
    Desk(DeskItem),
    /// A widget of the user's own.
    Own(u32, smooth_core::own::Kind),
    Tile(usize),
    /// A folder that was opened.
    Folder(usize),
    /// The file manager.
    Files,
    /// The apps at the side of the screen.
    Drawer,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    /// A folder on the desktop, and one of the things in it.
    Folder(usize),
    InFolder(usize, usize),
    /// Something in the drawer at the side.
    Drawer(String),
    /// A notification.
    Note(u32),
    /// Something in the file manager: where it is, and whether it is a folder.
    Entry(String, bool),
    /// The folder on show in the file manager.
    Here,
    /// A subject of the map, and a window in it.
    Subject(usize),
    Thumb(isize),
    Own(u32),
    Widget(smooth_core::config::DeskItem),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Models,
    Signs,
    Rest,
}
/// An effect, and what it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fx {
    Open(smooth_core::config::Effect),
    Away(smooth_core::config::Effect),
    Close(smooth_core::config::Effect),
    Catch(smooth_core::config::Catch),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Themes,
    Camo,
    Effects,
    Desk,
    Library,
    Moments,
    Sweep,
    Memory,
    Texts,
    Look,
    Bar,
    Drawer,
    Corners,
    Control,
    Home,
    Search,
    Alerts,
    Keys,
    Voice,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 24] = [Page::General, Page::Themes, Page::Camo, Page::Library, Page::Desk, Page::Moments, Page::Sweep, Page::Memory, Page::Texts, Page::Look, Page::Effects, Page::Bar, Page::Drawer, Page::Corners, Page::Control, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Voice, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    /// The address a corner of the screen opens.
    Site,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The name of the folder that is open.
    Folder,
    /// The new name of a file.
    File,
    /// The search in a folder or among files.
    Find,
    /// What a look of the bar is to be called.
    Layout,
    /// The name of a subject of the map.
    Subject,
    /// What a widget of the user's own says.
    OwnName,
    OwnText,
    OwnDate,
    OwnGoal,
    /// A short name, and the text it stands for.
    ShortName,
    ShortText,
}

/// What a combination of keys of the user's own does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Snip,
    Speak,
    Map,
    Words,
    Film,
    Folder,
    /// What the corner that is being changed presses.
    Corner,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Videos,
    Music,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub size: u64,
    /// Last changed, local seconds.
    pub time: i64,
}
/// The file manager: where it is and what is there.
#[derive(Default)]
pub struct Files {
    pub dir: String,
    pub list: Vec<Entry>,
    pub back: Vec<String>,
    pub places: Vec<(Place, String)>,
    pub disks: Vec<os::stats::Disk>,
    pub loading: bool,
    pub error: Option<String>,
    /// This one is getting another name.
    pub renaming: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    /// How clear the drawer at the side is.
    Clear,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

#[derive(Default)]
pub struct Memory {
    pub list: Vec<smooth_core::memory::Prog>,
    pub used: u64,
    pub total: u64,
    pub busy: bool,
    /// What the next click on the same button will do for good.
    pub sure: String,
    /// Asked to close: file, name and size of each, and how often that was looked for.
    pub going: Vec<(String, String, u64)>,
    pub looks: u8,
}

/// What of Windows a corner of the screen can lead to: what it is kept as, its name, its symbol, and what it opens. Those
/// that open nothing are ours.
pub const WINDOWS: [(&str, &str, char, &str); 20] = [
    ("wifi", "Redes", crate::ui::g::WIFI[4], ""),
    ("bluetooth", "Bluetooth", crate::ui::g::BLUETOOTH, ""),
    ("central", "Central de controle", crate::ui::g::SPEED, ""),
    ("night", "Luz noturna", crate::ui::g::NIGHT, ""),
    ("network", "Configurar a rede", crate::ui::g::NETWORK, "ms-settings:network"),
    ("sound", "Som", crate::ui::g::SPEAKER, "ms-settings:sound"),
    ("display", "Tela", crate::ui::g::SCREEN, "ms-settings:display"),
    ("power", "Energia", crate::ui::g::BOLT, "ms-settings:powersleep"),
    ("printers", "Impressoras", '\u{E749}', "ms-settings:printers"),
    ("mouse", "Mouse", '\u{E962}', "ms-settings:mousetouchpad"),
    ("storage", "Armazenamento", crate::ui::g::DISK, "ms-settings:storagesense"),
    ("apps", "Apps instalados", crate::ui::g::APPS, "ms-settings:appsfeatures"),
    ("update", "Windows Update", crate::ui::g::REFRESH, "ms-settings:windowsupdate"),
    ("settings", "Configurações", crate::ui::g::SETTINGS, "ms-settings:"),
    ("control", "Painel de Controle", crate::ui::g::ACCESS, "control.exe"),
    ("taskmgr", "Gerenciador", crate::ui::g::CPU, "taskmgr.exe"),
    ("explorer", "Explorador", crate::ui::g::FOLDER, "explorer.exe"),
    ("bin", "Lixeira", crate::ui::g::DELETE, "shell:RecycleBinFolder"),
    ("project", "Projetar a tela", crate::ui::g::CAST, "DisplaySwitch.exe"),
    ("calc", "Calculadora", crate::ui::g::CALC, "calc.exe"),
];

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    /// Everything from one program.
    NotesFrom(String),
    /// A new folder on the desktop, perhaps with something in it.
    NewFolder(Option<String>),
    /// Fill a new folder with the apps of this kind.
    FolderFill(usize, String),
    /// Choose a file for a folder.
    FolderFile(usize),
    /// Choose which apps are in the open folder, or stop doing so.
    FolderEdit,
    /// Take a folder off the desktop; what it points at stays.
    FolderUndo(usize),
    /// Keep the bar as it looks now, under the name that was typed.
    SaveBar,
    /// Listen with this microphone from now on, or just show how loud it is.
    Mic(String),
    MicTry,
    /// Nothing on the desktop stays hidden.
    ShowAll,
    /// The recycle bin is on the desktop or not.
    HideBin(bool),
    /// Widgets of the user's own: a new one, its settings, away with it, one more or less.
    OwnAdd(smooth_core::own::Kind),
    OwnEdit(u32),
    OwnLibrary,
    OwnDrop(u32),
    OwnCopy(u32),
    OwnBump(u32, i64),
    OwnPhoto(u32),
    OwnFocus(i64),
    /// Today's square of a habit.
    OwnMark(u32),
    /// The night light, all radios at once, and the battery saver.
    Night,
    Airplane(bool),
    Saver(bool),
    /// The volume by so many hundredths.
    Louder(i32),
    /// Copy the words in a part of the screen; film one, or stop filming.
    Words,
    Film,
    Tool(crate::tools::Tool, String),
    /// The texts with short names: keep what is written, change one, forget one, take what was copied.
    ShortSave,
    ShortEdit(usize),
    ShortDrop(usize),
    ShortPaste,
    /// Look into a file, at another page or sheet of it, at the next file.
    Peek(String),
    PeekPage(u32),
    PeekNext(isize),
    /// Keep what is open; open again what was, before Windows was started (`None`) or what was kept; forget that.
    MomentKeep,
    MomentOpen(Option<usize>),
    MomentDrop(usize),
    /// What takes up memory: look, close or end one by its file, close all that are not used.
    MemoryLook,
    MemoryClose(String),
    MemoryEnd(String),
    MemoryIdle,
    /// The downloads: look, sort, put back, copies away.
    SweepLook,
    SweepSort,
    SweepUndo,
    SweepTwins,
    /// Put our own window away, or make it larger and small again.
    Park(What),
    Wide,
    /// The same for those of programs.
    MinWindow(isize),
    WideWindow(isize),
    MinApp(String),
    WideApp(String),
    Top(isize),
    /// Work on this subject: its windows come, those of the others go.
    Subject(usize),
    /// All windows again.
    SubjectAll,
    /// The drawer goes on, down or up.
    Drift(bool),
    SubjectWindow(isize),
    /// A new one with this window, or with all that are open and have none.
    SubjectNew(Option<isize>),
    SubjectMove(isize, Option<usize>),
    SubjectName(usize),
    SubjectEnd(usize),
    /// In place of the taskbar of Windows, or beside it.
    Full(bool),
    /// Show how the open folder could be split up; leave a kind out of that; do it; take it back.
    Split,
    SplitOpen(usize),
    SortKeep(&'static str),
    SortNow(usize),
    SortUndo,
    /// Wait for the keys that are to do this from now on.
    Record(Shortcut),
    /// Have one of the makers tell the limits: sign in first if need be. Or ask all again.
    AiConnect(crate::jobs::Maker),
    AiAsk,
    /// Take a picture of the screen.
    Snip,
    /// Show this folder in the file manager; empty: where it was last.
    Files(String),
    FilesBack,
    FilesUp,
    FilesNew,
    FilesPaste,
    /// One of the things Windows can do with a file, or its whole menu.
    Shell(&'static str, String),
    Rename(String),
    /// Take the name that was typed, or leave it.
    RenameDone(bool),
    Pack(String),
    Unpack(String),
    Terminal(String),
    FilesWindows,
    Recycle(String),
    CopyFile(String),
    /// Listen to one sentence and do what it says.
    Voice,
    /// Everything loose on the desktop goes into folders by its kind.
    ReadyFiles,
    /// Folders made from the apps on this computer.
    ReadyFolders,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    /// One of the gallery; `None` goes back to how it was before.
    Theme(Option<usize>),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    /// A part of the page about the bar.
    Shelf(Shelf),
    /// Change this corner of the screen; a file or a folder for it.
    Corner(u8),
    CornerFile(u8, bool),
    /// Choose an effect and see it.
    Fx(Fx),
    /// A picture of the user's own for the desktop: look for one, or take this one.
    WallFind,
    WallTake(String),
    WallFit(smooth_core::config::Fit),
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

/// What is to be seen of a file.
pub enum Look {
    Wait,
    Picture(Rc<Bitmap>),
    Text(String),
    Sheet(smooth_core::office::Table),
    /// What is in a folder or an archive.
    List(Vec<String>),
    Nothing(String),
}
pub struct Peek {
    pub path: String,
    pub name: String,
    pub folder: bool,
    pub size: u64,
    /// Last changed, local seconds.
    pub time: i64,
    pub page: u32,
    pub pages: u32,
    pub look: Look,
    /// Our window it was found in, which comes back afterwards.
    pub from: Option<What>,
    /// The files to go through.
    pub all: Vec<String>,
}
/// What there is to be done about the downloads.
#[derive(Clone, Debug, Default)]
pub struct Swept {
    pub looked: bool,
    pub busy: bool,
    /// Kind, how many, how large.
    pub kinds: Vec<(&'static str, usize, u64)>,
    pub twins: Vec<Vec<smooth_core::tidy::Item>>,
    pub log: smooth_core::tidy::Log,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Where this file is.
    Show(String),
    /// Start this file.
    Play(String),
    /// Go on where one was.
    Moment,
    /// The page about the downloads.
    Sweep,
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    /// The colour the chameleon has now, and where it is from.
    pub camo: Option<(smooth_core::color::Color, String)>,
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    /// What foreign money is worth.
    pub quotes: Vec<smooth_core::around::Quote>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    /// The open folder shows all apps, to choose from.
    pub choosing: bool,
    /// What lies on the desktop, to choose from as well.
    pub loose: Vec<String>,
    pub files: Files,
    /// Which way of listening works here; the ones before it have failed.
    pub ear: u8,
    /// Files opened from a folder, in sight until their window is closed.
    pub using: Vec<(String, Instant)>,
    /// The next keys are to be a shortcut for this.
    pub recording: Option<Shortcut>,
    /// The folder panel shows how its things could be split up; these kinds are to stay.
    pub sorting: bool,
    pub staying: Vec<&'static str>,
    /// The folders before they were split up last.
    pub unsorted: Option<Vec<smooth_core::config::Folder>>,
    /// How loud it is at the microphone, 0 to 1.
    pub loud: f32,
    pub mics: Vec<smooth_platform::audio::Device>,
    pub mic: String,
    /// Which subject a window belongs to, the one that is being worked on, and the one that is getting a name.
    pub subject: HashMap<isize, usize>,
    pub here: Option<usize>,
    pub naming: Option<usize>,
    /// The window used last in each subject.
    pub used: HashMap<usize, isize>,
    /// The microphone is on.
    pub listening: bool,
    /// What was heard last.
    pub heard: String,
    /// A folder on the pointer: which, and where its corner is.
    pub carry: Option<(What, f32, f32)>,
    pub peek: Option<Peek>,
    pub filming: bool,
    /// Whether the night light is on, where that can be told.
    pub night: Option<bool>,
    /// Which short text is being changed.
    pub short: Option<usize>,
    pub moments: smooth_core::moment::Moments,
    pub swept: Swept,
    pub memory: Memory,
    /// The widget that is being changed in the library.
    pub tuning: Option<u32>,
    /// Which part of the page about the bar is open.
    pub shelf: Shelf,
    /// The corner of the screen that is being changed.
    pub corner: u8,
    /// Our own window that was put away, and whether ours are large.
    pub parked: Option<What>,
    pub wide: bool,
    /// How far the drawer has gone on, and whether there is more above and below.
    pub drawer_from: usize,
    pub drawer_rest: (bool, bool),
    /// What is held over it, and where among the others it would go.
    pub drawer_ghost: Option<(String, usize)>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
    /// The recycle bin is not on the desktop.
    pub no_bin: bool,
    /// How many seconds after signing in the bar was there, if Windows has started it.
    pub booted: Option<f32>,
    /// In place of the taskbar of Windows.
    pub full: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            camo: None,
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            quotes: vec![],
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            choosing: false,
            loose: vec![],
            files: Files::default(),
            ear: 0,
            using: vec![],
            recording: None,
            subject: HashMap::new(),
            here: None,
            naming: None,
            used: HashMap::new(),
            sorting: false,
            staying: vec![],
            unsorted: None,
            loud: 0.0,
            mics: vec![],
            mic: String::new(),
            listening: false,
            heard: String::new(),
            carry: None,
            peek: None,
            filming: false,
            night: None,
            short: None,
            moments: Default::default(),
            swept: Default::default(),
            memory: Default::default(),
            tuning: None,
            shelf: Shelf::Models,
            corner: 0,
            parked: None,
            wide: false,
            drawer_from: 0,
            drawer_rest: (false, true),
            drawer_ghost: None,
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
            no_bin: false,
            booted: None,
            full: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    /// What a corner of the screen does, in words.
    pub fn corner_does(&self, n: usize) -> String {
        use smooth_core::config::{Corner::*, Spot};
        match self.cfg.general.corners[n] {
            Nada => "Nada".into(),
            Mapa => "Mapa".into(),
            Arquivos => "Arquivos".into(),
            Tela => "Mostrar a tela".into(),
            Iniciar => "Menu Iniciar".into(),
            Continuar => "Continuar".into(),
            Print => "Capturar tela".into(),
            Texto => "Copiar texto".into(),
            Gravar => "Gravar a tela".into(),
            Copiados => "Copiados".into(),
            Musica => "Tocar ou pausar".into(),
            Bloquear => "Bloquear o PC".into(),
            Atalho => match Spot::of(&self.cfg.general.spots[n]) {
                Spot::Nothing => "Nada".into(),
                Spot::Keys(c) => c.to_string(),
                Spot::System(k) => WINDOWS.iter().find(|w| w.0 == k).map_or("Nada", |w| w.1).into(),
                Spot::Site(s) => s.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').into(),
                Spot::File(p) => p.trim_end_matches('\\').rsplit('\\').next().unwrap_or(p).into(),
                Spot::App(id) => self.app_name(id),
            },
        }
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
