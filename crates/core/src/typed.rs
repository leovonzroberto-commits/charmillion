//! Short names that turn into long texts while somebody types: `;pix`.
//! What was typed is only kept as long as it may still become one of them, and never leaves this memory.
use crate::date::{minutes, Date, clock};
use crate::voice::plain;

/// Every short name begins with it, so that no word does by accident.
pub const SIGN: char = ';';
/// Nobody thinks for longer than this in the middle of a name, in milliseconds.
const PAUSE: u32 = 5000;
pub const LONGEST: usize = 20;

#[derive(Default)]
pub struct Typed {
    /// From the sign on.
    so_far: String,
    at: u32,
}
impl Typed {
    pub fn clear(&mut self) {
        self.so_far.clear();
    }
    pub fn back(&mut self) {
        self.so_far.pop();
    }
    /// A letter is about to be typed. If it ends one of `names`: which one, and how many letters are on the screen already.
    /// Then this letter must not get there.
    pub fn put(&mut self, c: char, now: u32, names: &[String]) -> Option<(usize, usize)> {
        if now.wrapping_sub(self.at) > PAUSE {
            self.clear();
        }
        self.at = now;
        if c == SIGN {
            self.so_far = SIGN.to_string();
            return None;
        }
        if self.so_far.is_empty() {
            return None;
        }
        let shown = self.so_far.chars().count();
        let is = |s: &str| names.iter().position(|n| !n.is_empty() && *n == s[SIGN.len_utf8()..]);
        if c.is_whitespace() {
            // It could have become a longer one, but now it is over.
            let hit = is(&self.so_far);
            self.clear();
            return hit.map(|n| (n, shown));
        }
        self.so_far.extend(c.to_lowercase());
        if shown > LONGEST || !c.is_alphanumeric() {
            self.clear();
            return None;
        }
        let word = &self.so_far[SIGN.len_utf8()..];
        if names.iter().any(|n| n.len() > word.len() && n.starts_with(word)) {
            return None;
        }
        // Otherwise it may still be put right.
        let hit = is(&self.so_far)?;
        self.clear();
        Some((hit, shown))
    }
}
/// A name as it can be typed: small letters and figures, without the sign.
pub fn name(s: &str) -> String {
    plain(s).chars().filter(|c| c.is_ascii_alphanumeric()).take(LONGEST).collect()
}
/// `{data}`, `{hora}` and `{saudação}` as they are right now. `now` is local.
pub fn fill(text: &str, now: i64) -> String {
    let (d, m) = (Date::of(now), minutes(now));
    let greeting = match m / 60 {
        5..=11 => "Bom dia",
        12..=17 => "Boa tarde",
        _ => "Boa noite",
    };
    text.replace("{data}", &format!("{:02}/{:02}/{}", d.d, d.m, d.y)).replace("{hora}", &clock(m, true)).replace("{saudação}", greeting).replace("{saudacao}", greeting)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn all() -> Vec<String> {
        ["pix", "end", "endloja", "cnpj2"].map(String::from).to_vec()
    }
    fn run(s: &str) -> Vec<(usize, usize)> {
        let (mut t, n) = (Typed::default(), all());
        s.chars().filter_map(|c| t.put(c, 0, &n)).collect()
    }
    #[test]
    fn a_name_becomes_its_text() {
        assert_eq!(run("oi ;pix"), [(0, 3)]);
        assert_eq!(run(";PIX;cnpj2"), [(0, 3), (3, 5)]);
        // Only after the sign, and only whole.
        assert!(run("pix ; pix ;pi x ;pox ;.pix").is_empty());
    }
    #[test]
    fn a_longer_one_may_still_come() {
        assert!(run(";end").is_empty());
        assert_eq!(run(";end "), [(1, 4)]);
        assert_eq!(run(";endloja"), [(2, 7)]);
        assert!(run(";endl ").is_empty());
    }
    #[test]
    fn mistakes_and_pauses() {
        let (mut t, n) = (Typed::default(), all());
        for c in ";pu".chars() {
            assert!(t.put(c, 0, &n).is_none());
        }
        t.back();
        assert!(t.put('i', 10, &n).is_none());
        assert_eq!(t.put('x', 20, &n), Some((0, 3)));
        for c in ";pi".chars() {
            t.put(c, 100, &n);
        }
        assert!(t.put('x', 100 + PAUSE + 1, &n).is_none());
        assert!(run(&format!(";{}", "a".repeat(200))).is_empty());
        t.back();
        assert!(t.put('x', 0, &[]).is_none());
    }
    #[test]
    fn names_and_times() {
        assert_eq!(name(";Endereço da Loja 2"), "enderecodaloja2");
        let now = Date::new(2026, 12, 29).at(12 * 60 + 4);
        assert_eq!(fill("{saudação}! Hoje é {data}, {hora}. {x}", now), "Boa tarde! Hoje é 29/12/2026, 12:04. {x}");
    }
}
