//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use crate::combo::Combo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// How the bar is laid out. `Vidro`: islands of glass, apps on the left. `Horizonte`: no glass, a line, the pill at the other edge.
    /// `Doca`: one piece of glass with everything in it. `Aba`: the same, grown out of the edge. `Faixa`: from side to side.
    /// `Central`: the pill at the left end, the apps in the middle. `Blocos`: like `Vidro` with square corners. `Livre`: only the pill has glass.
    /// `Degrau`: one piece whose middle is higher. `Topo`: the pill hangs from the other edge. `Moldura`: a frame around the
    /// screen. `Lateral`: upright, at one side. `Bolhas`: a bubble for each app. `Console`: tall, with names, music and gauges.
    /// `Canto`: all of it in one corner. `Letras`: names instead of icons. `Pomar`: a dock of large icons, and a thin bar with
    /// a notch at the other edge. `Gotas`: three drops that hold on to each other. `Onda`: a band that swells under the islands.
    /// `Berco`: a band with a hollow for the pill. `Arco`: its upper edge is one wide arch. `Cockpit`: three pieces with
    /// slanting ends. `Contorno`: only lines of light. `Sobrado`: two rows in one piece. `Trilho`: islands on a rail.
    /// `Mare`: a liquid that climbs around the islands. `Nuvem`: three clouds. `Hexagono`: three long hexagons. `Fita`: ribbons.
    /// `Ingresso`: a ticket to tear at two places. `Ponte`: a bridge on arches. `Escada`: steps up to the pill.
    Model { Vidro, Horizonte, Doca, Aba, Faixa, Central, Blocos, Livre, Degrau, Topo, Moldura, Lateral, Bolhas, Console, Canto, Letras, Pomar, Gotas, Onda, Berco, Arco, Cockpit, Contorno, Sobrado, Trilho, Classica, Mare, Nuvem, Hexagono, Fita, Ingresso, Ponte, Escada }
);
choice!(
    /// Where a bar that does not fill the screen goes. `Lateral` and `Canto` take `Center` for the left.
    Align { Center, Left, Right }
);
choice!(
    /// `Auto`: as the model has them.
    Corners { Auto, Square, Soft, Round }
);
choice!(
    /// What shows that an app is open.
    Mark { Dot, Line, Glow }
);
choice!(
    /// How much of the accent colour is in the glass.
    Hue { Neutral, Light, Strong }
);
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// The widgets on the desktop.
    DeskItem { Clock, Voice, Weather, Ai, Music, Notes, Agenda, Todo, System, Quick }
);
choice!(
    /// How the file manager lays things out.
    FileView { Grade, Lista, Compacta, Galeria, Tipos, Datas }
);
choice!(FileSort { Name, Date, Size, Kind });
choice!(
    /// What the pointer does in a corner of the screen.
    /// `Atalho`: what the user chose, in `General::spots`.
    Corner { Nada, Mapa, Arquivos, Tela, Iniciar, Continuar, Print, Texto, Gravar, Copiados, Musica, Bloquear, Atalho }
);
choice!(
    /// The looks of the drawer at the side.
    Tray { Gaveta, Pilula, Colada, Grade, Lista, Nomes, Bolhas, Leque, Onda, Colmeia }
);
choice!(
    /// Which part of the edge calls it.
    Reach { Meio, Cima, Baixo, Toda }
);
choice!(
    /// How long the pointer has to rest there.
    Patience { Normal, Rapida, Calma }
);
impl Reach {
    /// From where to where, as parts of the height.
    pub fn span(self) -> (f32, f32) {
        match self {
            Reach::Meio => (0.30, 0.70),
            Reach::Cima => (0.05, 0.38),
            Reach::Baixo => (0.62, 0.90),
            Reach::Toda => (0.05, 0.90),
        }
    }
}
impl Patience {
    pub fn millis(self) -> u32 {
        match self {
            Patience::Rapida => 200,
            Patience::Normal => 450,
            Patience::Calma => 900,
        }
    }
}
// What turns into dust when it is closed.
choice!(Dust { Tudo, Janelas, Nada });
choice!(
    /// How a picture fills the desktop.
    Fit { Preencher, Inteira, Esticar, Centro }
);
choice!(
    /// How a folder or the bar reaches for what is dragged to it.
    Catch { Liquido, Bolha, Boca, Dedos, Ondas, Colina, Elastico, Simbionte, Espinhos, Nenhum }
);
choice!(
    /// How a window comes and goes.
    Effect { Poeira, Genio, Liquido, Zoom, Estilhacos, Pixels, Persiana, Giro, Redemoinho, Tv, Cortina, Simbionte, Tinta, Nenhum }
);
choice!(
    /// How many icons a folder on the desktop shows without being opened: 3×3, 4×4 or 2×2.
    FolderSize { Big, Huge, Small }
);
choice!(
    /// How the battery is drawn.
    Cell { Lado, Dentro, Pilula, Anel, Esfera, Carinha, EmPe, Degraus, Ponteiro, Simbolo, Liquida, Gota, Frasco, Tubo, Lava, Coracao, Broto, Blocos }
);
choice!(
    /// How Wi-Fi is drawn on the bar.
    Waves { Padrao, Barras, Arcos, Leque, Pontos, Anel, Pilha, Antena, Liquido, Triangulo, Radar, Globo, Roteador, Satelite, Onda, Losango, Petalas, Setas }
);
choice!(
    /// How the volume is drawn on the bar.
    Loud { Padrao, Ondas, Equalizador, Botao, Nota, Caixa, Coluna, Fone, Liquido, Cunha, Pulso, Disco, Megafone, Teclas, Radio, Fita, Linha, Pontos }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Model {
    /// The pill is at the edge across from everything else.
    pub fn split(self) -> bool {
        matches!(self, Model::Horizonte | Model::Topo | Model::Pomar)
    }
    /// Dragging along the bar makes no sense where it does not lie flat, or has no icons.
    pub fn fixed(self) -> bool {
        matches!(self, Model::Lateral | Model::Canto | Model::Letras | Model::Sobrado)
    }
    /// The islands lie on one piece of glass.
    pub fn one_piece(self) -> bool {
        use Model::*;
        matches!(self, Doca | Aba | Faixa | Classica | Topo | Lateral | Console | Canto | Pomar | Sobrado) || self.drawn()
    }
    /// That piece is no rounded box.
    pub fn drawn(self) -> bool {
        use Model::*;
        matches!(self, Degrau | Moldura | Gotas | Onda | Berco | Arco | Cockpit | Contorno | Mare | Nuvem | Hexagono | Fita | Ingresso | Ponte | Escada)
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
    /// The name of the app in use; only `Pomar` has it, and nobody can choose it.
    Front,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

/// The place and the size of one of our windows, in units of the interface.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// `;pix` and what comes instead.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Text {
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub desk: Desk,
    pub drawer: Drawer,
    /// Short names for long texts.
    pub texts: Vec<Text>,
    /// Our windows as the user has left them.
    pub frames: Vec<Frame>,
    /// The subjects of the map.
    pub map: Vec<Subject>,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// What cuts something out of the screen, and what listens. Empty: nothing does.
    pub snip_key: Combo,
    /// The words of a part of the screen, and a film of it.
    pub words_key: Combo,
    pub film_key: Combo,
    /// A new folder with what is selected.
    pub folder_key: Combo,
    /// What is heard in a film: the computer, the microphone.
    pub film_sound: bool,
    pub film_voice: bool,
    pub speak_key: Combo,
    pub map_key: Combo,
    /// Top left, top right, bottom left, bottom right.
    pub corners: [Corner; 4],
    /// For those with `Atalho`: an app, a file or folder, an address, a part of Windows as `win:sound`, or keys as `keys:Ctrl + C`.
    pub spots: [String; 4],
    /// Space over a file in Explorer shows what is in it.
    pub peek: bool,
    /// Remember what is open, to go on there after the next start.
    pub moments: bool,
    /// Sort the downloads by kind, and tell of files that are there twice.
    pub sweep: bool,
    pub twins: bool,
    /// Say so when the memory is nearly full.
    pub full_alert: bool,
    /// The Print Screen key cuts too, if Windows lets go of it.
    pub print_key: bool,
    /// The voice typing of Windows, with a window of its own, takes over when ours does not understand.
    pub dictation: bool,
    /// Draw and write on a picture of the screen before it is kept.
    pub snip_edit: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions. It has another name than it had, because it is on now unless somebody turns it off.
    #[serde(rename = "tell_updates")]
    pub updates: bool,
}

/// How the quick settings are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    #[default]
    Classico,
    Mosaico,
    Colunas,
    Medidores,
    Orbita,
    Energia,
    Linhas,
    Compacto,
    Regua,
    Colmeia,
    Estudio,
    Velocimetro,
    Vinil,
    Interruptores,
    Letras,
    Relogio,
    Holograma,
    Teclado,
    Radio,
    Metro,
    Paisagem,
    Controle,
    RaioX,
    Bilhetes,
    Janela,
    Aquario,
    Cassete,
    Calculadora,
    Jornal,
    Constelacao,
    Cidade,
    Aneis,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub control: Control,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    /// More animations than are needed.
    pub lively: bool,
    /// Glass that looks thick and wet.
    pub liquid: bool,
    /// What is behind a menu or an open folder is out of focus.
    pub veil: bool,
    pub dust: Dust,
    /// What opens comes together out of dust.
    pub gather: bool,
    /// How windows and panels open, how a window goes into its icon, and how they are closed.
    pub fx_open: Effect,
    pub fx_away: Effect,
    pub fx_close: Effect,
    pub catch: Catch,
    /// Pictures the user has chosen for the desktop, the newest first.
    pub walls: Vec<String>,
    /// A theme leaves the picture of the desktop alone.
    pub keep_wall: bool,
    pub fit: Fit,
    pub marquee: bool,
    pub album_colour: bool,
    /// The edge of the glass in the accent colour.
    pub rim: bool,
    pub hue: Hue,
    pub camo: Camo,
    /// The theme chosen in the gallery, if any.
    pub gallery: String,
    pub mine: Mine,
}

/// What a corner of the user's own leads to.
#[derive(Clone, Debug, PartialEq)]
pub enum Spot<'a> {
    Nothing,
    Keys(crate::combo::Combo),
    /// Something Windows can do, by the name it has in the list of the shell.
    System(&'a str),
    Site(&'a str),
    File(&'a str),
    App(&'a str),
}
impl<'a> Spot<'a> {
    pub fn of(s: &'a str) -> Self {
        if let Some(k) = s.strip_prefix("keys:") {
            let c = crate::combo::Combo::from(k.to_string());
            return if c.key == 0 { Self::Nothing } else { Self::Keys(c) };
        }
        if let Some(k) = s.strip_prefix("win:") {
            return Self::System(k);
        }
        match s {
            "" => Self::Nothing,
            _ if s.starts_with("http://") || s.starts_with("https://") => Self::Site(s),
            _ if s.contains(":\\") || s.starts_with("\\\\") => Self::File(s),
            _ => Self::App(s),
        }
    }
    /// What was typed as an address, as one that can be opened.
    pub fn site(typed: &str) -> Option<String> {
        let t = typed.trim();
        if t.is_empty() || t.contains(char::is_whitespace) {
            return None;
        }
        let low = t.to_lowercase();
        if low.starts_with("http://") || low.starts_with("https://") {
            return Some(format!("{}{}", &low[..low.find("//")? + 2], &t[low.find("//")? + 2..]));
        }
        // Nothing but addresses: no other kind of link, and no file.
        (t.contains('.') && !t.contains("://") && !t.contains('\\')).then(|| format!("https://{t}"))
    }
}

/// What the chameleon takes its colour from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Follow {
    /// The program in front.
    #[default]
    App,
    /// The cover of what is playing.
    Musica,
    Hora,
    /// The first of these that has something to say: music, program, hour.
    Tudo,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dye {
    /// Only buttons and marks.
    Detalhe,
    Suave,
    #[default]
    Forte,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Camo {
    pub on: bool,
    pub by: Follow,
    pub dye: Dye,
    /// With the hour the picture of the desktop changes too.
    pub walls: bool,
    /// The picture it has put there, and the one that was there before.
    pub scene: String,
    pub before: String,
}
impl Camo {
    pub fn paints(&self) -> bool {
        self.on && self.walls && self.by == Follow::Hora
    }
}

/// What it looked like before the first theme of the gallery.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub kept: bool,
    pub wallpaper: String,
    pub theme: Theme,
    pub accent: String,
    pub tint: f32,
    pub model: Model,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub model: Model,
    pub battery: Cell,
    pub wifi: Waves,
    pub volume: Loud,
    /// Wi-Fi in the colour of its quality, the volume in that of the theme.
    pub tinted: bool,
    pub align: Align,
    pub corners: Corners,
    pub mark: Mark,
    /// Looks of the bar the user put together and gave a name.
    pub saved: Vec<Saved>,
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub growth: Growth,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
    /// Start opens as a large panel of apps.
    pub wide: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    /// Those of Windows stay out of sight while ours are shown.
    pub only_ours: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Ask the command line of Antigravity, where the limits of Gemini are.
    pub gemini: bool,
    pub grok: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            snip_key: Combo::with(true, true, false, 0x50),
            words_key: Combo::with(true, true, false, 0x54),
            film_key: Combo::with(true, true, false, 0x47),
            folder_key: Combo::with(true, true, false, 0x4E),
            film_sound: true,
            film_voice: false,
            speak_key: Combo::with(true, true, false, 0x46),
            map_key: Combo::with(true, true, false, 0x4D),
            corners: [Corner::Mapa, Corner::Nada, Corner::Nada, Corner::Tela],
            spots: Default::default(),
            peek: true,
            moments: true,
            sweep: false,
            full_alert: true,
            twins: true,
            print_key: true,
            snip_edit: true,
            dictation: false,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
/// The apps that come out of the side of the screen when the pointer rests there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Drawer {
    pub on: bool,
    pub left: bool,
    pub reach: Reach,
    pub patience: Patience,
    pub look: Tray,
    /// Apps and files. `None`: what is pinned to the bar.
    pub items: Option<Vec<String>>,
    /// Those that are open come below.
    pub open: bool,
    /// Over what is full screen too, except for games.
    pub full: bool,
    /// 0: like any other panel. Up to `CLEAREST`, where little is left of its glass.
    pub clear: f32,
    /// It comes and goes with the effects chosen for windows.
    pub fx: bool,
}
impl Default for Drawer {
    fn default() -> Self {
        Self { on: true, left: false, reach: Reach::default(), patience: Patience::default(), look: Tray::default(), items: None, open: true, full: false, clear: 0.0, fx: true }
    }
}
impl Drawer {
    pub const CLEAREST: f32 = 0.95;
    /// Put something in, before another one or at the end; if it is there already, move it. `now`: what is in it.
    pub fn put(&mut self, now: &[String], id: &str, before: Option<&str>) {
        if before == Some(id) {
            return;
        }
        let mut v: Vec<String> = now.iter().filter(|x| *x != id).cloned().collect();
        let at = before.and_then(|b| v.iter().position(|x| x == b)).unwrap_or(v.len());
        v.insert(at, id.into());
        self.items = Some(v);
    }
    pub fn take(&mut self, now: &[String], id: &str) {
        self.items = Some(now.iter().filter(|x| *x != id).cloned().collect());
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            control: Control::default(),
            glass: Glass::Live,
            tint: 0.62,
            accent: "#e8cda6".into(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            lively: true,
            liquid: false,
            veil: true,
            dust: Dust::Tudo,
            gather: true,
            marquee: true,
            album_colour: true,
            rim: false,
            hue: Hue::Neutral,
            fx_open: Effect::Poeira,
            fx_away: Effect::Poeira,
            fx_close: Effect::Poeira,
            catch: Catch::Liquido,
            walls: vec![],
            keep_wall: false,
            fit: Fit::Preencher,
            camo: Camo::default(),
            gallery: String::new(),
            mine: Mine::default(),
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            model: Model::Doca,
            battery: Cell::Lado,
            wifi: Waves::Padrao,
            volume: Loud::Padrao,
            tinted: false,
            align: Align::Center,
            corners: Corners::Auto,
            mark: Mark::Dot,
            saved: vec![],
            edge: Edge::Bottom,
            order: vec![Apps, Pill, Status],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            growth: Growth::Soft,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
/// A group of apps and files on the desktop. It only points at them: nothing on the disk is moved or deleted.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub name: String,
    pub size: FolderSize,
    /// Apps by their id, files by their path.
    pub items: Vec<String>,
    /// Where the user put it, in units of the interface; `None`: the first free place.
    pub at: Option<(f32, f32)>,
    /// Its size was pulled by hand, so it stays that large however little is in it.
    pub hand: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    pub on: bool,
    pub left: bool,
    /// What is in a folder is out of sight on the desktop of Windows.
    pub tuck: bool,
    /// Folders open in our file manager instead of Explorer.
    pub files: bool,
    pub view: FileView,
    pub sort: FileSort,
    /// A click on an icon in a folder starts it, without opening the folder first.
    pub direct: bool,
    /// What appears on the desktop goes into the folder of its kind, if there is one.
    pub auto: bool,
    /// Folders are only as large as what is in them, up to their size.
    pub fit: bool,
    pub items: Vec<DeskItem>,
    /// Where the user put widgets, in units of the interface. Those that are not here stand in a column.
    pub spots: Vec<(DeskItem, f32, f32)>,
    pub folders: Vec<Folder>,
    /// Widgets made by the user.
    pub own: Vec<crate::own::Own>,
}
impl Default for Desk {
    fn default() -> Self {
        use DeskItem::*;
        Self { on: true, left: false, tuck: true, files: true, view: FileView::Grade, sort: FileSort::Name, direct: false, auto: false, fit: true, items: vec![Clock, Voice, Weather, Ai, Music, Notes, Agenda, Todo, System], spots: vec![], folders: vec![], own: vec![] }
    }
}
impl Desk {
    pub fn shows(&self, i: DeskItem) -> bool {
        self.on && self.items.contains(&i)
    }
    pub fn spot(&self, i: DeskItem) -> Option<(f32, f32)> {
        self.spots.iter().find(|s| s.0 == i).map(|s| (s.1, s.2))
    }
    /// Put a widget on the desktop or take it off; it comes back to its usual place in the row.
    pub fn switch(&mut self, i: DeskItem) {
        if self.items.contains(&i) {
            self.items.retain(|x| *x != i);
        } else {
            self.items = DeskItem::ALL.iter().copied().filter(|x| *x == i || self.items.contains(x)).collect();
        }
    }
    /// Take something out of a folder. Says whether it was in there.
    pub fn take(&mut self, folder: usize, id: &str) -> bool {
        let Some(f) = self.folders.get_mut(folder) else { return false };
        let n = f.items.len();
        f.items.retain(|i| i != id);
        f.items.len() < n
    }
    /// Put something before another thing in the same folder, or at its end.
    pub fn sort(&mut self, folder: usize, id: &str, before: Option<&str>) {
        if before == Some(id) || !self.take(folder, id) {
            return;
        }
        let v = &mut self.folders[folder].items;
        let at = before.and_then(|b| v.iter().position(|i| i == b)).unwrap_or(v.len());
        v.insert(at, id.to_string());
    }
    /// Put things into a folder; what is in there already stays where it is.
    /// Into the folder of that name, which is made if there is none.
    pub fn put(&mut self, name: &str, items: impl IntoIterator<Item = String>) {
        let at = self.folders.iter().position(|f| f.name == name).unwrap_or_else(|| {
            self.folders.push(Folder { name: name.into(), size: FolderSize::Small, ..Default::default() });
            self.folders.len() - 1
        });
        self.add(at, items);
    }
    pub fn add(&mut self, folder: usize, items: impl IntoIterator<Item = String>) {
        let Some(f) = self.folders.get_mut(folder) else { return };
        for i in items {
            if !i.is_empty() && !f.items.contains(&i) {
                f.items.push(i);
            }
        }
    }
}

/// Windows that belong together, whatever program they are of.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subject {
    pub name: String,
    /// Those that are known again, by `map::key`.
    pub windows: Vec<String>,
}

/// How much the icons of the bar grow under the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Growth {
    #[default]
    Soft,
    Medium,
    Large,
}
impl Growth {
    /// What is added to their size.
    pub fn more(self) -> f32 {
        match self {
            Growth::Soft => 0.4,
            Growth::Medium => 0.7,
            Growth::Large => 1.0,
        }
    }
}

/// Everything that makes up the looks of the bar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub name: String,
    pub model: Model,
    pub edge: Edge,
    pub align: Align,
    pub corners: Corners,
    pub mark: Mark,
    pub rim: bool,
    pub hue: Hue,
    pub icon_size: f32,
    pub magnify: bool,
    pub growth: Growth,
    pub accent: String,
    pub tint: f32,
    pub theme: Theme,
}
impl Saved {
    pub fn of(name: &str, c: &Config) -> Saved {
        let (b, l) = (&c.bar, &c.look);
        Saved {
            name: name.into(),
            model: b.model,
            edge: b.edge,
            align: b.align,
            corners: b.corners,
            mark: b.mark,
            rim: l.rim,
            hue: l.hue,
            icon_size: b.icon_size,
            magnify: b.magnify,
            growth: b.growth,
            accent: l.accent.clone(),
            tint: l.tint,
            theme: l.theme,
        }
    }
    pub fn apply(&self, c: &mut Config) {
        let b = &mut c.bar;
        (b.model, b.edge, b.align, b.corners, b.mark) = (self.model, self.edge, self.align, self.corners, self.mark);
        (b.icon_size, b.magnify, b.growth) = (self.icon_size, self.magnify, self.growth);
        (c.look.rim, c.look.hue, c.look.tint, c.look.theme) = (self.rim, self.hue, self.tint, self.theme);
        c.look.accent.clone_from(&self.accent);
    }
    /// Whether the bar looks like this now.
    pub fn on(&self, c: &Config) -> bool {
        *self == Saved::of(&self.name, c)
    }
}

impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true, wide: false }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, only_ours: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true,
            gemini: true,
            grok: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            frames: t.get("frames").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.clone().try_into().ok()).filter(|f: &Frame| [f.x, f.y, f.w, f.h].iter().all(|v| v.is_finite())).collect(),
            texts: t.get("texts").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.clone().try_into().ok()).collect(),
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            desk: section(&t, "desk"),
            drawer: section(&t, "drawer"),
            map: section(&t, "map"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, 0), (Island::Apps, usize::MAX), (Island::Status, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        // It had a switch of its own before there were others to choose from.
        if !std::mem::replace(&mut self.look.gather, true) {
            self.look.fx_open = Effect::Nenhum;
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.drawer.clear = if self.drawer.clear.is_finite() { self.drawer.clear.clamp(0.0, Drawer::CLEAREST) } else { 0.0 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        let mut seen = vec![];
        self.desk.items.retain(|i| !seen.contains(i) && {
            seen.push(*i);
            true
        });
        let mut seen = vec![];
        self.desk.spots.retain(|s| s.1.is_finite() && s.2.is_finite() && !seen.contains(&s.0) && {
            seen.push(s.0);
            true
        });
        for f in &mut self.desk.folders {
            f.at = f.at.filter(|a| a.0.is_finite() && a.1.is_finite());
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_corner_leads_to_what_was_chosen() {
        use super::Spot;
        assert_eq!(Spot::of(""), Spot::Nothing);
        assert_eq!(Spot::of("keys:"), Spot::Nothing);
        assert!(matches!(Spot::of("keys:Ctrl + Shift + T"), Spot::Keys(c) if c.ctrl && c.shift && c.key == b'T' as u16));
        assert_eq!(Spot::of(r"C:\Notas\a.txt"), Spot::File(r"C:\Notas\a.txt"));
        assert_eq!(Spot::of(r"\\pc\pasta"), Spot::File(r"\\pc\pasta"));
        assert_eq!(Spot::of("https://a.com"), Spot::Site("https://a.com"));
        assert_eq!(Spot::of("win:sound"), Spot::System("sound"));
        assert_eq!(Spot::of("Microsoft.Windows.Explorer"), Spot::App("Microsoft.Windows.Explorer"));
        assert_eq!(Spot::site(" youtube.com/Abc ").as_deref(), Some("https://youtube.com/Abc"));
        assert_eq!(Spot::site("HTTPS://X.com/Ab").as_deref(), Some("https://X.com/Ab"));
        for no in ["", "duas palavras", "file://a.exe", r"C:\a.exe", "nada"] {
            assert_eq!(Spot::site(no), None, "{no}");
        }
    }
    #[test]
    fn windows_are_kept() {
        let c = Config { frames: vec![Frame { name: "arquivos".into(), x: 10.0, y: 20.0, w: 900.0, h: 500.5 }], ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        assert!(Config::parse("[[frames]]\nname = \"arquivos\"\nx = nan").frames.is_empty());
    }
    #[test]
    fn texts_are_kept() {
        let one = |a: &str, b: &str| Text { name: a.into(), text: b.into() };
        let c = Config { texts: vec![one("pix", "minha \"chave\"\né a@b.c"), one("end", "Rua A, 1")], ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        let c = Config::parse("texts = [3, { name = \"a\", text = \"b\" }]");
        assert_eq!(c.texts, [one("a", "b")]);
        assert!(Config::parse("texts = 3").texts.is_empty());
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn folders_and_widgets_survive_the_file() {
        let mut c = Config::default();
        c.desk.folders.push(Folder { name: "Trabalho".into(), at: Some((120.0, 24.0)), ..Default::default() });
        c.desk.add(0, ["a".to_string(), "a".into(), String::new(), "C:\\x.pdf".into()]);
        c.desk.add(7, ["b".to_string()]);
        c.desk.add(0, ["z".to_string()]);
        c.desk.sort(0, "z", Some("a"));
        assert_eq!(c.desk.folders[0].items[0], "z");
        c.desk.sort(0, "z", None);
        assert_eq!(c.desk.folders[0].items[2], "z");
        assert!(c.desk.take(0, "z") && !c.desk.take(0, "z") && !c.desk.take(9, "a"));
        c.desk.switch(DeskItem::Music);
        assert_eq!(c.desk.folders[0].items, ["a", "C:\\x.pdf"]);
        let t = toml::to_string(&c).unwrap();
        assert_eq!(toml::from_str::<Config>(&t).unwrap().desk, c.desk);
        c.desk.switch(DeskItem::Music);
        assert_eq!(c.desk.items, Desk::default().items);
        // Settings of a version without widgets get them.
        assert!(toml::from_str::<Config>("").unwrap().desk.on);
    }
    #[test]
    fn a_saved_bar_comes_back() {
        let mut c = Config::default();
        (c.bar.model, c.bar.align, c.look.hue, c.look.rim) = (Model::Degrau, Align::Left, Hue::Strong, true);
        c.look.accent = "#8ff0c8".into();
        let s = Saved::of("Meu", &c);
        c.bar.saved.push(s.clone());
        c = toml::from_str(&toml::to_string(&c).unwrap()).unwrap();
        assert!(s.on(&c));
        let mut d = Config::default();
        assert!(!s.on(&d));
        s.apply(&mut d);
        assert!(s.on(&d));
    }
}
