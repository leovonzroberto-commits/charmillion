//! The chameleon: the glass takes on the colour of what is going on.
use crate::color::{rgb, Color, Palette};
use crate::config::Dye;

/// The colour of the day, at what minute it is there in full. Between them one turns into the next.
const DAY: [(i64, u32); 8] = [
    (0, 0x6f86e8),
    (5 * 60, 0x8f7fe0),
    (7 * 60, 0xe879a8),
    (10 * 60, 0x4fb3e8),
    (14 * 60, 0x3f8ff0),
    (17 * 60, 0xf0a04a),
    (18 * 60 + 30, 0xf0704a),
    (20 * 60, 0x9a78e8),
];

/// What the day looks like at this minute.
pub fn day(minute: i64) -> Color {
    let m = minute.rem_euclid(1440);
    let n = DAY.iter().rposition(|d| d.0 <= m).unwrap_or(0);
    let (a, b) = (DAY[n], DAY[(n + 1) % DAY.len()]);
    let end = if b.0 > a.0 { b.0 } else { 1440 };
    rgb(a.1).mix(rgb(b.1), (m - a.0) as f32 / (end - a.0) as f32)
}

/// The theme whose picture goes with this part of the day, and whether its glass is dark.
pub fn scene(minute: i64) -> (&'static str, bool) {
    match minute.rem_euclid(1440) / 30 {
        10..=21 => ("algodao", false),
        22..=32 => ("classico-dia", false),
        33..=37 => ("por-do-sol", true),
        _ => ("horizonte-noite", true),
    }
}

/// Put that much of a colour into the glass. What is written on it stays as easy to read.
pub fn dye(p: &mut Palette, c: Color, how: Dye) {
    let share = match how {
        Dye::Detalhe => return,
        Dye::Suave => 0.45,
        Dye::Forte => 0.9,
    };
    let (h, s, _) = c.hsl();
    let s = s.min(0.7);
    let (top, low) = if p.dark { (Color::from_hsl(h, s * 0.85, 0.16), Color::from_hsl(h, s * 0.9, 0.12)) } else { (Color::from_hsl(h, s, 0.93), Color::from_hsl(h, s, 0.88)) };
    let mix = |was: Color, to: Color| was.mix(to, share).alpha(was.a);
    p.tint = (mix(p.tint.0, top), mix(p.tint.1, low));
    p.solid = mix(p.solid, top);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_day_has_no_jumps() {
        for m in 0..1440 {
            let (a, b) = (day(m), day(m + 1));
            let d = (a.r - b.r).abs().max((a.g - b.g).abs()).max((a.b - b.b).abs());
            assert!(d < 0.02, "{m}: {d}");
        }
        assert_eq!(day(-1), day(1439));
    }
    #[test]
    fn every_part_of_the_day_has_its_picture() {
        assert_eq!([4 * 60 + 59, 5 * 60, 10 * 60 + 59, 11 * 60, 16 * 60 + 29, 16 * 60 + 30, 18 * 60 + 59, 19 * 60].map(|m| scene(m).0), ["horizonte-noite", "algodao", "algodao", "classico-dia", "classico-dia", "por-do-sol", "por-do-sol", "horizonte-noite"]);
    }
    #[test]
    fn what_is_written_stays_readable_in_every_colour() {
        for h in 0..72 {
            for s in [0.2, 0.55, 0.85] {
                for how in [Dye::Detalhe, Dye::Suave, Dye::Forte] {
                    for dark in [true, false] {
                        let c = crate::color::vivid(Color::from_hsl(h as f32 * 5.0, s, 0.5));
                        let mut p = Palette::new(dark, c, 0.62);
                        dye(&mut p, c, how);
                        for g in [p.tint.0, p.tint.1, p.solid] {
                            let g = g.alpha(1.0);
                            assert!(p.text.contrast(g) >= 7.0, "{h} {how:?} {dark}: {}", p.text.contrast(g));
                            assert!(p.accent.contrast(g) >= 3.0, "{h} {how:?} {dark}: {}", p.accent.contrast(g));
                        }
                    }
                }
            }
        }
    }
}
