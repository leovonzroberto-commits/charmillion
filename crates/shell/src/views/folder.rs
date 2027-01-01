//! Folders on the desktop: a large tile whose apps start with one click, and the panel that shows all of it.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Config, Folder, FolderSize};
use smooth_core::{rect, Rect};
use std::rc::Rc;

/// With documents in it the icons alone say too little, so their names go below.
const PLAIN: (f32, f32) = (62.0, 62.0);
const NAMED: (f32, f32) = (84.0, 78.0);
const PAD: f32 = 12.0;
const NAME: f32 = 28.0;
/// About as wide as one place in an open folder.
const EACH: f32 = 116.0;
const ROW: f32 = 98.0;
/// One kind, where a folder is about to be split up.
const PART: f32 = 62.0;

fn get(st: &State, n: usize) -> Option<&Folder> {
    st.cfg.desk.folders.get(n)
}
pub fn name(st: &State, n: usize) -> &str {
    get(st, n).map_or("", |f| f.name.as_str())
}
pub fn count(n: usize) -> String {
    match n {
        0 => "Vazia".into(),
        1 => "1 item".into(),
        n => format!("{n} itens"),
    }
}
/// Files go by their path. Apps that are not in the list of Windows do too, and open the same way.
pub fn is_file(id: &str) -> bool {
    id.contains(":\\") || id.starts_with("\\\\")
}
pub fn go(id: &str) -> Act {
    if is_file(id) {
        Act::Url(id.into())
    } else {
        Act::Launch(id.into())
    }
}
fn change(f: impl Fn(&mut Config) + 'static) -> Act {
    Act::Set(Rc::new(f))
}
pub fn take_out(n: usize, id: String) -> Act {
    change(move |c| {
        if let Some(f) = c.desk.folders.get_mut(n) {
            f.items.retain(|x| *x != id);
        }
    })
}
/// The group goes, what was in it stays where it always was.
pub fn undo(n: usize) -> Act {
    Act::FolderUndo(n)
}
fn side(s: FolderSize) -> usize {
    match s {
        FolderSize::Small => 2,
        FolderSize::Big => 3,
        FolderSize::Huge => 4,
    }
}
/// How many icons side by side, and how many lines of them.
fn grid(st: &State, f: &Folder) -> (usize, usize) {
    let most = side(f.size);
    if st.cfg.desk.fit && !f.hand { smooth_core::files::grid(f.items.len(), most) } else { (most, most) }
}
/// The sizes it can be pulled to.
pub fn sizes(st: &State, n: usize) -> Vec<(FolderSize, (f32, f32))> {
    let c = get(st, n).map_or(PLAIN, cell);
    [FolderSize::Small, FolderSize::Big, FolderSize::Huge].into_iter().map(|s| (s, (side(s) as f32 * c.0 + 2.0 * PAD, side(s) as f32 * c.1 + 2.0 * PAD + NAME))).collect()
}
pub fn tile_size(st: &State, n: usize) -> (f32, f32) {
    let ((cols, rows), c) = get(st, n).map_or(((3, 3), PLAIN), |f| (grid(st, f), cell(f)));
    (cols as f32 * c.0 + 2.0 * PAD, rows as f32 * c.1 + 2.0 * PAD + NAME)
}
fn cell(f: &Folder) -> (f32, f32) {
    if f.items.iter().any(|i| is_file(i)) {
        NAMED
    } else {
        PLAIN
    }
}
pub fn icon(ui: &mut Ui, id: &str, r: Rect) {
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&if is_file(id) { IconRef::File(key.into()) } else { IconRef::App(key.into()) }, r);
}

pub fn tile(ui: &mut Ui, n: usize) {
    let (st, c) = (ui.st, ui.c);
    let Some(f) = get(st, n) else { return };
    let all = ui.p.area();
    let open = Act::Open(What::Folder(n));
    // Under everything else: a click between the icons opens it.
    let s = ui.spot(all, &f.name, 24.0, open.clone());
    s.alt = Act::Open(What::Menu(Menu::Folder(n)));
    s.glow = None;
    let mut a = all.inset(PAD, PAD);
    let foot = rect(a.x, all.bottom() - NAME - 6.0, a.w, NAME);
    // In a narrow one the name needs all of it; a click opens the search as well.
    let find = !f.items.is_empty() && grid(st, f).0 > 2;
    ui.center(&f.name, if find { foot.inset(28.0, 0.0) } else { foot }, 13.0, 600, c.text);
    if find {
        // Opens it with the caret in the search.
        ui.icon_button(rect(foot.right() - 26.0, foot.cy() - 13.0, 26.0, 26.0), g::SEARCH, "Buscar nesta pasta", open.clone());
    }
    a.h -= NAME;
    if f.items.is_empty() {
        let q = a.center(a.w, 84.0);
        ui.p.icon(g::ADD, rect(q.x, q.y, q.w, 34.0), 20.0, c.accent);
        ui.center("Arraste para cá", rect(q.x, q.y + 38.0, q.w, 18.0), 12.0, 400, c.dim);
        ui.center("ou clique", rect(q.x, q.y + 55.0, q.w, 18.0), 12.0, 400, c.faint);
        return;
    }
    // All of it is in there; what does not fit is a turn of the wheel away.
    let lines = f.items.len().div_ceil(grid(st, f).0) as f32;
    ui.out.body = Some((rect(a.x, a.y, a.w + PAD - 3.0, a.h), lines * cell(f).1));
}
pub fn tile_body(ui: &mut Ui, n: usize) {
    let (st, c) = (ui.st, ui.c);
    let Some(f) = get(st, n) else { return };
    let a = ui.p.area();
    let (k, (w, h)) = (grid(st, f).0, cell(f));
    let named = (w, h) == NAMED;
    let direct = st.cfg.desk.direct;
    // Between and below the icons it is still the folder.
    let s = ui.spot(rect(a.x, a.y, a.w, a.h.max(2000.0)), &f.name, 0.0, Act::Open(What::Folder(n)));
    s.alt = Act::Open(What::Menu(Menu::Folder(n)));
    s.glow = None;
    for (i, id) in f.items.iter().enumerate() {
        let r = rect(a.x + (i % k) as f32 * w, a.y + (i / k) as f32 * h, w, h);
        let name = st.app_name(id);
        let s = ui.spot(r.inset(3.0, 3.0), &name, 15.0, if direct { go(id) } else { Act::Open(What::Folder(n)) });
        if !direct {
            s.glow = None;
        }
        s.alt = Act::Open(What::Menu(Menu::InFolder(n, i)));
        s.tip = Some(name.clone());
        if !ui.p.sees(r) {
            continue;
        }
        // Above the name, or in the middle.
        icon(ui, id, if named { rect(r.cx() - 20.0, r.y + 8.0, 40.0, 40.0) } else { r.center(40.0, 40.0) });
        if named {
            ui.center(&name, rect(r.x + 5.0, r.y + 53.0, r.w - 10.0, 17.0), 11.0, 400, c.text);
        }
    }
}

/// The things in a folder that the search leaves, with their numbers.
pub fn found(st: &State, n: usize) -> Vec<(usize, &str)> {
    use smooth_core::voice::plain;
    let q = plain(st.draft(Field::Find).trim());
    let hit = |id: &str| q.is_empty() || plain(&st.app_name(id)).contains(&q);
    get(st, n).map_or(vec![], |f| f.items.iter().enumerate().filter(|i| hit(i.1)).map(|(k, i)| (k, i.as_str())).collect())
}
/// What to choose from: what lies on the desktop, then the apps.
fn offered(st: &State) -> Vec<(usize, &str)> {
    use smooth_core::voice::plain;
    let q = plain(st.draft(Field::Find).trim());
    let loose = st.loose.iter().filter(|p| q.is_empty() || plain(&st.app_name(p)).contains(&q)).map(|p| p.as_str());
    let apps = st.apps.iter().filter(|a| q.is_empty() || plain(&a.name).contains(&q)).map(|a| a.id.as_str());
    loose.chain(apps).enumerate().collect()
}
pub fn size(ctx: Ctx) -> (f32, f32) {
    (620.0f32.min(ctx.w - 40.0), 560.0f32.min(ctx.h - 110.0))
}
pub fn draw(ui: &mut Ui, n: usize) {
    let (st, c) = (ui.st, ui.c);
    let Some(f) = get(st, n) else { return };
    let mut a = ui.p.area().inset(20.0, 18.0);
    let mut head = a.cut_top(40.0);
    ui.frame_keys(&mut head, What::Folder(n));
    ui.icon_button(head.cut_right(38.0).center(34.0, 34.0), g::DELETE, "Desfazer pasta", undo(n)).tip = Some("Desfaz a pasta. Os apps e arquivos continuam no PC".into());
    head.cut_right(10.0);
    ui.field(rect(head.x, head.y + 1.0, head.w * 0.46, 38.0), Field::Folder, "Nome da pasta", None, 15.0);
    let x = head.x + head.w * 0.46 + 10.0;
    ui.field(rect(x, head.y + 1.0, head.right() - x, 38.0), Field::Find, "Buscar por nome", Some(g::SEARCH), 13.0);
    a.cut_top(12.0);
    let mut foot = a.cut_bottom(38.0);
    a.cut_bottom(10.0);
    let kind = if st.choosing { Kind::Primary } else { Kind::Normal };
    ui.button(foot.cut_left(150.0), Some(if st.choosing { g::CHECK } else { g::APPS }), if st.choosing { "Pronto" } else { "Escolher itens" }, kind, Act::FolderEdit);
    foot.cut_left(8.0);
    ui.button(foot.cut_left(172.0), Some(g::FILE), "Adicionar arquivo", Kind::Normal, Act::FolderFile(n));
    let parts = smooth_core::files::split(&f.items);
    if !parts.is_empty() {
        foot.cut_left(8.0);
        ui.button(foot.cut_left(160.0), Some(if st.sorting { g::BACK } else { g::APPS }), if st.sorting { "Voltar" } else { "Separar por tipo" }, Kind::Normal, Act::Split);
    }
    if st.sorting && !parts.is_empty() {
        let go = parts.iter().filter(|p| !st.staying.contains(&p.0)).count();
        let r = a.cut_bottom(44.0);
        ui.text("Os arquivos não saem do lugar no PC.", rect(r.x, r.y, r.w - 210.0, r.h), 12.5, 400, c.dim);
        if go > 0 {
            ui.button(rect(r.right() - 200.0, r.y + 3.0, 200.0, 38.0), Some(g::CHECK), &if go == 1 { "Separar em 1 pasta".to_string() } else { format!("Separar em {go} pastas") }, Kind::Primary, Act::SortNow(n));
        }
        ui.out.body = Some((a, parts.len() as f32 * PART));
        return;
    }
    ui.right(&if f.items.is_empty() || foot.w < 210.0 { count(f.items.len()) } else { format!("{} · arraste para fora para tirar", count(f.items.len())) }, foot, 12.0, 400, c.faint);
    // A new one can be filled with one click.
    if st.choosing && f.items.is_empty() && st.draft(Field::Find).trim().is_empty() {
        let kinds = ready(st);
        if !kinds.is_empty() {
            let mut r = a.cut_top(36.0);
            a.cut_top(8.0);
            ui.text("Já pronta:", r.cut_left(74.0), 12.5, 400, c.dim);
            for k in kinds {
                let label = format!("{} · {}", k.name, k.items.len());
                let w = ui.p.measure(&label, 13.0, 600) + 30.0;
                if w > r.w {
                    break;
                }
                ui.button(r.cut_left(w).inset(0.0, 1.0), None, &label, Kind::Normal, Act::FolderFill(n, k.name.clone()));
                r.cut_left(8.0);
            }
        }
    }
    let len = if st.choosing { offered(st).len() } else { found(st, n).len() };
    if len == 0 && !st.draft(Field::Find).trim().is_empty() {
        return ui.empty(a, g::SEARCH, "Nada com esse nome", "Tente outra parte do nome");
    }
    if len == 0 {
        return ui.empty(a, g::FOLDER, "Pasta vazia", "Escolha apps ou arraste arquivos para ela");
    }
    ui.out.body = Some((a, len.div_ceil(crate::frame::columns(a.w, EACH)) as f32 * ROW));
}
pub fn body(ui: &mut Ui, n: usize) {
    let (st, c) = (ui.st, ui.c);
    let Some(f) = get(st, n) else { return };
    let mut a = ui.p.area();
    let parts = if st.sorting { smooth_core::files::split(&f.items) } else { vec![] };
    if !parts.is_empty() {
        for (kind, items) in parts {
            let on = !st.staying.contains(&kind);
            let r = a.cut_top(PART).inset(4.0, 3.0);
            ui.p.fill(r, 16.0, c.card);
            ui.spot(r, kind, 16.0, Act::SortKeep(kind)).role = Role::Toggle(on);
            let b = rect(r.x + 16.0, r.cy() - 11.0, 22.0, 22.0);
            if on {
                ui.p.fill(b, 11.0, c.accent);
                ui.p.icon(g::CHECK, b, 12.0, c.on_accent);
            } else {
                ui.p.stroke(b, 11.0, 1.5, c.faint);
            }
            let x = b.right() + 14.0;
            ui.text(&format!("{kind}  ·  {}", count(items.len())), rect(x, r.cy() - 19.0, r.right() - x - 14.0, 19.0), 13.5, 600, if on { c.text } else { c.dim });
            let names: Vec<String> = items.iter().take(6).map(|i| st.app_name(i)).collect();
            ui.text(&names.join(", "), rect(x, r.cy() + 1.0, r.right() - x - 14.0, 17.0), 12.0, 400, c.dim);
        }
        return;
    }
    let ids = if st.choosing { offered(st) } else { found(st, n) };
    let searching = !st.choosing && !st.draft(Field::Find).trim().is_empty();
    let cols = crate::frame::columns(a.w, EACH);
    for (line, row) in ids.chunks(cols).enumerate() {
        for (k, ((own, id), r)) in row.iter().zip(a.cut_top(ROW).columns(cols, 0.0)).enumerate() {
            let q = r.inset(4.0, 3.0);
            let name = st.app_name(id);
            let inside = f.items.iter().any(|i| i == id);
            if searching && line + k == 0 {
                // What Enter opens.
                ui.p.stroke(q, 16.0, 1.5, c.accent.alpha(0.6));
            }
            if st.choosing {
                let it = id.to_string();
                let act = if inside { take_out(n, it) } else { change(move |c| c.desk.add(n, [it.clone()])) };
                ui.spot(q, &name, 16.0, act).role = Role::Toggle(inside);
            } else {
                ui.spot(q, &name, 16.0, go(id)).alt = Act::Open(What::Menu(Menu::InFolder(n, *own)));
            }
            icon(ui, id, rect(q.cx() - 22.0, q.y + 10.0, 44.0, 44.0));
            ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, c.text);
            if st.choosing {
                let b = rect(q.right() - 28.0, q.y + 6.0, 20.0, 20.0);
                if inside {
                    ui.p.fill(b, 10.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 10.0, 1.5, c.faint);
                }
            }
        }
    }
}

/// Which words in an app's name put it where. The first match counts; the rest is left alone rather than guessed at.
const KINDS: [(&str, &[&str]); 7] = [
    ("Internet", &["chrome", "edge", "firefox", "opera", "brave", "vivaldi"]),
    ("Conversas", &["whatsapp", "telegram", "discord", "teams", "zoom", "skype", "outlook", "slack", "messenger", "mail", "e-mail"]),
    ("Trabalho", &["word", "excel", "powerpoint", "onenote", "access", "acrobat", "pdf", "notion", "libreoffice", "planilha", "calculadora", "calculator"]),
    ("Criação", &["photoshop", "illustrator", "premiere", "after effects", "capcut", "canva", "figma", "blender", "gimp", "inkscape", "obs studio", "davinci", "paint", "audacity", "lightroom"]),
    ("Projetos", &["visual studio", "code", "android studio", "github", "git", "claude", "chatgpt", "cursor", "obsidian", "terminal", "powershell", "docker", "python"]),
    ("Jogos", &["steam", "epic games", "xbox", "riot", "valorant", "minecraft", "roblox", "rockstar", "battle.net", "ubisoft", "ea app", "gog galaxy", "fivem"]),
    ("Música e vídeo", &["spotify", "vlc", "netflix", "youtube", "prime video", "disney", "itunes", "deezer", "media player", "filmes"]),
];
fn kind(name: &str, id: &str) -> Option<usize> {
    let name = format!(" {} ", name.to_lowercase());
    if ["uninstall", "desinstal", "leia-me", "readme", "help", "ajuda"].iter().any(|w| name.contains(w)) {
        return None;
    }
    if id.starts_with("steam:") {
        return KINDS.iter().position(|k| k.0 == "Jogos");
    }
    // At the start of a word: "code" is not in "barcode".
    KINDS.iter().position(|k| k.1.iter().any(|w| name.match_indices(w).any(|(i, _)| name[..i].ends_with(|c: char| !c.is_alphanumeric()))))
}
/// Still called what every new one is called.
pub fn unnamed(name: &str) -> bool {
    name.strip_prefix(NEW).is_some_and(|r| r.trim().chars().all(|c| c.is_ascii_digit()))
}
const NEW: &str = "Nova pasta";
/// A name for a folder with these things: what they have in common, if anything. None has the name of another.
pub fn suggest(st: &State, items: &[String]) -> String {
    use smooth_core::files::{group, OTHER};
    let what = |id: &String| -> Option<&'static str> {
        let app = || kind(&st.app_name(id), id).map(|k| KINDS[k].0);
        if !is_file(id) || [".lnk", ".url", ".exe"].iter().any(|e| id.to_lowercase().ends_with(e)) {
            return app();
        }
        let name = id.rsplit('\\').next().unwrap_or(id);
        Some(group(name, !name.contains('.'))).filter(|g| *g != OTHER)
    };
    let first = items.first().and_then(what).filter(|f| items.iter().all(|i| what(i) == Some(f)));
    let name = first.unwrap_or(NEW);
    let taken = |n: &str| st.cfg.desk.folders.iter().any(|f| f.name.eq_ignore_ascii_case(n));
    if !taken(name) {
        return name.into();
    }
    (2..1000).map(|k| format!("{name} {k}")).find(|n| !taken(n)).unwrap_or_else(|| name.into())
}
/// Folders for what is on this computer, without what is in one already.
pub fn ready(st: &State) -> Vec<Folder> {
    let taken: Vec<&String> = st.cfg.desk.folders.iter().flat_map(|f| &f.items).collect();
    let mut all: Vec<Folder> = KINDS.iter().map(|k| Folder { name: k.0.into(), ..Default::default() }).collect();
    for a in st.apps.iter().filter(|a| !taken.contains(&&a.id)) {
        if let Some(k) = kind(&a.name, &a.id) {
            all[k].items.push(a.id.clone());
        }
    }
    all.retain(|f| f.items.len() > 1);
    for f in &mut all {
        if f.items.len() <= 4 {
            f.size = FolderSize::Small;
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn apps_find_their_folder() {
        let k = |n: &str| kind(n, "x").map(|i| KINDS[i].0);
        assert_eq!(k("Google Chrome"), Some("Internet"));
        assert_eq!(k("Visual Studio Code"), Some("Projetos"));
        assert_eq!(k("Barcode Maker"), None);
        assert_eq!(k("Uninstall Steam"), None);
        assert_eq!(kind("Qualquer", "steam://rungameid/1").map(|i| KINDS[i].0), Some("Jogos"));
        assert!(is_file("C:\\a.pdf") && !is_file("Microsoft.Paint_8wekyb!App"));
    }
}
