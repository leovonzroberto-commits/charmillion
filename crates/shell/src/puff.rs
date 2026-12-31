//! Dust on the screen: what was thrown away, as it was on the screen a moment before.
//! Every picture of it is made on a thread of its own, one for each picture the screen shows, so the interface only has
//! to pass it on.
use smooth_compose::{Gfx, Layer};
pub use smooth_core::dust::{half, pane, round};
use smooth_core::config::Effect;
use smooth_core::dust::still;
use smooth_core::effect::{pace, room, Play};
use smooth_core::Rect;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// The window that is woken up when a picture is ready.
pub static HOST: AtomicIsize = AtomicIsize::new(0);
/// When what comes together is complete, as a part of the time.
pub const WHOLE: f32 = 0.86;
/// How long an effect takes where dust would take `dust`. What opens may not be waited for, but it has to be seen.
pub fn span(how: Effect, dust: Duration, back: bool) -> Duration {
    let k = pace(how);
    dust.mul_f32(if back { k.powf(0.6) } else { k })
}
/// If nobody wakes us up.
const LATEST: Duration = Duration::from_millis(60);

#[derive(Default)]
struct Shared {
    /// The newest picture that has not been shown.
    next: Mutex<Option<Vec<u8>>>,
    /// One that has been shown, to be written over.
    old: Mutex<Option<Vec<u8>>>,
    stop: AtomicBool,
    /// The clock runs from the first picture on: what it takes to make it is not lost.
    began: OnceLock<Instant>,
    told: AtomicBool,
}
pub struct Puff {
    host: ContainerVisual,
    layer: Layer,
    shared: Arc<Shared>,
    /// With all the room around it, in pixels of the picture.
    size: (usize, usize),
    /// Pixels of the screen to one of the picture.
    step: usize,
    made: Instant,
    time: Duration,
    /// It comes together instead.
    back: bool,
    /// It is a picture all the time, and may not go before the real thing is there.
    solid: bool,
    /// Windows has been told how it goes away.
    fading: bool,
}
struct Plan {
    how: Effect,
    r: Rect,
    step: usize,
    cell: usize,
    k: f32,
    to: Option<(f32, f32)>,
    time: Duration,
    back: bool,
}

impl Puff {
    /// `r`: where the picture was, in pixels of the host. `px`: premultiplied BGRA of `r` divided by `step`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(gfx: &Rc<Gfx>, host: &ContainerVisual, how: Effect, r: Rect, px: Vec<u8>, step: usize, k: f32, time: Duration) -> Result<Puff> {
        Puff::start(gfx, host, px, Plan { how, r, step, cell: Puff::cell(r, step, k), k, to: None, time, back: false })
    }
    /// Dust from all around becomes the picture.
    #[allow(clippy::too_many_arguments)]
    pub fn gather(gfx: &Rc<Gfx>, host: &ContainerVisual, how: Effect, r: Rect, px: Vec<u8>, step: usize, k: f32, time: Duration) -> Result<Puff> {
        Puff::start(gfx, host, px, Plan { how, r, step, cell: if step > 1 && r.w * r.h < 1_600_000.0 { 1 } else { Puff::cell(r, step, k) }, k, to: None, time, back: true })
    }
    /// It runs to `to`, in pixels of the host; `back`: it comes from there.
    #[allow(clippy::too_many_arguments)]
    pub fn pour(gfx: &Rc<Gfx>, host: &ContainerVisual, how: Effect, r: Rect, px: Vec<u8>, step: usize, k: f32, time: Duration, to: (f32, f32), back: bool) -> Result<Puff> {
        let cell = if (r.w * r.h) as usize / (step * step) > 700_000 { 3 } else if step > 2 { 1 } else { 2 };
        Puff::start(gfx, host, px, Plan { how, r, step, cell, k, to: Some(to), time, back })
    }
    /// What is large may have coarser dust, or nobody could draw it in time.
    fn cell(r: Rect, step: usize, k: f32) -> usize {
        match (r.w * r.h) as usize / (step * step) {
            0..700_000 if step > 2 => 1,
            0..700_000 => (1.6 * k).round().max(1.0) as usize,
            _ => 3,
        }
    }
    fn start(gfx: &Rc<Gfx>, host: &ContainerVisual, px: Vec<u8>, p: Plan) -> Result<Puff> {
        let (r, step, s) = (p.r, p.step, p.step as f32);
        let (w, h, k) = ((r.w as usize / step).max(1), (r.h as usize / step).max(1), p.k / s);
        let to = p.to.map(|t| ((t.0 - r.x) / s, (t.1 - r.y) / s));
        let pad = room(p.how, w, h, k, to);
        let layer = gfx.layer()?;
        layer.visual.SetOffset(Vector3 { X: r.x.round() - (pad[0] * step) as f32, Y: r.y.round() - (pad[1] * step) as f32, Z: 0.0 })?;
        let size = (w + pad[0] + pad[2], h + pad[1] + pad[3]);
        let shared = Arc::<Shared>::default();
        let puff = Puff { host: host.clone(), layer, shared: shared.clone(), size, step, made: Instant::now(), time: p.time, back: p.back, solid: p.how != Effect::Poeira, fading: false };
        // There at once, so that nobody sees it missing.
        if !p.back {
            puff.show(&still(&px, w, h, pad))?;
        }
        puff.host.Children()?.InsertAtTop(&puff.layer.visual)?;
        let (time, back, cell, how) = (p.time.as_secs_f32().max(0.01), p.back, p.cell, p.how);
        smooth_platform::util::thread("dust", move || {
            smooth_platform::util::eager();
            let seed = (r.x + r.y * 3.0) as u32;
            let mut dust = Play::new(how, w, h, px, cell, k, to, seed);
            let began = *shared.began.get_or_init(Instant::now);
            // What comes together has the real thing under it, so that some can stay away from the start.
            let mut share = if back && dust.grains() > 120_000 { 0.6 } else { 1.0f32 };
            while !shared.stop.load(Relaxed) {
                let turn = Instant::now();
                // As it will be when it is on the screen.
                let t = (began.elapsed().as_secs_f32() + 0.014) / time;
                let mut out = shared.old.lock().unwrap().take().unwrap_or_default();
                // Quick at first, then every grain finds its place. At last only the real thing is left.
                let left = (1.0 - t / WHOLE).max(0.0);
                let t1 = match (back, how) {
                    (false, _) => t,
                    (true, Effect::Poeira) => left.powf(1.25) * 0.90,
                    // It begins where there is something to be seen.
                    _ => left * 0.96,
                };
                dust.frame(t1, share, &mut out);
                // Better fewer grains than fewer pictures.
                if turn.elapsed() > Duration::from_millis(8) {
                    share = (share * 0.82).max(0.3);
                }
                let missed = shared.next.lock().unwrap().replace(out);
                if missed.is_some() {
                    *shared.old.lock().unwrap() = missed;
                }
                if !shared.told.swap(true, SeqCst) {
                    let _ = unsafe { PostMessageW(Some(smooth_platform::util::hwnd(HOST.load(Relaxed))), crate::win::WAKE, WPARAM(0), LPARAM(0)) };
                }
                if t >= 1.0 {
                    break;
                }
                // One for each picture of the screen, but no more than anybody can see.
                loop {
                    let before = Instant::now();
                    if unsafe { DwmFlush() }.is_err() || before.elapsed() < Duration::from_micros(300) {
                        std::thread::sleep(Duration::from_millis(4));
                    }
                    if turn.elapsed() > Duration::from_millis(9) {
                        break;
                    }
                }
            }
        });
        Ok(puff)
    }
    fn show(&self, px: &[u8]) -> Result<()> {
        let ((w, h), s) = (self.size, self.step as f32);
        if px.len() != w * h * 4 {
            return Ok(());
        }
        self.layer.paint(w as f32, h as f32, 1.0, |p| p.raw(w as u32, h as u32, px))?;
        if self.step > 1 {
            self.layer.stretch()?;
            self.layer.visual.SetSize(Vector2 { X: w as f32 * s, Y: h as f32 * s })?;
        }
        Ok(())
    }
    /// The next picture; `None` when there is nothing left of it.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let Some(began) = self.shared.began.get().copied() else {
            // Nothing was made of it for a long time: nobody waits for that.
            return (now.saturating_duration_since(self.made) < Duration::from_secs(1)).then_some(now + LATEST);
        };
        if now.saturating_duration_since(began) >= self.time {
            return None;
        }
        self.shared.told.store(false, SeqCst);
        let next = self.shared.next.lock().unwrap().take();
        if let Some(px) = next {
            if self.back && !std::mem::replace(&mut self.fading, true) {
                // Left to Windows, it goes on even while we are busy with what appears.
                let _ = smooth_compose::glass::fade(&self.layer.visual, Some(1.0), 0.0, self.time.mul_f32(if self.solid { 0.10 } else { 0.28 }), self.time.mul_f32(if self.solid { 0.885 } else { 0.70 }));
            }
            self.show(&px).ok()?;
            *self.shared.old.lock().unwrap() = Some(px);
        }
        Some((now + LATEST).min(began + self.time))
    }
}
impl Drop for Puff {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        let _ = self.host.Children().and_then(|c| c.Remove(&self.layer.visual));
    }
}
