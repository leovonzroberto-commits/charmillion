//! The pointer pushed into a corner of a screen, or to a part of its side, and left there for a moment.
use crate::{util, Post};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Which corners do something, a bit for each: top left, top right, bottom left, bottom right.
pub static ON: AtomicU8 = AtomicU8::new(0);
/// Told instead of a corner when the pointer rests at the side.
pub const SIDE: u8 = 4;
/// A part of the left or right side of every screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub left: bool,
    /// From where to where, as parts of the height.
    pub span: (f32, f32),
    /// How long the pointer has to stay, in milliseconds.
    pub rest: u32,
}
static STRIP: Mutex<Option<Strip>> = Mutex::new(None);
pub fn strip(s: Option<Strip>) {
    *STRIP.lock().unwrap_or_else(|e| e.into_inner()) = s;
}
/// Whether a point is at that part of the side of its screen.
fn beside(x: i32, y: i32, m: (i32, i32, i32, i32), s: &Strip) -> bool {
    let (l, t) = (x - m.0, y - m.1);
    if l < 0 || t < 0 || l >= m.2 || t >= m.3 {
        return false;
    }
    let part = t as f32 / m.3 as f32;
    (if s.left { l < 2 } else { l >= m.2 - 2 }) && part >= s.span.0 && part <= s.span.1
}
/// Long enough not to happen by accident, short enough not to be waited for.
const REST: Duration = Duration::from_millis(230);

/// In which corner of its screen a point is.
pub fn corner(x: i32, y: i32, m: (i32, i32, i32, i32)) -> Option<u8> {
    const NEAR: i32 = 3;
    let (l, t) = (x - m.0, y - m.1);
    let (r, b) = (m.2 - 1 - l, m.3 - 1 - t);
    if l < 0 || t < 0 || r < 0 || b < 0 {
        return None;
    }
    let side = if l < NEAR { 0 } else if r < NEAR { 1 } else { return None };
    let edge = if t < NEAR { 0 } else if b < NEAR { 2 } else { return None };
    Some(side + edge)
}
/// Tells the corner and the screen.
pub fn watch(post: Post<(u8, isize)>) {
    util::thread("corners", move || {
        let mut since: Option<(u8, Instant)> = None;
        let mut told = false;
        let mut screens = (util::monitors(), Instant::now());
        loop {
            let on = ON.load(Relaxed);
            let side = *STRIP.lock().unwrap_or_else(|e| e.into_inner());
            std::thread::sleep(Duration::from_millis(if on == 0 && side.is_none() { 500 } else if since.is_some() { 30 } else { 70 }));
            if on == 0 && side.is_none() {
                (since, told) = (None, false);
                continue;
            }
            if screens.1.elapsed() > Duration::from_secs(5) {
                screens = (util::monitors(), Instant::now());
            }
            let (x, y) = util::cursor();
            let held = [VK_LBUTTON, VK_RBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
            let at = screens.0.iter().find_map(|m| {
                let r = (m.x, m.y, m.w, m.h);
                let c = corner(x, y, r).filter(|c| on & 1 << c != 0).or_else(|| side.filter(|s| beside(x, y, r, s)).map(|_| SIDE))?;
                Some((c, m.id))
            });
            let rest = |c: u8| if c == SIDE { side.map_or(REST, |s| Duration::from_millis(s.rest as u64)) } else { REST };
            match at {
                // Something is being dragged there.
                _ if held => (since, told) = (None, at.is_some()),
                None => (since, told) = (None, false),
                Some((c, m)) => match since {
                    Some((o, t)) if o == c => {
                        if !told && t.elapsed() >= rest(c) {
                            told = true;
                            post((c, m));
                        }
                    }
                    _ => since = Some((c, Instant::now())),
                },
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_part_of_the_side() {
        let m = (1920, 0, 1920, 1000);
        let s = Strip { left: false, span: (0.3, 0.7), rest: 0 };
        assert_eq!([(3839, 500), (3838, 300), (3837, 500), (3839, 200), (3839, 800), (1920, 500), (3840, 500)].map(|p| beside(p.0, p.1, m, &s)), [true, true, false, false, false, false, false]);
        assert!(beside(1920, 500, m, &Strip { left: true, ..s }));
    }
    #[test]
    fn four_corners() {
        let m = (1920, 0, 1920, 1080);
        assert_eq!([(1920, 0), (3839, 2), (1921, 1079), (3838, 1078), (2500, 0), (1920, 500), (0, 0), (3840, 0)].map(|p| corner(p.0, p.1, m)), [Some(0), Some(1), Some(2), Some(3), None, None, None, None]);
    }
}
