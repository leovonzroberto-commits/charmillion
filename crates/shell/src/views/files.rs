//! "Arquivos": a file manager in the clothes of everything else. Explorer cannot be given another look from outside.
use super::bar::percent;
use crate::state::*;
use crate::ui::*;
use smooth_core::voice::plain;
use smooth_core::rect;

const NAV: f32 = 200.0;
const COLS: usize = 5;
const ROW: f32 = 112.0;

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
    ui.icon_button(head.cut_right(36.0).center(34.0, 34.0), g::CLOSE, "Fechar", Act::Close);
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
    let mut foot = a.cut_bottom(34.0);
    a.cut_bottom(8.0);
    ui.button(foot.cut_left(124.0), Some(g::ADD), "Nova pasta", Kind::Normal, Act::FilesNew);
    foot.cut_left(8.0);
    ui.button(foot.cut_left(92.0), Some(g::PASTE), "Colar", Kind::Normal, Act::FilesPaste);
    foot.cut_left(8.0);
    ui.button(foot.cut_left(176.0), None, "Abrir no Windows", Kind::Quiet, Act::FilesWindows);
    let list = shown(st);
    ui.right(&super::folder::count(list.len()), foot, 12.5, 400, c.faint);
    if list.is_empty() {
        let (title, sub) = match (&st.files.error, st.files.loading, st.files.list.is_empty()) {
            (Some(_), ..) => ("Não consegui abrir", "O Windows não deixou ler esta pasta"),
            (_, true, _) => ("Abrindo…", ""),
            (_, _, true) => ("Pasta vazia", "Arraste arquivos no Windows ou use Colar"),
            _ => ("Nada com esse nome", "Tente outra parte do nome"),
        };
        return ui.empty(a, g::FOLDER, title, sub);
    }
    ui.out.body = Some((a, list.len().div_ceil(COLS) as f32 * ROW));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let searching = !st.draft(Field::Find).trim().is_empty();
    for (line, row) in shown(st).chunks(COLS).enumerate() {
        for (k, (e, r)) in row.iter().zip(a.cut_top(ROW).columns(COLS, 0.0)).enumerate() {
            let q = r.inset(4.0, 3.0);
            let s = ui.spot(q, &e.name, 16.0, if e.folder { Act::Files(e.path.clone()) } else { Act::Url(e.path.clone()) });
            s.alt = Act::Open(What::Menu(Menu::Entry(e.path.clone(), e.folder)));
            s.tip = Some(e.name.clone());
            if searching && line == 0 && k == 0 {
                // What Enter opens.
                ui.p.stroke(q, 16.0, 1.5, c.accent.alpha(0.6));
            }
            let face = rect(q.cx() - 26.0, q.y + 9.0, 52.0, 52.0);
            if e.folder {
                ui.p.fill(face, 15.0, c.accent.alpha(0.16));
                ui.p.icon(g::FOLDER, face, 24.0, c.accent);
            } else {
                ui.picture(&IconRef::File(e.path.clone()), face);
            }
            ui.center(&e.name, rect(q.x + 6.0, q.y + 66.0, q.w - 12.0, 18.0), 12.0, 400, c.text);
            let sub = if e.folder { "Pasta".into() } else { bytes(e.size) };
            ui.center(&sub, rect(q.x + 6.0, q.y + 83.0, q.w - 12.0, 15.0), 10.5, 400, c.faint);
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
