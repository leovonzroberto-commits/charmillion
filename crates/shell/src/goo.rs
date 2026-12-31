//! A folder or the bar that reaches for what is dragged to it. Which shape it takes is worked out in `core`, and its own
//! glass takes it; here is what moves: a little behind the pointer, as something heavy and wet does.
use smooth_core::config::Catch;
use smooth_core::goo::{nearness, Blob, Body, Scene};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Home {
    Tile(usize),
    Bar,
    /// The one at the side of the screen.
    Drawer,
}
/// How long it takes to swallow something.
const GULP: f32 = 0.26;

pub struct Reach {
    how: Catch,
    pub home: (Home, Body),
    /// Something else has come nearer. This one draws back first.
    then: Option<(Home, Body)>,
    goal: (f32, f32),
    at: (f32, f32),
    speed: (f32, f32),
    r: f32,
    k: f32,
    near: f32,
    wanted: bool,
    since: Instant,
    last: Instant,
    gulp: Option<(Instant, (f32, f32))>,
    pub eaten: bool,
    /// The folder that has been made larger for it.
    pub grown: Option<usize>,
}
/// What there is to do now.
pub enum Step {
    /// Nothing before this.
    Wait(Instant),
    /// This is how it looks. `None`: as always.
    Shape(Option<Blob>),
    Over,
}
impl Reach {
    /// Everything in pixels of the screen.
    pub fn new(how: Catch, home: (Home, Body), at: (f32, f32), r: f32, k: f32) -> Reach {
        let now = Instant::now();
        Reach { how, home, then: None, goal: at, at, speed: (0.0, 0.0), r, k, near: 0.0, wanted: true, since: now, last: now, gulp: None, eaten: false, grown: None }
    }
    pub fn follow(&mut self, how: Catch, home: (Home, Body), at: (f32, f32), r: f32) {
        if self.gulp.is_some() {
            return;
        }
        (self.how, self.goal, self.r, self.wanted) = (how, at, r, true);
        if home.0 == self.home.0 {
            (self.home, self.then) = (home, None);
        } else {
            self.then = Some(home);
        }
    }
    pub fn leave(&mut self) {
        if self.gulp.is_none() {
            self.wanted = false;
        }
    }
    pub fn swallow(&mut self) {
        if self.gulp.is_some() {
            return;
        }
        self.turn();
        self.gulp = Some((Instant::now(), self.at));
    }
    /// Now it is the other one's.
    fn turn(&mut self) {
        if let Some(h) = self.then.take() {
            (self.home, self.near) = (h, 0.0);
        }
    }
    /// The folder that would take it now.
    pub fn takes(&self) -> Option<usize> {
        match self.then.as_ref().unwrap_or(&self.home) {
            (Home::Tile(n), b) if self.wanted && self.gulp.is_none() && nearness(b, self.goal, self.r, self.k) > 0.97 => Some(*n),
            _ => None,
        }
    }
    pub fn step(&mut self, now: Instant) -> Step {
        let dt = now.saturating_duration_since(self.last).as_secs_f32().min(0.05);
        if dt < 0.004 {
            return Step::Wait(self.last + Duration::from_millis(5));
        }
        self.last = now;
        let mut r = self.r;
        if let Some((from, start)) = self.gulp {
            let u = now.saturating_duration_since(from).as_secs_f32() / GULP;
            if u >= 1.0 {
                self.eaten = true;
                return Step::Over;
            }
            // In through the nearest side, and smaller on the way.
            let (g, n, d) = self.home.1.door(start);
            let deep = d.min(-26.0 * self.k);
            let e = u * u * (3.0 - 2.0 * u);
            self.at = (start.0 + (g.0 + n.0 * deep - start.0) * e, start.1 + (g.1 + n.1 * deep - start.1) * e);
            r *= 1.0 - 0.72 * e;
            self.near = (self.near + dt * 6.0).min(1.0) * (1.0 - ((u - 0.7) / 0.3).max(0.0));
        } else {
            // A spring, in steps small enough for it.
            let n = (dt / 0.004).ceil().max(1.0);
            let h = dt / n;
            for _ in 0..n as usize {
                const W: f32 = 46.0;
                let pull = |goal: f32, at: f32, v: f32| (goal - at) * W * W - 2.0 * 0.74 * W * v;
                self.speed.0 += pull(self.goal.0, self.at.0, self.speed.0) * h;
                self.speed.1 += pull(self.goal.1, self.at.1, self.speed.1) * h;
                self.at.0 += self.speed.0 * h;
                self.at.1 += self.speed.1 * h;
            }
            let to = if self.wanted && self.then.is_none() { nearness(&self.home.1, self.goal, self.r, self.k) } else { 0.0 };
            self.near += (to - self.near) * (1.0 - (-dt * if to < self.near { 20.0 } else { 16.0 }).exp());
            if to == 0.0 && self.near < 0.02 {
                if !self.wanted {
                    return Step::Over;
                }
                if self.then.is_some() {
                    // Its last picture is the one it always has.
                    return Step::Shape(None);
                }
            }
        }
        let s = Scene { home: &self.home.1, at: self.at, r, near: self.near, time: self.since.elapsed().as_secs_f32(), k: self.k };
        Step::Shape(Blob::new(self.how, &s))
    }
    /// After a picture was shown: is there another home now?
    pub fn move_on(&mut self) {
        if self.gulp.is_none() && self.near < 0.02 {
            self.turn();
        }
    }
}
