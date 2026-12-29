//! Words found in a picture, put back into lines the way they stood there.

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
struct Line {
    top: f32,
    low: f32,
    words: Vec<Word>,
}

/// `found`: lines as they were recognised, which breaks a table into its cells. What stands side by side comes into one
/// line here, with a tab where a column ends, so that it can be pasted into a sheet.
pub fn page(found: Vec<Vec<Word>>) -> String {
    let mut rows: Vec<Line> = vec![];
    let ends = |v: &[Word]| v.iter().fold((f32::MAX, f32::MIN), |m, w| (m.0.min(w.y), m.1.max(w.y + w.h)));
    let mut found: Vec<_> = found.into_iter().filter(|v| !v.is_empty()).map(|v| (ends(&v), v)).collect();
    found.sort_by(|a, b| (a.0 .0 + a.0 .1).total_cmp(&(b.0 .0 + b.0 .1)));
    for ((top, low), words) in found {
        let side = |r: &Line| r.low.min(low) - r.top.max(top) > 0.55 * (r.low - r.top).min(low - top);
        match rows.last_mut().filter(|r| side(r)) {
            Some(r) => {
                (r.top, r.low) = (r.top.min(top), r.low.max(low));
                r.words.extend(words);
            }
            None => rows.push(Line { top, low, words }),
        }
    }
    let mut out = String::new();
    let mut before: Option<(f32, f32)> = None;
    for mut r in rows {
        r.words.sort_by(|a, b| a.x.total_cmp(&b.x));
        let tall = r.words.iter().map(|w| w.h).sum::<f32>() / r.words.len() as f32;
        if let Some((low, h)) = before {
            out.push('\n');
            // More room than between two lines: a paragraph.
            if r.top - low > 1.1 * h.max(tall) {
                out.push('\n');
            }
        }
        let mut end = None;
        for w in &r.words {
            if let Some(e) = end {
                out.push(if w.x - e > 1.8 * tall { '\t' } else { ' ' });
            }
            out.push_str(w.text.trim());
            end = Some(w.x + w.w);
        }
        before = Some((r.low, tall));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(y: f32, words: &[(&str, f32)]) -> Vec<Word> {
        words.iter().map(|(s, x)| Word { text: s.to_string(), x: *x, y, w: s.chars().count() as f32 * 9.0, h: 16.0 }).collect()
    }
    #[test]
    fn lines_and_paragraphs() {
        let s = page(vec![line(10.0, &[("Bom", 0.0), ("dia.", 32.0)]), line(32.0, &[("Tudo", 0.0), ("bem?", 42.0)]), line(90.0, &[("Tchau", 0.0)])]);
        assert_eq!(s, "Bom dia.\nTudo bem?\n\nTchau");
    }
    #[test]
    fn a_table_stays_one() {
        // Column by column, as it may be found.
        let s = page(vec![line(0.0, &[("Produto", 0.0)]), line(24.0, &[("Parafuso", 0.0), ("8", 80.0)]), line(1.0, &[("Preço", 300.0)]), line(23.0, &[("3,50", 300.0)])]);
        assert_eq!(s, "Produto\tPreço\nParafuso 8\t3,50");
        assert_eq!(page(vec![]), "");
        assert_eq!(page(vec![vec![]]), "");
    }
}
