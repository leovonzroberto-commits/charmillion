//! The cards that rest on the desktop, behind every window.
use super::bar::{degrees, greeting, load_color, load_track, music_color, percent, sky_glyph, utc};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::config::{Count, DeskItem, Island};
use smooth_core::date::minutes;
use smooth_core::i18n::{capital, long_date, span, weekday_short};
use smooth_core::usage::Window;
use smooth_core::{rect, Rect};
use smooth_platform::media::Cmd;

pub const W: f32 = 300.0;
/// Where the service itself shows the limits.
pub const USAGE: &str = "https://claude.ai/settings/usage";
const PAD: f32 = 16.0;
const HEAD: f32 = 26.0;
const EVENT: f32 = 34.0;
const TASK: f32 = 32.0;
const MOST: usize = 4;
const LIMIT: f32 = 40.0;
const NOTE: f32 = 46.0;

/// The limits worth a line: up to two of each account, four in all.
/// How long ago the youngest of the numbers was written, in seconds.
fn age(st: &State) -> Option<i64> {
    super::widgets::plans(st).map(|p| utc(st) - p.seen).min().map(|a| a.max(0))
}
/// Too old to be taken for what is true now.
const OLD: i64 = 45 * 60;
fn limits(st: &State) -> Vec<(String, Window, i64)> {
    let now = utc(st);
    super::widgets::plans(st).flat_map(|p| p.windows.iter().take(2).map(move |w| (p.maker.clone(), w.current(now), p.seen))).take(8).collect()
}

/// Where a folder is, by the names Windows itself uses: they hold wherever the user moved them.
const FOLDERS: [(char, &str, &str); 4] =
    [(g::FOLDER, "Arquivos", ""), (g::FILE, "Documentos", "shell:Personal"), (g::DOWNLOAD, "Downloads", "shell:Downloads"), (g::PICTURE, "Imagens", "shell:My Pictures")];

pub fn name(i: DeskItem) -> (&'static str, &'static str, char) {
    match i {
        DeskItem::Clock => ("Relógio", "Hora, data e saudação", g::CLOCK),
        DeskItem::Voice => ("Falar", "Peça por voz: abrir, procurar, fechar", g::MIC),
        DeskItem::Weather => ("Clima", "Agora e nas próximas horas", g::SUN),
        DeskItem::Music => ("Música", "O que está tocando, com botões", g::HEADPHONES),
        DeskItem::Agenda => ("Agenda", "Os compromissos de hoje", g::CALENDAR),
        DeskItem::Todo => ("Tarefas", "Marque como feito com um clique", g::TODO),
        DeskItem::System => ("Computador", "Processador, memória e disco", g::SPEED),
        DeskItem::Ai => ("Limites de IA", "Claude, ChatGPT, Gemini e Grok juntos", g::BOLT),
        DeskItem::Notes => ("Notificações", "As últimas, com apagar e limpar tudo", g::BELL),
        DeskItem::Quick => ("Atalhos", "Arquivos, Documentos, Downloads e Imagens", g::FOLDER),
    }
}

/// Appointments of today that are not over yet.
fn ahead(st: &State) -> Vec<(i64, i64, String, String, Option<usize>)> {
    let mut v = st.agenda(st.today());
    v.retain(|e| e.1.max(e.0 + 1800) > st.now);
    v
}
fn open(st: &State) -> impl Iterator<Item = (usize, &smooth_core::store::Todo)> {
    st.todos.iter().enumerate().filter(|t| !t.1.done)
}

pub fn height(st: &State, i: DeskItem) -> f32 {
    let list = |n: usize, row: f32| PAD * 2.0 + HEAD + n.clamp(1, MOST) as f32 * row;
    match i {
        DeskItem::Clock => 116.0,
        DeskItem::Voice => 64.0,
        DeskItem::Weather if st.weather.is_some() => 142.0,
        DeskItem::Weather => 72.0,
        DeskItem::Music if st.track.is_some() => 96.0,
        DeskItem::Music => 64.0,
        DeskItem::Agenda => list(ahead(st).len(), EVENT),
        DeskItem::Todo => list(open(st).count(), TASK),
        DeskItem::System => 122.0,
        DeskItem::Quick => 98.0,
        DeskItem::Ai => match limits(st).len() {
            0 => 72.0,
            n => PAD * 2.0 + HEAD + n as f32 * LIMIT - 6.0 + 20.0,
        },
        DeskItem::Notes if st.notes.is_empty() => 64.0,
        DeskItem::Notes => PAD * 2.0 + HEAD + st.notes.len().min(3) as f32 * NOTE - 4.0,
    }
}

fn heading(ui: &mut Ui, a: &mut Rect, title: &str, right: &str, act: Act) {
    let r = a.cut_top(HEAD);
    ui.text(title, rect(r.x, r.y - 2.0, r.w, 18.0), 12.5, 600, ui.c.dim);
    ui.right(right, rect(r.x, r.y - 2.0, r.w, 18.0), 12.0, 400, ui.c.faint);
    ui.spot(rect(r.x - 6.0, r.y - 5.0, r.w + 12.0, 24.0), title, 9.0, act);
}

/// One line for a card that has nothing to show yet, which leads to where that changes.
fn quiet(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, act: Act) {
    let c = ui.c;
    ui.spot(r, title, 22.0, act);
    let mut a = r.inset(PAD, 0.0);
    let k = a.cut_left(34.0).center(34.0, 34.0);
    ui.p.fill(k, 11.0, c.card);
    ui.p.icon(glyph, k, 15.0, c.accent);
    a.cut_left(12.0);
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.5, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 17.0), 12.0, 400, c.dim);
}

pub fn draw(ui: &mut Ui, i: DeskItem) {
    let (st, c) = (ui.st, ui.c);
    let all = ui.p.area();
    let mut a = all.inset(PAD, PAD);
    match i {
        DeskItem::Clock => {
            ui.text(&st.clock(minutes(st.now)), rect(a.x, a.y - 6.0, a.w, 58.0), 48.0, 600, c.text);
            ui.text(&capital(&long_date(st.today())), rect(a.x, a.y + 50.0, a.w, 18.0), 13.0, 600, c.accent);
            ui.text(&greeting(st), rect(a.x, a.y + 68.0, a.w, 18.0), 12.5, 400, c.dim);
        }
        DeskItem::Voice if st.listening => {
            ui.p.fill_gradient(all, 22.0, &[(0.0, c.accent.alpha(0.30)), (1.0, c.accent.alpha(0.06))], true);
            // How loud it is, along the bottom.
            let line = rect(all.x + 22.0, all.bottom() - 9.0, all.w - 44.0, 4.0);
            ui.p.fill(line, 2.0, c.track);
            ui.p.fill(rect(line.x, line.y, (line.w * st.loud.min(1.0)).max(4.0), 4.0), 2.0, c.accent);
            quiet(ui, all, g::MIC, "Ouvindo…", if st.loud > 0.2 { "Estou ouvindo você" } else { "Pode falar" }, Act::Voice)
        }
        DeskItem::Voice => {
            let sub = if st.heard.is_empty() { "“abrir Chrome”, “procurar contrato”".to_string() } else { format!("“{}”", st.heard) };
            quiet(ui, all, g::MIC, "Falar", &sub, Act::Voice)
        }
        DeskItem::Weather => {
            let Some(w) = &st.weather else {
                let to = Act::Open(What::Settings(Page::Feeds));
                return match st.cfg.weather.town {
                    Some(_) => quiet(ui, all, g::SUN, "Buscando o clima…", "Aparece aqui em instantes", to),
                    None => quiet(ui, all, g::SUN, "Clima", "Clique para escolher sua cidade", to),
                };
            };
            ui.spot(all, "Clima", 22.0, Act::Open(What::Weather));
            let mut top = a.cut_top(46.0);
            ui.p.text(sky_glyph(w.sky, w.day), top.cut_left(46.0), Ui::style(32.0, 400, c.text, Align::Left));
            top.cut_left(6.0);
            ui.text(&degrees(st, w.temp), top.cut_left(76.0), 32.0, 600, c.text);
            let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
            ui.right(town, rect(top.x, top.y + 4.0, top.w, 19.0), 13.0, 600, c.text);
            if let Some((_, lo, hi, _)) = w.days.first() {
                ui.right(&format!("{} / {}", degrees(st, *hi), degrees(st, *lo)), rect(top.x, top.y + 23.0, top.w, 17.0), 12.0, 400, c.dim);
            }
            a.cut_top(8.0);
            for (r, (h, t, s, _)) in a.columns(5, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
                ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 14.0), 10.5, 400, c.faint);
                ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 15.0, r.w, 21.0), Ui::style(14.0, 400, c.text, Align::Center));
                ui.center(&degrees(st, *t), rect(r.x, r.y + 37.0, r.w, 16.0), 12.5, 600, c.text);
            }
        }
        DeskItem::Music => {
            let Some(t) = &st.track else {
                return quiet(ui, all, g::HEADPHONES, "Nada tocando", "Toque algo e os botões aparecem", Act::Open(What::Home));
            };
            let tint = music_color(st);
            ui.p.fill_gradient(all, 22.0, &[(0.0, tint.alpha(0.22)), (1.0, tint.alpha(0.03))], true);
            let cover = a.cut_left(64.0);
            match &st.cover {
                Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
                None => {
                    ui.p.fill(cover, 13.0, c.track);
                    ui.picture(&IconRef::App(t.app.clone()), cover.center(34.0, 34.0));
                }
            }
            ui.spot(cover, "Abrir a ilha", 13.0, Act::Open(What::Home));
            a.cut_left(13.0);
            ui.text(&t.title, rect(a.x, a.y - 2.0, a.w, 18.0), 13.5, 600, c.text);
            ui.text(&t.artist, rect(a.x, a.y + 15.0, a.w, 16.0), 12.0, 400, c.dim);
            // The keys start under the title, not in the middle of what is left.
            let keys = rect(a.x - 6.0, a.bottom() - 32.0, 128.0, 32.0);
            super::home::transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
        }
        DeskItem::Agenda => {
            let v = ahead(st);
            let day = format!("{} {}", capital(weekday_short(st.today().weekday()).trim_end_matches('.')), st.today().d);
            heading(ui, &mut a, "Agenda", &day, Act::Open(What::Home));
            if v.is_empty() {
                ui.text("Nada marcado para hoje", a, 13.0, 400, c.dim);
            }
            for (n, (start, end, title, _, _)) in v.iter().take(MOST).enumerate() {
                let mut r = a.cut_top(EVENT);
                let now = *start <= st.now;
                ui.p.fill(rect(r.x, r.y + 7.0, 3.0, r.h - 14.0), 1.5, if n == 0 { c.accent } else { c.faint });
                r.cut_left(13.0);
                let when = if end - start >= 86400 { "Dia todo".to_string() } else { st.clock(minutes(*start)) };
                ui.text(&when, r.cut_left(58.0), 12.5, 600, if now { c.accent } else { c.dim });
                ui.text(title, r, 13.0, 400, c.text);
            }
        }
        DeskItem::Todo => {
            let left = open(st).count();
            heading(ui, &mut a, "Tarefas", &if left > 0 { left.to_string() } else { String::new() }, Act::Open(What::Home));
            if left == 0 {
                ui.text("Tudo em dia", a, 13.0, 400, c.dim);
            }
            for (k, t) in open(st).take(MOST) {
                let mut r = a.cut_top(TASK);
                ui.spot(rect(r.x - 6.0, r.y + 1.0, r.w + 12.0, r.h - 2.0), &t.text, 9.0, Act::TodoDone(k)).role = Role::Toggle(false);
                ui.p.stroke(r.cut_left(17.0).center(17.0, 17.0), 6.0, 1.6, c.faint);
                r.cut_left(11.0);
                ui.text(&t.text, r, 13.0, 400, c.text);
            }
        }
        DeskItem::System => {
            let s = &st.stats;
            let memory = s.mem_used as f32 / s.mem_total.max(1) as f32;
            let disk = s.disks.first().map_or(0.0, |d| 1.0 - d.free as f32 / d.total.max(1) as f32);
            let disk_name = s.disks.first().map_or("Disco".to_string(), |d| format!("Disco {}:", d.letter));
            for (r, (label, v, to)) in a.columns(3, 6.0).into_iter().zip([
                ("Processador".to_string(), s.cpu, What::Widget(Island::Cpu)),
                ("Memória".to_string(), memory, What::Widget(Island::Memory)),
                (disk_name, disk, What::Widget(Island::Disk)),
            ]) {
                ui.spot(r.inset(-3.0, -6.0), &format!("{label} {}", percent(v)), 14.0, Act::Open(to));
                ui.p.ring(r.cx(), r.y + 32.0, 28.0, 5.0, v, load_color(&c, v), c.track);
                ui.center(&percent(v), rect(r.x, r.y + 22.0, r.w, 20.0), 13.5, 600, c.text);
                ui.center(&label, rect(r.x, r.y + 70.0, r.w, 17.0), 11.5, 400, c.dim);
            }
        }
        DeskItem::Ai => {
            let v = limits(st);
            let to = Act::Open(What::Settings(Page::Ai));
            // Numbers from before the limit started over say nothing about it.
            let page = Act::Url(USAGE.into());
            let live = &st.found.live;
            // Whoever does well with another one need not be told about this one all the time.
            let waits = st.cfg.ai.claude && live[0].waits() && (v.iter().any(|x| x.0 == "Claude") || !live.contains(&crate::jobs::Live::Good));
            if v.is_empty() {
                return quiet(ui, all, g::BOLT, "Limites de IA", "Conecte Claude, ChatGPT, Gemini ou Grok", to);
            }
            let left = st.cfg.ai.count == Count::Left;
            heading(ui, &mut a, "Limites de IA", if left { "quanto resta" } else { "quanto usou" }, Act::Open(What::Widget(Island::Ai)));
            let old = age(st).unwrap_or(0);
            let foot = rect(a.x, all.bottom() - PAD - 13.0, a.w, 17.0);
            if waits {
                ui.text("Conectar o Claude para ler ao vivo", foot, 11.5, 600, c.accent);
                ui.spot(rect(foot.x - 6.0, foot.y - 4.0, foot.w + 12.0, 25.0), "Conectar o Claude", 9.0, Act::AiConnect(crate::jobs::Maker::Claude));
            } else if old > OLD {
                ui.text(&format!("Lido há {}. Ver os limites no site", span(old)), foot, 11.5, 400, c.warn);
                ui.spot(rect(foot.x - 6.0, foot.y - 4.0, foot.w + 12.0, 25.0), "Ver os limites no site do Claude", 9.0, page);
            } else {
                let when = if old < 90 { "agora".to_string() } else { format!("há {}", span(old)) };
                ui.text(&format!("Atualizado {when}"), foot, 11.5, 400, c.faint);
                ui.spot(rect(foot.x - 6.0, foot.y - 4.0, foot.w + 12.0, 25.0), "Ler os limites agora", 9.0, Act::AiAsk);
            }
            let now = utc(st);
            for (who, w, seen) in v {
                let mut r = a.cut_top(LIMIT);
                // With the moment it starts over it stays true; without that not for long.
                let known = w.resets_at > 0 || now - seen < (w.length / 2).min(3 * 3600);
                let used = if known { w.used / 100.0 } else { 0.0 };
                let shown = if known { st.cfg.ai.shown(used) } else { 0.0 };
                let mut t = r.cut_top(19.0);
                ui.right(&if known { percent(shown) } else { "—".into() }, t.cut_right(44.0), 13.0, 600, if !known { c.faint } else if used > 0.8 { load_color(&c, used) } else { c.text });
                let when = match w.resets_at - now {
                    _ if !known => "sem leitura recente".into(),
                    _ if w.resets_at == 0 => String::new(),
                    s @ 1.. => format!("volta em {}", span(s)),
                    _ => "acabou de voltar".into(),
                };
                let wide = ui.p.measure(&when, 11.5, 400) + 4.0;
                ui.right(&when, t.cut_right(wide), 11.5, 400, c.faint);
                ui.text(&format!("{who} · {}", super::widgets::window_name(&w)), t, 12.5, 400, c.dim);
                let b = rect(r.x, r.y + 4.0, r.w, 6.0);
                ui.p.fill(b, 3.0, load_track(&c, used));
                if shown > 0.0 {
                    ui.p.fill(rect(b.x, b.y, (b.w * shown.min(1.0)).max(6.0), 6.0), 3.0, load_color(&c, used));
                }
            }
        }
        DeskItem::Notes => {
            if st.notes.is_empty() {
                let (sub, to) = if st.notes_denied { ("Clique para o Windows liberar", Act::Url("ms-settings:privacy-notifications".into())) } else { ("Nenhum aviso novo", Act::Open(What::Home)) };
                return quiet(ui, all, g::BELL, "Notificações", sub, to);
            }
            let mut h = a.cut_top(HEAD);
            h.y -= 5.0;
            ui.button(h.cut_right(92.0), None, "Limpar tudo", Kind::Quiet, Act::NotesClear);
            ui.text(&format!("Notificações  {}", st.unread()), rect(h.x, h.y + 3.0, h.w, 18.0), 12.5, 600, c.dim);
            for n in st.notes.iter().take(3) {
                let mut r = a.cut_top(NOTE);
                ui.spot(rect(r.x - 6.0, r.y, r.w + 12.0, r.h - 2.0), &format!("{}: {}", n.app, n.title), 11.0, Act::NoteOpen(n.id)).alt = Act::Open(What::Menu(Menu::Note(n.id)));
                ui.sender(n, r.cut_left(28.0).center(28.0, 28.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(28.0).center(26.0, 26.0), g::CLOSE, "Apagar", Act::NoteDismiss(n.id));
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, r.y + 5.0, r.w - 4.0, 17.0), 12.5, 600, c.text);
                ui.text(&n.body.replace('\n', " "), rect(r.x, r.y + 22.0, r.w - 4.0, 16.0), 11.5, 400, c.dim);
            }
        }
        DeskItem::Quick => {
            for (r, (glyph, label, to)) in a.columns(4, 6.0).into_iter().zip(FOLDERS) {
                ui.spot(r.inset(-3.0, -6.0), label, 14.0, if to.is_empty() { Act::Files(String::new()) } else { Act::Url(to.into()) });
                let k = rect(r.cx() - 22.0, r.y - 1.0, 44.0, 44.0);
                ui.p.fill(k, 13.0, c.card);
                ui.p.icon(glyph, k, 18.0, c.accent);
                ui.center(label, rect(r.x - 4.0, r.y + 49.0, r.w + 8.0, 16.0), 11.0, 400, c.dim);
            }
        }
    }
}
