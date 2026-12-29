//! Windows by what they are about, not by program. Which belong together is remembered by their program and document.
use crate::voice::plain;
use crate::{rect, Rect};

/// What a window is known by the next time it is there. `None`: nothing in its title lasts, as with a browser.
pub fn key(exe: &str, title: &str) -> Option<String> {
    let app = exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_lowercase();
    let app = app.trim_end_matches(".exe");
    const WANDERERS: [&str; 8] = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "applicationframehost", "windowsterminal"];
    if app.is_empty() || WANDERERS.contains(&app) {
        return None;
    }
    // "PEDIDOS.xlsx - Excel": the document comes first. Unsaved changes and unread messages come and go.
    let doc = [" - ", " — ", " – "].iter().filter_map(|s| title.rfind(s)).max().map_or(title, |i| &title[..i]);
    let doc = doc.trim().trim_matches('*').trim();
    let doc = match doc.strip_prefix('(').and_then(|d| d.split_once(')')) {
        Some((n, rest)) if n.chars().all(|c| c.is_ascii_digit()) => rest.trim(),
        _ => doc,
    };
    Some(format!("{app}|{}", plain(doc)))
}

/// The places of `n` cards in a room, each as large as can be.
pub fn cards(n: usize, a: Rect, gap: f32) -> Vec<Rect> {
    let n = n.max(1);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        ((a.w - gap * (cols - 1) as f32) / cols as f32, (a.h - gap * (rows - 1) as f32) / rows as f32)
    };
    // Rather wide than tall, like the windows in them.
    let good = |cols: usize| {
        let (w, h) = shape(cols);
        w.min(h * 1.9)
    };
    let cols = (1..=n).max_by(|x, y| good(*x).total_cmp(&good(*y)).then(y.cmp(x))).unwrap_or(1);
    let h = shape(cols).1;
    (0..n)
        .map(|i| {
            let row = i / cols;
            // The last line is as wide as the others, with fewer in it.
            let here = (n - row * cols).min(cols);
            let w = (a.w - gap * (here - 1) as f32) / here as f32;
            rect(a.x + (i % cols) as f32 * (w + gap), a.y + row as f32 * (h + gap), w, h)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_document_is_known_again() {
        let k = |e: &str, t: &str| key(e, t);
        assert_eq!(k("C:\\Office\\EXCEL.EXE", "PEDIDOS 2026.xlsx - Excel"), Some("excel|pedidos 2026.xlsx".into()));
        assert_eq!(k("C:\\Office\\EXCEL.EXE", "PEDIDOS 2026.xlsx - Excel"), k("D:\\excel.exe", "*Pedidos 2026.xlsx - Excel"));
        assert_eq!(k("C:\\x\\WhatsApp.exe", "(4) WhatsApp"), k("C:\\x\\WhatsApp.exe", "WhatsApp"));
        assert_eq!(k("C:\\x\\cad.exe", "Peça (2) - CAD"), Some("cad|peca (2)".into()));
        assert_eq!(k("C:\\x\\chrome.exe", "Mercado Livre - Google Chrome"), None);
        assert_eq!(k("", "x"), None);
    }
    #[test]
    fn cards_fill_the_room() {
        let a = rect(10.0, 20.0, 1500.0, 700.0);
        for n in 1..=12 {
            let v = cards(n, a, 14.0);
            assert_eq!(v.len(), n);
            for (i, r) in v.iter().enumerate() {
                assert!(r.x >= a.x - 0.1 && r.right() <= a.right() + 0.1 && r.y >= a.y - 0.1 && r.bottom() <= a.bottom() + 0.1 && r.w > 200.0 && r.h > 100.0, "{n}: {r:?}");
                assert!(v[i + 1..].iter().all(|q| r.right() <= q.x + 0.1 || q.right() <= r.x + 0.1 || r.bottom() <= q.y + 0.1), "{n}");
            }
        }
        assert_eq!(cards(2, a, 14.0)[1].y, 20.0);
    }
}
