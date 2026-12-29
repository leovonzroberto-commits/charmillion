//! The map: every subject with its windows, live. One key or one click, and the desk is about that.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::map::cards;
use smooth_core::{rect, Rect};

const PAD: f32 = 22.0;
const HEAD: f32 = 46.0;

pub fn color(n: usize) -> Color {
    const ALL: [u32; 8] = [0xffb25e, 0x6fd6c4, 0x8ab4ff, 0xe58bc4, 0xa8d86a, 0xff8a7a, 0xb79cff, 0x6cc8f0];
    rgb(ALL[n % ALL.len()])
}
pub fn size(ctx: Ctx) -> (f32, f32) {
    ((ctx.w * 0.88).min(1700.0).min(ctx.w - 40.0), (ctx.h * 0.80).min(ctx.h - 130.0))
}
/// The windows of a subject; `None`: those without one.
pub fn windows(st: &State, n: Option<usize>) -> Vec<&smooth_platform::wins::Win> {
    st.wins.iter().filter(|w| st.subject.get(&w.hwnd).copied() == n).collect()
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(38.0);
    ui.icon_button(head.cut_right(36.0).center(34.0, 34.0), g::CLOSE, "Fechar", Act::Close);
    ui.text("Mapa", head.cut_left(88.0), 22.0, 600, c.text);
    let all = &st.cfg.map;
    let hint = if all.is_empty() { "Junte as janelas de um mesmo trabalho e troque de um para outro com uma tecla" } else { "Aperte o número para entrar. Botão direito numa janela muda ela de assunto" };
    ui.text(hint, head, 13.5, 400, c.dim);
    a.cut_top(12.0);
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(14.0);
    let open = st.wins.iter().filter(|w| !w.minimized && !st.subject.contains_key(&w.hwnd)).count();
    if open > 0 && all.len() < 9 {
        let label = if open == 1 { "Novo assunto com a janela aberta".to_string() } else { format!("Novo assunto com as {open} janelas abertas") };
        ui.button(foot.cut_left(340.0), Some(g::ADD), &label, if all.is_empty() { Kind::Primary } else { Kind::Normal }, Act::SubjectNew(None));
        foot.cut_left(10.0);
    }
    if st.here.is_some() {
        ui.button(foot.cut_left(210.0), Some(g::APPS), "Mostrar tudo (0)", Kind::Normal, Act::SubjectAll);
    }
    let loose = windows(st, None);
    let n = all.len() + (!loose.is_empty()) as usize;
    if n == 0 {
        return ui.empty(a, g::WINDOW, "Nenhuma janela aberta", "Abra seus programas e volte aqui");
    }
    for (i, r) in cards(n, a, 14.0).into_iter().enumerate() {
        let own = (i < all.len()).then_some(i);
        subject(ui, own, if own.is_some() { windows(st, own) } else { loose.clone() }, r);
    }
}

fn subject(ui: &mut Ui, n: Option<usize>, wins: Vec<&smooth_platform::wins::Win>, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let col = n.map_or(c.faint, color);
    let here = n.is_some() && st.here == n;
    ui.p.fill(r, 22.0, col.alpha(if n.is_some() { 0.13 } else { 0.05 }));
    ui.p.stroke(r, 22.0, if here { 2.5 } else { 1.0 }, col.alpha(if here { 1.0 } else { 0.45 }));
    let mut a = r.inset(14.0, 8.0);
    let mut head = a.cut_top(HEAD - 8.0);
    let name = n.and_then(|n| st.cfg.map.get(n)).map_or("Sem assunto", |s| s.name.as_str());
    if let Some(n) = n {
        let s = ui.spot(r, name, 22.0, Act::Subject(n));
        s.alt = Act::Open(What::Menu(Menu::Subject(n)));
        s.role = Role::Radio(here);
        let b = head.cut_left(28.0).center(26.0, 26.0);
        ui.p.fill(b, 8.0, col);
        ui.center(&(n + 1).to_string(), b, 14.0, 600, rgb(0x14161c));
        head.cut_left(11.0);
        if st.naming == Some(n) {
            return ui.field(rect(head.x, head.cy() - 17.0, head.w.min(300.0), 34.0), Field::Subject, "Nome do assunto", None, 14.0);
        }
    }
    let w = ui.p.measure(name, 17.0, 600).min(head.w * 0.7) + 12.0;
    ui.text(name, head.cut_left(w), 17.0, 600, if n.is_some() { c.text } else { c.dim });
    let count = match wins.len() {
        0 => "nada aberto".to_string(),
        1 => "1 janela".into(),
        k => format!("{k} janelas"),
    };
    ui.text(&if n.is_none() { format!("{count} · ficam sempre à mão") } else if here { format!("{count} · você está aqui") } else { count }, head, 12.5, 400, c.dim);
    if wins.is_empty() {
        return ui.center("Entre e abra o que for deste assunto", a, 12.5, 400, c.faint);
    }
    let most = 12;
    for (w, q) in wins.iter().zip(cards(wins.len().min(most), a, 8.0)) {
        window(ui, w, q);
    }
}
fn window(ui: &mut Ui, w: &smooth_platform::wins::Win, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
    let s = ui.spot(r, &w.title, 13.0, Act::SubjectWindow(w.hwnd));
    s.alt = Act::Open(What::Menu(Menu::Thumb(w.hwnd)));
    let mut q = r.inset(5.0, 4.0);
    let mut t = q.cut_top(20.0);
    ui.picture(&IconRef::App(id.clone()), t.cut_left(16.0).center(15.0, 15.0));
    t.cut_left(6.0);
    ui.text(&w.title, t, 11.5, if st.active == w.hwnd { 600 } else { 400 }, c.text);
    q.cut_top(3.0);
    if q.h < 24.0 {
        return;
    }
    ui.p.fill(q, 10.0, c.card);
    if w.minimized {
        ui.picture(&IconRef::App(id), q.center(40.0f32.min(q.h), 40.0f32.min(q.h)));
    }
    ui.out.thumbs.push((w.hwnd, q));
}
