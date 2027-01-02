//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::horizon::Horizon;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer, Painter, Pen, Thumbs};
use smooth_core::config::{Edge, Effect, Island, Model};
use smooth_core::goo::Body;
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// The outline of what is drawn below the islands, in pixels, if it has one.
fn body(f: &layout::Figure, h: f32, k: f32) -> Option<Body> {
    let a = f.area(h);
    if let layout::Figure::Rule { .. } = f {
        return Some(Body::Box(px(a, k), 0.5 * k));
    }
    let at = px(a, k);
    let all: Vec<Vec<(f32, f32)>> = f
        .outlines()
        .iter()
        .map(|o| {
            let mut v: Vec<(f32, f32)> = vec![];
            for p in o {
                match *p {
                    Pen::Line(x, y) => v.push((x, y)),
                    Pen::Curve(a, b, c, d, x, y) => {
                        let (sx, sy) = v.last().copied().unwrap_or((x, y));
                        v.extend((1..=24).map(|n| {
                            let t = n as f32 / 24.0;
                            let u = 1.0 - t;
                            let on = |p: f32, q: f32, r: f32, s: f32| u * u * u * p + 3.0 * u * u * t * q + 3.0 * u * t * t * r + t * t * t * s;
                            (on(sx, a, c, x), on(sy, b, d, y))
                        }));
                    }
                }
            }
            v.into_iter().map(|p| (at.x + p.0 * k, at.y + p.1 * k)).collect()
        })
        .collect();
    (!all.is_empty()).then_some(Body::Lines(all))
}
/// Draw what lies under the islands and is no rounded box. `a`: where its part of the screen is on the layer, `more`: what
/// it has gained.
fn sketch(p: &Painter, f: layout::Figure, a: Rect, more: &[Vec<(f32, f32)>], pal: &smooth_core::color::Palette, rim: bool) {
    let (fill, line) = (pal.solid.alpha(if pal.dark { 0.86 } else { 0.90 }), pal.rim);
    let wide = if rim { 1.6 } else { 1.0 };
    let v: Vec<Vec<Pen>> = f
        .outlines()
        .into_iter()
        .map(|o| {
            let go = |p| match p {
                Pen::Line(x, y) => Pen::Line(x + a.x, y + a.y),
                Pen::Curve(b, c, d, e, x, y) => Pen::Curve(b + a.x, c + a.y, d + a.x, e + a.y, x + a.x, y + a.y),
            };
            o.into_iter().map(go).collect()
        })
        .collect();
    let v: Vec<&[Pen]> = v.iter().map(|o| o.as_slice()).collect();
    match f {
        layout::Figure::Rule { .. } => {
            p.fill_gradient(a, 0.0, &[(0.0, pal.dim.alpha(0.0)), (0.06, pal.dim.alpha(0.45)), (0.94, pal.dim.alpha(0.45)), (1.0, pal.dim.alpha(0.0))], true);
            if !more.is_empty() {
                p.outline_with(&[], more, fill, line, wide);
            }
        }
        layout::Figure::Rail { s, .. } => {
            for (l, r) in s.into_iter().filter(|s| s.1 - s.0 > 1.0) {
                p.fill(rect(a.x + l, a.y + 1.0, r - l, 2.0), 1.0, pal.accent.alpha(0.75));
            }
        }
        layout::Figure::Trio { model: Model::Contorno, .. } => {
            // Light spreads; dark enough inside for words on any picture.
            for (w, s) in [(9.0, 0.10), (5.5, 0.16), (3.2, 0.28)] {
                p.outline_with(&v, more, pal.accent.alpha(0.0), pal.accent.alpha(s), w);
            }
            p.outline_with(&v, more, pal.solid.alpha(if pal.dark { 0.46 } else { 0.62 }), pal.accent, 1.8);
        }
        _ => {
            // The edges of a cockpit are lit.
            let line = if matches!(f, layout::Figure::Trio { model: Model::Cockpit, .. }) { pal.accent.alpha(0.80) } else { line };
            p.outline_with(&v, more, fill, line, wide);
        }
    }
}
/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    if floats(st, w) {
        None
    } else {
        panel_owner(w)
    }
}

/// Opens beside its island instead of out of it. Start rises from its own button. The pill of `Vidro` always grows:
/// that is what it is there for, whatever the panels of the other islands do.
pub fn floats(st: &State, w: &What) -> bool {
    if st.cfg.bar.model != Model::Horizonte && panel_owner(w) == Some(Island::Pill) {
        return false;
    }
    st.cfg.bar.floating_panels || matches!(w, What::Start)
}

/// The island that normally expands, even when the panel is set to float.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Start => Some(Island::Apps),
        What::Quick(_) => Some(Island::Status),
        _ => None,
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher | What::Map | What::Peek | What::Folder(_) | What::Files)
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island under the pointer while it is being dragged, and the pointer's place.
    pub held: Option<(Island, f32)>,
    pub cargo: Option<Cargo>,
    /// A window is hanging on the pointer by an edge or its head: it follows at once.
    pub sizing: bool,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Sheet,
    Pop,
    Bar(Island),
}

/// What was in the place of a window, over that window.
struct Cover {
    h: isize,
    r: Rect,
    layer: Layer,
    until: Instant,
    formed: bool,
}
pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    horizon: Horizon,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    thumbs_for: Vec<(isize, Rect)>,
    strip: Option<Strip>,
    /// The same at the edge across, for the models that have something there too.
    across: Option<Strip>,
    strip_at: Option<Instant>,
    /// Light on its way across the screen, and until when.
    sweep: Option<(ContainerVisual, Instant)>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Rings, light and flowing glass, until they are over.
    briefs: Vec<(smooth_compose::fx::Fx, Instant)>,
    /// What is being blown away.
    puffs: Vec<crate::puff::Puff>,
    /// The folder or the bar that reaches for what is dragged.
    goo: Option<crate::goo::Reach>,
    /// Which of them is out of shape.
    drawn: Option<crate::goo::Home>,
    last_motion: Motion,
    /// How things open, go away and are closed.
    fx: [Effect; 3],
    /// Below everything of ours: what hides windows that are still coming together.
    under: ContainerVisual,
    covers: Vec<Cover>,
    /// Everything behind us out of focus, and which place is not.
    veils: ContainerVisual,
    veil: Option<(ContainerVisual, Option<Rect>)>,
    lifted: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    /// The glass under all islands, for the models that have it, and what is drawn there instead.
    bands: Vec<smooth_compose::Glass>,
    figure: Option<(Layer, layout::Figure)>,
    /// What it looked like in the colours before.
    faded: Vec<(Layer, Instant)>,
    /// What it is drawn with.
    figure_ink: Option<(smooth_core::color::Palette, bool)>,
    /// It is out of shape: the part of the screen its layer has now, and what was painted anew last, both in pixels.
    spread: Option<(Rect, Rect)>,
    /// Widgets and folders, behind all windows.
    pub desk: Option<crate::desk::Desk>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    hide_at: Option<Instant>,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size.factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        let horizon = Horizon::new(gfx, (m.w as f32, m.h as f32), scale)?;
        horizon.style(&st.pal, st.cfg.bar.edge == Edge::Bottom)?;
        let veils = c.CreateContainerVisual()?;
        let under = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&under)?;
        root.Children()?.InsertAtTop(&veils)?;
        root.Children()?.InsertAtTop(&horizon.visual)?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            horizon,
            touch,
            style: GlassStyle { liquid: st.cfg.look.liquid.then_some(scale), ..GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st))? },
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            thumbs_for: vec![],
            strip: None,
            across: None,
            strip_at: None,
            sweep: None,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            tip: None,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            briefs: vec![],
            puffs: vec![],
            goo: None,
            drawn: None,
            last_motion: Motion::default(),
            fx: [Effect::Poeira; 3],
            under,
            covers: vec![],
            veils,
            veil: None,
            lifted: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            bands: vec![],
            figure: None,
            faded: vec![],
            figure_ink: None,
            spread: None,
            desk: None,
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            hide_at: None,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        if st.pal.dark {
            1.0
        } else {
            0.55
        }
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    /// Everything in the colours of now, which come slowly.
    pub fn recolor(&mut self, st: &State, motion: Motion, time: Duration) -> Result<()> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            s.recolor(&cx, time)?;
        }
        for b in &self.bands {
            b.recolor(&st.pal, time)?;
        }
        if let Some(d) = &mut self.desk {
            d.recolor(&cx, time)?;
        }
        if let Some((l, f)) = self.figure.take() {
            self.trace(st, Some(f))?;
            if time.is_zero() || self.side != Side::Here {
                self.bars.Children()?.Remove(&l.visual)?;
            } else {
                // The old one goes while the new one is there already below it.
                smooth_compose::glass::fade(&l.visual, None, 0.0, time, Duration::ZERO)?;
                self.faded.push((l, Instant::now() + time));
            }
        }
        self.horizon.style(&st.pal, st.cfg.bar.edge == Edge::Bottom)?;
        self.sky(st, motion);
        self.target = None;
        Ok(())
    }
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        self.style = GlassStyle { liquid: st.cfg.look.liquid.then_some(self.scale), ..GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st))? };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        for b in &self.bands {
            b.style(&self.style, &st.pal)?;
        }

        if let Some(d) = &mut self.desk {
            d.redo(&cx, &self.style)?;
        }
        if let Some((l, f)) = self.figure.take() {
            self.bars.Children()?.Remove(&l.visual)?;
            self.trace(st, Some(f))?;
        }
        self.horizon.style(&st.pal, st.cfg.bar.edge == Edge::Bottom)?;
        self.sky(st, motion);
        self.target = None;
        Ok(())
    }
    /// Put the glass under the islands where it belongs, or take it away.
    fn lay(&mut self, st: &State, motion: Motion, all: Vec<(Rect, f32)>) -> Result<()> {
        if self.bands.len() != all.len() {
            for b in self.bands.drain(..) {
                self.bars.Children()?.Remove(&b.root)?;
            }
        }
        for (n, (r, q)) in all.into_iter().enumerate() {
            let shape = smooth_compose::Shape { rect: px(r, self.scale), radius: q * self.scale };
            if let Some(b) = self.bands.get(n) {
                b.move_to(shape, motion.follow().or(motion.panel()))?;
                continue;
            }
            let b = smooth_compose::Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
            b.style(&self.style, &st.pal)?;
            b.set_anchor(0.5, if r.cy() > self.ctx.h / 2.0 { 1.0 } else { 0.0 })?;
            b.move_to(shape, None)?;
            self.bars.Children()?.InsertAtBottom(&b.root)?;
            b.show()?;
            self.bands.push(b);
        }
        Ok(())
    }
    /// Draw what is no rounded box.
    fn trace(&mut self, st: &State, f: Option<layout::Figure>) -> Result<()> {
        let Some(f) = f else { return Ok(()) };
        let a = f.area(self.ctx.h);
        let l = self.gfx.layer()?;
        l.paint(a.w, a.h, self.scale, |p| sketch(p, f, rect(0.0, 0.0, a.w, a.h), &[], &st.pal, st.cfg.look.rim))?;
        self.figure_ink = Some((st.pal.clone(), st.cfg.look.rim));
        self.spread = None;
        let at = px(a, self.scale);
        l.visual.SetOffset(windows_numerics::Vector3 { X: at.x, Y: at.y, Z: 0.0 })?;
        self.bars.Children()?.InsertAtBottom(&l.visual)?;
        self.figure = Some((l, f));
        Ok(())
    }
    /// Bring what rests on the desktop up to date. The bar must not suffer when that fails.
    pub fn rest(&mut self, st: &State, motion: Motion, dirty: u32) {
        let desk = &st.cfg.desk;
        if !desk.on || desk.items.is_empty() && desk.folders.is_empty() && desk.own.is_empty() {
            self.desk = None;
            return;
        }
        if self.desk.is_none() {
            self.desk = crate::desk::Desk::new(&self.gfx, &self.m).ok();
            if let Some(d) = &self.desk {
                crate::drop::accept(d.input);
            }
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        if let Some(d) = &mut self.desk {
            if d.refresh(&cx, &self.style, dirty).is_err() {
                self.desk = None;
            }
        }
    }
    pub fn desk_do(&mut self, st: &State, motion: Motion, f: impl FnOnce(&Cx, &mut crate::desk::Desk)) {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        if let Some(d) = &mut self.desk {
            f(&cx, d);
        }
    }
    pub fn desk_hover(&mut self, st: &State, motion: Motion, at: Option<(What, Place)>) {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        if let Some(d) = &mut self.desk {
            d.hover(&cx, at);
        }
    }
    /// Bring the line up to date.
    fn sky(&self, st: &State, motion: Motion) {
        let day = smooth_core::date::minutes(st.now) as f32 / 1440.0;
        let _ = self.horizon.at(day, st.cfg.bar.edge == Edge::Bottom);
        for b in &self.bands {
            let _ = b.bare(self.side != Side::Here, motion.popover());
        }
        if let Some((l, _)) = &self.figure {
            let _ = smooth_compose::glass::fade(&l.visual, None, if self.side == Side::Here { 1.0 } else { 0.0 }, motion.popover(), Duration::ZERO);
        }
        let _ = self.horizon.show(self.side == Side::Here && st.cfg.bar.model == Model::Horizonte, motion.popover());
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strip = None;
            self.across = None;
            self.strip_at = None;
            return;
        }
        let height = (layout::strip(st) * self.scale).round() as i32;
        let strip = self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP));
        match layout::column(st) {
            Some(left) => strip.set_side(&self.m, left, (layout::COLUMN * self.scale).round() as i32),
            None => strip.set(&self.m, st.cfg.bar.edge == Edge::Top, height),
        }
        let other = (layout::across(st) * self.scale).round() as i32;
        if other > 0 {
            // Windows keeps one strip for each window, and this is the other one there is.
            self.across.get_or_insert_with(|| Strip::new(self.input, win::STRIP)).set(&self.m, st.cfg.bar.edge == Edge::Bottom, other);
        } else {
            self.across = None;
        }
        self.strip_at = Some(Instant::now());
    }
    /// Re-apply the reserved strip if Explorer dropped it from this screen's work area.
    pub fn check_strip(&mut self, st: &State) {
        if self.strip.is_none() || self.strip_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let height = (layout::strip(st) * self.scale).round() as i32;
        let top = st.cfg.bar.edge == Edge::Top;
        let other = (layout::across(st) * self.scale).round() as i32;
        let open = |w| smooth_platform::taskbar::strip_uncovered(w, &self.m, top, height) || other > 0 && smooth_platform::taskbar::strip_uncovered(w, &self.m, !top, other);
        if smooth_platform::taskbar::work_area(self.m.id).is_some_and(open) {
            self.reserve(st, true);
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::strip(st).max(8.0) + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        if let Some(left) = layout::column(st) {
            let w = (layout::COLUMN * self.scale).round() as i32;
            return if left { (m.x, m.y, m.x + w, m.y + m.h) } else { (m.x + m.w - w, m.y, m.x + m.w, m.y + m.h) };
        }
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.across = None;
        self.strip_at = None;
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        self.last_motion = motion;
        self.fx = [st.cfg.look.fx_open, st.cfg.look.fx_away, st.cfg.look.fx_close];
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, &p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        if matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let (Some(old), Some((_, new))) = (old, places.iter().find(|p| p.0 == Island::Status)) {
                let dx = old.rect.x - new.x;
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= layout::MARGIN && r.right() <= self.ctx.w - layout::MARGIN)
                });
            }
        }
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        if let Some((i, x)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
            }
        }
        // The bar as it is without what grows out of it.
        let rest = if grown.is_some() { layout::islands(st, &sh, &mut self.ctx.clone(), None) } else { places.clone() };
        self.lay(st, motion, layout::bands(st, self.ctx, &rest))?;
        let figure = layout::figure(st, self.ctx, &rest);
        if self.figure.as_ref().map(|f| f.1) != figure {
            if let Some((l, _)) = self.figure.take() {
                self.bars.Children()?.Remove(&l.visual)?;
            }
            self.trace(st, figure)?;
        }
        self.sky(st, motion);
        let hold = |i: Island| if layout::edge(st, i) == Edge::Bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        // What grows out of the bar keeps its foot there, what grows out of the island its head.
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    // Another model may keep it at the other edge.
                    let a = hold(*i);
                    s.glass.set_anchor(a.0, a.1)?;
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    s.update(&cx, &what, *r, dirty, spring)?;
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, hold(*i))?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        let at = px(*r, self.scale).center_point();
                        if motion.rich() {
                            s.glass.arrive(at, 0.6, 0.0, motion.arrive(), motion.popover(), Duration::ZERO)?;
                        } else {
                            s.glass.pop_in(at, motion.popover())?;
                        }
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let lifted = (views::bar::rise(st) + 9.0).max(19.0);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                What::Drawer => views::drawer::place(st, cx.ctx, s, p.from.cy()),
                w if in_the_middle(w) => crate::frame::place(st, cx.ctx, w, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { lifted } else { 9.0 }),
                w if floats(st, w) && panel_owner(w).is_some() => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        // Away from the nearer edge, like the place it goes to.
        let middle = self.ctx.h / 2.0;
        let foot = |p: &Option<Panel>| if p.as_ref().is_none_or(|p| p.from.cy() > middle) { (0.5, 1.0) } else { (0.5, 0.0) };
        let (pop_foot, tip_foot) = (if panel.as_ref().is_some_and(|p| p.what == What::Drawer) { (if st.cfg.drawer.left { 0.0 } else { 1.0 }, 0.5) } else { foot(&panel) }, foot(&tip));
        // A folder comes out of its place on the desktop and goes back there.
        let (desk, k) = (&self.desk, self.scale);
        let home = |w: &What, r: Rect| match w {
            What::Folder(n) if motion.rich() => {
                let t = desk.as_ref()?.card(&What::Tile(*n))?;
                Some((smooth_compose::Shape { rect: px(t, k), radius: 24.0 * k }, (t.w / r.w.max(1.0)).max(t.h / r.h.max(1.0))))
            }
            _ => None,
        };
        // The drawer comes in from beyond the edge, and goes back there.
        let (wide, left) = (self.ctx.w, st.cfg.drawer.left);
        let beyond = |w: &What, r: Rect, now: smooth_compose::Shape| (*w == What::Drawer && !motion.reduced).then(|| smooth_compose::Shape { rect: now.rect.offset(if left { -(r.right() + 24.0) * k } else { (wide - r.x + 24.0) * k }, 0.0), ..now });
        // Panels fall to dust as well. A menu is only on the way to something else.
        let (mut parting, m) = (vec![], self.m.clone());
        let parked = st.parked.clone();
        let [fx_open, _, fx_close] = self.fx;
        let (gfx, ctx) = (self.gfx.clone(), self.ctx);
        let corner = |w: &What, h: f32| if *w == What::Drawer { smooth_core::drawer::radius(st.cfg.drawer.look) } else { views::radius(w, h) };
        let falls = |s: &Surface| {
            let light = matches!(s.what, What::Menu(_) | What::Tip(_) | What::Switcher | What::Carried(_) | What::Shot | What::Code | What::Folder(_) | What::Windows(_)) || s.what == What::Drawer && !st.cfg.drawer.fx;
            if light || !motion.rich() || fx_close == Effect::Nenhum || st.cfg.look.dust != smooth_core::config::Dust::Tudo || parked.as_ref() == Some(&s.what) || crate::snip::busy() {
                return None;
            }
            let r = px(s.rect, k).clip(rect(0.0, 0.0, m.w as f32, m.h as f32));
            let r = rect((m.x as f32 + r.x).trunc(), (m.y as f32 + r.y).trunc(), r.w.trunc(), r.h.trunc());
            if s.what == What::Drawer {
                // Drawn, because around its shape there is something else to be seen, and a part may be off the screen.
                let q = px(s.rect, k);
                let q = rect((m.x as f32 + q.x).trunc(), (m.y as f32 + q.y).trunc(), q.w.trunc(), q.h.trunc());
                return crate::render::portrait(&gfx, st, ctx, &s.what, s.rect, k, (q.w as u32, q.h as u32)).map(|p| (q, p));
            }
            smooth_platform::wins::grab(r.x as i32, r.y as i32, r.w as i32, r.h as i32).map(|p| (r, p))
        };
        // Whoever has something in hand is not kept waiting.
        let holding = self.held.is_some();
        let mut rising = vec![];
        let explorer = self.icon(smooth_core::tasks::EXPLORER);
        let rises = |w: &What, r: Rect| {
            let light = matches!(w, What::Menu(_) | What::Tip(_) | What::Switcher | What::Carried(_) | What::Shot | What::Code | What::Folder(_) | What::Windows(_) | What::Map | What::Welcome(_)) || *w == What::Drawer && (!st.cfg.drawer.fx || holding);
            if light || !motion.rich() || fx_open == Effect::Nenhum || st.cfg.look.dust != smooth_core::config::Dust::Tudo {
                return None;
            }
            // Half as fine: it is dust, and it has to be there at once.
            let q = px(r, k);
            crate::render::portrait(&gfx, st, cx.ctx, w, r, k / 2.0, (q.w as u32 / 2, q.h as u32 / 2))
        };
        let slots = [(&mut self.pop, floating(&panel, false), pop_foot), (&mut self.sheet, floating(&panel, true), (0.5, 0.5)), (&mut self.menu, menu, (0.0, 0.0)), (&mut self.tip, tip, tip_foot)];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures.
                    let quick = s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    s.update(&cx, &p.what, r, dirty, if jump || shown.sizing { None } else { motion.follow().filter(|_| quick).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    if let Some(h) = &self.held {
                        // What hangs on the pointer stays above what opens for it.
                        self.panels.Children()?.Remove(&h.root)?;
                        self.panels.Children()?.InsertAtTop(&h.root)?;
                    }
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => (p.from.cx(), if p.from.cy() > middle { r.bottom() } else { r.y }),
                    };
                    let time = if p.what == What::Switcher { motion.popover().mul_f32(0.6) } else { motion.popover() };
                    let at = (at.0 * self.scale, at.1 * self.scale);
                    // What is only there for a moment comes without ado.
                    let drawn = if p.what == What::Drawer { rises(&p.what, r) } else { None };
                    if let Some(out) = beyond(&p.what, r, s.glass.target()).filter(|_| drawn.is_none()) {
                        let full = s.glass.target();
                        s.glass.move_to(out, None)?;
                        s.glass.show()?;
                        s.glass.move_to(full, motion.panel())?;
                    } else if let Some((small, part)) = home(&p.what, r) {
                        let full = s.glass.target();
                        s.glass.move_to(small, None)?;
                        s.glass.show()?;
                        s.glass.move_to(full, motion.panel())?;
                        s.page.unfold(&cx, part)?;
                    } else if let Some(px) = drawn.or_else(|| rises(&p.what, r)) {
                        // Dust rises out of the button, as the windows of programs do, and what it was all along appears under it.
                        let slow = crate::puff::span(fx_open, motion.dust().mul_f32(if in_the_middle(&p.what) { 0.46 } else { 0.42 }), true);
                        let f = p.from;
                        let out = explorer.filter(|_| p.what == What::Files).or((f.w > 0.0).then(|| rect(f.x * k, f.y * k, f.w * k, f.h * k))).map(|b| (b.cx(), b.cy()));
                        if fx_open == Effect::Poeira {
                            let after = if out.is_some() { 0.36 } else { 0.06 };
                            s.glass.arrive(out.unwrap_or(at), 0.97, 0.0, motion.panel(), slow.mul_f32(0.42), slow.mul_f32(after))?;
                        } else {
                            // The picture of it is on its way: the real thing is there when that has arrived.
                            s.glass.arrive(at, 1.0, 0.0, motion.panel(), slow.mul_f32(0.16), slow.mul_f32(0.62))?;
                        }
                        rising.push((r, px, corner(&p.what, r.h) * k, slow, out));
                    } else if motion.rich() && !matches!(p.what, What::Switcher | What::Tip(_)) {
                        s.glass.arrive(at, if matches!(p.what, What::Menu(_)) { 0.80 } else { 0.84 }, 0.0, motion.arrive(), time, Duration::ZERO)?;
                    } else {
                        s.glass.pop_in(at, time)?;
                    }
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    let gone = if s.what == What::Drawer { falls(&s) } else { None };
                    if let Some(out) = beyond(&s.what, s.rect, s.glass.target()).filter(|_| gone.is_none()) {
                        s.glass.sink(out, motion.retreat(), motion.popover() * 2)?;
                    } else if let Some((small, part)) = home(&s.what, s.rect) {
                        s.page.fold(&cx, part)?;
                        s.glass.sink(small, motion.retreat(), motion.popover() * 2)?;
                    } else if let Some((r, px)) = gone.or_else(|| falls(&s)) {
                        parting.push((r, px, corner(&s.what, s.rect.h) * k, if in_the_middle(&s.what) { 0.72 } else { 0.5 }));
                        s.glass.hide()?;
                    } else {
                        s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    }
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        for (r, mut p, q, time, out) in rising {
            let r = px(r, k);
            let r = rect(r.x, r.y, (r.w).trunc(), (r.h).trunc());
            crate::puff::round(&mut p, r.w as usize / 2, r.h as usize / 2, q / 2.0);
            self.puffs.extend(match out {
                Some(o) => crate::puff::Puff::pour(&self.gfx, &self.panels, fx_open, r, p, 2, k, time, o, true),
                None => crate::puff::Puff::gather(&self.gfx, &self.panels, fx_open, r, p, 2, k, time),
            });
        }
        for (r, p, q, slow) in parting {
            self.part(motion, fx_close, r, p, q, slow);
        }
        self.rest(st, motion, dirty);
        // Without it everything still works.
        let _ = self.blur(st, motion, shown);
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// Put what is behind out of focus while a menu or a folder is open.
    fn blur(&mut self, st: &State, motion: Motion, shown: &Shown) -> Result<()> {
        let menu = shown.menu.as_ref().filter(|p| p.monitor == self.m.id && matches!(p.what, What::Menu(_)));
        let folder = matches!(self.sheet.as_ref().map(|s| &s.what), Some(What::Folder(_)));
        let on = st.cfg.look.veil && matches!(self.style.backdrop, Backdrop::Live) && (menu.is_some() || folder);
        // What the menu is about stays as it is.
        let about = menu.filter(|_| self.sheet.is_none()).and_then(|p| self.desk.as_ref()?.around(p.from.x, p.from.y)).map(|a| px(a.0, self.scale));
        let hole = about.or(self.veil.as_ref().filter(|_| on && !folder && menu.is_none()).and_then(|v| v.1));
        if self.veil.as_ref().is_some_and(|v| on && v.1 == hole) || self.veil.is_none() && !on {
            return Ok(());
        }
        let time = motion.popover() + motion.popover() / 2;
        if let Some((old, _)) = self.veil.take() {
            smooth_compose::glass::fade(&old, None, 0.0, time, Duration::ZERO)?;
            self.lifted.push((old, Instant::now() + time));
        }
        if on {
            let v = smooth_compose::fx::veil(&self.gfx, self.area_px(), hole, if st.pal.dark { 0.20 } else { 0.08 })?;
            self.veils.Children()?.InsertAtTop(&v)?;
            smooth_compose::glass::fade(&v, Some(0.0), 1.0, time, Duration::ZERO)?;
            self.veil = Some((v, hole));
        }
        Ok(())
    }
    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = if r.cy() > self.ctx.h / 2.0 { rect(r.x, r.y, r.w, self.ctx.h - r.y) } else { rect(r.x, 0.0, r.w, r.bottom()) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Drop the thumbnail composition device after a display or graphics reset and refresh any open preview.
    pub fn recover_thumbs(&mut self) {
        self.thumbs.recover();
        self.thumbs_for.clear();
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs_at = None;
        } else {
            self.thumbs_for = list;
            self.thumbs_at = Some(Instant::now());
        }
    }
    /// Rebuild thumbnails only when their composition device has been lost.
    pub fn check_thumbs(&mut self) {
        if !self.thumbs.healthy() {
            self.recover_thumbs();
        }
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand. They
    /// cannot travel with it: they go when it sets out, and come when it is there.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        let now = Instant::now();
        let there = self.pop.as_ref().map_or(Duration::ZERO, |s| s.glass.left(now));
        let delay = if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover().max(there) };
        match plan_thumbs(&list, self.thumbs.shows(&list), self.thumbs_at, &self.thumbs_for, now, delay) {
            ThumbPlan::Clear => {
                self.thumbs.clear();
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Shown => {
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Keep => {}
            ThumbPlan::Wait(at) => {
                if !self.thumbs.any(&list) {
                    // The windows of another app, whose panel this was a moment ago.
                    self.thumbs.clear();
                }
                self.thumbs_for = list;
                self.thumbs_at = Some(at);
            }
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        // The pictures are above all of our glass, and a menu has to be read.
        let read = self.menu.is_some();
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().filter(move |s| !(read && s.what == What::Map)).flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| self.to_the_edge(st, b.0, b.1.rect)).collect();
        for r in resting {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(&s.what, s.rect.h) * k) as i32));
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The button for the
    /// desktop has all of its corner.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let corner = i == Island::ShowDesktop && r.right() > self.ctx.w - layout::MARGIN - 1.0;
        let r = if corner { rect(r.x, r.y, self.ctx.w - r.x, r.h) } else { r };
        match layout::column(st) {
            Some(true) => return rect(0.0, r.y, r.right(), r.h),
            Some(false) => return rect(r.x, r.y, self.ctx.w - r.x, r.h),
            None => {}
        }
        // Something else lies between it and the edge.
        if matches!(st.cfg.bar.model, Model::Canto | Model::Sobrado) && i != Island::Apps {
            return r;
        }
        match layout::edge(st, i) {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Menu, Slot::Sheet, Slot::Pop];
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                self.to_the_edge(st, i, f.rect).contains(x, y).then(|| ((x - f.rect.x).min(f.rect.w - 1.0), f.rect.h / 2.0))
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    /// How much room there is, in units of the interface.
    pub fn room(&self) -> (f32, f32) {
        (self.ctx.w, self.ctx.h)
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    /// How far along the row of apps a point in units of the interface is, in pixels.
    fn along(&self, st: &State, at: (f32, f32)) -> f32 {
        let from = self.island(Island::Apps).map_or((0.0, 0.0), |r| (r.x, r.y));
        self.scale * if layout::column(st).is_some() { at.1 - from.1 } else { at.0 - from.0 }
    }
    /// The pointer is over the apps, at `at`, or no longer there.
    pub fn magnify(&self, st: &State, at: Option<(f32, f32)>, motion: Motion) {
        let _ = at.map_or(Ok(()), |a| self.lens.follow(self.along(st, a))).and_then(|_| self.lens.strength(at.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, st: &State, at: (f32, f32)) {
        let _ = self.lens.follow(self.along(st, at));
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let side = layout::column(st).map_or(0.0, |left| if left { -layout::COLUMN - 12.0 } else { layout::COLUMN + 12.0 }) * self.scale;
        let far_off = layout::reach(st);
        let away = |i| if side != 0.0 { 0.0 } else { (if layout::edge(st, i) == Edge::Bottom { far_off } else { -far_off }) * self.scale };
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let dy = away(i);
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: if side != 0.0 { side } else { pull }, y: dy, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: if side != 0.0 { side } else { pull * 0.6 }, y: dy, scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.sky(st, motion);
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.cfg.bar.edge == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let dy = if layout::edge(st, i) == Edge::Bottom { -3.0 } else { 3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = if motion.rich() { s.glass.wobble(0.8, motion.bounce()) } else { s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce())) };
        }
    }
    /// Light spreads from a point of the desktop over all of the screen.
    pub fn light(&mut self, motion: Motion, at: (i32, i32), col: smooth_core::color::Color, time: Duration) {
        if !motion.rich() || time.is_zero() {
            return;
        }
        let r = rect(0.0, 0.0, self.m.w as f32, self.m.h as f32);
        let at = ((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32);
        let Ok(v) = smooth_compose::play::bloom(&self.gfx, r, 0.0, at, col, time) else { return };
        let Ok(all) = self.panels.Children() else { return };
        if let Some((old, _)) = self.sweep.take() {
            let _ = all.Remove(&old);
        }
        // Below what is open, or that could not be read for a moment.
        let _ = all.InsertAtBottom(&v);
        self.sweep = Some((v, Instant::now() + time));
    }
    fn area_px(&self) -> (f32, f32) {
        (self.m.w as f32, self.m.h as f32)
    }
    /// Something that is only there for `time`, above everything.
    fn brief(&mut self, v: Result<smooth_compose::fx::Fx>, time: Duration) {
        // Nobody sees more than this at once, and nothing may pile up.
        if self.briefs.len() > 40 {
            return;
        }
        if let Ok(v) = v {
            if self.panels.Children().and_then(|c| c.InsertAtTop(&v.visual)).is_ok() {
                self.briefs.push((v, Instant::now() + time));
            }
        }
    }
    /// Where the icon of an app is, in pixels of this screen.
    pub fn icon(&self, id: &str) -> Option<Rect> {
        let s = self.surface(Slot::Bar(Island::Apps)).filter(|s| self.side == Side::Here && matches!(s.what, What::Island(_)))?;
        let r = s.page.out.sprites.iter().find(|x| x.key == id)?.r;
        Some(px(r.offset(s.rect.x, s.rect.y), self.scale))
    }
    pub fn icon_picture(&self, id: &str) -> Option<Rc<Bitmap>> {
        let s = self.surface(Slot::Bar(Island::Apps))?;
        s.page.out.sprites.iter().find(|x| x.key == id).and_then(|x| match &x.draw {
            crate::ui::Drawn::Icon(b, _) => Some(b.clone()),
            _ => None,
        })
    }
    /// A wave leaves this place, given in units of the interface.
    pub fn ripple(&mut self, motion: Motion, r: Rect, radius: f32, far: f32, col: smooth_core::color::Color) {
        if !motion.rich() {
            return;
        }
        let (k, time) = (self.scale, motion.ripple());
        for (n, a) in [(0, 1.0), (1, 0.45)] {
            let after = time.mul_f32(0.16 * n as f32);
            let v = smooth_compose::fx::ring(&self.gfx, self.area_px(), px(r, k), radius * k, far * k * if n == 0 { 1.0 } else { 0.7 }, 2.4 * k, col.alpha(col.a * a), time, after);
            self.brief(v, time + after);
        }
    }
    /// What is on the screen there turns into dust. Units of the interface.
    pub fn dust(&mut self, motion: Motion, r: Rect) {
        let r = px(r, self.scale).clip(rect(0.0, 0.0, self.m.w as f32, self.m.h as f32));
        if !motion.rich() || r.w < 4.0 || r.h < 4.0 || self.puffs.len() > 5 || crate::snip::busy() {
            return;
        }
        let Some(p) = smooth_platform::wins::grab(self.m.x + r.x as i32, self.m.y + r.y as i32, r.w as i32, r.h as i32) else { return };
        let r = rect(r.x.trunc(), r.y.trunc(), r.w.trunc(), r.h.trunc()).offset(self.m.x as f32, self.m.y as f32);
        self.part(motion, Effect::Poeira, r, p, 12.0 * self.scale, 1.0);
    }
    /// A picture of what was closed falls to dust where it was. `r`: pixels of the desktop.
    pub fn part(&mut self, motion: Motion, how: Effect, r: Rect, mut px: Vec<u8>, corner: f32, slow: f32) {
        let (w, h) = (r.w as usize, r.h as usize);
        if !motion.rich() || how == Effect::Nenhum || w < 4 || h < 4 || px.len() != w * h * 4 || self.puffs.len() > 4 {
            return;
        }
        crate::puff::round(&mut px, w, h, corner);
        let step = if w * h > if how == Effect::Poeira { 1_300_000 } else { 500_000 } { 2 } else { 1 };
        let px = if step == 2 { crate::puff::half(&px, w, h) } else { px };
        let r = r.offset(-self.m.x as f32, -self.m.y as f32);
        self.puffs.extend(crate::puff::Puff::new(&self.gfx, &self.panels, how, r, px, step, self.scale, crate::puff::span(how, motion.dust().mul_f32(slow), false)));
    }
    /// Show an effect with a window that never was.
    pub fn demo(&mut self, st: &State, motion: Motion, n: usize, how: Effect) {
        use smooth_core::effect::sample;
        if !motion.rich() || how == Effect::Nenhum || self.puffs.len() > 1 {
            return;
        }
        let (k, w, h) = (self.scale, (430.0 * self.scale) as usize & !1, (290.0 * self.scale) as usize & !1);
        let r = rect(((self.m.w as f32 - w as f32) / 2.0).round(), (self.m.h as f32 * 0.40 - h as f32 / 2.0).round(), w as f32, h as f32);
        let mut px = sample(w, h, k, st.pal.accent, st.pal.dark);
        crate::puff::round(&mut px, w, h, 12.0 * k);
        let to = self.icon(smooth_core::tasks::EXPLORER).map_or((self.m.w as f32 / 2.0, self.m.h as f32 - 30.0 * k), |i| (i.cx(), i.cy()));
        if n != 0 {
            let time = crate::puff::span(how, motion.dust().mul_f32(0.85), false);
            let puff = if n == 1 { crate::puff::Puff::pour(&self.gfx, &self.panels, how, r, px, 1, k, time, to, false) } else { crate::puff::Puff::new(&self.gfx, &self.panels, how, r, px, 1, k, time) };
            return self.puffs.extend(puff);
        }
        let time = crate::puff::span(how, motion.dust().mul_f32(0.46), true);
        // When it has come together it stays for a moment.
        let mut stay = || -> Result<()> {
            let l = self.gfx.layer()?;
            l.paint(w as f32, h as f32, 1.0, |p| p.raw(w as u32, h as u32, &px))?;
            l.visual.SetOffset(windows_numerics::Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
            smooth_compose::glass::fade(&l.visual, Some(0.0), 1.0, time.mul_f32(0.12), time.mul_f32(0.66))?;
            self.panels.Children()?.InsertAtTop(&l.visual)?;
            self.fading_drags.push((l.visual.cast()?, Instant::now() + time + Duration::from_millis(650)));
            Ok(())
        };
        let _ = stay();
        self.puffs.extend(crate::puff::Puff::pour(&self.gfx, &self.panels, how, r, px, 1, k, time, to, true));
    }
    /// What can take something that is dragged, in pixels of this screen: the folders and the bar.
    fn homes(&self) -> Vec<(crate::goo::Home, Body)> {
        use crate::goo::Home;
        let k = self.scale;
        let mut v: Vec<_> = self.desk.iter().flat_map(|d| d.tiles()).map(|(n, r, q)| (Home::Tile(n), Body::Box(px(r, k), q * k))).collect();
        if let Some(s) = self.surface(Slot::Bar(Island::Apps)).filter(|s| self.side == Side::Here && matches!(s.what, What::Island(_))) {
            let r = px(s.rect, k);
            // The glass below it, if it lies on some, or what is drawn there.
            let slab = self.bands.iter().map(|b| b.target()).find(|b| b.rect.contains(r.cx(), r.cy()));
            v.push(match slab {
                Some(b) => (Home::Bar, Body::Box(b.rect, b.radius)),
                None if self.figure.as_ref().is_some_and(|f| body(&f.1, self.ctx.h, k).is_some()) => {
                    let b = self.figure.as_ref().and_then(|f| body(&f.1, self.ctx.h, k)).unwrap_or_default();
                    (Home::Bar, b)
                }
                None => {
                    let t = s.glass.target();
                    (Home::Bar, Body::Box(t.rect, t.radius))
                }
            });
        }
        if let Some(s) = self.pop.as_ref().filter(|s| s.what == What::Drawer) {
            let t = s.glass.target();
            v.push((Home::Drawer, match s.page.outline() {
                Some(all) => Body::Lines(all.iter().map(|l| l.iter().map(|q| (t.rect.x + q.0 * k, t.rect.y + q.1 * k)).collect()).collect()),
                None => Body::Box(t.rect, t.radius),
            }));
        }
        v
    }
    /// Something is dragged to here, in pixels of the desktop, and reaches `r` units around that. `None`: no longer.
    /// `inside`: it is one of the icons of the bar.
    pub fn reach_for(&mut self, st: &State, motion: Motion, at: Option<(f32, f32)>, r: f32, inside: bool) {
        use smooth_core::config::Catch;
        let how = st.cfg.look.catch;
        let off = !motion.rich() || how == Catch::Nenhum || crate::snip::busy();
        let Some((x, y)) = at.filter(|_| !off) else {
            if let Some(g) = &mut self.goo {
                g.leave();
            }
            return;
        };
        let (at, r, k) = ((x - self.m.x as f32, y - self.m.y as f32), r * self.scale, self.scale);
        // A long bar takes it only where the apps are.
        let apps = self.surface(Slot::Bar(Island::Apps)).is_some_and(|s| px(s.rect, k).inset(-120.0 * k, -200.0 * k).contains(at.0, at.1));
        let near = |h: &(crate::goo::Home, Body)| smooth_core::goo::nearness(&h.1, at, r, k);
        let bar = |h: &(crate::goo::Home, Body)| h.0 == crate::goo::Home::Bar;
        let best = self.homes().into_iter().filter(|h| if bar(h) { apps } else { !inside }).max_by(|a, b| near(a).total_cmp(&near(b))).filter(|h| near(h) > 0.0);
        // Of many small shapes only those nearby count.
        let best = best.map(|(h, b)| match b {
            Body::Lines(mut v) if v.len() > 6 => {
                let far = |l: &Vec<(f32, f32)>| l.iter().map(|q| (q.0 - at.0).hypot(q.1 - at.1)).fold(f32::MAX, f32::min);
                v.sort_by(|a, b| far(a).total_cmp(&far(b)));
                v.truncate(6);
                (h, Body::Lines(v))
            }
            b => (h, b),
        });
        let Some(home) = best else {
            if let Some(g) = &mut self.goo {
                g.leave();
            }
            return;
        };
        match &mut self.goo {
            Some(g) => g.follow(how, home, at, r),
            None => self.goo = Some(crate::goo::Reach::new(how, home, at, r, k)),
        }
        self.grow(motion);
    }
    /// It was let go of, and what reached for it has it.
    pub fn gulp(&mut self, motion: Motion) {
        if let Some(g) = &mut self.goo {
            g.swallow();
        }
        self.grow(motion);
    }
    /// Which folder is larger than it was.
    fn grow(&mut self, motion: Motion) {
        let Some(g) = &mut self.goo else { return };
        let (old, new) = (g.grown, g.takes());
        if old != new {
            g.grown = new;
            if let Some(d) = &self.desk {
                d.swell(new, motion);
            }
        }
    }
    fn reach_on(&mut self, now: Instant) -> Option<Instant> {
        use crate::goo::Home;
        use crate::goo::Step;
        let g = self.goo.as_mut()?;
        let home = g.home.0;
        match g.step(now) {
            Step::Wait(t) => return Some(t),
            Step::Shape(b) => {
                // Without its shape it can still be dropped there.
                let _ = self.warp(home, b.as_ref());
                if let Some(g) = &mut self.goo {
                    g.move_on();
                }
                return Some(now + Duration::from_millis(7));
            }
            Step::Over => {}
        }
        let _ = self.warp(home, None);
        let g = self.goo.take()?;
        let motion = self.last_motion;
        if let (Some(d), Some(_)) = (&self.desk, g.grown) {
            d.swell(None, motion);
        }
        if g.eaten {
            match home {
                Home::Tile(n) => self.desk.iter().for_each(|d| d.gulp(n, motion)),
                Home::Bar => self.land(Island::Apps, motion),
                Home::Drawer => {}
            }
        }
        None
    }
    /// A folder or the bar takes this shape; `None`: its own.
    fn warp(&mut self, home: crate::goo::Home, to: Option<&smooth_core::goo::Blob>) -> Result<()> {
        if let Some(old) = self.drawn.take().filter(|d| *d != home) {
            self.warp(old, None)?;
        }
        self.drawn = to.map(|_| home);
        if let crate::goo::Home::Tile(n) = home {
            return self.desk.as_mut().map_or(Ok(()), |d| d.warp(n, to));
        }
        let change = |g: &smooth_compose::Glass| match to {
            Some(b) => g.warp(b.bounds(), &|i| b.lines(i)),
            None => g.unwarp(),
        };
        if home == crate::goo::Home::Drawer {
            let k = self.scale;
            let Some(s) = self.pop.as_mut().filter(|s| s.what == What::Drawer) else { return Ok(()) };
            change(&s.glass)?;
            let r = s.glass.target().rect;
            return s.page.spill(k, (r.x, r.y), to);
        }
        let apps = self.surface(Slot::Bar(Island::Apps));
        let mid = apps.map(|s| px(s.rect, self.scale).center_point());
        let slab = self.bands.iter().find(|b| mid.is_some_and(|m| b.target().rect.contains(m.0, m.1)));
        let drawn = self.figure.as_ref().is_some_and(|f| body(&f.1, self.ctx.h, self.scale).is_some());
        if let Some(b) = slab {
            change(b)?;
        }
        // Without glass of its own it goes along, so that no icon is cut off where the bar has grown.
        if let Some(s) = apps.filter(|s| s.glass.is_bare() || slab.is_none() && !drawn || to.is_none()) {
            change(&s.glass)?;
        }
        if slab.is_none() && drawn { self.redraw(to) } else { Ok(()) }
    }
    /// The same for a bar that is drawn. Only the part that changes is painted.
    fn redraw(&mut self, to: Option<&smooth_core::goo::Blob>) -> Result<()> {
        let (Some((l, f)), Some((pal, rim))) = (&self.figure, &self.figure_ink) else { return Ok(()) };
        let k = self.scale;
        let a = f.area(self.ctx.h);
        let put = |r: Rect| l.visual.SetOffset(windows_numerics::Vector3 { X: r.x, Y: r.y, Z: 0.0 });
        let Some(b) = to else {
            if self.spread.take().is_some() {
                l.paint(a.w, a.h, k, |p| sketch(p, *f, rect(0.0, 0.0, a.w, a.h), &[], pal, *rim))?;
                put(px(a, k))?;
            }
            return Ok(());
        };
        const MORE: f32 = 190.0;
        let (all, before) = match self.spread {
            Some(s) => s,
            None => {
                // Room for what it becomes, up to the edge of the screen.
                let t = (a.y - MORE).max(0.0);
                let d = rect(a.x, t, a.w, (a.bottom() + MORE).min(self.ctx.h) - t);
                let d = if matches!(f, layout::Figure::Step { .. }) {
                    let x = (d.x - MORE).max(0.0);
                    rect(x, d.y, (d.right() + MORE).min(self.ctx.w) - x, d.h)
                } else {
                    d
                };
                if d != a {
                    l.paint(d.w, d.h, k, |p| sketch(p, *f, a.offset(-d.x, -d.y), &[], pal, *rim))?;
                    put(px(d, k))?;
                }
                (px(d, k), Rect::default())
            }
        };
        let now = b.bounds().inset(-12.0 * k, -12.0 * k);
        let part = if before.w > 0.0 {
            let (x, y) = (before.x.min(now.x), before.y.min(now.y));
            rect(x, y, before.right().max(now.right()) - x, before.bottom().max(now.bottom()) - y)
        } else {
            now
        };
        let more: Vec<Vec<(f32, f32)>> = b.lines(0.0).into_iter().map(|v| v.into_iter().map(|p| ((p.0 - all.x) / k, (p.1 - all.y) / k)).collect()).collect();
        l.patch(part.offset(-all.x, -all.y), k, |p| sketch(p, *f, a.offset(-all.x / k, -all.y / k), &more, pal, *rim))?;
        self.spread = Some((all, now));
        Ok(())
    }
    /// What is behind our own things in a place of the desktop.
    pub fn behind(&self, r: Rect) -> Option<Vec<u8>> {
        let (x, y, w, h) = (r.x as i32, r.y as i32, r.w as i32, r.h as i32);
        // Nothing of ours is in the way most of the time.
        if self.pop.is_some() || self.sheet.is_some() || self.menu.is_some() || !self.leaving.is_empty() {
            return smooth_platform::wins::grab_behind(self.show, x, y, w, h);
        }
        smooth_platform::wins::grab(x, y, w, h)
    }
    pub fn holds(&self, r: Rect) -> bool {
        r.x >= self.m.x as f32 && r.y >= self.m.y as f32 && r.right() <= (self.m.x + self.m.w) as f32 && r.bottom() <= (self.m.y + self.m.h) as f32
    }
    /// The same picture over a window that will be gone in a moment.
    pub fn keep(&mut self, h: isize, r: Rect, px: &[u8]) {
        if !self.holds(r) || px.len() != (r.w * r.h) as usize * 4 || self.side == Side::Gone || crate::snip::busy() {
            return;
        }
        self.release(h);
        if let Ok(layer) = self.sheet_of(r, px) {
            self.covers.push(Cover { h, r, layer, until: Instant::now() + Duration::from_millis(550), formed: true });
        }
    }
    /// Its dust is there, or it stays after all.
    pub fn release(&mut self, h: isize) {
        self.covers.iter_mut().filter(|c| c.h == h).for_each(|c| c.until = Instant::now());
    }
    fn sheet_of(&self, r: Rect, px: &[u8]) -> Result<Layer> {
        let l = self.gfx.layer()?;
        l.visual.SetOffset(windows_numerics::Vector3 { X: r.x - self.m.x as f32, Y: r.y - self.m.y as f32, Z: 0.0 })?;
        l.paint(r.w, r.h, 1.0, |p| p.raw(r.w as u32, r.h as u32, px))?;
        self.under.Children()?.InsertAtTop(&l.visual)?;
        Ok(l)
    }
    /// A window is about to be here, in pixels of the desktop. `px`, what was there before, hides it until it has come together.
    pub fn cover(&mut self, motion: Motion, h: isize, r: Rect, px: &[u8]) -> bool {
        if !motion.rich() || !self.holds(r) || r.w < 60.0 || r.h < 60.0 || px.len() != (r.w * r.h) as usize * 4 || self.covers.len() > 1 || self.side == Side::Gone || crate::snip::busy() {
            return false;
        }
        let Ok(layer) = self.sheet_of(r, px) else { return false };
        // Whatever goes wrong, nobody waits longer than this for a window.
        self.covers.push(Cover { h, r, layer, until: Instant::now() + Duration::from_millis(420), formed: false });
        true
    }
    /// The window behind a cover comes together: out of its icon, or out of dust from all around. `px` is half as large as `r`.
    pub fn form(&mut self, motion: Motion, h: isize, r: Rect, px: Vec<u8>, icon: Option<Rect>) {
        let Some(c) = self.covers.iter_mut().find(|c| c.h == h && !c.formed) else { return };
        // It is somewhere else than it was said to be.
        if c.r != r {
            c.until = Instant::now();
            return;
        }
        let how = self.fx[0];
        let (all, time) = (self.m.clone(), crate::puff::span(how, motion.dust().mul_f32(0.46), true));
        let q = r.offset(-all.x as f32, -all.y as f32);
        let puff = match icon {
            Some(i) => crate::puff::Puff::pour(&self.gfx, &self.under, how, q, px, 2, self.scale, time, (i.cx() - all.x as f32, i.cy() - all.y as f32), true),
            None => crate::puff::Puff::gather(&self.gfx, &self.under, how, q, px, 2, self.scale, time),
        };
        if let Ok(p) = puff {
            self.puffs.push(p);
            (c.formed, c.until) = (true, Instant::now() + time.mul_f32(crate::puff::WHOLE + 0.02));
        }
    }
    pub fn uncover(&mut self, h: isize) {
        self.covers.iter_mut().filter(|c| c.h == h && !c.formed).for_each(|c| c.until = Instant::now());
    }
    /// A window becomes dust that runs into its icon. Both in pixels of the desktop.
    /// Without a picture it is glass that does.
    pub fn pour(&mut self, motion: Motion, r: Rect, px: Option<Vec<u8>>, icon: Rect, col: smooth_core::color::Color) -> bool {
        let all = rect(self.m.x as f32, self.m.y as f32, self.m.w as f32, self.m.h as f32);
        let how = self.fx[1];
        if !motion.rich() || how == Effect::Nenhum || r.w < 60.0 || r.h < 60.0 || self.puffs.len() > 3 || self.side == Side::Gone || crate::snip::busy() {
            return false;
        }
        let (mut r, mut px) = (rect(r.x.trunc(), r.y.trunc(), r.w.trunc(), r.h.trunc()), px);
        if px.is_none() || r.x < all.x || r.y < all.y || r.right() > all.right() || r.bottom() > all.bottom() {
            // Only what is on this screen.
            let q = r.clip(all);
            let q = rect(q.x.trunc(), q.y.trunc(), q.w.trunc(), q.h.trunc());
            px = px.filter(|p| p.len() == (r.w * r.h) as usize * 4).map(|p| {
                let (w, x, y) = (r.w as usize, (q.x - r.x) as usize, (q.y - r.y) as usize);
                (y..y + q.h as usize).flat_map(|v| p[(v * w + x) * 4..(v * w + x + q.w as usize) * 4].iter().copied()).collect()
            });
            r = q;
        }
        let (w, h) = (r.w as usize, r.h as usize);
        if w < 60 || h < 60 {
            return false;
        }
        let (step, px) = match px.filter(|p| p.len() == w * h * 4) {
            Some(mut p) => {
                crate::puff::round(&mut p, w, h, 8.0 * self.scale);
                (2, crate::puff::half(&p, w, h))
            }
            None => (3, crate::puff::pane(w / 3, h / 3, col)),
        };
        let to = (icon.cx() - all.x, icon.cy() - all.y);
        self.puffs.extend(crate::puff::Puff::pour(&self.gfx, &self.panels, how, r.offset(-all.x, -all.y), px, step, self.scale, crate::puff::span(how, motion.dust().mul_f32(if how == Effect::Poeira { 0.62 } else { 0.85 }), false), to, false));
        true
    }
    /// A window was here, in pixels of the desktop: a pane of glass in its place falls to dust.
    pub fn shatter(&mut self, motion: Motion, r: Rect, col: smooth_core::color::Color) {
        const STEP: usize = 3;
        let r = r.offset(-self.m.x as f32, -self.m.y as f32).clip(rect(0.0, 0.0, self.m.w as f32, self.m.h as f32));
        let how = self.fx[2];
        if !motion.rich() || how == Effect::Nenhum || r.w < 40.0 || r.h < 40.0 || self.puffs.len() > 2 || self.side == Side::Gone {
            return;
        }
        let p = crate::puff::pane(r.w as usize / STEP, r.h as usize / STEP, col);
        self.puffs.extend(crate::puff::Puff::new(&self.gfx, &self.panels, how, r, p, STEP, self.scale, crate::puff::span(how, motion.dust().mul_f32(0.72), false)));
    }
    /// What the user means at a point: the row, the tile or the message that is there, not the small button on it.
    pub fn whole(&self, x: f32, y: f32, small: Rect) -> Option<Rect> {
        let pick = |all: Vec<Rect>| all.into_iter().filter(|r| r.w * r.h > (small.w * small.h * 1.6).max(700.0) && (small.h < 1.0 || r.h < 300.0 && r.w < 900.0)).min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)));
        for s in [&self.sheet, &self.pop].into_iter().flatten().chain(self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1)).filter(|s| s.rect.contains(x, y)) {
            let all = s.page.around(x - s.rect.x, y - s.rect.y).into_iter().map(|r| r.offset(s.rect.x, s.rect.y)).collect();
            let line = rect(s.rect.x + 12.0, small.y - 6.0, s.rect.w - 24.0, small.h + 12.0);
            let found = pick(all);
            // From a menu it is known exactly, or not at all.
            return if small.h < 1.0 { found } else { Some(found.unwrap_or(if s.rect.h < 120.0 { s.rect } else { line })) };
        }
        let (card, all) = self.desk.as_ref()?.around(x, y)?;
        Some(pick(all).unwrap_or(card))
    }
    /// The list that is open there, or the card.
    pub fn lot(&self, x: f32, y: f32) -> Option<Rect> {
        for s in [&self.sheet, &self.pop].into_iter().flatten().chain(self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1)).filter(|s| s.rect.contains(x, y)) {
            return Some(s.page.list().map_or(s.rect, |r| r.offset(s.rect.x, s.rect.y)));
        }
        self.desk.as_ref()?.around(x, y).map(|a| a.0)
    }
    /// Glass flows from one place to another, both in pixels of the desktop.
    pub fn flow(&mut self, motion: Motion, from: (Rect, f32), to: (Rect, f32), icon: Option<&Bitmap>, col: smooth_core::color::Color) {
        if !motion.rich() || self.side == Side::Gone {
            return;
        }
        let here = |(r, q): (Rect, f32)| (r.offset(-self.m.x as f32, -self.m.y as f32), q * self.scale);
        let (time, line) = (motion.flow(), 1.6 * self.scale);
        self.brief(smooth_compose::fx::flow(&self.gfx, self.area_px(), here(from), here(to), icon, col, line, time), time);
    }
    /// The volume as waves that leave the pill, the brightness as light around it. `v` from 0 to 1.
    pub fn level(&mut self, motion: Motion, v: f32, light: bool, col: smooth_core::color::Color) {
        let Some((r, on)) = self.surface(Slot::Bar(Island::Pill)).filter(|_| motion.rich() && self.side.shows(Island::Pill)).map(|s| (s.rect, matches!(s.what, What::Island(_)))) else { return };
        let k = self.scale;
        if on {
            if let Some(s) = self.surface(Slot::Bar(Island::Pill)) {
                let _ = s.glass.wobble(0.25 + 0.55 * v, motion.bounce());
            }
        }
        if light {
            let time = motion.ripple() + motion.ripple() / 2;
            let at = (r.cx() * k, r.cy() * k);
            let reach = ((r.w * 0.6 + 60.0 + 260.0 * v) * k, (50.0 + 170.0 * v) * k);
            self.brief(smooth_compose::fx::glow(&self.gfx, at, reach, col.alpha(0.62), 0.25 + 0.75 * v, time), time);
        } else {
            self.ripple(motion, r, r.h / 2.0, 6.0 + 34.0 * v, col.alpha(0.30 + 0.55 * v));
        }
    }
    /// The light in the glass under the pointer.
    pub fn shine(&self, slot: Slot, at: Option<(f32, f32)>, motion: Motion) {
        let at = at.map(|(x, y)| (x * self.scale, y * self.scale));
        if let Some(s) = self.surface(slot) {
            let _ = s.glass.shine(at, motion.popover());
        }
        if matches!(slot, Slot::Bar(_)) {
            for b in &self.bands {
                let _ = b.shine(at, motion.popover());
            }
        }
    }
    /// The pill swells with the voice.
    pub fn breathe(&self, motion: Motion, loud: f32) {
        if let Some(s) = self.surface(Slot::Bar(Island::Pill)).filter(|_| motion.rich()) {
            let _ = s.glass.swell(1.0 + 0.055 * loud.clamp(0.0, 1.0), motion.follow());
        }
    }
    /// The widgets come in once more.
    pub fn again(&mut self, st: &State, motion: Motion) {
        self.desk_do(st, motion, |cx, d| d.again(cx));
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
        if let Some(d) = &self.desk {
            d.vanish(gone);
        }
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        if let Some((v, t)) = self.sweep.take() {
            if now >= t {
                let _ = self.panels.Children().and_then(|c| c.Remove(&v));
            } else {
                soon(Some(t));
                self.sweep = Some((v, t));
            }
        }
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.desk.as_mut().and_then(|d| d.tick(now)));
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        let panels = &self.panels;
        self.briefs.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(&v.visual));
            }
            now < *t
        });
        soon(self.briefs.iter().map(|f| f.1).min());
        let veils = &self.veils;
        self.lifted.retain(|(v, t)| {
            if now >= *t {
                let _ = veils.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.lifted.iter().map(|f| f.1).min());
        let under = &self.under;
        self.covers.retain(|c| {
            if now >= c.until {
                let _ = under.Children().and_then(|v| v.Remove(&c.layer.visual));
            }
            now < c.until
        });
        soon(self.covers.iter().map(|c| c.until).min());
        let bars = &self.bars;
        self.faded.retain(|(l, t)| {
            if now >= *t {
                let _ = bars.Children().and_then(|v| v.Remove(&l.visual));
            }
            now < *t
        });
        soon(self.faded.iter().map(|f| f.1).min());
        self.puffs.retain_mut(|p| {
            let t = p.tick(now);
            soon(t);
            t.is_some()
        });
        soon(self.reach_on(now));
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        if crate::snip::busy() {
            return;
        }
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.strip = None;
        self.across = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[derive(Debug, PartialEq)]
enum ThumbPlan {
    Clear,
    Shown,
    Keep,
    Wait(Instant),
}

/// Decide whether live window previews need a new reveal timer. Repeated refreshes while a popover
/// is still opening must keep the first deadline instead of pushing it forward indefinitely.
fn plan_thumbs(list: &[(isize, Rect)], shown: bool, pending_at: Option<Instant>, pending_for: &[(isize, Rect)], now: Instant, delay: Duration) -> ThumbPlan {
    if list.is_empty() {
        return ThumbPlan::Clear;
    }
    if shown {
        return ThumbPlan::Shown;
    }
    if pending_at.is_some() && pending_for == list {
        return ThumbPlan::Keep;
    }
    ThumbPlan::Wait(now + delay)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refreshes_do_not_starve_pending_window_previews() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(180);
        let a = [(1, rect(10.0, 20.0, 160.0, 90.0))];
        let b = [(2, rect(10.0, 20.0, 160.0, 90.0))];

        assert_eq!(plan_thumbs(&a, false, None, &[], t0, delay), ThumbPlan::Wait(t0 + delay));
        // Another refresh arrives before the reveal deadline: keep the original deadline.
        assert_eq!(plan_thumbs(&a, false, Some(t0 + delay), &a, t0 + Duration::from_millis(80), delay), ThumbPlan::Keep);
        // Once shown on a healthy device, no extra timer is armed.
        assert_eq!(plan_thumbs(&a, true, None, &[], t0 + delay, delay), ThumbPlan::Shown);
        // Switching to another app reschedules for the new target.
        assert_eq!(plan_thumbs(&b, false, Some(t0 + delay), &a, t0 + Duration::from_millis(100), delay), ThumbPlan::Wait(t0 + Duration::from_millis(100) + delay));
        // If the preview device is lost (`shown == false`), a refresh schedules recovery immediately.
        assert_eq!(plan_thumbs(&a, false, None, &[], t0 + Duration::from_secs(5), delay), ThumbPlan::Wait(t0 + Duration::from_secs(5) + delay));
        assert_eq!(plan_thumbs(&[], false, Some(t0 + delay), &a, t0, delay), ThumbPlan::Clear);
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.floating_panels = true;
        assert_eq!(grows_from(&st, &What::Home), Some(Island::Pill));
        st.cfg.bar.model = Model::Horizonte;
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            for what in [What::Home, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(grows_from(&st, &What::Start), None);
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
