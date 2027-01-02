//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{floats, grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn show_desktop(&mut self) {
        self.close(false);
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        let all = matches!(a, Act::NotesClear | Act::StashClear);
        let thrown = all || matches!(a, Act::NoteDismiss(_) | Act::StashDelete(_) | Act::TodoDelete(_) | Act::EventDelete(_) | Act::Recycle(_) | Act::FolderUndo(_) | Act::SubjectEnd(_) | Act::Unpin(_) | Act::OwnDrop(_)) && self.st.cfg.look.dust != smooth_core::config::Dust::Nada;
        if thrown && self.motion.rich() {
            let menu = self.shown.menu.clone().filter(|_| at.slot == Slot::Menu);
            // It is about what the menu was opened on, or what the button belongs to.
            let (x, y, small) = menu.as_ref().map_or((at.from.cx(), at.from.cy(), at.from), |m| (m.from.x, m.from.y, Rect::default()));
            let place = self.screen(at.monitor).and_then(|s| match &a {
                Act::Unpin(id) => s.icon(id).map(|r| smooth_core::rect(r.x / s.scale, r.y / s.scale, r.w / s.scale, r.h / s.scale)),
                // From the menu of the bar nothing of it is to be seen.
                _ if matches!(menu.as_ref().map(|m| &m.what), Some(What::Menu(Menu::Bar))) => None,
                _ if all => s.lot(x, y),
                Act::OwnDrop(id) => s.desk.as_ref().filter(|_| menu.is_some()).and_then(|d| self.st.cfg.desk.own.iter().find(|o| o.id == *id).and_then(|o| d.card(&What::Own(o.id, o.kind)))),
                Act::FolderUndo(n) => s.desk.as_ref().and_then(|d| d.card(&What::Tile(*n))),
                _ => s.whole(x, y, small),
            });
            if let Some(r) = place {
                if menu.is_some() {
                    self.close_menu();
                    self.doomed.push((a, At { slot: Slot::Pop, from: r, ..at }));
                    return self.after(Tick::Doom, (self.motion.popover().as_millis() as u64) * 3 / 2 + 30);
                }
                self.dust(at.monitor, r);
            }
        }
        self.carry_out(a, at)
    }
    pub fn carry_out(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        if matches!(a, Act::Launch(_) | Act::App(_) | Act::Url(_)) && at.slot != Slot::Menu {
            self.origin = self.screen(at.monitor).map(|s| {
                let (r, k) = (at.from, s.scale);
                // The picture is in the upper part of what was clicked.
                let q = r.w.min(r.h).min(56.0);
                (smooth_core::rect(s.m.x as f32 + (r.cx() - q / 2.0) * k, s.m.y as f32 + (r.y + (r.h - q).min(r.h * 0.15)) * k, q * k, q * k), Instant::now())
            });
        }
        match a {
            Act::None | Act::Slide(_) => {}
            // As with any other program: a click on the icon of what is open puts it away.
            Act::App(id) if id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) && self.panel() == Some(&What::Files) => {
                let monitor = self.shown.panel.as_ref().map_or(at.monitor, |p| p.monitor);
                self.poke(&id, Poke::Dip);
                self.park(What::Files, monitor, false);
            }
            Act::App(id) | Act::Launch(id) if self.st.cfg.desk.files && id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) && (self.st.parked == Some(What::Files) || self.windows_of(&id, at.monitor).is_empty()) => self.files_at(None, false),
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            Act::Open(What::Drawer) => {
                self.close(false);
                self.draw_out(at.monitor);
                // Long enough to get there from the settings.
                self.later(Tick::Unhover, 3000);
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(What::Settings(Page::Sweep)) if !self.st.swept.looked && !self.st.swept.busy => {
                self.sweep_look();
                self.open(What::Settings(Page::Sweep), Some(at.monitor), None);
            }
            Act::Open(What::Settings(Page::Memory)) => {
                self.memory_look();
                self.open(What::Settings(Page::Memory), Some(at.monitor), None);
            }
            Act::MemoryLook => self.memory_look(),
            Act::MemoryClose(exe) => self.memory_close(vec![exe]),
            Act::MemoryIdle => {
                let v = self.st.memory.list.iter().filter(|p| p.group() == smooth_core::memory::Group::Idle).map(|p| p.exe.clone()).collect();
                if self.memory_sure("*") {
                    self.memory_close(v);
                }
            }
            Act::MemoryEnd(exe) => {
                if self.memory_sure(&exe) {
                    self.memory_end(&exe);
                }
            }
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (floats(&self.st, &w) && panel_owner(&w).is_some() || matches!(w, What::Widget(smooth_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close if self.panel() == Some(&What::Peek) => self.peek_close(),
            Act::Close => self.close(true),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    self.keep_picture(h);
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                self.bring(h);
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::CloseWindow(h) => {
                self.keep_picture(h);
                wins::close(h);
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesFrom(app) => {
                let gone: Vec<u32> = self.st.notes.iter().filter(|n| n.app == app).map(|n| n.id).collect();
                gone.into_iter().for_each(|id| self.dismiss(id));
            }
            // With several things selected on the desktop it is about those.
            Act::NewFolder(None) => self.folder_of_selected(at.monitor, false),
            Act::NewFolder(Some(id)) => {
                let n = self.make_folder(vec![id], None);
                self.open(What::Folder(n), Some(at.monitor), None);
            }
            Act::FolderFill(n, name) => {
                if let Some(f) = crate::views::folder::ready(&self.st).into_iter().find(|f| f.name == name) {
                    self.set(|c| c.desk.folders.get_mut(n).into_iter().for_each(|x| (x.name, x.size, x.items) = (f.name.clone(), f.size, f.items.clone())));
                    self.st.drafts.insert(Field::Folder, TextBox::new(&name));
                    self.st.choosing = false;
                    self.dirty |= topic::VIEW | topic::EDIT;
                }
            }
            Act::FolderFile(n) => {
                self.close(false);
                crate::jobs::choose_file(&self.link, n);
            }
            Act::FolderEdit => {
                self.st.choosing ^= true;
                self.st.loose = self.loose();
                self.st.sorting = false;
                self.dirty |= topic::VIEW;
            }
            Act::FolderUndo(n) => {
                // The panel belongs to a number that is about to mean another folder.
                self.st.field = None;
                self.close(false);
                self.set(|c| {
                    if n < c.desk.folders.len() {
                        c.desk.folders.remove(n);
                    }
                });
            }
            Act::Files(dir) => self.files_at(Some(dir).filter(|d| !d.is_empty()), false),
            Act::FilesBack => self.files_back(),
            Act::FilesUp => self.files_up(),
            Act::FilesNew => self.files_new(),
            Act::FilesPaste => self.files_paste(),
            Act::FilesWindows => {
                let dir = self.st.files.dir.clone();
                self.expect();
                self.close(false);
                util::thread("open", move || {
                    util::open(&dir);
                });
            }
            Act::Recycle(p) => self.recycle(p),
            Act::Shell(verb, p) => self.file_verb(verb, p),
            Act::Rename(p) => self.rename(p),
            Act::RenameDone(yes) => self.rename_done(yes),
            Act::Pack(p) => self.pack(p),
            Act::Unpack(p) => self.unpack(p),
            Act::Terminal(dir) => {
                self.close(false);
                util::thread("terminal", move || {
                    if !util::run("wt.exe", &format!("-d \"{}\"", dir.trim_end_matches('\\')), false) {
                        util::run("powershell.exe", &format!("-NoExit -Command Set-Location -LiteralPath '{}'", dir.replace('\'', "''")), false);
                    }
                });
            }
            Act::CopyFile(p) => {
                if smooth_platform::clipboard::write(self.link_host(), &smooth_platform::clipboard::Clip::Files(vec![p])) {
                    self.say("Copiado", "Use Colar na pasta de destino");
                }
            }
            Act::SaveBar => {
                let typed = self.st.draft(Field::Layout).trim().to_string();
                self.set(|c| {
                    let mut name = if typed.is_empty() { format!("Meu layout {}", c.bar.saved.len() + 1) } else { typed };
                    name.truncate(name.char_indices().nth(28).map_or(name.len(), |x| x.0));
                    let new = smooth_core::config::Saved::of(&name, c);
                    match c.bar.saved.iter_mut().find(|s| s.name == name) {
                        Some(old) => *old = new,
                        None => c.bar.saved.push(new),
                    }
                });
                self.st.drafts.remove(&Field::Layout);
                self.set_field(None);
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::Mic(id) => {
                self.st.mic.clone_from(&id);
                self.dirty |= topic::VIEW;
                crate::jobs::microphones(&self.link, Some(id));
                crate::jobs::try_microphone(&self.link);
            }
            Act::MicTry => crate::jobs::try_microphone(&self.link),
            Act::Full(on) => match crate::install::set_full(on) {
                Ok(()) => self.quit(),
                Err(e) => self.say(tr("That did not work"), &e.message()),
            },
            Act::Subject(n) => self.enter(n, None),
            Act::SubjectAll => self.enter_all(),
            Act::Drift(down) => self.drift_by(down, if crate::views::drawer::bare(&self.st) { 3.0 } else { 320.0 }),
            Act::SubjectWindow(h) => match self.st.subject.get(&h).copied() {
                Some(n) => self.enter(n, Some(h)),
                None => {
                    self.close(false);
                    self.bring(h);
                }
            },
            Act::SubjectNew(h) => {
                let v: Vec<isize> = match h {
                    Some(h) => vec![h],
                    None => self.st.wins.iter().filter(|w| !w.minimized && !self.st.subject.contains_key(&w.hwnd)).map(|w| w.hwnd).collect(),
                };
                let n = self.st.cfg.map.len();
                if n >= 9 || v.is_empty() {
                    return;
                }
                self.set(|c| c.map.push(smooth_core::config::Subject { name: format!("Assunto {}", n + 1), ..Default::default() }));
                for h in v {
                    self.belong(h, Some(n));
                }
                // Those windows are what is on the screen already.
                self.st.here = self.st.here.or(Some(n).filter(|_| h.is_none()));
                self.name_subject(n);
            }
            Act::SubjectMove(h, n) => self.belong(h, n),
            Act::SubjectName(n) => self.name_subject(n),
            Act::SubjectEnd(n) => {
                self.set(|c| {
                    if n < c.map.len() {
                        c.map.remove(n);
                    }
                });
                let after = |x: usize| if x > n { x - 1 } else { x };
                self.st.subject.retain(|_, x| *x != n);
                self.st.subject.values_mut().for_each(|x| *x = after(*x));
                self.st.used = self.st.used.drain().filter(|u| u.0 != n).map(|(x, h)| (after(x), h)).collect();
                self.st.here = self.st.here.filter(|x| *x != n).map(after);
                self.st.naming = None;
                self.dirty |= topic::VIEW;
            }
            Act::Peek(p) => self.peek(p, vec![]),
            Act::PeekPage(n) => self.peek_page(n),
            Act::PeekNext(by) => self.peek_next(by),
            Act::MomentKeep => {
                let name = self.moment_name();
                self.note_moment(Some(name));
            }
            Act::MomentOpen(n) => {
                let m = match n {
                    None => Some(self.st.moments.before.clone()),
                    Some(n) => self.st.moments.kept.get(n).cloned(),
                };
                if let Some(m) = m {
                    self.st.toast = None;
                    self.resume(m);
                }
            }
            Act::MomentDrop(n) => self.forget_moment(n),
            Act::SweepLook => self.sweep_look(),
            Act::SweepSort => self.sweep_sort(0, false),
            Act::SweepUndo => self.sweep_undo(),
            Act::SweepTwins => self.sweep_twins(),
            Act::Fx(f) => {
                use crate::state::Fx;
                self.set(|c| match f {
                    Fx::Open(e) => c.look.fx_open = e,
                    Fx::Away(e) => c.look.fx_away = e,
                    Fx::Close(e) => c.look.fx_close = e,
                    Fx::Catch(e) => c.look.catch = e,
                });
                if let Some(s) = self.screens.iter_mut().find(|s| s.m.id == at.monitor) {
                    match f {
                        Fx::Open(e) => s.demo(&self.st, self.motion, 0, e),
                        Fx::Away(e) => s.demo(&self.st, self.motion, 1, e),
                        Fx::Close(e) => s.demo(&self.st, self.motion, 2, e),
                        Fx::Catch(_) => {
                            // Something that is not there comes down to the bar and is taken.
                            self.playing = Some(Instant::now());
                            self.after(Tick::Play, 10);
                        }
                    }
                }
            }
            Act::WallFind => jobs::choose_wall(&self.link),
            Act::WallTake(p) => self.take_wall(p),
            Act::WallFit(f) => {
                self.set(|c| c.look.fit = f);
                if !self.run.hands_off {
                    util::thread("fit wallpaper", move || {
                        wallpaper::fit(f as u8);
                    });
                }
            }
            Act::Corner(n) => {
                self.commit_field();
                self.st.corner = n & 3;
                self.corner_draft();
                self.dirty |= topic::VIEW | topic::EDIT;
                if self.panel() != Some(&What::Settings(Page::Corners)) {
                    self.open(What::Settings(Page::Corners), Some(at.monitor), None);
                }
            }
            Act::CornerFile(n, folder) => crate::jobs::choose_corner(&self.link, n, folder),
            Act::Shelf(s) => {
                self.st.shelf = s;
                self.dirty |= topic::VIEW;
                if self.panel() != Some(&What::Settings(Page::Bar)) {
                    self.open(What::Settings(Page::Bar), Some(at.monitor), None);
                }
            }
            Act::OwnLibrary => {
                self.set_field(None);
                self.st.tuning = None;
                self.dirty |= topic::VIEW;
                self.open(What::Settings(Page::Library), Some(at.monitor), None);
            }
            Act::OwnAdd(k) => {
                let id = self.st.cfg.desk.own.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                let o = smooth_core::own::Own::new(id, k, self.st.today());
                self.set(|c| {
                    c.desk.on = true;
                    c.desk.own.push(o);
                });
                self.tune(id, at.monitor);
                self.quote();
            }
            Act::OwnEdit(id) => self.tune(id, at.monitor),
            Act::OwnCopy(id) => {
                let new = self.st.cfg.desk.own.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                self.set_field(None);
                self.set(|c| {
                    if let Some(o) = c.desk.own.iter().find(|o| o.id == id).cloned() {
                        c.desk.own.push(smooth_core::own::Own { id: new, at: None, ..o });
                    }
                });
                if self.st.tuning.is_some() {
                    self.tune(new, at.monitor);
                }
            }
            Act::OwnDrop(id) => {
                if self.st.tuning == Some(id) {
                    self.st.field = None;
                    self.st.tuning = None;
                }
                self.set(|c| c.desk.own.retain(|o| o.id != id));
                self.dirty |= topic::VIEW;
            }
            Act::OwnBump(id, by) => {
                let today = self.st.today();
                self.set(|c| c.desk.own.iter_mut().filter(|o| o.id == id).for_each(|o| o.bump(by, today)));
                self.dirty |= topic::VIEW;
            }
            Act::OwnMark(id) => {
                let today = self.st.today();
                self.set(|c| c.desk.own.iter_mut().filter(|o| o.id == id).for_each(|o| o.mark(today)));
                self.dirty |= topic::VIEW;
            }
            Act::OwnPhoto(id) => {
                self.close(false);
                jobs::choose_photo(&self.link, id);
            }
            Act::OwnFocus(minutes) => self.timer(minutes.clamp(1, 600) * 60, true),
            Act::Park(w) => {
                // Whoever sees its icon knows where it went.
                let icon = w == What::Files && self.screen(at.monitor).is_some_and(|s| s.icon(smooth_core::tasks::EXPLORER).is_some());
                self.park(w, at.monitor, !icon);
            }
            Act::Wide => {
                self.st.wide ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::MinWindow(h) => {
                self.close(false);
                self.send_away(h);
            }
            Act::WideWindow(h) => {
                self.close(false);
                wins::swell(h);
                wins::activate(h);
            }
            Act::MinApp(id) => self.windows_of(&id, at.monitor).into_iter().for_each(wins::minimize),
            Act::WideApp(id) => {
                if let Some(h) = self.windows_of(&id, at.monitor).first().copied() {
                    wins::swell(h);
                    wins::activate(h);
                }
            }
            Act::Top(h) => {
                let on = !wins::on_top(h);
                let ok = wins::set_on_top(h, on) && wins::on_top(h) == on;
                match (ok, on) {
                    (true, true) => self.say("Janela fixada", "Ela fica por cima das outras"),
                    (true, false) => self.say("Janela solta", ""),
                    _ => self.say("O Windows não deixou", "Esse programa roda como administrador"),
                }
            }
            Act::HideBin(on) => {
                if self.run.hands_off {
                } else if crate::tuck::hide_bin(on) {
                    self.st.no_bin = on;
                    self.say(if on { "Lixeira oculta" } else { "Lixeira de volta" }, if on { "Para abrir, procure por Lixeira no Iniciar" } else { "Se não aparecer, aperte F5 na área de trabalho" });
                } else {
                    self.say(tr("Windows did not allow it"), "");
                }
                self.dirty |= topic::VIEW;
            }
            Act::ShowAll => {
                crate::tuck::return_bin();
                self.st.no_bin = crate::tuck::bin_hidden();
                let files = self.st.cfg.desk.folders.iter().flat_map(|f| f.items.clone()).filter(|i| crate::views::folder::is_file(i)).collect();
                self.set(|c| c.desk.tuck = false);
                let tell = self.link.post(crate::jobs::Msg::Shown);
                crate::tuck::show_all(files, move |n| tell(n));
            }
            Act::SplitOpen(n) => {
                self.open(What::Folder(n), None, None);
                self.st.sorting = true;
                self.st.staying.clear();
                self.dirty |= topic::VIEW;
            }
            Act::Split => {
                self.st.sorting ^= true;
                self.st.choosing = false;
                self.st.staying.clear();
                self.dirty |= topic::VIEW;
            }
            Act::SortKeep(k) => {
                let v = &mut self.st.staying;
                match v.iter().position(|x| *x == k) {
                    Some(i) => drop(v.remove(i)),
                    None => v.push(k),
                }
                self.dirty |= topic::VIEW;
            }
            Act::SortNow(n) => self.split_folder(n),
            Act::SortUndo => {
                if let Some(old) = self.st.unsorted.take() {
                    self.close(false);
                    self.set(|c| c.desk.folders = old);
                    self.say("Separação desfeita", "As pastas voltaram ao que eram");
                }
            }
            Act::Record(s) => {
                self.st.recording = Some(s).filter(|s| self.st.recording != Some(*s));
                self.hotkeys();
                self.dirty |= topic::VIEW;
            }
            Act::Snip => {
                self.close(false);
                self.snip(true);
            }
            Act::Words => {
                self.close(false);
                self.mark(true, crate::snip::For::Words);
            }
            Act::Film => {
                self.close(false);
                self.film(true);
            }
            Act::Tool(t, p) => self.tool(t, p),
            Act::ShortSave => self.short_save(),
            Act::ShortEdit(n) => self.short_edit(n),
            Act::ShortDrop(n) => self.short_drop(n),
            Act::ShortPaste => self.short_paste(),
            Act::Voice => {
                if self.st.ear == 2 && self.st.cfg.general.dictation {
                    self.dictate();
                } else if !std::mem::replace(&mut self.st.listening, true) {
                    self.close(false);
                    self.say("Ouvindo…", "Pode falar");
                    self.hear();
                    self.dirty |= topic::VOICE;
                }
            }
            Act::ReadyFiles => {
                let n = self.tidy_desktop();
                if n == 0 {
                    self.say("Nada solto para juntar", "A tela já está organizada");
                } else {
                    self.close(false);
                    self.say("Tela organizada", &format!("{n} itens guardados em pastas"));
                }
            }
            Act::ReadyFolders => {
                let made = crate::views::folder::ready(&self.st);
                if made.is_empty() {
                    self.say("Nada novo para juntar", "Seus apps já estão nas pastas");
                } else {
                    self.set(|c| {
                        c.desk.on = true;
                        c.desk.folders.extend(made);
                    });
                    self.close(false);
                    self.say("Pastas prontas", "Arraste para mudar de lugar");
                }
            }
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Louder(by) => self.volume(by),
            Act::Night => {
                self.st.night = power::night_switch();
                self.dirty |= topic::POWER;
                if self.st.night.is_none() {
                    self.act(Act::Url("ms-settings:nightlight".into()), at);
                }
            }
            Act::Airplane(on) => {
                if self.st.net.wifi.is_some() {
                    self.act(Act::Wifi(!on), at);
                }
                if self.st.net.bluetooth.is_some() {
                    self.act(Act::Bluetooth(!on), at);
                }
            }
            Act::Saver(on) => {
                if let Some(b) = &mut self.st.battery {
                    b.saver = on;
                }
                let _ = self.to.power.send(power::Pick::Saver(on));
                self.dirty |= topic::POWER;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => {
                self.own_wall();
                util::thread("set wallpaper", move || {
                    wallpaper::set(&p);
                })
            }
            Act::Theme(n) => {
                let picture = match n.and_then(|n| crate::themes::ALL.get(n)) {
                    Some(l) => {
                        // Only what was there before the first of them counts as the user's own.
                        if self.st.cfg.look.gallery.is_empty() {
                            let m = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
                            let mine = crate::themes::mine(&self.st.cfg, m);
                            self.set(|c| c.look.mine = mine);
                        }
                        self.set(|c| l.apply(c));
                        l.file().to_string_lossy().into_owned()
                    }
                    None => {
                        let mine = self.st.cfg.look.mine.clone();
                        if !mine.kept {
                            return;
                        }
                        let picture = mine.wallpaper.clone();
                        self.set(|c| {
                            (c.look.theme, c.look.accent, c.look.tint, c.bar.model) = (mine.theme, mine.accent, mine.tint, mine.model);
                            if c.look.control == smooth_core::config::Control::Janela {
                                c.look.control = Default::default();
                            }
                            c.look.gallery.clear();
                            c.look.mine = Default::default();
                        });
                        picture
                    }
                };
                self.light(self.st.pal.accent.alpha(0.42), self.motion.sweep());
                if !self.st.cfg.look.keep_wall {
                    self.own_wall();
                }
                if !self.run.hands_off && !self.st.cfg.look.keep_wall {
                    util::thread("set wallpaper", move || {
                        crate::themes::unpack();
                        wallpaper::set(&picture);
                    });
                }
            }
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) if self.folder_of(&u).is_some() => {
                let to = self.folder_of(&u);
                self.files_at(to, false)
            }
            // In a small window of its own, as if it were part of this.
            Act::Url(u) if u == crate::views::desk::USAGE => {
                self.close(false);
                util::thread("usage", move || {
                    if !util::run("msedge.exe", &format!("--app={u} --window-size=520,760"), false) {
                        util::open(&u);
                    }
                });
            }
            Act::Url(u) => {
                self.expect();
                self.make_room();
                let shot = u.starts_with("ms-screenclip:");
                let kept = self.st.cfg.desk.folders.iter().any(|f| f.items.contains(&u)) && !smooth_core::tuck::is_link(&u);
                if kept {
                    self.st.using.retain(|x| x.0 != u);
                    self.st.using.push((u.clone(), Instant::now()));
                }
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    if kept {
                        crate::tuck::show(&u);
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                // Explorer cannot point at what it does not show.
                if self.st.cfg.desk.folders.iter().any(|f| f.items.contains(&p)) {
                    self.st.using.push((p.clone(), Instant::now()));
                    crate::tuck::show(&p);
                }
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::AiConnect(m) => {
                use crate::jobs::Maker;
                self.set(|c| match m {
                    Maker::Claude => c.ai.claude = true,
                    Maker::Codex => c.ai.codex = true,
                    Maker::Gemini => c.ai.gemini = true,
                    Maker::Grok => c.ai.grok = true,
                });
                self.say(&format!("Conectando: {}", m.name()), "Se abrir uma janela, siga o que ela pedir");
                crate::jobs::connect(&self.link, m);
            }
            Act::AiAsk => crate::jobs::live_limits(&self.link, &self.st.cfg.ai, true),
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| c.ai.claude = to != Claude::Off);
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// Change a widget of the user's own.
    fn tune(&mut self, id: u32, monitor: isize) {
        self.set_field(None);
        let Some(o) = self.st.cfg.desk.own.iter().find(|o| o.id == id).cloned() else { return };
        for (f, s) in [(Field::OwnName, o.name), (Field::OwnText, o.text), (Field::OwnDate, o.date), (Field::OwnGoal, o.goal.to_string())] {
            self.st.drafts.insert(f, TextBox::new(&s));
        }
        self.st.tuning = Some(id);
        self.dirty |= topic::VIEW | topic::EDIT;
        self.open(What::Settings(Page::Library), Some(monitor), None);
    }
    /// A window that is about to be closed by us is still to be seen, if it is the one in front.
    fn keep_picture(&mut self, h: isize) {
        let on = self.motion.rich() && !self.game && self.st.cfg.look.dust != smooth_core::config::Dust::Nada;
        if on && self.st.active == h {
            if let Some((r, _)) = wins::frame(h) {
                smooth_platform::parting::expect(h, r);
            }
        }
    }
    /// Put one of our own windows away, to come back later. `tell`: say how.
    fn park(&mut self, w: What, monitor: isize, tell: bool) {
        self.set_field(None);
        let name = crate::views::title(&self.st, &w);
        // A folder has its place on the desktop, the map its keys.
        let back = !matches!(w, What::Folder(_) | What::Map);
        self.st.parked = Some(w.clone()).filter(|_| back);
        self.put_away(&w, monitor);
        self.close(false);
        if back && tell {
            self.say(&format!("{name} minimizado"), "Botão direito na barra traz de volta");
        }
    }
    /// Our own window flows into the bar.
    fn put_away(&mut self, w: &What, monitor: isize) {
        let dusty = self.st.cfg.look.dust != smooth_core::config::Dust::Nada;
        let (motion, col) = (self.motion, self.st.pal.accent);
        let Some(s) = self.screens.iter_mut().find(|s| s.m.id == monitor) else { return };
        let (k, x, y) = (s.scale, s.m.x as f32, s.m.y as f32);
        let out = |r: Rect| smooth_core::rect(r.x * k + x, r.y * k + y, r.w * k, r.h * k);
        let Some(from) = s.surface(Slot::Sheet).map(|s| out(s.rect)) else { return };
        let icon = s.icon(smooth_core::tasks::EXPLORER).filter(|_| *w == What::Files).map(|r| r.offset(x, y));
        let to = icon.or_else(|| s.surface(Slot::Bar(smooth_core::config::Island::Pill)).map(|s| out(s.rect)));
        if let Some(to) = to {
            let from = smooth_core::rect(from.x.trunc(), from.y.trunc(), from.w.trunc(), from.h.trunc());
            let px = if dusty { wins::grab(from.x as i32, from.y as i32, from.w as i32, from.h as i32) } else { None };
            if px.is_none() || !s.pour(motion, from, px, to, col) {
                s.flow(motion, (from, 28.0), (to, 14.0), None, col);
            }
        }
    }
    /// Work on a subject. Its windows come back, those of the others get out of the way, and what has none stays.
    pub fn enter(&mut self, n: usize, to: Option<isize>) {
        let Some(name) = self.st.cfg.map.get(n).map(|s| s.name.clone()) else { return };
        if let Some(h) = self.st.here {
            // Where the user was is where they come back to.
            let last = self.st.active;
            if self.st.subject.get(&last) == Some(&h) {
                self.st.used.insert(h, last);
            }
        }
        self.close(false);
        if self.run.hands_off {
            return;
        }
        let of = |h: isize| self.st.subject.get(&h).copied();
        for w in self.st.wins.iter().filter(|w| !w.minimized && of(w.hwnd).is_some_and(|m| m != n)) {
            wins::minimize(w.hwnd);
        }
        let mine: Vec<&wins::Win> = self.st.wins.iter().filter(|w| of(w.hwnd) == Some(n)).collect();
        for w in mine.iter().filter(|w| w.minimized) {
            wins::restore(w.hwnd);
        }
        let front = to.or(self.st.used.get(&n).copied()).filter(|h| mine.iter().any(|w| w.hwnd == *h)).or(mine.first().map(|w| w.hwnd));
        let sub = if mine.is_empty() { "Nada aberto ainda. O que você abrir agora fica aqui" } else { "O que você abrir agora fica neste assunto" };
        if let Some(h) = front {
            wins::activate(h);
        }
        self.st.here = Some(n);
        self.say(&name, sub);
    }
    pub fn enter_all(&mut self) {
        self.close(false);
        if self.run.hands_off {
            return;
        }
        for w in self.st.wins.iter().filter(|w| w.minimized && self.st.subject.contains_key(&w.hwnd)) {
            wins::restore(w.hwnd);
        }
        self.st.here = None;
        self.say("Todos os assuntos", "As janelas estão de volta");
    }
    /// Put a window into a subject, now and whenever it is there again.
    fn belong(&mut self, h: isize, n: Option<usize>) {
        let key = self.st.wins.iter().find(|w| w.hwnd == h).and_then(|w| smooth_core::map::key(&w.exe, &w.title));
        if let Some(k) = key {
            self.set(|c| {
                c.map.iter_mut().for_each(|s| s.windows.retain(|x| *x != k));
                if let Some(s) = n.and_then(|n| c.map.get_mut(n)) {
                    s.windows.push(k);
                    // The oldest are the least likely to come back.
                    let over = s.windows.len().saturating_sub(60);
                    s.windows.drain(..over);
                }
            });
        }
        match n {
            Some(n) => self.st.subject.insert(h, n),
            None => self.st.subject.remove(&h),
        };
        self.dirty |= topic::VIEW;
    }
    fn name_subject(&mut self, n: usize) {
        let Some(s) = self.st.cfg.map.get(n) else { return };
        let name = s.name.clone();
        self.st.naming = Some(n);
        self.st.drafts.insert(Field::Subject, smooth_core::edit::TextBox::new(&name));
        self.set_field(Some(Field::Subject));
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    /// Tell Windows which keys are ours. While new ones are being chosen none are, or they would do what they did before.
    /// Says for each of them whether it is free.
    pub fn hotkeys(&self) -> [bool; 6] {
        use crate::win;
        use smooth_core::combo::Combo;
        let g = &self.st.cfg.general;
        let on = |c: Combo| if self.st.recording.is_some() || self.run.hands_off { Combo::default() } else { c };
        let print = |ctrl| on(if g.print_key { Combo::with(ctrl, false, false, 0x2C) } else { Combo::default() });
        let h = self.link_host();
        // Whoever asked for something of their own comes before what is there by default.
        let good = [win::hotkey(h, win::SNIP, on(g.snip_key)), win::hotkey(h, win::SPEAK, on(g.speak_key)), win::hotkey(h, win::MAP, on(g.map_key)), win::hotkey(h, win::WORDS, on(g.words_key)), win::hotkey(h, win::FILM, on(g.film_key)), win::hotkey(h, win::FOLDER, on(g.folder_key))];
        for (n, ctrl) in win::PRINT.into_iter().zip([false, true]) {
            win::hotkey(h, n, print(ctrl));
        }
        good
    }
    /// A key while a shortcut is being chosen.
    pub fn record(&mut self, key: u16, held: [bool; 4]) {
        use smooth_core::combo::Combo;
        let Some(what) = self.st.recording else { return };
        if Combo::modifier(key) {
            return;
        }
        self.st.recording = None;
        self.dirty |= topic::VIEW;
        let [ctrl, alt, shift, win] = held;
        let c = Combo { ctrl, alt, shift, win, key };
        if what == Shortcut::Corner {
            self.hotkeys();
            if key == 0x1B && !ctrl && !alt && !win {
                return;
            }
            if !c.good() {
                return self.say("Esse não serve", "Junte Ctrl, Alt ou Win, ou use uma tecla F");
            }
            if c.ctrl && c.alt && c.key == 0x2E || c.win && c.key == b'L' as u16 {
                return self.say("O Windows não deixa usar esse", "Para bloquear o PC, escolha Bloquear nas opções prontas");
            }
            return self.corner_to(self.st.corner, format!("keys:{c}"));
        }
        let g = self.st.cfg.general.clone();
        let all = [g.snip_key, g.speak_key, g.map_key, g.words_key, g.film_key, g.folder_key];
        let old = all[what as usize];
        let taken = all.iter().enumerate().any(|(n, o)| n != what as usize && *o == c);
        if key == 0x1B && !ctrl && !alt && !win {
            self.hotkeys();
            return;
        }
        if !c.good() {
            self.hotkeys();
            return self.say("Esse não serve", "Junte Ctrl, Alt ou Win, ou use uma tecla F");
        }
        if taken {
            self.hotkeys();
            return self.say("Esse já está em uso aqui", &format!("{c} já é do outro atalho"));
        }
        let put = |a: &mut App, c: Combo| {
            a.set(|cfg| match what {
                Shortcut::Snip => cfg.general.snip_key = c,
                Shortcut::Speak => cfg.general.speak_key = c,
                Shortcut::Map => cfg.general.map_key = c,
                Shortcut::Words => cfg.general.words_key = c,
                Shortcut::Film => cfg.general.film_key = c,
                Shortcut::Folder => cfg.general.folder_key = c,
                Shortcut::Corner => {}
            });
            a.hotkeys()[what as usize]
        };
        if put(self, c) {
            self.say("Atalho novo", &c.to_string());
        } else {
            put(self, old);
            self.say("Outro programa já usa esse", &format!("{c} não ficou livre. Tente outro"));
        }
    }
    pub fn memory_look(&mut self) {
        self.st.memory.sure.clear();
        if !self.st.memory.busy && !self.run.hands_off {
            self.st.memory.busy = true;
            crate::jobs::programs(&self.link);
        }
        self.dirty |= topic::VIEW;
    }
    /// The first click only asks.
    fn memory_sure(&mut self, what: &str) -> bool {
        self.dirty |= topic::VIEW;
        if self.st.memory.sure == what {
            self.st.memory.sure.clear();
            return true;
        }
        self.st.memory.sure = what.into();
        false
    }
    fn memory_windows(&self, exe: &str) -> Vec<isize> {
        self.st.wins.iter().filter(|w| w.exe.eq_ignore_ascii_case(exe)).map(|w| w.hwnd).collect()
    }
    /// The same as clicking on the cross: whoever has something unsaved asks first.
    fn memory_close(&mut self, all: Vec<String>) {
        for exe in all {
            self.memory_windows(&exe).into_iter().for_each(wins::close);
            self.memory_going(&exe);
        }
    }
    fn memory_end(&mut self, exe: &str) {
        let Some(p) = self.st.memory.list.iter().find(|p| p.exe == exe).cloned() else { return };
        // A number may have gone to somebody else in the meantime.
        let mine: Vec<u32> = p.pids.into_iter().filter(|n| util::process_path(*n).is_some_and(|q| q.eq_ignore_ascii_case(exe))).collect();
        if !mine.is_empty() && !mine.into_iter().any(wins::end_task) {
            return self.say(tr("Windows did not allow it"), &p.name);
        }
        self.memory_going(exe);
    }
    fn memory_going(&mut self, exe: &str) {
        let m = &mut self.st.memory;
        if let Some(p) = m.list.iter().find(|p| p.exe == exe) {
            m.going.retain(|g| g.0 != exe);
            m.going.push((p.exe.clone(), p.name.clone(), p.memory));
        }
        m.looks = 0;
        self.dirty |= topic::VIEW;
        self.later(Tick::Memory, 1200);
    }
    pub fn memory_again(&mut self) {
        self.st.memory.busy = false;
        self.memory_look();
    }
    pub fn memory_found(&mut self, mut v: Vec<smooth_core::memory::Prog>, (used, total): (u64, u64)) {
        let now = util::now();
        let front = self.st.wins.iter().find(|w| w.hwnd == self.st.active).map(|w| w.exe.to_lowercase());
        let playing = self.st.track.as_ref().filter(|t| t.playing).map(|t| t.app.clone());
        for p in &mut v {
            let all: Vec<_> = self.st.wins.iter().filter(|w| w.exe.eq_ignore_ascii_case(&p.exe)).collect();
            p.windows = all.len();
            p.hung = all.iter().any(|w| wins::hung(w.hwnd));
            let id = all.iter().find_map(|w| self.st.owner.get(&w.hwnd));
            p.busy = front.as_ref() == Some(&p.exe.to_lowercase()) || playing.is_some() && id == playing.as_ref();
            p.idle = now - all.iter().filter_map(|w| self.last_used.get(&w.hwnd)).max().copied().unwrap_or(self.begun);
            if let Some(id) = id {
                p.name = self.st.app_name(id);
            }
        }
        let gone: Vec<(String, String, u64)> = self.st.memory.going.iter().filter(|g| !v.iter().any(|p| p.exe == g.0)).cloned().collect();
        let m = &mut self.st.memory;
        m.going.retain(|g| !gone.contains(g));
        (m.list, m.used, m.total, m.busy) = (smooth_core::memory::tidy(v), used, total, false);
        m.looks += 1;
        // Somebody may still be asked whether to save.
        let again = !m.going.is_empty() && m.looks < 6;
        if !again {
            m.going.clear();
        }
        if !gone.is_empty() {
            let title = if gone.len() == 1 { format!("{} fechado", gone[0].1) } else { format!("{} programas fechados", gone.len()) };
            self.say(&title, &format!("Cerca de {} liberados", smooth_core::memory::size(gone.iter().map(|g| g.2).sum())));
        }
        if again {
            self.later(Tick::Memory, 2500);
        }
        self.dirty |= topic::VIEW;
    }
    /// Once a minute: is it nearly full? Said at most every two hours.
    pub fn memory_mind(&mut self) {
        if !self.st.cfg.general.full_alert || self.game || self.run.hands_off {
            return;
        }
        let (used, total) = smooth_platform::stats::memory();
        let full = total > 0 && used as f64 / total as f64 >= 0.92;
        // Not for a moment only.
        self.full_for = if full { self.full_for + 1 } else { 0 };
        let now = util::now();
        if self.full_for >= 3 && now - self.full_told > 2 * 3600 {
            self.full_told = now;
            self.say("Memória quase cheia", "Em Configurações, Memória, veja o que dá para fechar");
        }
    }
    /// What lies on the desktop and is not one of the apps anyway.
    fn loose(&self) -> Vec<String> {
        let mut v: Vec<String> = crate::tuck::desktop().into_iter().filter(|p| !p.to_lowercase().ends_with("desktop.ini") && !crate::tuck::hidden(p) && self.app_of(p).is_none()).collect();
        v.sort_by_key(|p| p.to_lowercase());
        v
    }
    /// A folder with these things in it, called after them. Says which one it is.
    pub fn make_folder(&mut self, items: Vec<String>, at: Option<(f32, f32)>) -> usize {
        let name = crate::views::folder::suggest(&self.st, &items);
        let n = self.st.cfg.desk.folders.len();
        self.set(|c| {
            c.desk.on = true;
            c.desk.folders.push(smooth_core::config::Folder { name, at, ..Default::default() });
            c.desk.add(n, items);
        });
        self.dirty |= topic::VIEW;
        n
    }
    /// One that was never given a name gets one that says what is in it.
    pub fn name_folder(&mut self, n: usize) {
        let Some(f) = self.st.cfg.desk.folders.get(n).filter(|f| crate::views::folder::unnamed(&f.name) && !f.items.is_empty()) else { return };
        let items = f.items.clone();
        let name = crate::views::folder::suggest(&self.st, &items);
        if !crate::views::folder::unnamed(&name) {
            self.set(|c| c.desk.folders[n].name = name);
            self.dirty |= topic::VIEW;
        }
    }
    pub fn folder_of_selected(&mut self, monitor: isize, keys: bool) {
        if self.run.hands_off {
            return self.selected_folder(vec![], monitor, keys);
        }
        let link = self.link.clone();
        util::thread("selected", move || link.send(crate::jobs::Msg::Selected(smooth_platform::explorer::all_selected(wins::foreground()), monitor, keys)));
    }
    pub fn selected_folder(&mut self, v: Vec<String>, monitor: isize, keys: bool) {
        // One alone may have stayed selected by chance, unless the keys were pressed with it.
        if v.len() >= if keys { 1 } else { 2 } {
            self.close(false);
            let n = self.make_folder(v, None);
            let f = &self.st.cfg.desk.folders[n];
            let (name, many) = (f.name.clone(), crate::views::folder::count(f.items.len()));
            return self.say(&format!("Pasta “{name}” criada"), &format!("{many}. Arraste para mudar de lugar"));
        }
        let n = self.make_folder(vec![], None);
        self.open(What::Folder(n), Some(monitor), None);
        // An empty one is of no use yet.
        self.st.choosing = true;
        self.st.loose = self.loose();
    }
    /// The corner leads there from now on.
    pub fn corner_to(&mut self, n: u8, to: String) {
        let n = n as usize & 3;
        self.set(|c| (c.general.corners[n], c.general.spots[n]) = (smooth_core::config::Corner::Atalho, to));
        self.corner_draft();
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    /// The field shows the address of the corner that is being changed.
    pub fn corner_draft(&mut self) {
        use smooth_core::config::{Corner, Spot};
        let (g, n) = (&self.st.cfg.general, self.st.corner as usize);
        let t = match Spot::of(&g.spots[n]) {
            Spot::Site(s) if g.corners[n] == Corner::Atalho => s,
            _ => "",
        };
        self.st.drafts.insert(Field::Site, TextBox::new(t));
    }
    /// Cut something out of the screen.
    pub fn snip(&mut self, wait: bool) {
        let what = if self.st.cfg.general.snip_edit { crate::snip::For::Drawing } else { crate::snip::For::Picture };
        self.mark(wait, what);
    }
    /// Film a part of the screen, or be done with it.
    pub fn film(&mut self, wait: bool) {
        if crate::film::on() { crate::film::stop() } else { self.mark(wait, crate::snip::For::Film) }
    }
    pub fn mark(&mut self, wait: bool, what: crate::snip::For) {
        if !self.run.hands_off {
            let windows = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
            let g = &self.st.cfg.general;
            crate::snip::start(&self.link, windows, wait, what, (g.film_sound, g.film_voice));
        }
    }
    /// Listen in the way that works here.
    fn hear(&mut self) {
        let mut words: Vec<String> = ["área de trabalho", "aumentar o volume", "abaixar o volume", "limpar notificações", "próxima", "anterior", "pausar", "temas", "widgets", "limites da IA", "tirar print", "abrir arquivos", "procurar", "procurar arquivo", "buscar arquivo"].map(String::from).to_vec();
        let folders = self.st.cfg.desk.folders.iter().map(|f| f.name.as_str());
        let open = self.st.tasks.iter().map(|t| self.st.app_name(&t.id)).collect::<Vec<_>>();
        words.extend(smooth_core::voice::sentences(folders.chain(open.iter().map(|n| n.as_str())).chain(self.st.apps.iter().map(|a| a.name.as_str())), 1200));
        crate::jobs::listen(&self.link, self.st.ear, words);
    }
    /// Windows cannot listen here in any way of ours.
    fn no_voice(&mut self, at: At) {
        if self.st.cfg.general.dictation {
            self.st.ear = 2;
            return self.dictate();
        }
        self.say("A voz em português falta no Windows", "Abri a tela onde ela é instalada");
        self.act(Act::Url("ms-settings:speech".into()), at);
    }
    /// Windows' own voice typing, into our search. It asks for whatever it still needs by itself.
    fn dictate(&mut self) {
        self.open(What::Start, None, None);
        self.set_field(Some(Field::Search));
        util::thread("dictate", || {
            std::thread::sleep(Duration::from_millis(450));
            smooth_platform::keys::dictate();
        });
    }
    /// Each kind in the folder goes into one of its own, except those that are to stay.
    fn split_folder(&mut self, n: usize) {
        let Some(f) = self.st.cfg.desk.folders.get(n) else { return };
        let stay = std::mem::take(&mut self.st.staying);
        let parts: Vec<_> = smooth_core::files::split(&f.items).into_iter().filter(|p| !stay.contains(&p.0)).collect();
        if parts.is_empty() {
            return;
        }
        let made = parts.len();
        self.st.field = None;
        let before = self.st.cfg.desk.folders.clone();
        self.close(false);
        self.set(|c| {
            for (name, items) in parts {
                c.desk.folders[n].items.retain(|i| !items.contains(i));
                c.desk.put(name, items);
            }
            if c.desk.folders[n].items.is_empty() {
                c.desk.folders.remove(n);
            }
        });
        self.st.unsorted = Some(before);
        self.say(&format!("Separado em {made} pastas"), "Para desfazer, clique com o botão direito numa pasta");
    }
    /// What the microphone brought back.
    pub fn heard(&mut self, h: smooth_platform::voice::Heard, loud: f32) {
        use smooth_core::voice::{understand, Order};
        use smooth_platform::voice::Heard;
        self.st.listening = false;
        self.dirty |= topic::VOICE;
        let at = self.keyboard();
        let text = match h {
            Heard::Text(t) => t,
            Heard::Unsure(t) => {
                self.st.heard.clone_from(&t);
                return self.say(&format!("Acho que ouvi “{t}”"), "Não tive certeza. Fale de novo, mais perto do microfone");
            }
            // Not even the noise of the room: that is no microphone somebody speaks into.
            Heard::Silence if (0.0..0.004).contains(&loud) => {
                self.say("O microfone não captou nenhum som", "Escolha outro na lista que abri");
                return self.open(What::Settings(Page::Voice), None, None);
            }
            Heard::Silence if (0.0..0.03).contains(&loud) => return self.say("Quase não ouvi", "Fale mais perto do microfone"),
            // Whatever is not on the list sounds like nothing to it: then Windows writes it down.
            Heard::Silence if self.st.ear == 1 => {
                if self.st.cfg.general.dictation {
                    self.say("Pode falar o nome", "Vou escrever na busca o que você disser");
                    return self.dictate();
                }
                return self.say("Ouvi, mas não entendi", "Tente: abrir Chrome, procurar contrato");
            }
            Heard::Silence => return self.say("Não ouvi nada", "Clique no microfone e fale de novo"),
            Heard::Off => {
                self.say("Ligue o reconhecimento de fala", "Abri a tela do Windows onde ele fica");
                return self.act(Act::Url("ms-settings:privacy-speech".into()), at);
            }
            Heard::Microphone => {
                self.say("Não consegui usar o microfone", "Abri a tela de permissão do Windows");
                return self.act(Act::Url("ms-settings:privacy-microphone".into()), at);
            }
            // Without Portuguese for writing down there may still be Portuguese for commands.
            Heard::Language if self.st.ear == 0 => {
                self.st.ear = 1;
                self.st.listening = true;
                return self.hear();
            }
            Heard::Language => return self.no_voice(at),
            Heard::Failed(_) if self.st.ear == 0 => {
                self.st.ear = 1;
                self.st.listening = true;
                // It fails at once, before anybody has said much.
                return self.hear();
            }
            Heard::Failed(_) => return self.no_voice(at),
        };
        self.st.heard.clone_from(&text);
        // What was understood, whatever comes of it.
        self.say(&format!("Entendi: “{text}”"), "");
        let said = format!("“{text}”");
        let find = |a: &mut App, q: String| {
            a.open(What::Start, None, None);
            a.st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new(&q));
            a.dirty |= topic::EDIT;
            a.edited(Field::Search);
        };
        match understand(&text) {
            Order::Open(name) => match self.meant(&name) {
                Some((title, act)) => {
                    self.act(act, at);
                    self.say(&format!("Abrindo {title}"), &said);
                }
                None => find(self, name),
            },
            Order::Close(name) => {
                let best = self.st.tasks.iter().filter(|t| !t.windows.is_empty()).filter_map(|t| Some((smooth_core::search::score(&name, &self.st.app_name(&t.id))?, t.id.clone()))).max();
                match best {
                    Some((_, id)) => {
                        let title = self.st.app_name(&id);
                        for h in self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)) {
                            wins::close(h.hwnd);
                        }
                        self.say(&format!("Fechando {title}"), &said);
                    }
                    None => self.say(&format!("Não está aberto: {name}"), &said),
                }
            }
            Order::Find(q) => find(self, q),
            Order::Web(q) => {
                let url = self.st.cfg.search.engine.url(&q);
                self.act(Act::Url(url), at);
            }
            Order::Volume(up) => self.volume(if up { 10 } else { -10 }),
            Order::Mute => self.key(smooth_platform::keys::Key::Mute),
            Order::Play => self.act(Act::Media(media::Cmd::Toggle), at),
            Order::Next => self.act(Act::Media(media::Cmd::Next), at),
            Order::Previous => self.act(Act::Media(media::Cmd::Prev), at),
            Order::Desktop => self.show_desktop(),
            Order::Files => self.files_at(None, false),
            Order::Themes => self.open(What::Settings(Page::Themes), None, None),
            Order::Widgets => self.open(What::Settings(Page::Desk), None, None),
            Order::Ai => self.open(What::Widget(smooth_core::config::Island::Ai), None, None),
            Order::ClearNotes => {
                self.act(Act::NotesClear, at);
                self.say("Notificações apagadas", &said);
            }
            Order::Shot => self.act(Act::Snip, at),
            Order::Ask => {
                if self.st.cfg.general.dictation {
                    self.say("Pode falar o nome", "Vou escrever na busca o que você disser");
                    return self.dictate();
                }
                self.open(What::Start, None, None);
                self.set_field(Some(Field::Search));
                self.say("Digite, ou fale tudo junto", "Por exemplo: procurar contrato");
            }
            Order::Nothing => self.say("Não entendi", &text),
        }
    }
    /// The thing that goes by this name: a folder on the desktop, a place Windows knows, or an app.
    fn meant(&self, name: &str) -> Option<(String, Act)> {
        use smooth_core::voice::plain;
        let said = plain(name);
        if let Some(n) = self.st.cfg.desk.folders.iter().position(|f| plain(&f.name) == said) {
            return Some((self.st.cfg.desk.folders[n].name.clone(), Act::Open(What::Folder(n))));
        }
        let known = [
            ("downloads", "shell:Downloads"),
            ("documentos", "shell:Personal"),
            ("imagens", "shell:My Pictures"),
            ("fotos", "shell:My Pictures"),
            ("videos", "shell:My Video"),
            ("musicas", "shell:My Music"),
            ("lixeira", "shell:RecycleBinFolder"),
            ("configuracoes", "ms-settings:"),
        ];
        if let Some((_, to)) = known.iter().find(|k| k.0 == said) {
            return Some((name.into(), Act::Url(to.to_string())));
        }
        let best = self.st.apps.iter().filter_map(|a| Some((smooth_core::search::score(name, &a.name)?, a))).max_by_key(|x| x.0)?;
        // What is open comes forward instead of starting twice.
        let act = if self.st.tasks.iter().any(|t| t.id == best.1.id && !t.windows.is_empty()) { Act::App(best.1.id.clone()) } else { Act::Launch(best.1.id.clone()) };
        Some((best.1.name.clone(), act))
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.make_room();
                self.poke(id, Poke::Dip);
                self.send_away(w[i]);
            }
            Some(_) => {
                self.make_room();
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                self.bring(*w.last().unwrap());
            }
            None => {
                self.make_room();
                self.poke(id, Poke::Hop(STEP));
                self.bring(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.make_room();
        self.poke(id, Poke::Hop(STEP));
        self.bring(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.make_room();
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let point = |x: f32, y: f32| (screen.m.x + (x * screen.scale).round() as i32, screen.m.y + (y * screen.scale).round() as i32);
            let (x, y) = point(at.x, at.y);
            let ((left, top), (right, bottom)) = (point(at.from.x, at.from.y), point(at.from.right(), at.from.bottom()));
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y, RECT { left, top, right, bottom });
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips => {}
            Field::Layout => {
                let at = self.keyboard();
                self.act(Act::SaveBar, at);
            }
            Field::Find => {
                if let Some(act) = self.find_first() {
                    let at = self.keyboard();
                    self.act(act, at);
                }
            }
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::File => self.rename_done(true),
            Field::ShortName => self.set_field(Some(Field::ShortText)),
            Field::ShortText => self.short_save(),
            Field::Subject | Field::OwnName | Field::OwnText | Field::OwnDate | Field::OwnGoal => self.set_field(None),
            Field::Name | Field::Font | Field::Github | Field::Folder | Field::Site => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Subject => {
                let n = self.st.naming.take();
                self.dirty |= topic::VIEW;
                if let Some(n) = n.filter(|_| !t.is_empty()) {
                    self.set(|c| c.map.get_mut(n).into_iter().for_each(|s| s.name.clone_from(&t)));
                }
            }
            Field::OwnName | Field::OwnText | Field::OwnDate | Field::OwnGoal => {
                let Some(id) = self.st.tuning else { return };
                let today = self.st.today();
                if f == Field::OwnDate && !t.is_empty() && smooth_core::own::read(&t, today).is_none() {
                    return self.say("Não entendi essa data", "Escreva como 25/12/2027");
                }
                self.set(|c| {
                    c.desk.own.iter_mut().filter(|o| o.id == id).for_each(|o| match f {
                        Field::OwnName => o.name.clone_from(&t),
                        Field::OwnText => o.text.clone_from(&t),
                        // With its year, or next year it would mean another day.
                        Field::OwnDate => o.date = smooth_core::own::read(&t, today).map(smooth_core::own::show).unwrap_or_default(),
                        _ => o.goal = t.parse::<i64>().unwrap_or(o.goal).clamp(1, if o.kind == smooth_core::own::Kind::Agua { 24 } else { 1_000_000 }),
                    })
                });
                self.quote();
                self.dirty |= topic::VIEW;
            }
            Field::Font => self.set(|c| c.look.font = t),
            Field::Site => {
                use smooth_core::config::{Corner, Spot};
                let n = self.st.corner;
                let g = &self.st.cfg.general;
                let now = g.corners[n as usize] == Corner::Atalho && matches!(Spot::of(&g.spots[n as usize]), Spot::Site(_));
                if t.is_empty() {
                    if now {
                        self.set(|c| (c.general.corners[n as usize], c.general.spots[n as usize]) = (Corner::Nada, String::new()));
                    }
                    return;
                }
                match Spot::site(&t) {
                    Some(s) => {
                        if !now || g.spots[n as usize] != s {
                            self.corner_to(n, s);
                        }
                    }
                    None => self.say("Não entendi esse endereço", "Escreva como youtube.com"),
                }
            }
            Field::Folder => {
                if let Some(What::Folder(n)) = self.panel().cloned().filter(|_| !t.is_empty()) {
                    self.set(|c| {
                        if let Some(f) = c.desk.folders.get_mut(n) {
                            f.name = t;
                        }
                    });
                }
            }
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
