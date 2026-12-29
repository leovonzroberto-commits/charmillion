//! Going on where one was: what is open is written down every minute, and can be opened again.
use crate::app::{file, App, Tick};
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_core::i18n::{capital, weekday};
use smooth_core::moment::{document, found, missing, Moment, Seen};
use smooth_core::store;
use smooth_core::voice::plain;
use smooth_platform::{apps, explorer, util, wins};
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};

/// A window that was asked for and has a place waiting for it.
pub struct Seat {
    seen: Seen,
    until: Instant,
}

impl App {
    fn seen(&self) -> Vec<(isize, Seen)> {
        let own = std::process::id();
        let fine = |w: &&wins::Win| w.pid != own && self.st.owner.get(&w.hwnd).is_some_and(|o| !o.starts_with("steam:"));
        let v = self.st.wins.iter().filter(fine).filter_map(|w| {
            let app = self.st.owner.get(&w.hwnd)?.clone();
            let (place, large, away) = wins::seat(w.hwnd)?;
            Some((w.hwnd, Seen { name: self.st.app_name(&app), app, title: w.title.clone(), doc: None, place, large, away }))
        });
        v.take(40).collect()
    }
    /// Write down what is open. `name`: to be kept under that.
    pub fn note_moment(&mut self, name: Option<String>) {
        // While Windows is going down one window after the other is gone.
        if name.is_none() && (!self.st.cfg.general.moments || self.run.hands_off || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0) {
            return;
        }
        let v = self.seen();
        if v.is_empty() {
            if name.is_some() {
                self.say("Nada aberto para salvar", "Abra seus programas e tente de novo");
            }
            return;
        }
        // Nothing has changed, so there is nothing to write down.
        if name.is_none() && v == self.noted {
            return;
        }
        if name.is_none() {
            self.noted = v.clone();
        }
        let (at, link) = (self.st.now, self.link.clone());
        util::thread("moment", move || {
            let recent = apps::recent(60);
            let folders = explorer::folders();
            let explorer = |a: &str| a.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER);
            let seen = v
                .into_iter()
                .filter_map(|(h, mut s)| {
                    s.doc = if explorer(&s.app) { folders.iter().find(|f| f.0 == h).map(|f| f.1.clone()) } else { found(&s.title, &recent).map(str::to_string) };
                    // An unknown place of Explorer would only open its start page.
                    (s.doc.is_some() || !explorer(&s.app)).then_some(s)
                })
                .collect();
            link.send(Msg::Moment(name, Moment { name: String::new(), at, boot: util::boot(), seen }));
        });
    }
    pub fn moment_noted(&mut self, name: Option<String>, mut m: Moment) {
        if m.seen.is_empty() {
            return;
        }
        match name {
            Some(n) => {
                m.name = n.clone();
                self.say("Momento salvo", &format!("{n}: {}", smooth_core::moment::summary(&m)));
                self.st.moments.keep(m);
            }
            None => self.st.moments.now = m,
        }
        self.dirty |= topic::VIEW;
        self.save_moments();
    }
    fn save_moments(&self) {
        let m = self.st.moments.clone();
        util::thread("moments", move || {
            let _ = store::save(&file("momentos.json"), &m);
        });
    }
    /// The program starts: is there something to go back to?
    pub fn wake_moments(&mut self) {
        self.st.moments = store::load(&file("momentos.json"));
        if self.st.moments.wake(util::boot()) {
            self.save_moments();
            // What starts with Windows by itself needs no help.
            self.later(Tick::Resume, 14_000);
        }
    }
    fn open_now(&self) -> Vec<(String, String)> {
        self.st.wins.iter().filter_map(|w| Some((self.st.owner.get(&w.hwnd)?.clone(), w.title.clone()))).collect()
    }
    pub fn offer_moment(&mut self) {
        if !self.st.cfg.general.moments || self.game {
            return;
        }
        let n = missing(&self.st.moments.before, &self.open_now()).len();
        if n > 0 {
            self.say_to("Continuar de onde parou?", &format!("{}. Clique para reabrir", smooth_core::moment::summary(&self.st.moments.before)), To::Moment);
        }
    }
    /// A name nobody has to think of: "Terça, 08:10".
    pub fn moment_name(&self) -> String {
        format!("{}, {}", capital(weekday(self.st.today().weekday())), self.st.clock(smooth_core::date::minutes(self.st.now)))
    }
    pub fn resume(&mut self, m: Moment) {
        let v: Vec<Seen> = missing(&m, &self.open_now()).into_iter().cloned().collect();
        self.close(false);
        if v.is_empty() {
            return self.say("Já está tudo aberto", "");
        }
        self.expect();
        let until = Instant::now() + Duration::from_secs(90);
        self.seats = v.iter().map(|s| Seat { seen: s.clone(), until }).collect();
        self.say("Reabrindo", &smooth_core::moment::summary(&Moment { seen: v.clone(), ..Default::default() }));
        util::thread("resume", move || {
            for s in v {
                match s.doc.as_ref().filter(|d| std::path::Path::new(d).exists()) {
                    Some(d) => {
                        util::open(d);
                    }
                    None if s.app.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) => {}
                    None => {
                        apps::launch(&s.app, false);
                    }
                }
                // All at once they would only be in each other's way.
                std::thread::sleep(Duration::from_millis(350));
            }
        });
    }
    /// Windows that have just appeared take the places that wait for them.
    pub fn seat(&mut self, new: &[isize]) {
        self.seats.retain(|s| s.until > Instant::now());
        if self.seats.is_empty() {
            return;
        }
        for h in new {
            let Some(w) = self.st.wins.iter().find(|w| w.hwnd == *h) else { continue };
            let Some(app) = self.st.owner.get(h) else { continue };
            let fits = |s: &Seat, exact: bool| s.seen.app == *app && (!exact || plain(document(&s.seen.title)) == plain(document(&w.title)));
            let Some(i) = self.seats.iter().position(|s| fits(s, true)).or_else(|| self.seats.iter().position(|s| fits(s, false))) else { continue };
            let (h, s) = (*h, self.seats.remove(i).seen);
            util::thread("seat", move || {
                // Many programs first go where they were themselves.
                std::thread::sleep(Duration::from_millis(700));
                wins::set_seat(h, s.place, s.large, s.away);
            });
        }
    }
    pub fn forget_moment(&mut self, n: usize) {
        if n < self.st.moments.kept.len() {
            self.st.moments.kept.remove(n);
            self.save_moments();
            self.dirty |= topic::VIEW;
        }
    }
}
