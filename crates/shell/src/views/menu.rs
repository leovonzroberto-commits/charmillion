//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::FolderSize;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use std::rc::Rc;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    let top = |h: isize| i(if smooth_platform::wins::on_top(h) { g::UNPIN } else { g::PIN }, if smooth_platform::wins::on_top(h) { "Soltar a janela" } else { "Manter por cima das outras" }, Act::Top(h));
    match m {
        Menu::Own(id) => vec![
            i(g::EDIT, "Personalizar", Act::OwnEdit(*id)),
            i(g::COPY, "Duplicar", Act::OwnCopy(*id)),
            i(g::ADD, "Outro widget", Act::OwnLibrary),
            None,
            bad(g::DELETE, "Tirar da tela", Act::OwnDrop(*id)),
        ],
        Menu::Widget(w) => {
            let w = *w;
            let mut v = vec![i(g::SCREEN, "Escolher widgets", Act::Open(What::Settings(Page::Desk))), i(g::ADD, "Criar um widget", Act::OwnLibrary)];
            if !st.cfg.desk.spots.is_empty() {
                v.push(i(g::BACK, "Voltar todos para a coluna", Act::Set(Rc::new(|c| c.desk.spots.clear()))));
            }
            v.push(None);
            v.push(bad(g::DELETE, "Tirar da tela", Act::Set(Rc::new(move |c| c.desk.items.retain(|x| *x != w)))));
            v
        }
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                if let Some(h) = st.windows_on(id, monitor).first().map(|w| w.hwnd) {
                    let wide = smooth_platform::wins::swollen(h);
                    v.push(top(h));
                    v.push(i(g::MIN, "Minimizar", Act::MinApp(id.clone())));
                    v.push(i(if wide { g::SMALLER } else { g::LARGER }, if wide { "Diminuir" } else { "Aumentar" }, Act::WideApp(id.clone())));
                }
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            for (n, f) in st.cfg.desk.folders.iter().enumerate().filter(|f| !f.1.items.contains(id)).take(3) {
                let id = id.clone();
                v.push(i(g::FOLDER, &format!("Pôr em “{}”", f.name), Act::Set(Rc::new(move |c| c.desk.add(n, [id.clone()])))));
            }
            let now = super::drawer::items(st);
            if st.cfg.drawer.on && !now.contains(id) {
                let id = id.clone();
                v.push(i(g::ADD, "Pôr na gaveta lateral", Act::Set(Rc::new(move |c| c.drawer.put(&now, &id, None)))));
            }
            v.push(i(g::ADD, "Nova pasta com ele", Act::NewFolder(Some(id.clone()))));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Drawer(id) => {
            let now = super::drawer::items(st);
            let mine = now.contains(id);
            let it = id.clone();
            let mut v = vec![i(g::WINDOW, tr("Open"), super::folder::go(id))];
            if !super::folder::is_file(id) {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.push(None);
            v.push(if mine { i(g::UNPIN, "Tirar da gaveta", Act::Set(Rc::new(move |c| c.drawer.take(&now, &it)))) } else { i(g::PIN, "Deixar na gaveta", Act::Set(Rc::new(move |c| c.drawer.put(&now, &it, None)))) });
            v.push(i(g::SETTINGS, "Mudar o estilo", Act::Open(What::Settings(Page::Drawer))));
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.unread() > 0 {
                v = vec![i(g::BELL, "Limpar notificações", Act::NotesClear), None];
            }
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Charmillion"), Act::Open(What::Update)), None];
            }
            if let Some(p) = &st.parked {
                v.push(i(g::BACK, &format!("Voltar para {}", super::title(st, p)), Act::Open(p.clone())));
                v.push(None);
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::FOLDER, "Arquivos", Act::Files(String::new())),
                i(g::WINDOW, &if st.cfg.general.map_key.key == 0 { "Mapa".to_string() } else { format!("Mapa   {}", st.cfg.general.map_key) }, Act::Open(What::Map)),
                i(g::CAMERA, &if st.cfg.general.snip_key.key == 0 { "Capturar tela".to_string() } else { format!("Capturar tela   {}", st.cfg.general.snip_key) }, Act::Snip),
                i(g::COPY, &if st.cfg.general.words_key.key == 0 { "Copiar texto da tela".to_string() } else { format!("Copiar texto da tela   {}", st.cfg.general.words_key) }, Act::Words),
                i(if st.filming { g::STOP } else { g::SCREEN }, &format!("{}{}", if st.filming { "Parar gravação" } else { "Gravar a tela" }, if st.cfg.general.film_key.key == 0 { String::new() } else { format!("   {}", st.cfg.general.film_key) }), Act::Film),
                i(g::MIC, "Falar", Act::Voice),
                i(g::FOLDER, &if st.cfg.general.folder_key.key == 0 { "Nova pasta".to_string() } else { format!("Nova pasta   {}", st.cfg.general.folder_key) }, Act::NewFolder(None)),
                i(g::APPS, "Organizar arquivos da tela", Act::ReadyFiles),
                i(g::ADD, "Meus widgets", Act::OwnLibrary),
                i(g::BACK, "Continuar de onde parei", Act::Open(What::Settings(Page::Moments))),
                i('\u{E8A0}', "Gaveta lateral", Act::Open(What::Settings(Page::Drawer))),
                i(g::SCREEN, "Widgets e pastas", Act::Open(What::Settings(Page::Desk))),
                i(g::PICTURE, "Temas", Act::Open(What::Settings(Page::Themes))),
                i(g::BRUSH, "Modo Camaleão", Act::Open(What::Settings(Page::Camo))),
                i(g::BRUSH, "Modelo da barra", Act::Shelf(Shelf::Models)),
                i(g::BATTERY[7], "Ícones de Wi-Fi, volume e bateria", Act::Shelf(Shelf::Signs)),
                i(g::APPS, tr("What is on the bar"), Act::Shelf(Shelf::Rest)),
                None,
                i(g::SCREEN, if st.full { "Mostrar a barra do Windows" } else { "Usar só o Charmillion" }, Act::Full(!st.full)),
                i(g::MEMORY, "Liberar memória", Act::Open(What::Settings(Page::Memory))),
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Folder(n) => {
            let n = *n;
            let Some(f) = st.cfg.desk.folders.get(n) else { return vec![] };
            let size = |label: &str, s: FolderSize| i(if f.size == s { g::CHECK } else { NONE }, label, Act::Set(Rc::new(move |c| c.desk.folders.get_mut(n).into_iter().for_each(|f| (f.size, f.hand) = (s, false)))));
            vec![
                i(g::FOLDER, "Abrir pasta", Act::Open(What::Folder(n))),
                i(g::FILE, "Adicionar arquivo…", Act::FolderFile(n)),
                None,
                size("Pequena", FolderSize::Small),
                size("Grande", FolderSize::Big),
                size("Enorme", FolderSize::Huge),
                None,
                i(g::ADD, "Nova pasta", Act::NewFolder(None)),
                if st.unsorted.is_some() {
                    i(g::BACK, "Desfazer separação", Act::SortUndo)
                } else if smooth_core::files::split(&f.items).is_empty() {
                    None
                } else {
                    i(g::APPS, "Separar por tipo…", Act::SplitOpen(n))
                },
                bad(g::DELETE, "Desfazer pasta", super::folder::undo(n)),
            ]
        }
        Menu::InFolder(n, k) => {
            let (n, k) = (*n, *k);
            let Some(x) = st.cfg.desk.folders.get(n).and_then(|f| f.items.get(k)) else { return vec![] };
            let mut v = vec![i(g::WINDOW, tr("Open"), super::folder::go(x))];
            if super::folder::is_file(x) {
                v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(x.clone())));
                v.extend(crate::tools::of(x).into_iter().map(|(t, name)| i(if t == crate::tools::Tool::Join { g::ADD } else { g::PICTURE }, name, Act::Tool(t, x.clone()))));
                v.push(i(g::INFO, "Propriedades", Act::Shell("properties", x.clone())));
                v.push(i(g::MORE, "Mais opções do Windows…", Act::Shell("menu", x.clone())));
            }
            v.extend([None, i(g::CLOSE, "Tirar da pasta", super::folder::take_out(n, x.clone()))]);
            v
        }
        Menu::Subject(n) => vec![i(g::WINDOW, "Entrar", Act::Subject(*n)), i(g::EDIT, "Mudar o nome", Act::SubjectName(*n)), None, bad(g::DELETE, "Desfazer assunto", Act::SubjectEnd(*n))],
        Menu::Thumb(h) => {
            let now = st.subject.get(h).copied();
            let mut v: Vec<_> = st.cfg.map.iter().enumerate().map(|(n, s)| i(if now == Some(n) { g::CHECK } else { NONE }, &s.name, Act::SubjectMove(*h, Some(n)))).collect();
            v.push(i(if now.is_none() { g::CHECK } else { NONE }, "Sem assunto, sempre à mão", Act::SubjectMove(*h, None)));
            v.push(None);
            if v.len() < 12 {
                v.push(i(g::ADD, "Novo assunto com esta janela", Act::SubjectNew(Some(*h))));
            }
            let wide = smooth_platform::wins::swollen(*h);
            v.push(top(*h));
            v.push(i(g::MIN, "Minimizar", Act::MinWindow(*h)));
            v.push(i(if wide { g::SMALLER } else { g::LARGER }, if wide { "Diminuir" } else { "Aumentar" }, Act::WideWindow(*h)));
            v.push(bad(g::CLOSE, "Fechar janela", Act::CloseWindow(*h)));
            v
        }
        Menu::Here => {
            let dir = st.files.dir.clone();
            vec![
                i(g::ADD, "Nova pasta", Act::FilesNew),
                i(g::PASTE, "Colar", Act::FilesPaste),
                None,
                i(g::CODE, "Abrir no Terminal", Act::Terminal(dir.clone())),
                i(g::LINK, tr("Copy the path"), Act::Copy(dir.clone())),
                i(g::FOLDER, "Abrir no Windows", Act::FilesWindows),
                i(g::INFO, "Propriedades", Act::Shell("properties", dir.clone())),
                None,
                i(g::MORE, "Mais opções do Windows…", Act::Shell("menu", dir)),
            ]
        }
        Menu::Entry(path, folder) => {
            let p = || path.clone();
            let open = if *folder { Act::Files(p()) } else { Act::Url(p()) };
            let zip = path.to_lowercase().ends_with(".zip");
            let mut v = vec![i(g::WINDOW, tr("Open"), open), i(g::PICTURE, "Espiar   Espaço", Act::Peek(p()))];
            if !*folder {
                v.push(i(g::APPS, "Abrir com…", Act::Shell("openwith", p())));
            }
            v.extend([
                None,
                i(g::STASH, "Recortar", Act::Shell("cut", p())),
                i(g::COPY, "Copiar", Act::CopyFile(p())),
                i(g::EDIT, "Renomear", Act::Rename(p())),
                i(g::LINK, tr("Copy the path"), Act::Copy(p())),
                None,
                if zip { i(g::DOWNLOAD, "Extrair tudo", Act::Unpack(p())) } else { i(g::DOWNLOAD, "Compactar em ZIP", Act::Pack(p())) },
            ]);
            for (t, name) in crate::tools::of(path).into_iter().filter(|_| !*folder) {
                v.push(i(if t == crate::tools::Tool::Join { g::ADD } else { g::PICTURE }, name, Act::Tool(t, p())));
            }
            if *folder {
                v.push(i(g::CODE, "Abrir no Terminal", Act::Terminal(p())));
                v.push(i(g::PIN, "Fixar no Acesso rápido", Act::Shell("pintohome", p())));
            }
            v.extend([i(g::FOLDER, "Mostrar no Windows", Act::Reveal(p())), i(g::INFO, "Propriedades", Act::Shell("properties", p())), i(g::MORE, "Mais opções do Windows…", Act::Shell("menu", p())), None]);
            for (n, f) in st.cfg.desk.folders.iter().enumerate().filter(|f| !f.1.items.contains(path)).take(5) {
                let p = path.clone();
                v.push(i(g::ADD, &format!("Pôr em “{}”", f.name), Act::Set(Rc::new(move |c| c.desk.add(n, [p.clone()])))));
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, "Mandar para a lixeira", Act::Recycle(path.clone())));
            v
        }
        Menu::Note(id) => {
            let Some(x) = st.notes.iter().find(|x| x.id == *id) else { return vec![] };
            vec![
                i(g::WINDOW, tr("Open"), Act::NoteOpen(*id)),
                None,
                i(g::CLOSE, "Apagar", Act::NoteDismiss(*id)),
                i(g::BELL, &format!("Apagar todas de {}", x.app), Act::NotesFrom(x.app.clone())),
                bad(g::DELETE, "Limpar tudo", Act::NotesClear),
            ]
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
