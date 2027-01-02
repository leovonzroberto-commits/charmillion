//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub const W: f32 = 880.0;
pub const H: f32 = 632.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Themes => (g::PICTURE, "Temas"),
        Page::Camo => ('\u{E706}', "Modo Camaleão"),
        Page::Desk => (g::SCREEN, "Área de trabalho"),
        Page::Library => (g::ADD, "Meus widgets"),
        Page::Moments => (g::BACK, "Continuar"),
        Page::Sweep => (g::DOWNLOAD, "Faxina"),
        Page::Memory => (g::MEMORY, "Memória"),
        Page::Texts => (g::EDIT, "Textos prontos"),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Effects => ('\u{E790}', "Efeitos"),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Drawer => ('\u{E8A0}', "Gaveta lateral"),
        Page::Corners => (g::LARGER, "Cantos da tela"),
        Page::Control => (g::SPEED, "Central de controle"),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Voice => (g::MIC, "Voz"),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    let tall = (nav.h / Page::ALL.len() as f32).min(38.0);
    for x in Page::ALL {
        let r = nav.cut_top(tall).inset(0.0, 1.0);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        let to = if x == Page::Library { Act::OwnLibrary } else { Act::Open(What::Settings(x)) };
        ui.spot(r, name, 12.0, to).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.frame_keys(&mut head, What::Settings(p));
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

const MODELS: [(Model, &str, &str); 33] = [
    (Model::Mare, "Maré", "Líquido que sobe em volta"),
    (Model::Gotas, "Gotas", "Três gotas que se seguram"),
    (Model::Nuvem, "Nuvem", "Três nuvens flutuando"),
    (Model::Hexagono, "Hexágono", "Pontas de seis lados"),
    (Model::Fita, "Fita", "Faixas com pontas dobradas"),
    (Model::Ingresso, "Ingresso", "Um bilhete picotado"),
    (Model::Ponte, "Ponte", "Arcos de um lado ao outro"),
    (Model::Escada, "Escada", "Degraus até o relógio"),
    (Model::Onda, "Onda", "A borda sobe e desce"),
    (Model::Berco, "Berço", "Relógio flutua num vão"),
    (Model::Arco, "Arco", "Curva de ponta a ponta"),
    (Model::Cockpit, "Cockpit", "Painel de corrida"),
    (Model::Contorno, "Contorno", "Só linhas de luz"),
    (Model::Sobrado, "Sobrado", "Dois andares no meio"),
    (Model::Trilho, "Trilho", "Ilhas presas num fio"),
    (Model::Pomar, "Pomar", "Estilo Mac: doca e barra no topo"),
    (Model::Degrau, "Degrau", "Relógio mais alto no meio"),
    (Model::Classica, "Clássica", "Como a do Windows"),
    (Model::Topo, "Topo", "Ilha pendurada em cima"),
    (Model::Moldura, "Moldura", "Contorno em volta da tela"),
    (Model::Lateral, "Lateral", "Em pé, ao lado"),
    (Model::Bolhas, "Bolhas", "Uma bolha por app"),
    (Model::Console, "Console", "Alta, com tudo à vista"),
    (Model::Canto, "Canto", "Tudo num canto só"),
    (Model::Letras, "Letras", "Só nomes, sem ícones"),
    (Model::Doca, "Doca", "Uma peça só, no meio"),
    (Model::Aba, "Aba", "Nasce da borda da tela"),
    (Model::Faixa, "Faixa", "De ponta a ponta"),
    (Model::Horizonte, "Horizonte", "Linha fina, ilha no topo"),
    (Model::Central, "Central", "Ilha à esquerda"),
    (Model::Livre, "Livre", "Ícones sem fundo"),
    (Model::Blocos, "Blocos", "Cantos retos"),
    (Model::Vidro, "Ilhas", "Três ilhas soltas"),
];
/// Signs that go well together: Wi-Fi, volume, battery, and whether they have colour.
const SETS: [(&str, Waves, Loud, Cell, bool); 10] = [
    ("Padrão", Waves::Padrao, Loud::Padrao, Cell::Lado, false),
    ("Líquido", Waves::Liquido, Loud::Liquido, Cell::Liquida, true),
    ("Colorido", Waves::Arcos, Loud::Ondas, Cell::Lado, true),
    ("Barrinhas", Waves::Barras, Loud::Equalizador, Cell::Degraus, false),
    ("Anéis", Waves::Anel, Loud::Botao, Cell::Anel, true),
    ("Divertido", Waves::Antena, Loud::Fone, Cell::Carinha, true),
    ("Discreto", Waves::Pontos, Loud::Coluna, Cell::Simbolo, false),
    ("Música", Waves::Leque, Loud::Nota, Cell::Esfera, true),
    ("Painel", Waves::Pilha, Loud::Caixa, Cell::Ponteiro, false),
    ("Retrô", Waves::Radar, Loud::Fita, Cell::Blocos, false),
];
/// Pictures of the effects, made once for each colour.
type Shown = std::collections::HashMap<(u8, u8, bool, bool, u32), Rc<smooth_compose::Bitmap>>;
thread_local!(static SHOWN: std::cell::RefCell<Shown> = Default::default());
fn shown(ui: &Ui, how: Option<smooth_core::config::Effect>, take: Option<smooth_core::config::Catch>, into: bool) -> Rc<smooth_compose::Bitmap> {
    let c = ui.c;
    let col = [c.accent.r, c.accent.g, c.accent.b].iter().fold(0, |v, x| v << 8 | (x * 255.0) as u32);
    let key = (how.map_or(255, |e| e as u8), take.map_or(255, |e| e as u8), into, c.dark, col);
    SHOWN.with_borrow_mut(|all| {
        if all.len() > 200 {
            all.clear();
        }
        let make = || match (how, take) {
            (Some(e), _) => smooth_compose::Bitmap::new(220, 132, smooth_core::effect::thumb(e, 220, 132, into, c.accent, c.dark)),
            (_, t) => {
                let ink = smooth_core::goo::Ink { glass: c.solid.mix(c.text, 0.10).alpha(0.95), line: c.text.alpha(0.30) };
                smooth_compose::Bitmap::new(280, 168, smooth_core::goo::thumb(t.unwrap_or_default(), 280, 168, &ink))
            }
        };
        all.entry(key).or_insert_with(make).clone()
    })
}
/// A model on its little wallpaper.
fn small(ui: &mut Ui, pic: Rect, m: Model) {
    let c = ui.c;
    ui.p.fill_gradient(pic, 12.0, &[(0.0, c.accent.mix(smooth_core::color::Color::BLACK, 0.72)), (1.0, c.accent.mix(smooth_core::color::Color::BLACK, 0.45))], false);
    // Some of them are wider than a small picture.
    ui.p.clip(pic);
    bar_of(ui, pic, m, smooth_core::color::Color::BLACK.alpha(0.62), c.accent);
    ui.p.unclip();
}
/// A model of the bar on a small picture of the screen.
fn bar_of(ui: &Ui, pic: Rect, m: Model, glass: smooth_core::color::Color, accent: smooth_core::color::Color) {
    let y = pic.bottom() - 14.0;
    let ends = [(pic.x + 8.0, 40.0), (pic.cx() - 19.0, 38.0), (pic.right() - 42.0, 34.0)];
    let dots = |x: f32, y: f32| (0..4).for_each(|k| ui.p.circle(x + k as f32 * 7.0, y, 2.0, if k == 0 { accent } else { smooth_core::color::Color::WHITE.alpha(0.85) }));
    match m {
        Model::Horizonte => {
            ui.p.fill(rect(pic.cx() - 14.0, pic.y + 6.0, 28.0, 6.0), 3.0, glass);
            ui.p.fill(rect(pic.x + 10.0, pic.bottom() - 9.0, pic.w - 20.0, 1.5), 0.75, accent);
        }
        Model::Doca => {
            ui.p.fill(rect(pic.cx() - 52.0, y - 2.0, 104.0, 11.0), 5.0, glass);
            dots(pic.cx() - 43.0, y + 3.5);
        }
        Model::Aba => {
            // The lower corners are square, like at the edge of a screen.
            let r = rect(pic.cx() - 56.0, y, 112.0, 14.0);
            ui.p.fill(r, 6.0, glass);
            dots(pic.cx() - 43.0, y + 7.0);
        }
        Model::Classica => {
            ui.p.fill(rect(pic.x, y + 2.0, pic.w, 12.0), 0.0, glass);
            ui.p.circle(pic.x + 9.0, y + 8.0, 2.5, accent);
            dots(pic.cx() - 11.0, y + 8.0);
            ui.p.fill(rect(pic.right() - 20.0, y + 5.0, 14.0, 1.5), 0.7, smooth_core::color::Color::WHITE.alpha(0.85));
            ui.p.fill(rect(pic.right() - 20.0, y + 9.0, 14.0, 1.5), 0.7, smooth_core::color::Color::WHITE.alpha(0.6));
        }
        Model::Faixa => {
            ui.p.fill(rect(pic.x, y, pic.w, 14.0), 0.0, glass);
            dots(pic.x + 12.0, y + 7.0);
        }
        Model::Livre => {
            dots(pic.x + 12.0, y + 4.0);
            ui.p.fill(rect(pic.cx() - 19.0, y, 38.0, 8.0), 4.0, glass);
        }
        Model::Degrau => {
            ui.p.fill(rect(pic.cx() - 56.0, y + 2.0, 36.0, 12.0), 3.0, glass);
            ui.p.fill(rect(pic.cx() + 20.0, y + 2.0, 36.0, 12.0), 3.0, glass);
            ui.p.fill(rect(pic.cx() - 21.0, y - 7.0, 42.0, 21.0), 6.0, glass);
            dots(pic.cx() - 50.0, y + 8.0);
            ui.p.fill(rect(pic.cx() - 9.0, y + 1.0, 18.0, 3.0), 1.5, accent);
        }
        Model::Topo => {
            ui.p.fill(rect(pic.cx() - 22.0, pic.y, 44.0, 10.0), 5.0, glass);
            ui.p.fill(rect(pic.cx() - 34.0, y - 2.0, 68.0, 11.0), 5.0, glass);
            dots(pic.cx() - 11.0, y + 3.5);
        }
        Model::Moldura => {
            ui.p.stroke(Rect { x: pic.x + 1.5, y: pic.y + 1.5, w: pic.w - 3.0, h: pic.h - 3.0 }, 11.0, 3.0, glass);
            ui.p.fill(rect(pic.x + 2.0, y, pic.w - 4.0, 12.0), 3.0, glass);
            dots(pic.x + 14.0, y + 6.0);
        }
        Model::Lateral => {
            ui.p.fill(rect(pic.x + 6.0, pic.y + 6.0, 12.0, pic.h - 12.0), 5.0, glass);
            (0..4).for_each(|k| ui.p.circle(pic.x + 12.0, pic.y + 14.0 + k as f32 * 7.0, 2.0, if k == 0 { accent } else { smooth_core::color::Color::WHITE.alpha(0.85) }));
        }
        Model::Bolhas => (0..6).for_each(|k| {
            ui.p.circle(pic.cx() - 32.0 + k as f32 * 13.0, y + 3.0, 5.0, glass);
            ui.p.circle(pic.cx() - 32.0 + k as f32 * 13.0, y + 3.0, 2.0, if k == 0 { accent } else { smooth_core::color::Color::WHITE.alpha(0.85) });
        }),
        Model::Pomar => {
            let black = smooth_core::color::Color::BLACK;
            ui.p.fill(rect(pic.x, pic.y, pic.w, 7.0), 3.0, glass);
            ui.p.fill(rect(pic.cx() - 13.0, pic.y, 26.0, 7.0), 3.0, black);
            ui.p.fill(rect(pic.cx() - 40.0, y - 5.0, 80.0, 14.0), 5.0, glass);
            (0..6).for_each(|k| ui.p.fill(rect(pic.cx() - 35.0 + k as f32 * 12.0, y - 2.0, 9.0, 9.0), 2.5, if k == 0 { accent } else { smooth_core::color::Color::WHITE.alpha(0.85) }));
        }
        Model::Console => {
            ui.p.fill(rect(pic.x + 10.0, y - 8.0, pic.w - 20.0, 18.0), 6.0, glass);
            ui.p.fill(rect(pic.x + 17.0, y - 3.0, 18.0, 4.0), 2.0, accent);
            dots(pic.cx() - 11.0, y + 1.0);
        }
        Model::Canto => {
            ui.p.fill(rect(pic.x, pic.bottom() - 27.0, 62.0, 27.0), 9.0, glass);
            ui.p.fill(rect(pic.x + 9.0, pic.bottom() - 21.0, 18.0, 4.0), 2.0, accent);
            dots(pic.x + 11.0, pic.bottom() - 9.0);
        }
        m if m.drawn() && !matches!(m, Model::Degrau | Model::Moldura) => {
            // The real thing, only smaller.
            const WIDE: f32 = 560.0;
            let k = pic.w / WIDE;
            let s = match m {
                Model::Gotas | Model::Ingresso => [(74.0, 196.0), (262.0, 336.0), (402.0, 486.0)],
                _ => [(18.0, 128.0), (232.0, 328.0), (442.0, 542.0)],
            };
            let put = |x: f32, y: f32| (pic.x + (x * k).clamp(0.5, pic.w - 0.5), pic.bottom() - ((112.0 - y) * k).clamp(0.5, pic.h));
            let v: Vec<Vec<smooth_compose::Pen>> = crate::layout::trio(m, s, WIDE)
                .into_iter()
                .map(|o| {
                    o.into_iter()
                        .map(|p| match p {
                            smooth_compose::Pen::Line(x, y) => {
                                let a = put(x, y);
                                smooth_compose::Pen::Line(a.0, a.1)
                            }
                            smooth_compose::Pen::Curve(a, b, c, d, x, y) => {
                                let (p, q, r) = (put(a, b), put(c, d), put(x, y));
                                smooth_compose::Pen::Curve(p.0, p.1, q.0, q.1, r.0, r.1)
                            }
                        })
                        .collect()
                })
                .collect();
            let v: Vec<_> = v.iter().map(|o| o.as_slice()).collect();
            ui.p.outline(&v, if m == Model::Contorno { glass.alpha(0.35) } else { glass }, if m == Model::Contorno { accent } else { glass }, if m == Model::Contorno { 1.4 } else { 0.5 });
            let up = match m {
                Model::Gotas | Model::Contorno | Model::Nuvem | Model::Hexagono | Model::Ingresso => 34.0,
                _ => 29.0,
            } * k;
            dots(pic.x + (s[0].0 + 14.0) * k, pic.bottom() - up);
            let q = rect(pic.x + s[1].0 * k, pic.bottom() - if m == Model::Berco { 80.0 } else { 40.0 } * k, (s[1].1 - s[1].0) * k, 9.0);
            if m == Model::Berco {
                ui.p.fill(rect(q.x, q.y - 1.0, q.w, 12.0), 6.0, glass);
            }
            ui.p.fill(rect(q.cx() - 8.0, q.cy() - 1.0, 16.0, 3.0), 1.5, accent);
        }
        Model::Sobrado => {
            ui.p.fill(rect(pic.cx() - 38.0, y - 17.0, 76.0, 26.0), 7.0, glass);
            ui.p.fill(rect(pic.cx() - 30.0, y - 11.0, 20.0, 4.0), 2.0, accent);
            ui.p.fill(rect(pic.cx() + 12.0, y - 11.0, 18.0, 4.0), 2.0, smooth_core::color::Color::WHITE.alpha(0.6));
            dots(pic.cx() - 11.0, y + 1.0);
        }
        Model::Trilho => {
            ui.p.fill(rect(pic.x, y + 3.5, pic.w, 1.2), 0.0, accent.alpha(0.8));
            for (x, w) in ends {
                ui.p.fill(rect(x, y, w, 8.0), 4.0, glass);
            }
            dots(pic.x + 14.0, y + 4.0);
        }
        Model::Letras => {
            let ink = smooth_core::color::Color::WHITE.alpha(0.75);
            ui.p.fill(rect(pic.x + 10.0, y - 3.0, pic.w - 20.0, 1.0), 0.0, ink.alpha(0.4));
            (0..4).for_each(|k| ui.p.fill(rect(pic.x + 12.0 + k as f32 * 21.0, y + 4.0, 15.0, 2.5), 1.0, if k == 0 { accent } else { ink }));
        }
        _ => {
            for (x, w) in ends {
                ui.p.fill(rect(x, y, w, 8.0), if m == Model::Blocos { 1.5 } else { 4.0 }, glass);
            }
            let x = if m == Model::Central { pic.cx() - 11.0 } else { pic.x + 14.0 };
            dots(x, y + 4.0);
        }
    }
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    /// A button, and another one that takes the thing off the list.
    fn pair(&mut self, title: &str, sub: &str, label: &str, act: Act, drop: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w + 40.0) {
            self.ui.icon_button(rect(q.right() - 32.0, q.cy() - 16.0, 32.0, 32.0), g::DELETE, "Apagar", drop).detail = title.into();
            self.ui.button(rect(q.right() - 40.0 - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail = title.into();
        }
    }
    /// Only to be read.
    fn line(&mut self, title: &str, sub: &str) {
        self.card(title, sub, 0.0);
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    /// The models of the bar, to choose from by their looks.
    fn models(&mut self) {
        let cols = crate::frame::even(self.a.w, 114.0, MODELS.len()).max(3);
        const GAP: f32 = 10.0;
        let w = (self.a.w - GAP * (cols - 1) as f32) / cols as f32;
        let tall = (w * 0.5).round();
        for chunk in MODELS.chunks(cols) {
            let line = self.a.cut_top(tall + 32.0);
            if self.dry {
                continue;
            }
            let c = self.ui.c;
            for (k, (m, name, sub)) in chunk.iter().enumerate() {
                let on = self.ui.st.cfg.bar.model == *m;
                let r = rect(line.x + k as f32 * (w + GAP), line.y, w, tall + 24.0);
                let to = *m;
                let s = self.ui.spot(r, name, 12.0, Act::Set(Rc::new(move |c: &mut Config| c.bar.model = to)));
                s.role = Role::Radio(on);
                s.detail = sub.to_string();
                s.tip = Some(sub.to_string());
                let pic = rect(r.x, r.y, w, tall);
                small(self.ui, pic, *m);
                if on {
                    self.ui.p.stroke(pic, 12.0, 2.5, c.accent);
                }
                self.ui.center(name, rect(r.x, pic.bottom() + 4.0, w, 18.0), 12.0, 600, if on { c.accent } else { c.text });
            }
        }
    }
    /// What the bar looks like now, and the three parts of its page.
    fn bar_head(&mut self) {
        let top = self.a.cut_top(76.0);
        let tabs = self.a.cut_top(48.0).cut_top(38.0);
        if self.dry {
            return;
        }
        let (st, c) = (self.ui.st, self.ui.c);
        let b = &st.cfg.bar;
        self.ui.card(rect(top.x, top.y, top.w, 66.0));
        let pic = rect(top.x + 8.0, top.y + 8.0, 114.0, 50.0);
        small(self.ui, pic, b.model);
        let (name, sub) = MODELS.iter().find(|m| m.0 == b.model).map_or(("", ""), |m| (m.1, m.2));
        // The signs at the right end, as large as they are on the bar.
        let mut x = top.right() - 18.0;
        let mid = top.y + 33.0;
        if let Some(charge) = &st.battery {
            let w = super::battery::width(20.0, charge, st.mode, b.battery);
            super::battery::draw(self.ui, rect(x - w, mid - 14.0, w, 28.0), 20.0, charge, st.mode, b.battery);
            x -= w + 14.0;
        }
        super::bar::sound_sign(self.ui, rect(x - 24.0, mid - 14.0, 24.0, 28.0), 20.0);
        super::bar::net_sign(self.ui, rect(x - 62.0, mid - 14.0, 24.0, 28.0), 20.0);
        let text = rect(pic.right() + 14.0, top.y + 13.0, x - 74.0 - pic.right() - 14.0, 20.0);
        self.ui.text(name, text, 14.5, 600, c.text);
        self.ui.text(sub, rect(text.x, text.y + 21.0, text.w, 18.0), 12.0, 400, c.dim);
        let at = st.shelf;
        let items: Vec<_> = [("Modelo", Shelf::Models), ("Ícones", Shelf::Signs), ("Ajustes", Shelf::Rest)].map(|(n, s)| (n.to_string(), at == s, Act::Shelf(s))).into();
        self.ui.segments(tabs, &items);
    }
    /// The models of the quick settings.
    /// Small pictures to choose from, each drawn as it would be now.
    fn tiles(&mut self, least: f32, all: &[(&str, bool, Change)], draw: &dyn Fn(&mut Ui, Rect, usize)) {
        let all: Vec<_> = all.iter().map(|(n, on, to)| (*n, *on, Act::Set(to.clone()))).collect();
        self.grid(least, 44.0, &all, draw);
    }
    /// `high`: the pictures.
    fn grid(&mut self, least: f32, high: f32, all: &[(&str, bool, Act)], draw: &dyn Fn(&mut Ui, Rect, usize)) {
        let cols = crate::frame::even(self.a.w, least, all.len()).max(3);
        const GAP: f32 = 8.0;
        let w = (self.a.w - GAP * (cols - 1) as f32) / cols as f32;
        for (row, chunk) in all.chunks(cols).enumerate() {
            let line = self.a.cut_top(high + 28.0);
            if self.dry {
                continue;
            }
            let c = self.ui.c;
            for (n, (name, on, to)) in chunk.iter().enumerate() {
                let r = rect(line.x + n as f32 * (w + GAP), line.y, w, high + 22.0);
                self.ui.spot(r, name, 12.0, to.clone()).role = Role::Radio(*on);
                let pic = rect(r.x, r.y, w, high);
                self.ui.card(pic);
                draw(self.ui, pic, row * cols + n);
                if *on {
                    self.ui.p.stroke(pic, 16.0, 2.2, c.accent);
                }
                self.ui.center(name, rect(r.x, pic.bottom() + 4.0, w, 16.0), 11.5, 600, if *on { c.accent } else { c.text });
            }
        }
    }
    /// How windows come and go, and how things are taken in. A click chooses and shows it.
    fn camo(&mut self) {
        use smooth_core::color::{rgb, Color, Palette};
        use smooth_core::config::{Dye, Follow};
        const BY: [(Follow, &str); 4] = [(Follow::App, "App aberto"), (Follow::Musica, "Música"), (Follow::Hora, "Hora do dia"), (Follow::Tudo, "Tudo junto")];
        const DYE: [(Dye, &str); 3] = [(Dye::Detalhe, "Só detalhes"), (Dye::Suave, "Suave"), (Dye::Forte, "Forte")];
        let st = self.ui.st;
        let k = &st.cfg.look.camo;
        let now = match &st.camo {
            Some((_, from)) if !from.is_empty() => format!("Agora: {from}"),
            _ if k.on => "Agora: cores do tema".into(),
            _ => "A barra, os widgets e as pastas mudam de cor sozinhos".into(),
        };
        self.toggle("Ligar o Modo Camaleão", &now, k.on, |c| c.look.camo.on ^= true);
        self.section("De onde vem a cor");
        let all: Vec<_> = BY.iter().map(|&(b, name)| (name, k.by == b, Rc::new(move |c: &mut Config| (c.look.camo.by, c.look.camo.on) = (b, true)) as Change)).collect();
        // A small screen in some of the colours it may take.
        let sketch = |ui: &mut Ui, r: Rect, colours: &[u32], dye: Dye, dark: bool| {
            let n = colours.len() as f32;
            let w = (r.w - 24.0 - 6.0 * (n - 1.0)) / n;
            for (i, c) in colours.iter().enumerate() {
                let c = smooth_core::color::vivid(rgb(*c));
                let mut p = Palette::new(dark, c, 0.62);
                smooth_core::camo::dye(&mut p, c, dye);
                let q = rect(r.x + 12.0 + i as f32 * (w + 6.0), r.cy() - 11.0, w, 22.0);
                ui.p.fill(q, 8.0, p.tint.0.alpha(1.0));
                ui.p.stroke(q, 8.0, 1.0, Color::WHITE.alpha(0.16));
                ui.p.fill(rect(q.x + 6.0, q.cy() - 4.0, 8.0, 8.0), 4.0, p.accent);
                if w > 34.0 {
                    ui.p.fill(rect(q.x + 19.0, q.cy() - 1.5, w - 27.0, 3.0), 1.5, p.text.alpha(0.7));
                }
            }
        };
        let (dark, dye) = (st.pal.dark, k.dye);
        self.tiles(150.0, &all, &|ui, r, n| {
            let c: &[u32] = [&[0x2f7df0, 0x1f9d5b, 0xe0702a][..], &[0xf0476c, 0x36bccb, 0x56b36d], &[0xe879a8, 0x3f8ff0, 0xf0704a], &[0x7d5cf0, 0xf0476c, 0x4fb3e8]][n];
            sketch(ui, r, c, dye, dark)
        });
        self.note(match k.by {
            Follow::App => "A cor sai do ícone do app que está na frente. Ícones em preto e branco deixam as cores do tema.",
            Follow::Musica => "A cor sai da capa do que está tocando. Sem música, ou sem capa, voltam as cores do tema.",
            Follow::Hora => "A cor muda aos poucos: rosa de manhã, azul à tarde, laranja no fim do dia e violeta à noite.",
            Follow::Tudo => "Com música tocando, vale a capa. Sem música, vale o app. Na área de trabalho vazia, vale a hora.",
        });
        if k.by == Follow::Hora {
            self.toggle("Trocar também o papel de parede", "Quatro fundos ao longo do dia. Ao desligar, o seu volta", k.walls, |c| c.look.camo.walls ^= true);
        }
        self.section("Quanta cor");
        let all: Vec<_> = DYE.iter().map(|&(d, name)| (name, k.dye == d, Rc::new(move |c: &mut Config| c.look.camo.dye = d) as Change)).collect();
        let c = st.camo.as_ref().map_or(0x2f7df0, |c| u32::from_str_radix(c.0.hex().trim_start_matches('#'), 16).unwrap_or(0x2f7df0));
        self.tiles(150.0, &all, &|ui, r, n| sketch(ui, r, &[c], DYE[n].0, dark));
        self.note("O texto continua fácil de ler em qualquer cor. O tema escolhido fica guardado e volta quando você desliga.");
    }
    fn effects(&mut self) {
        use crate::state::Fx;
        use smooth_core::config::{Catch, Dust, Effect};
        const ALL: [(Effect, &str); 14] = [
            (Effect::Poeira, "Poeira"),
            (Effect::Genio, "Gênio"),
            (Effect::Liquido, "Líquido"),
            (Effect::Zoom, "Zoom"),
            (Effect::Estilhacos, "Estilhaços"),
            (Effect::Pixels, "Pixels"),
            (Effect::Persiana, "Persiana"),
            (Effect::Giro, "Giro"),
            (Effect::Redemoinho, "Redemoinho"),
            (Effect::Tv, "TV antiga"),
            (Effect::Cortina, "Cortina"),
            (Effect::Simbionte, "Simbionte"),
            (Effect::Tinta, "Tinta"),
            (Effect::Nenhum, "Sem efeito"),
        ];
        const TAKE: [(Catch, &str); 10] = [
            (Catch::Liquido, "Líquido"),
            (Catch::Bolha, "Bolha"),
            (Catch::Boca, "Boca"),
            (Catch::Dedos, "Dedos"),
            (Catch::Ondas, "Ondas"),
            (Catch::Colina, "Colina"),
            (Catch::Elastico, "Elástico"),
            (Catch::Simbionte, "Simbionte"),
            (Catch::Espinhos, "Espinhos"),
            (Catch::Nenhum, "Sem efeito"),
        ];
        let l = self.ui.st.cfg.look.clone();
        self.note("Um clique escolhe o efeito e mostra como fica.");
        let three: [(&str, Effect, fn(Effect) -> Fx, bool); 3] = [("Abrir programas", l.fx_open, Fx::Open, true), ("Minimizar", l.fx_away, Fx::Away, true), ("Fechar", l.fx_close, Fx::Close, false)];
        for (title, now, to, into) in three {
            self.section(title);
            let all: Vec<_> = ALL.iter().map(|(e, name)| (*name, now == *e, Act::Fx(to(*e)))).collect();
            self.grid(100.0, 66.0, &all, &|ui, r, n| {
                let b = shown(ui, Some(ALL[n].0), None, into);
                ui.p.image(&b, r.center(110.0, 66.0), 0.0, 1.0);
            });
        }
        self.section("Arrastar para uma pasta ou para a barra");
        self.note("Ao chegar perto, a pasta ou a barra puxa o app para dentro. Solte um app na barra para ele ficar lá, ou puxe um da barra para uma pasta.");
        self.a.cut_top(4.0);
        let all: Vec<_> = TAKE.iter().map(|(e, name)| (*name, l.catch == *e, Act::Fx(Fx::Catch(*e)))).collect();
        self.grid(150.0, 84.0, &all, &|ui, r, n| {
            let b = shown(ui, None, Some(TAKE[n].0), false);
            ui.p.image(&b, r.center(140.0, 84.0), 0.0, 1.0);
        });
        self.section("Onde usar");
        self.pick("Efeitos ao abrir e fechar", "Escolha se valem também para o menu Iniciar e os painéis", &[
            ("Tudo", l.dust == Dust::Tudo, Rc::new(|c: &mut Config| c.look.dust = Dust::Tudo) as Change),
            ("Só janelas", l.dust == Dust::Janelas, Rc::new(|c: &mut Config| c.look.dust = Dust::Janelas) as Change),
            ("Nada", l.dust == Dust::Nada, Rc::new(|c: &mut Config| c.look.dust = Dust::Nada) as Change),
        ]);
    }
    /// The drawer at the side: what calls it, how it looks, what is in it.
    fn drawer(&mut self) {
        let st = self.ui.st;
        let d = &st.cfg.drawer;
        self.toggle("Gaveta lateral", "Encoste o mouse na borda da tela e espere um instante: seus apps aparecem", d.on, |c| c.drawer.on ^= true);
        if !d.on {
            return;
        }
        self.section("Estilo");
        const LOOKS: [(Tray, &str); 10] = [
            (Tray::Gaveta, "Gaveta"),
            (Tray::Pilula, "Pílula"),
            (Tray::Colada, "Colada"),
            (Tray::Grade, "Grade"),
            (Tray::Lista, "Lista"),
            (Tray::Nomes, "Só nomes"),
            (Tray::Bolhas, "Bolhas"),
            (Tray::Leque, "Leque"),
            (Tray::Onda, "Onda"),
            (Tray::Colmeia, "Colmeia"),
        ];
        let all: Vec<_> = LOOKS.iter().map(|(t, name)| (*name, d.look == *t, { let t = *t; Act::Set(Rc::new(move |c: &mut Config| c.drawer.look = t)) })).collect();
        self.grid(118.0, 150.0, &all, &|ui, r, n| super::drawer::small(ui, r, LOOKS[n].0));
        if let Some(q) = self.row("Transparência", "Quanto do fundo aparece através dela", 270.0) {
            let v = d.clear / Drawer::CLEAREST;
            let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
            self.ui.slider(r, v, None, "Transparência", Slide::Clear);
            let c = self.ui.c;
            self.ui.right(&format!("{:.0}%", v * 100.0), rect(r.x - 52.0, r.y, 42.0, r.h), 12.5, 600, c.dim);
        }
        self.toggle("Usar efeitos de abrir e fechar", "Os mesmos escolhidos na página Efeitos. Desligado, a gaveta só desliza", d.fx, |c| c.drawer.fx ^= true);
        self.button("Ver como ficou", "Abre a gaveta por alguns segundos", "Abrir", Act::Open(What::Drawer));
        self.section("Onde e quando");
        self.pick("Lado", "", picks!(d.left, drawer.left; "Esquerda" => true, "Direita" => false));
        self.pick("Parte da borda", "Onde o mouse precisa parar", picks!(d.reach, drawer.reach; "Em cima" => Reach::Cima, "No meio" => Reach::Meio, "Embaixo" => Reach::Baixo, "Toda" => Reach::Toda));
        self.pick("Tempo parado", "", picks!(d.patience, drawer.patience; "Curto" => Patience::Rapida, "Médio" => Patience::Normal, "Longo" => Patience::Calma));
        self.toggle("Aparecer em tela cheia", "Também por cima de vídeos, apresentações e apps em tela cheia. Em jogos, não", d.full, |c| c.drawer.full ^= true);
        self.note("Se ela abrir sem querer ao usar a barra de rolagem, escolha outra parte da borda ou um tempo maior.");
        self.section("Apps");
        self.toggle("Mostrar os que estão abertos", "Aparecem embaixo dos seus, até cinco", d.open, |c| c.drawer.open ^= true);
        self.note("Clique para pôr ou tirar. Também dá para arrastar um app ou arquivo até a borda, e puxar para fora para tirar.");
        self.a.cut_top(4.0);
        let now = super::drawer::items(st);
        // Those in it first, in their order.
        let ids: Vec<&String> = now.iter().chain(st.apps.iter().map(|a| &a.id).filter(|i| !now.contains(i))).collect();
        const GAP: f32 = 8.0;
        let cols = crate::frame::columns(self.a.w, 200.0).max(2);
        let w = (self.a.w - GAP * (cols - 1) as f32) / cols as f32;
        for row in ids.chunks(cols) {
            let line = self.a.cut_top(48.0);
            if self.dry {
                continue;
            }
            let c = self.ui.c;
            for (k, id) in row.iter().enumerate() {
                let r = rect(line.x + k as f32 * (w + GAP), line.y, w, 42.0);
                let on = now.contains(id);
                let (it, had) = (id.to_string(), now.clone());
                let act = Act::Set(Rc::new(move |c: &mut Config| if on { c.drawer.take(&had, &it) } else { c.drawer.put(&had, &it, None) }));
                let name = st.app_name(id);
                self.ui.p.fill(r, 13.0, c.card);
                if on {
                    self.ui.p.stroke(r, 13.0, 1.6, c.accent);
                }
                self.ui.spot(r, &name, 13.0, act).role = Role::Toggle(on);
                if self.ui.p.sees(r) {
                    super::folder::icon(self.ui, id, rect(r.x + 10.0, r.cy() - 13.0, 26.0, 26.0));
                }
                self.ui.text(&name, rect(r.x + 46.0, r.y, r.w - 78.0, r.h), 12.5, if on { 600 } else { 400 }, c.text);
                self.ui.p.icon(if on { g::CHECK } else { g::ADD }, rect(r.right() - 30.0, r.y, 20.0, r.h), 11.0, if on { c.accent } else { c.faint });
            }
        }
    }
    /// What takes up memory without being used.
    fn memory(&mut self) {
        use smooth_core::memory::{size, Group};
        let st = self.ui.st;
        let m = &st.memory;
        let line = self.a.cut_top(86.0);
        if !self.dry {
            let c = self.ui.c;
            let r = rect(line.x, line.y, line.w, 78.0);
            self.ui.card(r);
            let q = r.inset(18.0, 14.0);
            let part = if m.total > 0 { m.used as f32 / m.total as f32 } else { 0.0 };
            let title = if m.total == 0 { "Medindo…".to_string() } else { format!("{} de {} em uso", size(m.used), size(m.total)) };
            self.ui.text(&title, rect(q.x, q.y, q.w - 130.0, 22.0), 16.0, 600, c.text);
            let b = rect(q.x, q.bottom() - 12.0, q.w, 8.0);
            self.ui.p.fill(b, 4.0, c.track);
            self.ui.p.fill(rect(b.x, b.y, (b.w * part).max(8.0), b.h), 4.0, if part > 0.9 { c.bad } else { c.accent });
            self.ui.button(rect(q.right() - 110.0, q.y - 4.0, 110.0, 30.0), None, if m.busy { "Medindo…" } else { "Atualizar" }, Kind::Normal, Act::MemoryLook);
        }
        let of = |g: Group| m.list.iter().filter(move |p| p.group() == g);
        let going = |exe: &str| m.going.iter().any(|g| g.0 == exe);
        if of(Group::Hung).next().is_some() {
            self.section("Não estão respondendo");
            for p in of(Group::Hung) {
                let sure = m.sure == p.exe;
                self.button(&format!("{}  ·  {}", p.name, size(p.memory)), if sure { "O que não foi salvo nele se perde" } else { "Travou. Espere um pouco antes de encerrar" }, if sure { "Encerrar mesmo" } else { "Encerrar" }, Act::MemoryEnd(p.exe.clone()));
            }
        }
        self.section("Abertos e parados");
        let n = of(Group::Idle).count();
        if n == 0 {
            self.note(if m.total == 0 { "Um instante…" } else { "Nenhum. Aparecem aqui os programas grandes que você não usa há mais de 20 minutos." });
        }
        if n > 1 {
            let all: u64 = of(Group::Idle).map(|p| p.memory).sum();
            self.button(&format!("Fechar os {n} de uma vez"), "Quem tiver algo sem salvar pergunta antes", &if m.sure == "*" { "Clique para confirmar".to_string() } else { format!("Liberar {}", size(all)) }, Act::MemoryIdle);
        }
        for p in of(Group::Idle) {
            let sub = format!("Sem uso há {}{}", smooth_core::i18n::span(p.idle), if p.windows > 1 { format!("  ·  {} janelas", p.windows) } else { String::new() });
            self.button(&format!("{}  ·  {}", p.name, size(p.memory)), &sub, if going(&p.exe) { "Fechando…" } else { "Fechar" }, Act::MemoryClose(p.exe.clone()));
        }
        if of(Group::Open).next().is_some() {
            self.section("Em uso");
            for p in of(Group::Open).take(8) {
                let sub = match () {
                    _ if p.busy => "Na frente agora, ou tocando algo".to_string(),
                    _ if p.cpu >= 0.05 => format!("Trabalhando: {:.0}% do processador", p.cpu * 100.0),
                    _ if p.windows > 1 => format!("{} janelas", p.windows),
                    _ => "Usado há pouco".into(),
                };
                self.button(&format!("{}  ·  {}", p.name, size(p.memory)), &sub, if going(&p.exe) { "Fechando…" } else { "Fechar" }, Act::MemoryClose(p.exe.clone()));
            }
        }
        if of(Group::Back).next().is_some() {
            self.section("Rodando sem janela");
            self.note("Podem estar sincronizando arquivos, esperando mensagens ou cuidando de um aparelho. Encerre só o que você conhece.");
            for p in of(Group::Back).take(12) {
                let sure = m.sure == p.exe;
                let file = p.exe.rsplit('\\').next().unwrap_or(&p.exe);
                self.button(&format!("{}  ·  {}", p.name, size(p.memory)), if sure { "Fecha na hora, sem salvar. Ele pode voltar sozinho" } else { file }, if sure { "Encerrar mesmo" } else { "Encerrar" }, Act::MemoryEnd(p.exe.clone()));
            }
        }
        self.section("Para o PC ligar mais leve");
        self.button("Programas que abrem com o Windows", "Desligue os que você não usa todo dia. Costuma ajudar mais do que fechar depois", "Escolher", Act::Url("ms-settings:startupapps".into()));
        self.button("Gerenciador de Tarefas", "Tudo o que está rodando, em detalhes", "Abrir", Act::Url("taskmgr.exe".into()));
        self.toggle("Avisar quando a memória estiver quase cheia", "No máximo uma vez a cada duas horas, e nunca durante jogos", st.cfg.general.full_alert, |c| c.general.full_alert ^= true);
        self.note("O que é do Windows não aparece nesta lista. Memória ocupada não é problema por si só: o PC só fica lento quando ela enche.");
    }
    /// What happens in each corner of the screen.
    fn corners(&mut self) {
        use smooth_core::config::{Corner, Spot};
        const NAMES: [&str; 4] = ["Superior esquerdo", "Superior direito", "Inferior esquerdo", "Inferior direito"];
        const DOES: [(Corner, &str, char); 12] = [
            (Corner::Nada, "Nada", g::CLOSE),
            (Corner::Mapa, "Mapa", g::WINDOW),
            (Corner::Arquivos, "Arquivos", g::FOLDER),
            (Corner::Tela, "Mostrar a tela", g::SCREEN),
            (Corner::Iniciar, "Menu Iniciar", g::HOME),
            (Corner::Continuar, "Continuar", g::BACK),
            (Corner::Print, "Capturar tela", g::CAMERA),
            (Corner::Texto, "Copiar texto", g::TEXT),
            (Corner::Gravar, "Gravar a tela", g::CAST),
            (Corner::Copiados, "Copiados", g::STASH),
            (Corner::Musica, "Tocar ou pausar", g::PLAY),
            (Corner::Bloquear, "Bloquear o PC", g::LOCK),
        ];
        let st = self.ui.st;
        let n = st.corner as usize & 3;
        let now = st.cfg.general.corners[n];
        let spot = if now == Corner::Atalho { Spot::of(&st.cfg.general.spots[n]) } else { Spot::Nothing };
        self.note("Encoste o mouse no canto e espere um instante. Não funciona em tela cheia nem em jogos.");
        self.a.cut_top(4.0);
        let all: Vec<_> = (0..4).map(|k| (NAMES[k], k == n, Act::Corner(k as u8))).collect();
        self.grid(130.0, 76.0, &all, &|ui, r, k| {
            let c = ui.c;
            // A small screen, with the corner it is about.
            let s = rect(r.cx() - 27.0, r.y + 11.0, 54.0, 32.0);
            ui.p.stroke(s, 6.0, 1.4, c.faint);
            let (x, y) = (if k % 2 == 0 { s.x + 4.0 } else { s.right() - 16.0 }, if k < 2 { s.y + 4.0 } else { s.bottom() - 14.0 });
            ui.p.fill(rect(x, y, 12.0, 10.0), 3.0, c.accent);
            ui.center(&ui.st.corner_does(k), rect(r.x + 8.0, r.bottom() - 26.0, r.w - 16.0, 18.0), 11.5, 500, c.dim);
        });
        self.section(&format!("Canto {}", NAMES[n].to_lowercase()));
        let all: Vec<_> = DOES.iter().map(|&(to, name, _)| (name, now == to, Act::Set(Rc::new(move |c: &mut Config| c.general.corners[n] = to)))).collect();
        self.grid(118.0, 44.0, &all, &|ui, r, k| ui.p.icon(DOES[k].2, r, 18.0, if DOES[k].0 == now { ui.c.accent } else { ui.c.text }));
        self.section("Ou uma função do Windows");
        let has = if let Spot::System(k) = spot { k } else { "" };
        let all: Vec<_> = WINDOWS.iter().map(|w| (w.1, has == w.0, Act::Set(Rc::new(move |c: &mut Config| (c.general.corners[n], c.general.spots[n]) = (Corner::Atalho, format!("win:{}", w.0)))))).collect();
        self.grid(118.0, 44.0, &all, &|ui, r, k| ui.p.icon(WINDOWS[k].2, r, 18.0, if WINDOWS[k].0 == has { ui.c.accent } else { ui.c.text }));
        self.section("Ou um atalho seu");
        let it = st.corner_does(n);
        let on = st.recording == Some(Shortcut::Corner);
        let words = if on { "Aperte as teclas…  Esc cancela" } else { "Escolher" };
        self.button("Combinação de teclas", &if let Spot::Keys(_) = spot { format!("Agora: {it}") } else { "Vai para o programa que estiver na frente. Ex.: Ctrl+Shift+T".into() }, words, Act::Record(Shortcut::Corner));
        self.field("Site", "Enter para guardar", Field::Site, "youtube.com");
        let file = matches!(spot, Spot::File(_));
        self.button("Arquivo ou programa", &if file { format!("Agora: {it}") } else { "Qualquer coisa que abra com dois cliques".into() }, "Escolher", Act::CornerFile(n as u8, false));
        self.button("Pasta", "", "Escolher", Act::CornerFile(n as u8, true));
        self.section("Ou um app");
        self.note("Se ele já estiver aberto, o canto traz a janela para a frente.");
        self.a.cut_top(4.0);
        let mine = if let Spot::App(id) = spot { Some(id) } else { None };
        const GAP: f32 = 8.0;
        let cols = crate::frame::columns(self.a.w, 200.0).max(2);
        let w = (self.a.w - GAP * (cols - 1) as f32) / cols as f32;
        for row in st.apps.chunks(cols) {
            let line = self.a.cut_top(48.0);
            if self.dry {
                continue;
            }
            let c = self.ui.c;
            for (k, a) in row.iter().enumerate() {
                let r = rect(line.x + k as f32 * (w + GAP), line.y, w, 42.0);
                let on = mine == Some(a.id.as_str());
                let id = a.id.clone();
                let act = Act::Set(Rc::new(move |c: &mut Config| (c.general.corners[n], c.general.spots[n]) = (Corner::Atalho, id.clone())));
                self.ui.p.fill(r, 13.0, c.card);
                if on {
                    self.ui.p.stroke(r, 13.0, 1.6, c.accent);
                }
                self.ui.spot(r, &a.name, 13.0, act).role = Role::Radio(on);
                if self.ui.p.sees(r) {
                    super::folder::icon(self.ui, &a.id, rect(r.x + 10.0, r.cy() - 13.0, 26.0, 26.0));
                }
                self.ui.text(&a.name, rect(r.x + 46.0, r.y, r.w - 78.0, r.h), 12.5, if on { 600 } else { 400 }, c.text);
                if on {
                    self.ui.p.icon(g::CHECK, rect(r.right() - 30.0, r.y, 20.0, r.h), 11.0, c.accent);
                }
            }
        }
    }
    /// The user's own pictures for the desktop: one to look for more, then those there are, to the end of the line.
    fn walls(&mut self) {
        use smooth_core::config::Fit;
        let st = self.ui.st;
        let l = &st.cfg.look;
        self.section("Papel de parede");
        const GAP: f32 = 14.0;
        let cols = crate::frame::even(self.a.w, 204.0, crate::themes::ALL.len()).max(2);
        let w = (self.a.w - GAP * (cols - 1) as f32) / cols as f32;
        let tall = (w * 9.0 / 16.0).round();
        let line = self.a.cut_top(tall + 16.0);
        if !self.dry {
            let c = self.ui.c;
            let r = rect(line.x, line.y, w, tall);
            self.ui.p.fill(r, 14.0, c.card);
            self.ui.p.stroke(r, 14.0, 1.2, c.accent.alpha(0.55));
            self.ui.p.icon(g::ADD, rect(r.x, r.cy() - 26.0, r.w, 28.0), 22.0, c.accent);
            self.ui.center("Escolher uma foto", rect(r.x, r.cy() + 8.0, r.w, 18.0), 12.5, 600, c.text);
            self.ui.spot(r, "Escolher uma foto do computador", 14.0, Act::WallFind);
            let ours = crate::themes::folder().to_string_lossy().to_lowercase();
            let others = st.wallpapers.iter().filter(|p| !l.walls.contains(p) && !p.to_lowercase().starts_with(&ours));
            for (n, p) in l.walls.iter().chain(others).take(cols - 1).enumerate() {
                let r = rect(line.x + (n + 1) as f32 * (w + GAP), line.y, w, tall);
                self.ui.p.fill(r, 14.0, c.card);
                if self.ui.p.sees(r) {
                    if let Some(b) = st.icon(&format!("wall:{p}")) {
                        self.ui.p.image(&b, r, 14.0, 1.0);
                    }
                }
                let name = smooth_platform::util::file_stem(p);
                let s = self.ui.spot(r, &name, 14.0, Act::WallTake(p.clone()));
                s.tip = Some(name.clone());
            }
        }
        let fits = [("Preencher", Fit::Preencher), ("Inteira", Fit::Inteira), ("Esticar", Fit::Esticar), ("Centro", Fit::Centro)].map(|(n, f)| (n.to_string(), l.fit == f, Act::WallFit(f)));
        self.choose("Encaixe da foto", "Como ela ocupa a tela", &fits);
        self.toggle("Usar as cores da foto", "Botões e destaques pegam a cor do papel de parede", l.accent.is_empty(), |c| {
            // Without it the theme has its own colour again.
            let own = crate::themes::ALL.iter().find(|l| l.id == c.look.gallery).map_or("#e8cda6", |l| l.accent);
            c.look.accent = if c.look.accent.is_empty() { own.into() } else { String::new() };
        });
        self.toggle("Manter minha foto ao trocar de tema", "O tema muda as cores e a barra, e o fundo continua o mesmo", l.keep_wall, |c| c.look.keep_wall ^= true);
    }
    fn icons(&mut self) {
        use super::{bar, battery, signals};
        let st = self.ui.st;
        let b = &st.cfg.bar;
        // On a cable, or without a connection, an example says more.
        let bars = if st.net.online && st.net.wireless { st.net.bars } else { 3 };
        let (gl, loud) = (g::WIFI[bars.min(4) as usize], bar::volume_glyph(st));
        self.section("Conjuntos prontos");
        let all: Vec<_> = SETS
            .iter()
            .map(|&(name, w, l, k, t)| {
                let on = (b.wifi, b.volume, b.tinted) == (w, l, t) && (b.battery == k || st.battery.is_none());
                (name, on, Rc::new(move |c: &mut Config| (c.bar.wifi, c.bar.volume, c.bar.battery, c.bar.tinted) = (w, l, k, t)) as Change)
            })
            .collect();
        self.tiles(130.0, &all, &|ui, r, n| {
            let (_, w, l, k, t) = SETS[n];
            let last = |h: f32| st.battery.as_ref().map_or(0.0, |b| battery::width(h, b, st.mode, k) + 11.0);
            // As large as there is room for, with some air at both ends.
            let h = (17.0 * (r.w - 20.0) / (47.0 + last(17.0))).min(17.0);
            let last = last(h);
            let mut x = r.cx() - (47.0 + last) / 2.0;
            signals::net(ui, rect(x, r.y, 18.0, r.h), h, Some(bars), gl, w, t);
            x += 29.0;
            signals::sound(ui, rect(x, r.y, 18.0, r.h), h, st.sound.volume, st.sound.muted, loud, l, t);
            if let Some(charge) = &st.battery {
                battery::draw(ui, rect(x + 29.0, r.y, last - 11.0, r.h), h, charge, st.mode, k);
            }
        });
        if let Some(charge) = &st.battery {
            self.section("Bateria");
            let all: Vec<_> = battery::ALL.iter().map(|(k, name)| (*name, b.battery == *k, { let k = *k; Rc::new(move |c: &mut Config| c.bar.battery = k) as Change })).collect();
            self.tiles(68.0, &all, &|ui, r, n| {
                let k = battery::ALL[n].0;
                battery::draw(ui, r, (19.0 * (r.w - 12.0) / battery::width(19.0, charge, st.mode, k)).min(19.0), charge, st.mode, k)
            });
        }
        self.section("Wi-Fi");
        let all: Vec<_> = signals::NET.iter().map(|(k, name)| (*name, b.wifi == *k, { let k = *k; Rc::new(move |c: &mut Config| c.bar.wifi = k) as Change })).collect();
        self.tiles(68.0, &all, &|ui, r, n| signals::net(ui, r, 21.0, Some(bars), gl, signals::NET[n].0, b.tinted));
        if st.net.online && !st.net.wireless {
            self.note("Este PC está no cabo de rede. O desenho aparece quando ele usar o Wi-Fi.");
        }
        self.section("Volume");
        let all: Vec<_> = signals::SOUND.iter().map(|(k, name)| (*name, b.volume == *k, { let k = *k; Rc::new(move |c: &mut Config| c.bar.volume = k) as Change })).collect();
        self.tiles(68.0, &all, &|ui, r, n| signals::sound(ui, r, 21.0, st.sound.volume, st.sound.muted, loud, signals::SOUND[n].0, b.tinted));
        self.toggle("Wi-Fi e volume coloridos", "O Wi-Fi fica verde, amarelo ou vermelho conforme o sinal, e o volume usa a cor do tema", b.tinted, |c| c.bar.tinted ^= true);
    }
    fn controls(&mut self) {
        let cols = crate::frame::even(self.a.w, 153.0, super::control::ALL.len()).max(2);
        const GAP: f32 = 12.0;
        let w = (self.a.w - GAP * (cols - 1) as f32) / cols as f32;
        let tall = (w * 0.72).round();
        for chunk in super::control::ALL.chunks(cols) {
            let line = self.a.cut_top(tall + 54.0);
            if self.dry {
                continue;
            }
            let c = self.ui.c;
            for (k, (m, name, sub)) in chunk.iter().enumerate() {
                let on = self.ui.st.cfg.look.control == *m;
                let r = rect(line.x + k as f32 * (w + GAP), line.y, w, tall + 46.0);
                let to = *m;
                let s = self.ui.spot(r, name, 14.0, Act::Set(Rc::new(move |c: &mut Config| c.look.control = to)));
                s.role = Role::Radio(on);
                s.detail = sub.to_string();
                let pic = rect(r.x, r.y, w, tall);
                self.ui.p.fill_gradient(pic, 12.0, &[(0.0, c.accent.mix(smooth_core::color::Color::BLACK, 0.72)), (1.0, c.accent.mix(smooth_core::color::Color::BLACK, 0.45))], false);
                super::control::sketch(self.ui, pic, *m);
                if on {
                    self.ui.p.stroke(pic, 12.0, 2.5, c.accent);
                }
                self.ui.text(name, rect(r.x + 4.0, pic.bottom() + 6.0, w - 8.0, 19.0), 13.0, 600, if on { c.accent } else { c.text });
                self.ui.text(sub, rect(r.x + 4.0, pic.bottom() + 24.0, w - 6.0, 17.0), 11.5, 400, c.dim);
            }
        }
    }
    fn themes(&mut self) {
        let cols = crate::frame::even(self.a.w, 204.0, crate::themes::ALL.len()).max(2);
        const GAP: f32 = 14.0;
        let w = (self.a.w - GAP * (cols - 1) as f32) / cols as f32;
        let tall = (w * 9.0 / 16.0).round();
        for (row, chunk) in crate::themes::ALL.chunks(cols).enumerate() {
            let line = self.a.cut_top(tall + 62.0);
            if self.dry {
                continue;
            }
            let c = self.ui.c;
            for (k, l) in chunk.iter().enumerate() {
                let on = l.on(&self.ui.st.cfg);
                let r = rect(line.x + k as f32 * (w + GAP), line.y, w, tall + 50.0);
                let act = Act::Theme(Some(row * cols + k));
                let s = self.ui.spot(r, l.name, 16.0, act);
                s.role = Role::Radio(on);
                s.detail = l.sub.into();
                let pic = rect(r.x, r.y, w, tall);
                self.ui.p.fill(pic, 14.0, c.card);
                if self.ui.p.sees(pic) {
                    if let Some(b) = self.ui.st.icon(&format!("wall:{}", l.file().to_string_lossy())) {
                        self.ui.p.image(&b, pic, 14.0, 1.0);
                    }
                }
                let accent = smooth_core::color::Color::parse(l.accent).unwrap_or(c.accent);
                let glass = if l.dark { smooth_core::color::Color::BLACK.alpha(0.62) } else { smooth_core::color::Color::WHITE.alpha(0.8) };
                bar_of(self.ui, pic, l.model, glass, accent);
                if on {
                    self.ui.p.stroke(pic, 14.0, 2.5, c.accent);
                }
                self.ui.text(l.name, rect(r.x + 4.0, pic.bottom() + 7.0, w - 28.0, 20.0), 13.5, 600, c.text);
                self.ui.text(l.sub, rect(r.x + 4.0, pic.bottom() + 26.0, w - 8.0, 18.0), 12.0, 400, c.dim);
                if on {
                    self.ui.p.icon(g::CHECK, rect(r.right() - 24.0, pic.bottom() + 7.0, 20.0, 20.0), 13.0, c.accent);
                }
            }
        }
    }
    /// Every kind of widget as it would look, ready to be taken.
    fn library(&mut self) {
        use smooth_core::own::{Kind, Own, Size};
        const S: f32 = 144.0;
        let mine = &self.ui.st.cfg.desk.own;
        if !mine.is_empty() {
            self.section("Na sua tela");
            for o in mine {
                let name = if o.name.is_empty() { o.kind.title() } else { &o.name };
                self.button(name, o.kind.title(), "Personalizar", Act::OwnEdit(o.id));
            }
        }
        self.section("Escolha um para colocar na tela e deixar do seu jeito");
        let cols = ((self.a.w + 12.0) / (S + 12.0)).floor().max(1.0) as usize;
        let step = (self.a.w - S) / (cols.max(2) - 1) as f32;
        let today = self.ui.st.today();
        for chunk in Kind::ALL.chunks(cols) {
            let line = self.a.cut_top(S + 56.0);
            if self.dry {
                continue;
            }
            let c = self.ui.c;
            for (n, k) in chunk.iter().enumerate() {
                let r = rect(line.x + n as f32 * step.min(S + 20.0), line.y, S, S);
                if self.ui.p.sees(r) {
                    let mut o = Own::new(0, *k, today);
                    (o.size, o.count) = (Size::Pequeno, if *k == Kind::Meta { 13 } else { 0 });
                    if *k == Kind::Habito {
                        o.marks = (0..40).filter(|n| n % 7 != 3 && n % 11 != 5).map(|n| today.days() - n).collect();
                    }
                    if *k == Kind::Cofre {
                        o.count = 640;
                    }
                    if *k == Kind::Agua {
                        o.bump(3, today);
                    }
                    self.ui.p.fill(r, 22.0, c.card);
                    super::own::paint(self.ui, &o, r, false);
                }
                let s = self.ui.spot(rect(r.x, r.y, S, S + 46.0), k.title(), 22.0, Act::OwnAdd(*k));
                s.detail = k.about().into();
                self.ui.text(k.title(), rect(r.x + 5.0, r.bottom() + 6.0, S - 10.0, 19.0), 13.0, 600, c.text);
                self.ui.text(k.about(), rect(r.x + 5.0, r.bottom() + 24.0, S - 8.0, 17.0), 11.5, 400, c.dim);
            }
        }
    }
    /// One widget with everything about it that can be changed.
    fn tune(&mut self, o: &smooth_core::own::Own) {
        use smooth_core::own::{Ground, Kind, Size};
        let id = o.id;
        let with = |f: fn(&mut smooth_core::own::Own, u8), v: u8| Act::Set(Rc::new(move |c: &mut Config| c.desk.own.iter_mut().filter(|o| o.id == id).for_each(|o| f(o, v))));
        let mut top = self.a.cut_top(36.0);
        if !self.dry {
            self.ui.button(top.cut_left(130.0).inset(0.0, 1.0), Some(g::BACK), "Biblioteca", crate::ui::Kind::Normal, Act::OwnLibrary);
            self.ui.button(top.cut_right(120.0).inset(0.0, 1.0), Some(g::COPY), "Duplicar", crate::ui::Kind::Normal, Act::OwnCopy(id));
        }
        let (w, h) = o.size.units();
        let show = self.a.cut_top(h + 28.0);
        if !self.dry {
            let c = self.ui.c;
            let r = show.center(w, h);
            self.ui.p.fill(r, 22.0, c.card);
            super::own::paint(self.ui, o, r, false);
        }
        let sizes = [("Pequeno", Size::Pequeno), ("Largo", Size::Largo), ("Grande", Size::Grande)];
        let items: Vec<_> = sizes.iter().enumerate().map(|(n, (l, s))| (l.to_string(), o.size == *s, with(|o, v| o.size = [Size::Pequeno, Size::Largo, Size::Grande][v as usize % 3], n as u8))).collect();
        self.choose("Tamanho", "", &items);
        if o.kind != Kind::Foto {
            let grounds = [("Vidro", Ground::Vidro), ("Cor", Ground::Cor), ("Brilho", Ground::Brilho)];
            let items: Vec<_> = grounds.iter().enumerate().map(|(n, (l, s))| (l.to_string(), o.ground == *s, with(|o, v| o.ground = [Ground::Vidro, Ground::Cor, Ground::Brilho][v as usize % 3], n as u8))).collect();
            self.choose("Fundo", "", &items);
            if let Some(q) = self.row("Cor", "", 9.0 * 31.0) {
                for n in 0..9u8 {
                    let r = rect(q.right() - (9 - n) as f32 * 31.0 + 3.0, q.cy() - 13.0, 26.0, 26.0);
                    let col = super::own::tint(self.ui, n);
                    self.ui.p.circle(r.cx(), r.cy(), 10.0, col);
                    if n == 0 {
                        self.ui.center("T", r, 11.0, 600, smooth_core::color::rgb(0x101014));
                    }
                    if o.tint == n {
                        self.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, self.ui.c.text, self.ui.c.text);
                    }
                    self.ui.spot(r, if n == 0 { "Cor do tema" } else { "Cor" }, 13.0, with(|o, v| o.tint = v, n)).role = Role::Radio(o.tint == n);
                }
            }
        }
        if !matches!(o.kind, Kind::Ponteiros | Kind::Calendario | Kind::Frase | Kind::Progresso | Kind::Digital | Kind::Mundo | Kind::Clima | Kind::Sol | Kind::Lua | Kind::Desempenho | Kind::Vinil) {
            self.field(if o.kind == Kind::Foto { "Legenda" } else { "Nome" }, "", Field::OwnName, o.kind.title());
        }
        match o.kind {
            Kind::Recado => self.field("Recado", "Enter para salvar", Field::OwnText, "Escreva aqui"),
            Kind::Mundo => self.field("Cidades", "Separe com vírgula, até cinco", Field::OwnText, "Nova York, Lisboa, Tóquio"),
            Kind::Cotacao => self.field("Moedas", "Dólar, euro, libra, bitcoin, peso, yuan…", Field::OwnText, "Dólar, Euro"),
            Kind::Expediente => self.field("Horário", "Ex.: 08:00-18:00", Field::OwnText, "08:00-18:00"),
            Kind::Cofre => self.field("Objetivo", "Quanto quer juntar, em reais", Field::OwnGoal, "1000"),
            Kind::Sorteio => self.field("Quantos números", "2 é cara ou coroa, 6 é um dado", Field::OwnGoal, "6"),
            Kind::Clima | Kind::Sol => self.button("Cidade", "A mesma do clima do Charmillion", "Escolher", Act::Open(What::Settings(Page::Feeds))),
            Kind::Site => self.field("Endereço", "Ex.: mercadolivre.com.br", Field::OwnText, "Endereço do site"),
            Kind::Contagem => self.field("Data", "Dia/mês ou dia/mês/ano", Field::OwnDate, "25/12/2027"),
            Kind::Meta => self.field("Objetivo", "Até quanto somar", Field::OwnGoal, "20"),
            Kind::Agua => self.field("Copos por dia", "De 1 a 24", Field::OwnGoal, "8"),
            Kind::Foco => self.field("Minutos", "Quanto dura o foco", Field::OwnGoal, "25"),
            Kind::Foto => self.button("Foto", "Do seu computador", "Escolher", Act::OwnPhoto(id)),
            _ => {}
        }
        if o.kind == Kind::Cotacao {
            self.note("Os valores vêm da AwesomeAPI, pela internet, a cada dez minutos.");
        }
        if matches!(o.kind, Kind::Meta | Kind::Cofre) {
            self.button("Começar de novo", "Volta a conta para zero", "Zerar", Act::OwnBump(id, i64::MIN / 4));
        }
        self.button("Tirar da tela", "", "Tirar", Act::OwnDrop(id));
        self.note("Na tela, arraste o widget para onde quiser. Botão direito nele muda ou tira.");
    }
    /// The picture on top of the page about the program.
    fn cover(&mut self) {
        use smooth_compose::painter::Bitmap;
        thread_local! {
            static COVER: Option<Rc<Bitmap>> = smooth_platform::image::decode(include_bytes!("../../res/capa.jpg"), 1320).ok().map(|p| Bitmap::new(p.w, p.h, p.bgra));
        }
        let h = (self.a.w * 0.394).clamp(150.0, 240.0);
        let r = self.a.cut_top(h + 10.0).cut_top(h);
        if self.dry {
            return;
        }
        let ui = &mut *self.ui;
        let white = |a: f32| smooth_core::color::rgb(0xffffff).alpha(a);
        ui.p.fill(r, 18.0, smooth_core::color::rgb(0x10172f));
        COVER.with(|b| b.iter().for_each(|b| ui.p.image(b, r, 18.0, 1.0)));
        ui.p.stroke(r, 18.0, 1.0, white(0.12));
        // The words end where the animal begins.
        let q = rect(r.x + 26.0, r.cy() - 46.0, r.w * 0.56 - 26.0, 92.0);
        let size = (q.w / 6.4).clamp(22.0, 38.0);
        ui.text(smooth_core::APP, rect(q.x, q.y, q.w, 46.0), size, 700, white(1.0));
        ui.text(&format!("{} {}", tr("Version"), Version::own()), rect(q.x, q.y + 50.0, q.w, 20.0), 14.0, 600, white(0.92));
        ui.text("Seu Windows, do seu jeito", rect(q.x, q.y + 72.0, q.w, 18.0), 12.5, 400, white(0.68));
    }
    /// Whether there is something newer, and the button to look.
    fn updates(&mut self) {
        let st = self.ui.st;
        let u = &st.update;
        self.section("Atualizações");
        let look = ("Procurar", Act::LookForUpdate);
        let (title, sub, (label, act)) = match (&u.stage, u.newer()) {
            (Stage::Fetching(v), _) => ("Baixando a atualização".to_string(), format!("{:.0}% pronto", v * 100.0), ("Ver", Act::Open(What::Update))),
            (Stage::Ready, _) => ("Abrindo a versão nova".into(), String::new(), ("Ver", Act::Open(What::Update))),
            (Stage::Looking, _) => ("Procurando".into(), "Um instante…".into(), look),
            (_, Some(r)) => (format!("Versão {} disponível", r.version), "Veja o que muda e atualize com um clique".into(), ("Ver e atualizar", Act::Open(What::Update))),
            (Stage::Failed(e), _) => ("Não deu para procurar".into(), e.clone(), look),
            _ => match (u.looked, &u.release) {
                (Some(_), Some(r)) if !r.page.is_empty() => ("Você tem a versão mais recente".into(), "O Charmillion está em dia".into(), look),
                (Some(_), _) => ("Nenhuma versão mais nova".into(), "Ainda não há outra publicada".into(), look),
                _ => ("Procurar versão nova".into(), "Baixa, confere e troca sozinho. Suas configurações ficam".into(), look),
            },
        };
        self.button(&title, &sub, label, act);
        self.toggle("Avisar quando sair versão nova", "Olha no GitHub a cada seis horas. Só instala se você mandar", st.cfg.general.updates, |c| c.general.updates ^= true);
    }
    /// One version and what it brought.
    fn past(&mut self, p: &smooth_core::release::Past) {
        use smooth_core::release::Note;
        self.a.cut_top(10.0);
        let r = self.a.cut_top(24.0).inset(4.0, 0.0);
        if !self.dry {
            let c = self.ui.c;
            self.ui.text(&p.version.to_string(), r, 15.0, 600, c.text);
            self.ui.text(&p.date, rect(r.x + 58.0, r.y + 1.0, r.w - 58.0, r.h), 12.5, 400, c.dim);
        }
        for n in &p.notes {
            let (t, x, weight) = match n {
                Note::Head(t) => (t, 0.0, 600),
                Note::Item(t) => (t, 16.0, 400),
                Note::Text(t) => (t, 0.0, 400),
            };
            let w = self.a.w - 8.0 - x;
            let h = self.ui.p.shared().measure(t, 12.5, weight, Some(w)).1.ceil();
            let r = self.a.cut_top(h + 6.0);
            if self.dry {
                continue;
            }
            let c = self.ui.c;
            let at = rect(r.x + 4.0 + x, r.y + 3.0, w, h);
            match n {
                Note::Head(t) => self.ui.text(t, at, 12.5, 600, c.dim),
                _ => drop(self.ui.para(t, at, 12.5, c.text)),
            }
            if matches!(n, Note::Item(_)) {
                self.ui.p.circle(r.x + 9.0, at.y + 8.5, 2.0, c.accent);
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Front => "App em uso",
        Island::ShowDesktop => tr("Show desktop"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            let took = st.booted.map_or(String::new(), |s| format!("Desta vez ficou pronto {} s depois de entrar", format!("{s:.1}").replace('.', ",")));
            l.switch(tr("Start with Windows"), &took, st.autostart, Act::Autostart(!st.autostart));
            l.switch("Só o Charmillion", "Esconde a barra do Windows e assume a tecla Win e o Alt + Tab. Ele fecha e abre de novo", st.full, Act::Full(!st.full));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Themes => {
            l.walls();
            l.section("Temas");
            l.note("Um clique troca o fundo da tela, as cores e o estilo da barra.");
            l.a.cut_top(6.0);
            l.themes();
            if cfg.look.mine.kept {
                l.section("Seu visual");
                l.button("Voltar ao meu visual", "Traz de volta o fundo e as cores de antes da galeria", "Voltar", Act::Theme(None));
            }
        }
        Page::Effects => l.effects(),
        Page::Camo => l.camo(),
        Page::Corners => l.corners(),
        Page::Memory => l.memory(),
        Page::Drawer => l.drawer(),
        Page::Library => match st.tuning.and_then(|id| super::own::get(st, id)) {
            Some(o) => l.tune(o),
            None => l.library(),
        },
        Page::Moments => {
            use smooth_core::moment::summary;
            let when = |at: i64| {
                let d = smooth_core::date::Date::of(at);
                format!("{:02}/{:02} às {}", d.d, d.m, st.clock(smooth_core::date::minutes(at)))
            };
            let before = &st.moments.before;
            l.button("Salvar como está agora", "Guarda os programas, os arquivos abertos e o lugar de cada janela", "Salvar", Act::MomentKeep);
            l.section("Antes de ligar o computador");
            if before.seen.is_empty() {
                l.note("Depois que o computador reiniciar, o que estava aberto aparece aqui.");
            } else {
                l.button(&when(before.at), &summary(before), "Continuar", Act::MomentOpen(None));
            }
            l.section("Seus momentos");
            if st.moments.kept.is_empty() {
                l.note("Nenhum salvo ainda. Monte sua mesa de trabalho e clique em Salvar.");
            }
            for (n, m) in st.moments.kept.iter().enumerate() {
                l.pair(&m.name, &summary(m), "Abrir", Act::MomentOpen(Some(n)), Act::MomentDrop(n));
            }
            l.section("Automático");
            l.toggle("Lembrar o que está aberto", "Anota uma vez por minuto, só neste computador, e oferece continuar quando você ligar", cfg.general.moments, |c| c.general.moments ^= true);
            l.note("O navegador volta com as abas se a opção “Continuar de onde parou” estiver ligada nele. O que não foi salvo dentro de um programa não volta.");
        }
        Page::Texts => {
            use smooth_core::typed::name;
            l.note("Digite ponto e vírgula e o atalho, em qualquer programa, e o texto aparece no lugar. Ex.: ;pix");
            let was = st.short.and_then(|n| cfg.texts.get(n));
            l.section(&was.map_or("Novo texto".to_string(), |t| format!("Mudar ;{}", t.name)));
            l.field("Atalho", &{
                let n = name(st.draft(Field::ShortName));
                if n.is_empty() { "Só letras e números, sem espaço".to_string() } else { format!("Você vai digitar ;{n}") }
            }, Field::ShortName, "pix");
            l.field("Texto", "Para pular linha, escreva \\n", Field::ShortText, "Minha chave Pix é…");
            l.button("Usar o que copiei", "Põe aqui o último texto copiado, com as linhas dele", "Colar", Act::ShortPaste);
            l.button("Salvar", "Com {data}, {hora} ou {saudação} no texto, entra o valor do momento", if was.is_some() { "Salvar mudança" } else { "Salvar" }, Act::ShortSave);
            l.section("Seus textos");
            if cfg.texts.is_empty() {
                l.note("Nenhum ainda.");
            }
            for (n, t) in cfg.texts.iter().enumerate() {
                l.pair(&format!(";{}", t.name), &t.text.replace('\n', "  "), "Mudar", Act::ShortEdit(n), Act::ShortDrop(n));
            }
            l.note("Não guarde senhas aqui: os textos ficam salvos sem proteção neste computador. O que você digita não é gravado.");
        }
        Page::Sweep => {
            let s = &st.swept;
            let count = |n: usize| if n == 1 { "1 arquivo".to_string() } else { format!("{n} arquivos") };
            let n: usize = s.kinds.iter().map(|k| k.1).sum();
            l.button("Olhar a pasta Downloads", if s.busy { "Olhando…" } else if s.looked { "Olhar de novo" } else { "Nada muda até você mandar" }, "Olhar", Act::SweepLook);
            if s.looked {
                l.section("Separar por tipo");
                if n == 0 {
                    l.note("Não há arquivos soltos para separar.");
                } else {
                    let list: Vec<String> = s.kinds.iter().map(|k| format!("{} {}", k.1, k.0)).collect();
                    l.button(&format!("{} soltos", count(n)), &list.join(", "), "Separar", Act::SweepSort);
                }
                if !s.log.moved.is_empty() {
                    l.button("Desfazer a última faxina", &format!("Volta {} para onde estavam", count(s.log.moved.len())), "Desfazer", Act::SweepUndo);
                }
                l.section("Arquivos repetidos");
                let copies: usize = s.twins.iter().map(|g| g.len() - 1).sum();
                if copies == 0 {
                    l.note("Nenhum arquivo repetido.");
                } else {
                    let room: u64 = s.twins.iter().map(|g| g[0].size * (g.len() as u64 - 1)).sum();
                    l.button(&format!("{copies} {} a mais", if copies == 1 { "cópia" } else { "cópias" }), &format!("Ocupam {}. Vão para a Lixeira, e o original de cada um fica", bytes(room)), "Apagar cópias", Act::SweepTwins);
                    for g in s.twins.iter().take(30) {
                        let rest: Vec<&str> = g[1..].iter().map(|i| i.name.as_str()).collect();
                        l.line(&format!("Fica: {}", g[0].name), &format!("Sai: {}", rest.join(", ")));
                    }
                    if s.twins.len() > 30 {
                        l.note(&format!("E mais {}.", count(s.twins.len() - 30)));
                    }
                }
            }
            l.section("Automático");
            l.toggle("Separar sozinho", "Depois de um dia em Downloads, cada arquivo vai para a pasta do seu tipo", cfg.general.sweep, |c| c.general.sweep ^= true);
            l.toggle("Avisar sobre repetidos", "Uma vez por dia, se houver mais de dois", cfg.general.twins, |c| c.general.twins ^= true);
        }
        Page::Desk => {
            l.toggle("Mostrar na área de trabalho", "Widgets e pastas ficam atrás das janelas", cfg.desk.on, |c| c.desk.on ^= true);
            l.section("Pastas");
            l.button("Nova pasta", "Junte apps e arquivos num quadro grande", "Criar", Act::NewFolder(None));
            l.note(&format!("Jeito rápido: selecione os ícones na área de trabalho{} Ou arraste um app do menu Iniciar e solte na tela vazia.", if cfg.general.folder_key.key == 0 { " e escolha Nova pasta no menu da barra.".to_string() } else { format!(" e aperte {}.", cfg.general.folder_key) }));
            l.button("Organizar meus apps", "Cria pastas por assunto: Internet, Trabalho, Jogos…", "Organizar", Act::ReadyFolders);
            for (n, f) in cfg.desk.folders.iter().enumerate() {
                l.button(&f.name, &super::folder::count(f.items.len()), "Abrir", Act::Open(What::Folder(n)));
            }
            l.button("Organizar arquivos da tela", "Junta o que está solto em pastas: Planilhas, PDFs, Imagens…", "Organizar", Act::ReadyFiles);
            l.toggle("Ajustar o tamanho das pastas", "Cada pasta fica só do tamanho do que tem dentro, até o tamanho escolhido nela", cfg.desk.fit, |c| c.desk.fit ^= true);
            l.toggle("Abrir o app direto", "Um clique no ícone abre o app, sem abrir a pasta antes", cfg.desk.direct, |c| c.desk.direct ^= true);
            l.toggle("Esconder da tela o que está nas pastas", "O arquivo não sai do lugar e reaparece se você fechar o Charmillion", cfg.desk.tuck, |c| c.desk.tuck ^= true);
            l.switch("Ocultar a Lixeira", "Só o ícone sai da tela. Ela continua funcionando e abre pela busca do Iniciar", st.no_bin, Act::HideBin(!st.no_bin));
            l.button("Mostrar tudo de volta", "Traz para a tela tudo o que estiver escondido. As pastas continuam", "Mostrar", Act::ShowAll);
            l.toggle("Guardar arquivos novos sozinho", "O que cair na tela vai para a pasta do seu tipo, se ela existir: Planilhas, PDFs, Imagens…", cfg.desk.auto, |c| c.desk.auto ^= true);
            l.note("Arraste arquivos e atalhos do Windows para cima de uma pasta para guardar.");
            l.toggle("Abrir pastas no Arquivos", "Usa a janela do Charmillion no lugar do Explorer", cfg.desk.files, |c| c.desk.files ^= true);
            l.section("Widgets");
            l.button("Meus widgets", "Biblioteca para criar os seus: contagem, foto, meta, recado…", "Abrir", Act::OwnLibrary);
            l.note("Arraste um widget para qualquer lugar da tela. Ele se alinha sozinho com os que estiverem perto.");
            if !cfg.desk.spots.is_empty() {
                l.button("Voltar os widgets para a coluna", "Desfaz as mudanças de lugar. As pastas não se mexem", "Voltar", Act::Set(Rc::new(|c: &mut Config| c.desk.spots.clear())));
            }
            let side = |left: bool| Act::Set(Rc::new(move |c: &mut Config| {
                c.desk.left = left;
                c.desk.spots.clear();
            }));
            l.choose("Lado da coluna", "", &[("Direita".into(), !cfg.desk.left, side(false)), ("Esquerda".into(), cfg.desk.left, side(true))]);
            for i in DeskItem::ALL.iter().copied() {
                let (name, sub, _) = super::desk::name(i);
                l.switch(name, sub, cfg.desk.items.contains(&i), Act::Set(Rc::new(move |c| c.desk.switch(i))));
            }
        }
        Page::Look => {
            if !cfg.frames.is_empty() {
                l.section("Janelas");
                l.button("Tamanho e lugar das janelas", "Você mudou algumas. Aqui todas voltam ao original", "Restaurar", Act::Set(Rc::new(|c: &mut Config| c.frames.clear())));
            }
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle("Vidro líquido", "Borda grossa que pega a luz, brilho em cima e um reflexo que segue o mouse", cfg.look.liquid, |c| c.look.liquid ^= true);
            l.toggle("Desfocar o fundo", "Ao abrir um menu ou uma pasta, o resto da tela sai de foco", cfg.look.veil, |c| c.look.veil ^= true);
            l.button("Abrir, minimizar, fechar e arrastar", "Efeitos de janela e de arrastar apps", "Escolher", Act::Open(What::Settings(Page::Effects)));
            l.toggle("Mais animações", "O que é excluído vira poeira, janelas e pastas saem do ícone, ondas no clique e listas elásticas", cfg.look.lively, |c| c.look.lively ^= true);
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Control => {
            l.note("A central abre no clique em rede, som e bateria, ou com Win+A. Um clique aqui troca o modelo.");
            l.a.cut_top(6.0);
            l.controls();
            l.section("Experimente");
            l.button("Ver como ficou", "Abre a central no modelo escolhido", "Abrir", Act::Open(What::Quick(Quick::Main)));
        }
        Page::Bar => {
            l.bar_head();
            match st.shelf {
                Shelf::Models => {
                    l.models();
                    l.section("Meus layouts");
                    l.field("Nome", "Guarda estilo, lado, cantos, cores e ícones", Field::Layout, "Ex.: Trabalho");
                    l.button("Salvar a barra como está agora", "Com um nome que já existe, atualiza aquele", "Salvar", Act::SaveBar);
                    for (n, s) in cfg.bar.saved.iter().enumerate() {
                        let (on, look) = (s.on(cfg), s.clone());
                        l.choose(&s.name, "", &[("Usar".into(), on, Act::Set(Rc::new(move |c| look.apply(c)))), ("Apagar".into(), false, Act::Set(Rc::new(move |c| {
                            if n < c.bar.saved.len() {
                                c.bar.saved.remove(n);
                            }
                        })))]);
                    }
                }
                Shelf::Signs => l.icons(),
                Shelf::Rest => {
                    l.section("Ao passar o mouse");
                    if cfg.bar.model == Model::Letras {
                        l.note("A barra Letras só tem nomes. Nas outras, os ícones podem crescer ao passar o mouse, como no Mac.");
                    } else {
                        let now = cfg.bar.magnify.then_some(cfg.bar.growth);
                        let grow = |name, g: Option<Growth>| {
                            let set: Change = Rc::new(move |c: &mut Config| {
                                c.bar.magnify = g.is_some();
                                c.bar.growth = g.unwrap_or(c.bar.growth);
                            });
                            (name, now == g, set)
                        };
                        l.pick(
                            "Ícones crescem",
                            "Como no Mac. Precisa dos efeitos de animação do Windows ligados",
                            &[grow("Não", None), grow("Pouco", Some(Growth::Soft)), grow("Médio", Some(Growth::Medium)), grow("Bastante", Some(Growth::Large))],
                        );
                    }
                    l.section("Monte a sua");
                    if matches!(cfg.bar.model, Model::Doca | Model::Aba | Model::Topo | Model::Bolhas | Model::Console | Model::Gotas | Model::Ingresso | Model::Sobrado) {
                        l.pick("Alinhamento", "", picks!(cfg.bar.align, bar.align; "Esquerda" => Align::Left, "Centro" => Align::Center, "Direita" => Align::Right));
                    }
                    if matches!(cfg.bar.model, Model::Lateral | Model::Canto) {
                        let right = cfg.bar.align == Align::Right;
                        l.pick("Lado da tela", "", &[("Esquerda", !right, Rc::new(|c: &mut Config| c.bar.align = Align::Left) as Change), ("Direita", right, Rc::new(|c: &mut Config| c.bar.align = Align::Right) as Change)]);
                    }
                    if !matches!(cfg.bar.model, Model::Faixa | Model::Classica) && !cfg.bar.model.drawn() {
                        l.pick("Cantos", "", picks!(cfg.bar.corners, bar.corners; "Do layout" => Corners::Auto, "Retos" => Corners::Square, "Suaves" => Corners::Soft, "Redondos" => Corners::Round));
                    }
                    l.pick("Cor do vidro", "Mistura a cor do tema no vidro", picks!(cfg.look.hue, look.hue; "Neutra" => Hue::Neutral, "Leve" => Hue::Light, "Forte" => Hue::Strong));
                    l.toggle("Contorno colorido", "A borda do vidro na cor do tema", cfg.look.rim, |c| c.look.rim ^= true);
                    if !matches!(cfg.bar.model, Model::Bolhas | Model::Console | Model::Letras | Model::Lateral) {
                        l.pick("Sinal de app aberto", "", picks!(cfg.bar.mark, bar.mark; "Ponto" => Mark::Dot, "Traço" => Mark::Line, "Fundo" => Mark::Glow));
                    }
                    l.section(tr("Position"));
                    l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
                    l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
                    if cfg.bar.all_screens {
                        l.pick(
                            tr("Open apps"),
                            tr("On the bar of each screen"),
                            picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                        );
                    }
                    l.toggle(tr("Floating panels"), "Os ajustes abrem acima da barra. No Vidro, a ilha sempre cresce no lugar", cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
                    l.pick(
                        tr("Hide by itself"),
                        tr("Touch the screen edge to bring it back"),
                        picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
                    );
                    match cfg.bar.hide {
                        Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                        Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                        Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
                    }
                    l.section(tr("Islands"));
                    l.note(tr("Drag islands along the bar to arrange them."));
                    l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
                    for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                        let on = cfg.bar.order.contains(&i);
                        l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
                    }
                    if cfg.bar.order.contains(&Island::Disk) {
                        l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
                    }
                    l.section(tr("Apps"));
                    l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
                    if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                        let size = cfg.bar.icon_size;
                        let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                        let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                        l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                        let color = l.ui.c.text;
                        l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
                    }
                    l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
                    for id in &cfg.bar.hidden_apps {
                        let k = id.clone();
                        l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
                    }
                }
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.toggle("Esconder os avisos do Windows", "Só os do Charmillion aparecem. Ligações e alarmes continuam, por causa dos botões", cfg.alerts.only_ours, |c| c.alerts.only_ours ^= true);
            l.button("Avisos no Windows", "Escolher quais programas podem avisar", tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section("Seus atalhos");
            for (what, title, sub, now) in [
                (Shortcut::Snip, "Capturar tela", "Clique no atalho e aperte as teclas que quiser", cfg.general.snip_key),
                (Shortcut::Words, "Copiar texto da tela", "Marque uma área e cole o que está escrito nela", cfg.general.words_key),
                (Shortcut::Film, "Gravar a tela", "O mesmo atalho começa e para", cfg.general.film_key),
                (Shortcut::Folder, "Nova pasta", "Com o que estiver selecionado na área de trabalho ou no Explorer", cfg.general.folder_key),
                (Shortcut::Map, "Mapa", "Suas janelas por assunto", cfg.general.map_key),
                (Shortcut::Speak, "Falar", "Abrir, procurar e fechar por voz", cfg.general.speak_key),
            ] {
                let on = st.recording == Some(what);
                let words = if on { "Aperte as teclas…  Esc cancela".to_string() } else if now.key == 0 { "Escolher".into() } else { now.to_string() };
                let w = l.ui.p.measure(&words, 13.0, 600) + 34.0;
                if let Some(q) = l.row(title, sub, w) {
                    let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
                    l.ui.button(r, None, &words, if on { Kind::Primary } else { Kind::Normal }, Act::Record(what)).detail = title.into();
                }
            }
            l.section("Gravação da tela");
            l.toggle("Som do computador", "Músicas, vídeos e chamadas entram na gravação", cfg.general.film_sound, |c| c.general.film_sound ^= true);
            l.toggle("Microfone", "Sua voz entra na gravação", cfg.general.film_voice, |c| c.general.film_voice ^= true);
            l.note("Dá para mudar os dois antes de gravar e durante a gravação. Os vídeos ficam em Vídeos, na pasta Gravações Charmillion. Em chamadas, avise as pessoas antes de gravar.");
            l.button("Cantos da tela", "O que acontece ao encostar o mouse em cada canto", "Escolher", Act::Open(What::Settings(Page::Corners)));
            l.section("Mais");
            l.toggle("Espiar com a barra de espaço", "No Explorer, na área de trabalho e no Arquivos: mostra o arquivo sem abrir", cfg.general.peek, |c| c.general.peek ^= true);
            l.toggle("Anotar antes de salvar", "Seta, texto, destaque e borrão logo depois de recortar", cfg.general.snip_edit, |c| c.general.snip_edit ^= true);
            l.toggle("Print Screen também captura", "Se o Windows abrir a ferramenta dele, desligue lá em Acessibilidade, Teclado", cfg.general.print_key, |c| c.general.print_key ^= true);
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Voice => {
            l.section("Microfone");
            if st.mics.is_empty() {
                l.note("Nenhum microfone encontrado. Conecte um e abra esta página de novo.");
            }
            for m in &st.mics {
                let on = m.id == st.mic;
                let (sub, word) = if on { ("Em uso", "Testar") } else { ("", "Usar este") };
                l.button(&m.name, sub, word, if on { Act::MicTry } else { Act::Mic(m.id.clone()) });
            }
            if let Some(q) = l.row("Volume agora", "Clique em Testar e fale: a barra tem que se mexer", 220.0) {
                let r = rect(q.right() - 220.0, q.cy() - 4.0, 220.0, 8.0);
                let c = l.ui.c;
                l.ui.p.fill(r, 4.0, c.track);
                l.ui.p.fill(rect(r.x, r.y, (r.w * st.loud.min(1.0)).max(8.0), 8.0), 4.0, c.accent);
            }
            l.note("O microfone escolhido vale para o Windows todo, inclusive chamadas. O som não é gravado.");
            l.section("O que dizer");
            for (a, b) in [("“Abrir Excel”, “abre o Chrome”", "Abre um app ou uma pasta sua"), ("“Fechar Spotify”", "Fecha o app"), ("“Procurar contrato”", "Acha arquivos pelo nome"), ("“Tirar print”, “aumentar o volume”", "E também: próxima, pausar, limpar notificações")] {
                l.row(a, b, 0.0);
            }
            if !st.heard.is_empty() {
                l.row("Último pedido", &format!("“{}”", st.heard), 0.0);
            }
            l.toggle("Abrir o ditado do Windows", "Quando ele não entender, abre a janelinha de voz do Windows. Desligado fica mais limpo", cfg.general.dictation, |c| c.general.dictation ^= true);
            l.button("Experimentar", "Clique e fale um dos exemplos", "Falar", Act::Voice);
        }
        Page::Ai => {
            l.section("Suas IAs, ao vivo");
            for m in crate::jobs::Maker::ALL {
                use crate::jobs::Live;
                let (sub, word, act) = match st.found.live[m as usize] {
                    _ if !m.on(&cfg.ai) => ("Desligado. Conecte para ver os limites", "Conectar", Act::AiConnect(m)),
                    Live::Missing => ("Baixa o programa do site oficial e abre o navegador para você entrar", "Conectar", Act::AiConnect(m)),
                    Live::Old => ("O programa deste PC é antigo e precisa ser atualizado", "Atualizar", Act::AiConnect(m)),
                    Live::SignedOut => ("Falta entrar na sua conta. O navegador abre para isso", "Conectar", Act::AiConnect(m)),
                    Live::Good => ("Conectado. Lê a cada 5 minutos, sem gastar o seu limite", "Ler agora", Act::AiAsk),
                    Live::Silent => ("Não respondeu da última vez. Tenta de novo a cada 5 minutos", "Ler agora", Act::AiAsk),
                    Live::Unasked => ("Pergunta os limites ao programa oficial deste PC", "Conectar", Act::AiConnect(m)),
                };
                l.button(m.name(), sub, word, act);
            }
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            l.toggle("Gemini", "Pergunta ao Antigravity, do Google", cfg.ai.gemini, |c| c.ai.gemini ^= true);
            l.toggle("Grok", "Pergunta ao programa do Grok", cfg.ai.grok, |c| c.ai.grok ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Charmillion closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.cover();
            l.button(&format!("{} {}", tr("Version"), Version::own()), &build(), "Ver novidades", Act::Open(What::Update));
            l.updates();
            l.section("Origem");
            l.note("Baseado no Smooth, de fursonek e colaboradores. Código livre, licença GPL-3.0: github.com/fursonek/smooth");
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
            l.section("História das versões");
            for p in smooth_core::release::history() {
                l.past(&p);
            }
        }
    }
}

/// `Compilação 48 · 30 de dezembro de 2026`
pub fn build() -> String {
    let date = smooth_core::release::history().into_iter().next().map(|p| p.date).unwrap_or_default();
    match option_env!("BUILD").unwrap_or_default() {
        "" => date,
        n => format!("Compilação {n} · {date}"),
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
