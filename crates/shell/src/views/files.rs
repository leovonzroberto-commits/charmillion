//! "Arquivos": a file manager in the clothes of everything else. Explorer cannot be given another look from outside.
use super::bar::percent;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Config, FileSort, FileView};
use smooth_core::date::Date;
use smooth_core::files::{group, kind, rank, when};
use smooth_core::voice::plain;
use smooth_core::{rect, Rect};
use std::rc::Rc;

const NAV: f32 = 200.0;
/// The heading of a group, or of the columns.
const TITLE: f32 = 34.0;
const VIEWS: [(FileView, &str); 6] =
    [(FileView::Grade, "Grade"), (FileView::Lista, "Lista"), (FileView::Compacta, "Compacta"), (FileView::Galeria, "Galeria"), (FileView::Tipos, "Por tipo"), (FileView::Datas, "Por data")];

/// How many side by side in this width, and how high.
fn cells(v: FileView, w: f32) -> (usize, f32) {
    let n = |each: f32| crate::frame::columns(w, each);
    match v {
        FileView::Lista => (1, 42.0),
        FileView::Compacta => (n(253.0), 44.0),
        FileView::Galeria => (n(253.0), 176.0),
        _ => (n(152.0), 112.0),
    }
}

/// The places Windows has names for.
pub const PLACES: [(char, &str, Place); 6] = [
    (g::SCREEN, "Mesa", Place::Desktop),
    (g::FILE, "Documentos", Place::Documents),
    (g::DOWNLOAD, "Downloads", Place::Downloads),
    (g::PICTURE, "Imagens", Place::Pictures),
    (g::PLAY, "Vídeos", Place::Videos),
    (g::HEADPHONES, "Músicas", Place::Music),
];

pub fn size(ctx: Ctx) -> (f32, f32) {
    (1000.0f32.min(ctx.w - 40.0), 660.0f32.min(ctx.h - 110.0))
}
/// What the search leaves, folders first.
pub fn shown(st: &State) -> Vec<&Entry> {
    let q = plain(st.draft(Field::Find).trim());
    st.files.list.iter().filter(|e| q.is_empty() || plain(&e.name).contains(&q)).collect()
}
/// The same in the order and the groups the user wants. The title of a group may be empty.
fn groups(st: &State) -> Vec<(&'static str, Vec<&Entry>)> {
    let mut v = shown(st);
    match st.cfg.desk.sort {
        // They come in this order already.
        FileSort::Name => {}
        FileSort::Date => v.sort_by_key(|e| std::cmp::Reverse(e.time)),
        FileSort::Size => v.sort_by_key(|e| (!e.folder, std::cmp::Reverse(e.size))),
        FileSort::Kind => v.sort_by_key(|e| rank(group(&e.name, e.folder))),
    }
    let of = |e: &Entry| match st.cfg.desk.view {
        FileView::Tipos => {
            let g = group(&e.name, e.folder);
            (rank(g), g)
        }
        FileView::Datas => when(st.now, e.time),
        _ => (0, ""),
    };
    let mut out: std::collections::BTreeMap<(usize, &'static str), Vec<&Entry>> = Default::default();
    for e in v {
        out.entry(of(e)).or_default().push(e);
    }
    out.into_iter().map(|(k, v)| (k.1, v)).collect()
}
/// The very first, which Enter opens.
pub fn first(st: &State) -> Option<&Entry> {
    groups(st).first()?.1.first().copied()
}
fn date(t: i64) -> String {
    let d = Date::of(t);
    format!("{:02}/{:02}/{}", d.d, d.m, d.y)
}
/// The steps from the drive to here: what to write, and where it leads.
fn steps(dir: &str) -> Vec<(String, String)> {
    let mut path = String::new();
    let mut v = vec![];
    for s in dir.split('\\').filter(|s| !s.is_empty()) {
        path.push_str(s);
        path.push('\\');
        v.push((s.to_string(), if v.is_empty() { path.clone() } else { path.trim_end_matches('\\').to_string() }));
    }
    v
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 16.0);
    ui.text("Arquivos", nav.cut_top(34.0).inset(10.0, 0.0), 18.0, 600, c.text);
    nav.cut_top(8.0);
    for (glyph, name, place) in PLACES {
        let Some(to) = st.files.places.iter().find(|p| p.0 == place).map(|p| p.1.clone()) else { continue };
        let r = nav.cut_top(38.0).inset(0.0, 1.5);
        let on = st.files.dir.eq_ignore_ascii_case(&to);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Files(to)).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(glyph, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
    }
    nav.cut_top(12.0);
    ui.text("Discos", nav.cut_top(22.0).inset(11.0, 0.0), 12.0, 600, c.faint);
    for d in &st.files.disks {
        if nav.h < 48.0 {
            break;
        }
        let r = nav.cut_top(48.0).inset(0.0, 1.5);
        let name = if d.label.is_empty() { format!("Disco {}:", d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
        ui.spot(r, &name, 12.0, Act::Files(format!("{}:\\", d.letter)));
        let q = r.inset(11.0, 7.0);
        let used = 1.0 - d.free as f32 / d.total.max(1) as f32;
        ui.text(&name, rect(q.x, q.y, q.w - 38.0, 18.0), 12.5, 400, c.text);
        ui.right(&percent(used), rect(q.x, q.y, q.w, 18.0), 11.5, 400, c.dim);
        let b = rect(q.x, q.bottom() - 7.0, q.w, 5.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * used).max(5.0), 5.0), 2.5, super::bar::load_color(&c, used));
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);

    let mut a = a.inset(20.0, 16.0);
    let mut head = a.cut_top(38.0);
    ui.frame_keys(&mut head, What::Files);
    head.cut_right(6.0);
    ui.field(head.cut_right(230.0), Field::Find, "Buscar aqui", Some(g::SEARCH), 13.0);
    head.cut_right(10.0);
    if !st.files.back.is_empty() {
        ui.icon_button(head.cut_left(36.0).center(34.0, 34.0), g::BACK, "Voltar", Act::FilesBack);
    }
    if steps(&st.files.dir).len() > 1 {
        ui.icon_button(head.cut_left(36.0).center(34.0, 34.0), g::UP, "Subir", Act::FilesUp);
    }
    head.cut_left(6.0);
    // The last steps matter most: as many of them as there is room for.
    let all = steps(&st.files.dir);
    let wide: Vec<f32> = all.iter().map(|s| ui.p.measure(&s.0, 13.0, 600).min(190.0) + 14.0).collect();
    let mut from = all.len();
    let mut sum = 0.0;
    while from > 0 && (sum + wide[from - 1] + 14.0 < head.w || from == all.len()) {
        from -= 1;
        sum += wide[from] + 14.0;
    }
    for (k, (name, to)) in all.iter().enumerate().skip(from) {
        if k > from {
            ui.p.icon(g::RIGHT, head.cut_left(14.0), 8.0, c.faint);
        }
        let last = k + 1 == all.len();
        let r = head.cut_left(wide[k].min(head.w));
        ui.spot(r.inset(0.0, 4.0), name, 9.0, Act::Files(to.clone()));
        ui.text(name, r.inset(7.0, 0.0), 13.0, if last { 600 } else { 400 }, if last { c.text } else { c.dim });
    }
    a.cut_top(10.0);
    let mut bar = a.cut_top(34.0);
    let (view, sort) = (st.cfg.desk.view, st.cfg.desk.sort);
    let (name, next) = match sort {
        FileSort::Name => ("Nome", FileSort::Date),
        FileSort::Date => ("Data", FileSort::Size),
        FileSort::Size => ("Tamanho", FileSort::Kind),
        FileSort::Kind => ("Tipo", FileSort::Name),
    };
    let set = |f: Rc<dyn Fn(&mut Config)>| Act::Set(f);
    ui.button(bar.cut_right(142.0), None, &format!("Ordem: {name}"), Kind::Normal, set(Rc::new(move |c| c.desk.sort = next)));
    bar.cut_right(10.0);
    let items: Vec<_> = VIEWS.iter().map(|(v, n)| (n.to_string(), *v == view, set(Rc::new(move |c: &mut Config| c.desk.view = *v)))).collect();
    ui.segments(bar, &items);
    a.cut_top(10.0);
    let mut foot = a.cut_bottom(34.0);
    a.cut_bottom(8.0);
    if st.files.renaming.is_some() {
        let mut r = a.cut_top(42.0);
        r.h = 34.0;
        ui.text("Novo nome", r.cut_left(84.0), 13.0, 600, c.text);
        ui.button(r.cut_right(92.0), None, "Cancelar", Kind::Quiet, Act::RenameDone(false));
        r.cut_right(6.0);
        ui.button(r.cut_right(92.0), None, "Salvar", Kind::Primary, Act::RenameDone(true));
        r.cut_right(8.0);
        ui.field(r, Field::File, "Nome do arquivo", None, 13.0);
    }
    // Under everything in the list, and all there is in an empty folder.
    let s = ui.spot(a, "Opções desta pasta", 12.0, Act::None);
    (s.alt, s.glow) = (Act::Open(What::Menu(Menu::Here)), None);
    ui.button(foot.cut_left(124.0), Some(g::ADD), "Nova pasta", Kind::Normal, Act::FilesNew);
    foot.cut_left(8.0);
    ui.button(foot.cut_left(92.0), Some(g::PASTE), "Colar", Kind::Normal, Act::FilesPaste);
    foot.cut_left(8.0);
    ui.button(foot.cut_left(176.0), None, "Abrir no Windows", Kind::Quiet, Act::FilesWindows);
    let list = groups(st);
    let n: usize = list.iter().map(|g| g.1.len()).sum();
    ui.right(&super::folder::count(n), foot, 12.5, 400, c.faint);
    if list.is_empty() {
        let (title, sub) = match (&st.files.error, st.files.loading, st.files.list.is_empty()) {
            (Some(_), ..) => ("Não consegui abrir", "O Windows não deixou ler esta pasta"),
            (_, true, _) => ("Abrindo…", ""),
            (_, _, true) => ("Pasta vazia", "Arraste arquivos no Windows ou use Colar"),
            _ => ("Nada com esse nome", "Tente outra parte do nome"),
        };
        return ui.empty(a, g::FOLDER, title, sub);
    }
    let (cols, tall) = cells(view, a.w);
    let titled = |t: &str| if t.is_empty() && view != FileView::Lista { 0.0 } else { TITLE };
    ui.out.body = Some((a, list.iter().map(|g| titled(g.0) + g.1.len().div_ceil(cols) as f32 * tall).sum()));
}

/// Its picture: what is in it if it is to be large, or what it is.
fn face(ui: &mut Ui, e: &Entry, r: Rect, large: bool) {
    let c = ui.c;
    if e.folder {
        let q = if large { r.center(64.0, 64.0) } else { r };
        ui.p.fill(q, q.h * 0.29, c.accent.alpha(0.16));
        return ui.p.icon(g::FOLDER, q, q.h * 0.46, c.accent);
    }
    let picture = matches!(group(&e.name, false), "Imagens" | "Vídeos" | "PDFs");
    if large && picture && ui.p.sees(r) {
        if let Some(b) = ui.st.icon(&format!("preview:{}", e.path)) {
            return ui.p.image_fit(&b, r, 1.0);
        }
    }
    ui.picture(&IconRef::File(e.path.clone()), if large { r.center(64.0, 64.0) } else { r });
}
fn one(ui: &mut Ui, e: &Entry, r: Rect, view: FileView, chosen: bool) {
    let c = ui.c;
    let q = r.inset(if view == FileView::Lista { 0.0 } else { 4.0 }, if r.h < 60.0 { 1.0 } else { 3.0 });
    let round = if r.h < 60.0 { 11.0 } else { 16.0 };
    let s = ui.spot(q, &e.name, round, if e.folder { Act::Files(e.path.clone()) } else { Act::Url(e.path.clone()) });
    s.alt = Act::Open(What::Menu(Menu::Entry(e.path.clone(), e.folder)));
    if !ui.p.sees(q) {
        return;
    }
    if chosen {
        // What Enter opens.
        ui.p.stroke(q, round, 1.5, c.accent.alpha(0.6));
    }
    let size = if e.folder { String::new() } else { bytes(e.size) };
    match view {
        FileView::Lista => {
            let mut a = q.inset(10.0, 0.0);
            face(ui, e, a.cut_left(28.0).center(28.0, 28.0), false);
            a.cut_left(12.0);
            for (w, t) in [(86.0, size.as_str()), (110.0, kind(&e.name, e.folder)), (96.0, date(e.time).as_str())] {
                ui.right(t, a.cut_right(w), 12.0, 400, c.dim);
            }
            a.cut_right(12.0);
            ui.text(&e.name, a, 13.0, 400, c.text);
        }
        FileView::Compacta => {
            let mut a = q.inset(9.0, 0.0);
            face(ui, e, a.cut_left(26.0).center(26.0, 26.0), false);
            a.cut_left(10.0);
            ui.text(&e.name, a, 12.5, 400, c.text);
        }
        FileView::Galeria => {
            ui.p.fill(q, round, c.card);
            face(ui, e, rect(q.x + 8.0, q.y + 8.0, q.w - 16.0, q.h - 42.0), true);
            ui.text(&e.name, rect(q.x + 12.0, q.bottom() - 29.0, q.w - 24.0, 20.0), 12.5, 600, c.text);
        }
        _ => {
            face(ui, e, rect(q.cx() - 26.0, q.y + 9.0, 52.0, 52.0), false);
            ui.center(&e.name, rect(q.x + 6.0, q.y + 66.0, q.w - 12.0, 18.0), 12.0, 400, c.text);
            let sub = match view {
                FileView::Datas => date(e.time),
                _ if e.folder => "Pasta".into(),
                _ => size,
            };
            ui.center(&sub, rect(q.x + 6.0, q.y + 83.0, q.w - 12.0, 15.0), 10.5, 400, c.faint);
        }
    }
}
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let view = st.cfg.desk.view;
    let mut a = ui.p.area();
    let s = ui.spot(rect(a.x, a.y, a.w, a.h.max(2000.0)), "Opções desta pasta", 0.0, Act::None);
    (s.alt, s.glow) = (Act::Open(What::Menu(Menu::Here)), None);
    let mut chosen = !st.draft(Field::Find).trim().is_empty();
    let (cols, tall) = cells(view, a.w);
    for (title, list) in groups(st) {
        if view == FileView::Lista {
            let mut t = a.cut_top(TITLE).inset(10.0, 0.0);
            for (w, s) in [(86.0, "Tamanho"), (110.0, "Tipo"), (96.0, "Alterado")] {
                ui.right(s, t.cut_right(w), 11.5, 600, c.faint);
            }
            ui.text("Nome", t.inset(40.0, 0.0), 11.5, 600, c.faint);
        } else if !title.is_empty() {
            let t = a.cut_top(TITLE).inset(8.0, 0.0);
            let w = ui.p.measure(title, 14.0, 600) + 10.0;
            ui.text(title, t, 14.0, 600, c.text);
            ui.text(&list.len().to_string(), rect(t.x + w, t.y, 60.0, t.h), 12.5, 400, c.faint);
        }
        for row in list.chunks(cols) {
            for (e, r) in row.iter().zip(a.cut_top(tall).columns(cols, 0.0)) {
                one(ui, e, r, view, std::mem::take(&mut chosen));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steps_lead_back_to_the_drive() {
        let s = steps("C:\\Users\\Ana");
        assert_eq!(s.iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), ["C:\\", "C:\\Users", "C:\\Users\\Ana"]);
        assert_eq!(steps("D:\\").len(), 1);
    }
}
