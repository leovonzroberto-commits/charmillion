//! What rests on the desktop of one screen, widgets and folders: a pair of windows like that of the bar, but behind all others.
use crate::acts::At;
use crate::app::App;
use crate::layout;
use crate::overlay::{Panel, Slot};
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::Spot;
use crate::views::{self, folder};
use crate::win::{self, Button, Ev};
use smooth_compose::{Gfx, GlassStyle};
use smooth_core::config::{DeskItem, Edge, Model};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::util::{self, Monitor};
use std::rc::Rc;
use std::time::Instant;
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

const GAP: f32 = 12.0;
const EDGE: f32 = 24.0;
/// The first column of icons on the desktop.
const ICONS: f32 = 104.0;
/// Pointer travel that turns a click into moving a folder.
const DRAG: f32 = 6.0;

/// A button that went down: on what, with which button, where, and the corner of the folder from there.
struct Down {
    at: (What, Option<Place>),
    button: Button,
    from: (f32, f32),
    grip: Option<(What, f32, f32)>,
    /// On the bar at the side of its list.
    rail: bool,
    /// By its lower right corner: its size changes.
    size: bool,
}

pub struct Desk {
    m: Monitor,
    show: isize,
    pub input: isize,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    cards: Vec<Surface>,
    /// Taken away, but still to be seen.
    leaving: Vec<Surface>,
    puffs: Vec<crate::puff::Puff>,
    /// How many things each folder had when it was drawn last.
    held: Vec<usize>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    hot: Option<(What, Place)>,
    down: Option<Down>,
    front: bool,
    /// The folder that is out of shape.
    drawn: Option<usize>,
}

/// Cards from the top along one side; those that do not fit start another column towards the middle.
fn columns(cards: &[(What, f32)], w: f32, top: f32, bottom: f32, left: bool) -> Vec<(What, Rect)> {
    let (mut col, mut y) = (0, top);
    let mut v = vec![];
    for (i, h) in cards {
        if y + h > bottom && y > top {
            (col, y) = (col + 1, top);
        }
        // Half of the screen stays free for icons and folders.
        if col > 0 && (col + 1) as f32 * (views::desk::W + GAP) + EDGE > w * 0.5 || y + h > bottom {
            break;
        }
        let off = EDGE + col as f32 * (views::desk::W + GAP);
        v.push((i.clone(), rect(if left { off } else { w - off - views::desk::W }, y, views::desk::W, *h)));
        y += h + GAP;
    }
    v
}
fn meets(a: &Rect, b: &Rect) -> bool {
    a.x < b.right() + GAP && b.x < a.right() + GAP && a.y < b.bottom() + GAP && b.y < a.bottom() + GAP
}
/// Nobody lies on anybody: who is further down makes room. Without room below he stays where he is.
fn settle(v: &mut [Rect], bottom: f32) {
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_by(|a, b| v[*a].y.total_cmp(&v[*b].y));
    for n in 1..order.len() {
        let mut r = v[order[n]];
        for m in &order[..n] {
            let o = v[*m];
            if r.x < o.right() && o.x < r.right() && r.y < o.bottom() + GAP - 0.5 && o.y < r.bottom() {
                r.y = o.bottom() + GAP;
            }
        }
        if r.bottom() <= bottom {
            v[order[n]] = r;
        }
    }
}
/// Where something let go of comes to rest: in line with what is near, otherwise on a grid.
fn snap(r: Rect, others: &[Rect]) -> (f32, f32) {
    const NEAR: f32 = 16.0;
    let best = |v: f32, all: Vec<f32>| all.into_iter().filter(|a| (a - v).abs() <= NEAR && *a >= 0.0).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())).unwrap_or((v / GAP).round() * GAP).max(0.0);
    let x = others.iter().flat_map(|o| [o.x, o.right() + GAP, o.x - GAP - r.w, o.right() - r.w]).collect();
    let y = others.iter().flat_map(|o| [o.y, o.bottom() + GAP, o.y - GAP - r.h, o.bottom() - r.h]).collect();
    (best(r.x, x), best(r.y, y))
}
/// The first place for something of this size that is still free, line by line.
fn free(taken: &[(What, Rect)], s: (f32, f32), w: f32, top: f32, bottom: f32, from: f32) -> Option<Rect> {
    let mut y = top;
    while y + s.1 <= bottom {
        let mut x = from;
        while x + s.0 <= w - EDGE {
            let r = rect(x, y, s.0, s.1);
            match taken.iter().find(|t| meets(&t.1, &r)) {
                // Nothing fits before the end of what is in the way.
                Some(t) => x = t.1.right() + GAP,
                None => return Some(r),
            }
        }
        y += GAP;
    }
    None
}

fn places(st: &State, w: f32, h: f32) -> Vec<(What, Rect)> {
    let cfg = &st.cfg;
    let (mut top, mut bottom) = (EDGE, h - EDGE);
    let (room, model) = (layout::reach(st).max(layout::STRIP) + GAP, cfg.bar.model);
    // In a corner it is only in the way of what is at that side.
    let room = if model == Model::Canto { layout::STRIP + GAP } else { room };
    if model != Model::Lateral {
        if cfg.bar.edge == Edge::Top || model.split() {
            top = if cfg.bar.edge == Edge::Top { room } else { layout::STRIP + GAP };
        }
        if cfg.bar.edge == Edge::Bottom || model == Model::Topo {
            bottom = h - if cfg.bar.edge == Edge::Bottom { room } else { layout::STRIP + GAP };
        }
    }
    let column = layout::column(st);
    // Next to an upright bar everything begins further in.
    let (shift, w) = (if column == Some(true) { layout::COLUMN } else { 0.0 }, w - if column.is_some() { layout::COLUMN } else { 0.0 });
    let (stay, rest): (Vec<DeskItem>, Vec<DeskItem>) = cfg.desk.items.iter().partition(|i| cfg.desk.spot(**i).is_some());
    let mut put = vec![];
    let mut v: Vec<(What, Rect)> = vec![];
    for i in stay {
        let (x, y) = cfg.desk.spot(i).unwrap_or_default();
        let h = views::desk::height(st, i);
        put.push(What::Desk(i));
        v.push((What::Desk(i), rect(x.clamp(0.0, (w + shift - views::desk::W).max(0.0)), y.clamp(0.0, (bottom - h).max(0.0)), views::desk::W, h)));
    }
    let cards: Vec<_> = rest.into_iter().map(|i| (What::Desk(i), views::desk::height(st, i))).collect();
    if v.is_empty() {
        v = columns(&cards, w, top, bottom, cfg.desk.left);
    } else {
        // Who comes later takes what is free where the column was.
        for (what, h) in cards {
            let to = (0..4).find_map(|k| {
                let off = EDGE + k as f32 * (views::desk::W + GAP);
                let x = if cfg.desk.left { off } else { w - off - views::desk::W };
                let steps = ((bottom - top - h) / GAP).floor().max(-1.0) as i32;
                (0..=steps).map(|s| rect(x, top + s as f32 * GAP, views::desk::W, h)).find(|r| r.x >= 0.0 && !v.iter().any(|o| meets(&o.1, r)))
            });
            v.extend(to.map(|r| (what, r)));
        }
    }
    let hand = st.carry.as_ref().filter(|c| matches!(c.0, What::Desk(_)));
    let (mut still, free_now): (Vec<_>, Vec<_>) = v.into_iter().partition(|c| hand.is_none_or(|h| h.0 != c.0));
    if !put.is_empty() {
        let mut r: Vec<Rect> = still.iter().map(|c| c.1).collect();
        settle(&mut r, bottom);
        still.iter_mut().zip(r).for_each(|(c, r)| c.1 = r);
    }
    if let (Some(h), Some((what, r))) = (hand, free_now.into_iter().next()) {
        // It goes wherever the pointer goes, over the others.
        put.push(what.clone());
        still.push((what, rect(h.1, h.2, r.w, r.h)));
    }
    let mut v = still;
    let (mut loose, mut fixed) = (vec![], vec![]);
    for (n, f) in cfg.desk.folders.iter().enumerate() {
        let s = folder::tile_size(st, n);
        fixed.push((What::Tile(n), s, f.at));
    }
    fixed.extend(cfg.desk.own.iter().map(|o| (What::Own(o.id, o.kind), o.size.units(), o.at)));
    for (what, s, at) in fixed {
        let at = st.carry.as_ref().filter(|c| c.0 == what).map(|c| (c.1, c.2)).or(at);
        match at {
            Some((x, y)) => {
                put.push(what.clone());
                v.push((what, rect(x.clamp(0.0, (w - s.0).max(0.0)), y.clamp(0.0, (bottom - s.1).max(0.0)), s.0, s.1)))
            }
            None => loose.push((what, s)),
        }
    }
    for (n, (what, s)) in loose.into_iter().enumerate() {
        // Without room they lie on top of each other: what is in them is nowhere else to be seen.
        let k = n as f32 % 8.0;
        let r = free(&v, s, w, top, bottom, EDGE + ICONS).unwrap_or(rect(EDGE + ICONS + k * 44.0, top + k * 36.0, s.0, s.1));
        v.push((what, r));
    }
    // A folder the user has put somewhere is there already.
    for (what, r) in v.iter_mut() {
        if !put.contains(what) {
            r.x += shift;
        }
    }
    v
}

impl Desk {
    pub fn new(gfx: &Rc<Gfx>, m: &Monitor) -> Result<Desk> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        let inside = || -> Result<Desk> {
            let c = &gfx.compositor;
            let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
            let root = c.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            Ok(Desk { m: m.clone(), show, input, _target: target, root, cards: vec![], leaving: vec![], puffs: vec![], held: vec![], region: vec![], hot: None, down: None, front: false, drawn: None })
        };
        let d = inside().inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })?;
        for h in [show, input] {
            win::layer(h, false);
            win::visible(h, true);
        }
        Ok(d)
    }

    pub fn refresh(&mut self, cx: &Cx, style: &GlassStyle, dirty: u32) -> Result<()> {
        let want = places(cx.st, cx.ctx.w, cx.ctx.h);
        let root = self.root.Children()?;
        let rich = cx.motion.rich();
        let first = self.cards.is_empty();
        let mut k = 0;
        while k < self.cards.len() {
            if want.iter().any(|w| w.0 == self.cards[k].what) {
                k += 1;
                continue;
            }
            let s = self.cards.remove(k);
            let r = px(s.rect, cx.scale);
            let gone = if rich && matches!(s.what, What::Desk(_)) && !crate::snip::busy() { smooth_platform::wins::grab(self.m.x + r.x as i32, self.m.y + r.y as i32, r.w as i32, r.h as i32) } else { None };
            if let Some(p) = gone {
                // A widget that is taken off turns into dust.
                self.puffs.push(crate::puff::Puff::new(cx.gfx, &self.root, smooth_core::config::Effect::Poeira, r, p, 1, cx.scale, cx.motion.dust())?);
                root.Remove(&s.glass.root)?;
            } else if rich {
                s.glass.pop_out(cx.motion.popover())?;
                self.leaving.push(s);
            } else {
                root.Remove(&s.glass.root)?;
            }
        }
        let held: Vec<usize> = cx.st.cfg.desk.folders.iter().map(|f| f.items.len()).collect();
        // With another number of folders nobody knows which is which.
        let more = |n: usize| self.held.len() == held.len() && self.held.get(n) < held.get(n);
        let fuller: Vec<usize> = (0..held.len()).filter(|n| rich && more(*n)).collect();
        self.held = held;
        // From the top left, one after another.
        let mut order: Vec<usize> = (0..want.len()).collect();
        order.sort_by(|a, b| (want[*a].1.y + want[*a].1.x * 0.3).total_cmp(&(want[*b].1.y + want[*b].1.x * 0.3)));
        for (n, (what, r)) in want.iter().enumerate() {
            // What hangs on the pointer goes with it, everything else glides.
            let carried = cx.st.carry.as_ref().is_some_and(|c| c.0 == *what);
            match self.cards.iter_mut().find(|c| c.what == *what) {
                Some(s) => s.update(cx, what, *r, dirty, cx.motion.feedback().filter(|_| !carried))?,
                None => {
                    let s = Surface::new(cx, style, (self.m.w as f32, self.m.h as f32), what, *r, (0.5, 0.0))?;
                    root.InsertAtTop(&s.glass.root)?;
                    if rich {
                        let turn = if first { order.iter().position(|o| *o == n).unwrap_or(0) } else { 0 };
                        self.enter(cx, &s, *r, turn)?;
                    } else {
                        s.glass.show()?;
                    }
                    self.cards.push(s);
                }
            }
        }
        for n in fuller {
            // It has taken something in.
            if let Some(s) = self.cards.iter().find(|s| s.what == What::Tile(n)) {
                s.glass.wobble(1.0, cx.motion.bounce())?;
            }
        }
        let k = cx.scale;
        let v: Vec<_> = want
            .iter()
            .map(|(w, r)| {
                let q = px(*r, k);
                (q.x as i32, q.y as i32, q.right() as i32, q.bottom() as i32, (views::radius(w, r.h) * k) as i32)
            })
            .collect();
        if v != self.region {
            let b = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            win::place(self.input, self.m.x + b.0, self.m.y + b.1, b.2, b.3);
            win::region(self.input, (b.0, b.1), &v);
            self.region = v;
        }
        Ok(())
    }
    fn enter(&self, cx: &Cx, s: &Surface, r: Rect, turn: usize) -> Result<()> {
        let q = px(r, cx.scale);
        s.glass.arrive((q.cx(), q.cy()), 0.84, 34.0 * cx.scale, cx.motion.arrive(), cx.motion.popover() * 2, cx.motion.turn(turn))
    }
    /// All of them once more, as if they had just come.
    pub fn again(&self, cx: &Cx) {
        let mut v: Vec<&Surface> = self.cards.iter().collect();
        v.sort_by(|a, b| (a.rect.y + a.rect.x * 0.3).total_cmp(&(b.rect.y + b.rect.x * 0.3)));
        for (n, s) in v.into_iter().enumerate().filter(|_| cx.motion.rich()) {
            let _ = self.enter(cx, s, s.rect, n);
        }
    }
    pub fn recolor(&mut self, cx: &Cx, time: std::time::Duration) -> Result<()> {
        self.hot = None;
        self.cards.iter_mut().try_for_each(|s| s.recolor(cx, time))
    }
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle) -> Result<()> {
        self.hot = None;
        self.cards.iter_mut().try_for_each(|s| s.redo(cx, style))
    }
    /// The card at a point, in units of the interface, and what is on it there.
    fn hit(&self, x: f32, y: f32) -> Option<(&Surface, Option<Place>)> {
        self.cards.iter().rev().find_map(|s| s.local(x, y).map(|(px, py)| (s, s.page.hit(px, py))))
    }
    pub fn covers(&self, x: f32, y: f32) -> bool {
        self.hit(x, y).is_some()
    }
    /// The card at a point, and all that can be clicked there.
    pub fn around(&self, x: f32, y: f32) -> Option<(Rect, Vec<Rect>)> {
        let (s, _) = self.hit(x, y)?;
        Some((s.rect, s.page.around(x - s.rect.x, y - s.rect.y).into_iter().map(|r| r.offset(s.rect.x, s.rect.y)).collect()))
    }
    pub fn card(&self, w: &What) -> Option<Rect> {
        self.cards.iter().find(|c| c.what == *w).map(|c| c.rect)
    }
    /// What is about to be carried around is above the others.
    fn raise(&self, w: &What) -> Result<()> {
        let Some(s) = self.cards.iter().find(|s| s.what == *w) else { return Ok(()) };
        let root = self.root.Children()?;
        root.Remove(&s.glass.root)?;
        root.InsertAtTop(&s.glass.root)
    }
    /// The folder under a point.
    pub fn folder_at(&self, x: f32, y: f32) -> Option<usize> {
        match self.hit(x, y)?.0.what {
            What::Tile(n) => Some(n),
            _ => None,
        }
    }
    /// The folders, as places on the screen, and how round they are.
    pub fn tiles(&self) -> impl Iterator<Item = (usize, Rect, f32)> + '_ {
        self.cards.iter().filter_map(|s| if let What::Tile(n) = s.what { Some((n, s.rect, views::radius(&s.what, s.rect.h))) } else { None })
    }
    /// A folder that is about to take something is a little larger than the others.
    pub fn swell(&self, n: Option<usize>, motion: Motion) {
        for s in &self.cards {
            if let What::Tile(k) = s.what {
                let _ = s.glass.swell(if n == Some(k) { 1.045 } else { 1.0 }, motion.follow());
            }
        }
    }
    /// A folder takes this shape; `None`: that of a folder.
    pub fn warp(&mut self, n: usize, to: Option<&smooth_core::goo::Blob>) -> Result<()> {
        let Some(s) = self.cards.iter().find(|s| s.what == What::Tile(n)) else { return Ok(()) };
        let Some(b) = to else {
            self.drawn = None;
            return s.glass.unwarp();
        };
        if self.drawn.replace(n) != Some(n) {
            // It reaches over the others.
            let root = self.root.Children()?;
            root.Remove(&s.glass.root)?;
            root.InsertAtTop(&s.glass.root)?;
        }
        s.glass.warp(b.bounds(), &|i| b.lines(i))
    }
    pub fn gulp(&self, n: usize, motion: Motion) {
        if let Some(s) = self.cards.iter().find(|s| s.what == What::Tile(n)) {
            let _ = s.glass.wobble(1.0, motion.bounce());
        }
    }
    /// A place on a card and where that is on the screen.
    fn spot(&self, at: &(What, Place)) -> Option<(Spot, Rect)> {
        let s = self.cards.iter().find(|c| c.what == at.0)?;
        Some((s.page.spot(at.1)?.clone(), s.page.place(at.1)?.offset(s.rect.x, s.rect.y)))
    }
    pub fn hover(&mut self, cx: &Cx, at: Option<(What, Place)>) {
        if self.hot == at {
            return;
        }
        for s in &mut self.cards {
            let on = at.as_ref().filter(|a| a.0 == s.what).map(|a| a.1);
            let _ = s.page.hover(cx, on);
            if cx.motion.rich() {
                let _ = s.glass.lift(if on.is_some() { -4.0 * cx.scale } else { 0.0 }, cx.motion.follow());
            }
        }
        self.hot = at;
    }
    /// The light in the glass that is under the pointer.
    pub fn shine(&self, cx: &Cx, at: Option<(f32, f32)>) {
        for s in &self.cards {
            let on = at.filter(|(x, y)| s.rect.contains(*x, *y)).map(|(x, y)| (x * cx.scale, y * cx.scale));
            let _ = s.glass.shine(on, cx.motion.popover());
        }
    }
    /// The wheel over a card with more in it than there is room for.
    pub fn scroll(&mut self, cx: &Cx, x: f32, y: f32, by: f32) {
        if let Some(s) = self.cards.iter_mut().rev().find(|s| s.rect.contains(x, y)) {
            let what = s.what.clone();
            let _ = s.page.scroll(cx, &what, by);
        }
    }
    pub fn rail_to(&mut self, cx: &Cx, y: f32) {
        let Some(what) = self.down.as_ref().filter(|d| d.rail).map(|d| d.at.0.clone()) else { return };
        if let Some(s) = self.cards.iter_mut().find(|s| s.what == what) {
            let y = y - s.rect.y;
            let _ = s.page.rail_to(cx, &what, y);
        }
    }
    /// With "show desktop" the desktop itself comes before all windows, and what rests on it with it.
    /// Says whether that changed anything.
    pub fn come_forward(&mut self, on: bool) -> bool {
        let new = std::mem::replace(&mut self.front, on) != on;
        if new {
            win::layer(self.show, on);
            win::layer(self.input, on);
        }
        new
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        if let Ok(root) = self.root.Children() {
            self.leaving.retain(|s| {
                let _ = s.glass.tick(now);
                let keep = s.glass.leaving();
                if !keep {
                    let _ = root.Remove(&s.glass.root);
                }
                keep
            });
        }
        let gone = self.leaving.iter_mut().filter_map(|c| c.tick(now)).min();
        let mut soon = None;
        self.puffs.retain_mut(|p| {
            let t = p.tick(now);
            soon = soon.max(t);
            t.is_some()
        });
        self.cards.iter_mut().filter_map(|c| c.tick(now)).chain(gone).chain(soon).min()
    }
    pub fn vanish(&self, on: bool) {
        win::visible(self.show, !on);
        win::visible(self.input, !on);
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

/// Whether this is the corner it can be pulled by.
fn corner(w: &What, r: Rect, x: f32, y: f32) -> bool {
    matches!(w, What::Tile(_) | What::Own(..)) && r.right() - x < 20.0 && r.bottom() - y < 20.0
}

impl App {
    fn desk_of(&self, h: isize) -> Option<usize> {
        self.screens.iter().position(|s| s.desk.as_ref().is_some_and(|d| d.input == h))
    }
    /// Take what happens on the desktop; anything else is handed back.
    pub fn on_desk(&mut self, e: Ev) -> Option<Ev> {
        if e == Ev::Lost && !win::captured() {
            // Taken away in the middle of moving a folder: it goes back.
            for d in self.screens.iter_mut().filter_map(|s| s.desk.as_mut()) {
                d.down = None;
            }
            if self.st.carry.take().is_some() {
                self.dirty |= crate::views::topic::VIEW;
            }
        }
        let (Ev::Move(h, ..) | Ev::Leave(h) | Ev::Press(h, ..) | Ev::Release(h, ..) | Ev::Wheel(h, ..)) = e else { return Some(e) };
        let Some(n) = self.desk_of(h) else { return Some(e) };
        match e {
            Ev::Move(_, x, y) => self.desk_moved(n, x, y),
            Ev::Leave(_) => {
                self.desk_point(n, None);
                self.screens[n].desk_do(&self.st, self.motion, |cx, k| k.shine(cx, None));
            }
            Ev::Press(_, b, x, y) => self.desk_pressed(n, b, x, y),
            Ev::Release(_, b, x, y) => self.desk_released(n, b, x, y),
            Ev::Wheel(_, d, sx, sy) => {
                let (x, y) = self.screens[n].desktop_point(sx, sy);
                self.screens[n].desk_do(&self.st, self.motion, |cx, k| k.scroll(cx, x, y, -d as f32 / 120.0 * 78.0));
                self.desk_point(n, None);
            }
            _ => {}
        }
        None
    }
    fn desk_moved(&mut self, n: usize, sx: i32, sy: i32) {
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let Some(d) = &self.screens[n].desk else { return };
        if let Some(down) = &d.down {
            if down.rail {
                return self.screens[n].desk_do(&self.st, self.motion, |cx, k| k.rail_to(cx, y));
            }
            if down.size {
                let what = down.at.0.clone();
                return self.desk_resize(n, &what, x, y);
            }
            let Some((f, gx, gy)) = down.grip.clone() else { return };
            if self.st.carry.is_some() || (x - down.from.0).hypot(y - down.from.1) > DRAG {
                if self.st.carry.is_none() {
                    let _ = d.raise(&f);
                    self.shown.tip = None;
                }
                self.st.carry = Some((f, x - gx, y - gy));
                self.screens[n].rest(&self.st, self.motion, 0);
            }
            return;
        }
        let at = d.hit(x, y).and_then(|(s, p)| Some((s.what.clone(), p?)));
        let pull = d.hit(x, y).is_some_and(|(s, _)| corner(&s.what, s.rect, x, y));
        win::cursor(if pull { win::Look::Down } else { win::Look::Arrow });
        self.desk_point(n, at);
        if self.st.cfg.look.liquid && !self.motion.reduced {
            self.screens[n].desk_do(&self.st, self.motion, |cx, k| k.shine(cx, Some((x, y))));
        }
    }
    /// The pointer is on this now; an icon without words says what it is.
    fn desk_point(&mut self, n: usize, at: Option<(What, Place)>) {
        let Some(d) = self.screens[n].desk.as_ref().filter(|d| d.hot != at) else { return };
        let tip = at.as_ref().and_then(|a| d.spot(a)).and_then(|(s, r)| Some((s.tip?, r)));
        let monitor = self.screens[n].m.id;
        let new = tip.filter(|_| self.shown.menu.is_none()).map(|(t, from)| Panel { what: What::Tip(t), monitor, from });
        if new.is_some() || matches!(&self.shown.tip, Some(t) if t.monitor == monitor) {
            self.shown.tip = new;
            self.dirty |= crate::views::topic::VIEW;
        }
        self.screens[n].desk_hover(&self.st, self.motion, at);
    }
    fn desk_pressed(&mut self, n: usize, button: Button, sx: i32, sy: i32) {
        // Like a click on any other window, it closes what is open.
        let open = self.panel().cloned();
        if open.is_some() || self.shown.menu.is_some() {
            self.close(false);
        }
        if self.shown.tip.take().is_some() {
            self.dirty |= crate::views::topic::VIEW;
        }
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let Some(d) = &mut self.screens[n].desk else { return };
        let Some((what, place, r, rail)) = d.hit(x, y).map(|(s, p)| (s.what.clone(), p, s.rect, button == Button::Left && s.page.rail(x - s.rect.x, y - s.rect.y))) else { return };
        // A second click on the folder that is open only closes it.
        if let (What::Tile(a), Some(What::Folder(b))) = (&what, &open) {
            if a == b && button == Button::Left {
                return;
            }
        }
        let size = button == Button::Left && corner(&what, r, x, y);
        let rail = rail && !size;
        let grip = match what {
            What::Tile(_) | What::Own(..) | What::Desk(_) if button == Button::Left && !rail && !size => Some((what.clone(), x - r.x, y - r.y)),
            _ => None,
        };
        d.down = Some(Down { at: (what, place), button, from: (x, y), grip, rail, size });
        win::capture(Some(d.input));
        if rail {
            self.screens[n].desk_do(&self.st, self.motion, |cx, k| k.rail_to(cx, y));
        }
    }
    fn desk_released(&mut self, n: usize, button: Button, sx: i32, sy: i32) {
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let monitor = self.screens[n].m.id;
        let Some(d) = &mut self.screens[n].desk else { return };
        let down = d.down.take();
        win::capture(None);
        if let Some((f, x, y)) = self.st.carry.take() {
            let others: Vec<(What, Rect)> = d.cards.iter().filter(|c| c.what != f).map(|c| (c.what.clone(), c.rect)).collect();
            let size = d.card(&f).unwrap_or_default();
            let to = snap(rect(x, y, size.w, size.h), &others.iter().map(|o| o.1).collect::<Vec<_>>());
            self.set(|c| {
                let at = Some(to);
                match f {
                    What::Tile(n) => c.desk.folders.get_mut(n).into_iter().for_each(|f| f.at = at),
                    What::Own(id, _) => c.desk.own.iter_mut().filter(|o| o.id == id).for_each(|o| o.at = at),
                    What::Desk(i) => {
                        c.desk.spots.retain(|s| s.0 != i);
                        c.desk.spots.push((i, to.0, to.1));
                        // The others stay where they are, instead of closing the gap.
                        for (w, r) in &others {
                            if let What::Desk(o) = w {
                                if c.desk.spot(*o).is_none() {
                                    c.desk.spots.push((*o, r.x, r.y));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            });
            self.dirty |= crate::views::topic::VIEW;
            return;
        }
        let Some(down) = down.filter(|d| d.button == button && !d.rail && !d.size) else { return };
        let Some(d) = &self.screens[n].desk else { return };
        // Letting go elsewhere does nothing.
        if d.hit(x, y).is_none_or(|(s, p)| s.what != down.at.0 || p != down.at.1) {
            return;
        }
        let (what, place) = down.at;
        let found = place.and_then(|p| d.spot(&(what.clone(), p)));
        if let (Button::Right, What::Desk(i), true) = (button, &what, found.as_ref().is_none_or(|f| matches!(f.0.alt, Act::None))) {
            let from = d.card(&what).unwrap_or_default();
            return self.act(Act::Open(What::Menu(Menu::Widget(*i))), At { monitor, slot: Slot::Pop, from, x, y });
        }
        let Some((spot, from)) = found else { return };
        let act = match button {
            Button::Left => spot.act,
            Button::Middle => match spot.act {
                Act::NoteOpen(id) => Act::NoteDismiss(id),
                _ => return,
            },
            Button::Right if matches!(spot.alt, Act::None) => Act::Open(What::Settings(Page::Desk)),
            Button::Right => spot.alt,
        };
        self.act(act, At { monitor, slot: Slot::Pop, from, x, y });
    }
    /// A folder or a widget is pulled by its corner: it takes the size that comes nearest.
    fn desk_resize(&mut self, n: usize, what: &What, x: f32, y: f32) {
        let Some(r) = self.screens[n].desk.as_ref().and_then(|d| d.cards.iter().find(|c| c.what == *what)).map(|c| c.rect) else { return };
        let want = (x - r.x, y - r.y);
        let far = |s: &(f32, f32)| (s.0 - want.0).hypot(s.1 - want.1);
        // It stays where it is while the others make room.
        let at = Some((r.x, r.y));
        match what {
            What::Tile(k) => {
                let Some(s) = folder::sizes(&self.st, *k).into_iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1))) else { return };
                let k = *k;
                if (s.1.0 - r.w).abs() + (s.1.1 - r.h).abs() > 1.0 {
                    self.set(|c| c.desk.folders.get_mut(k).into_iter().for_each(|f| (f.size, f.hand, f.at) = (s.0, true, at)));
                }
            }
            What::Own(id, _) => {
                use smooth_core::own::Size;
                let Some(s) = [Size::Pequeno, Size::Largo, Size::Grande].into_iter().min_by(|a, b| far(&a.units()).total_cmp(&far(&b.units()))) else { return };
                if self.st.cfg.desk.own.iter().any(|o| o.id == *id && o.size != s) {
                    self.set(|c| c.desk.own.iter_mut().filter(|o| o.id == *id).for_each(|o| (o.size, o.at) = (s, at)));
                }
            }
            _ => return,
        }
        self.dirty |= crate::views::topic::VIEW;
    }
    /// Files let go over a folder go into it.
    pub fn dropped_on_desk(&mut self, h: isize, files: &[String]) -> bool {
        let Some(n) = self.desk_of(h) else { return false };
        let (sx, sy) = util::cursor();
        let (x, y) = self.screens[n].desktop_point(sx, sy);
        let to = self.screens[n].desk.as_ref().and_then(|d| match d.hit(x, y)?.0.what {
            What::Tile(f) => Some(f),
            _ => None,
        });
        if let Some(f) = to {
            let files = files.to_vec();
            self.screens[n].gulp(self.motion);
            self.set(|c| c.desk.add(f, files));
            return true;
        }
        // On a widget they are kept like on the pill.
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::DeskItem;
    #[test]
    fn cards_wrap_into_columns_and_leave_the_icons_alone() {
        let v: Vec<_> = DeskItem::ALL.iter().map(|i| (What::Desk(*i), 120.0)).collect();
        let p = columns(&v, 1920.0, 24.0, 700.0, false);
        assert_eq!(p.len(), v.len());
        assert!(p.iter().all(|(_, r)| r.bottom() <= 700.0 && r.x > 1920.0 * 0.5));
        // A small screen shows what fits.
        let p = columns(&v, 800.0, 24.0, 400.0, true);
        assert!(!p.is_empty() && p.len() < v.len());
        assert_eq!(p[0].1.x, EDGE);
    }
    #[test]
    fn widgets_make_room_for_each_other() {
        let mut v = [rect(0.0, 0.0, 300.0, 100.0), rect(0.0, 112.0, 300.0, 60.0), rect(0.0, 184.0, 300.0, 60.0), rect(500.0, 20.0, 300.0, 60.0)];
        let was = v;
        settle(&mut v, 900.0);
        assert_eq!(v, was, "in order already");
        v[0].h = 150.0;
        settle(&mut v, 900.0);
        assert_eq!([v[1].y, v[2].y, v[3].y], [162.0, 234.0, 20.0]);
        // Without room below nobody is pushed off the screen.
        let mut v = [rect(0.0, 0.0, 300.0, 100.0), rect(0.0, 50.0, 300.0, 100.0)];
        settle(&mut v, 160.0);
        assert_eq!(v[1].y, 50.0);
    }
    #[test]
    fn what_is_let_go_of_lines_up() {
        let o = [rect(100.0, 50.0, 300.0, 80.0)];
        // Just below, a little to the left.
        assert_eq!(snap(rect(93.0, 147.0, 300.0, 60.0), &o), (100.0, 142.0));
        // To its right.
        assert_eq!(snap(rect(405.0, 58.0, 200.0, 60.0), &o), (412.0, 50.0));
        // Far from it: on the grid, and on the screen.
        assert_eq!(snap(rect(803.0, -30.0, 200.0, 60.0), &o), (804.0, 0.0));
    }
    #[test]
    fn folders_find_free_places() {
        let mut v = columns(&[(What::Desk(DeskItem::Clock), 300.0)], 1280.0, 24.0, 700.0, false);
        for n in 0..6 {
            let r = free(&v, (210.0, 238.0), 1280.0, 24.0, 700.0, 128.0).unwrap();
            assert!(v.iter().all(|o| !meets(&o.1, &r)));
            v.push((What::Tile(n), r));
        }
        assert!(free(&v, (2000.0, 100.0), 1280.0, 24.0, 700.0, 128.0).is_none());
    }
}
