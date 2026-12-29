//! A key with others held down, as the user reads it and as it is kept in the settings: `Ctrl + Alt + P`.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// The virtual key code of Windows; 0: none.
    pub key: u16,
}

const NAMED: [(u16, &str); 27] = [
    (0x2C, "Print Screen"),
    (0x20, "Espaço"),
    (0x0D, "Enter"),
    (0x09, "Tab"),
    (0x08, "Backspace"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x24, "Home"),
    (0x23, "End"),
    (0x21, "Page Up"),
    (0x22, "Page Down"),
    (0x25, "←"),
    (0x26, "↑"),
    (0x27, "→"),
    (0x28, "↓"),
    (0x13, "Pause"),
    (0x91, "Scroll Lock"),
    (0x6A, "Num *"),
    (0x6B, "Num +"),
    (0x6D, "Num -"),
    (0x6E, "Num ,"),
    (0x6F, "Num /"),
    (0xBC, ","),
    (0xBE, "."),
    (0xBD, "-"),
    (0xBB, "="),
    (0x5D, "Menu"),
];

fn name(key: u16) -> Option<String> {
    Some(match key {
        0x30..=0x39 | 0x41..=0x5A => char::from(key as u8).to_string(),
        0x60..=0x69 => format!("Num {}", key - 0x60),
        0x70..=0x87 => format!("F{}", key - 0x6F),
        _ => NAMED.iter().find(|n| n.0 == key)?.1.to_string(),
    })
}
fn key(name: &str) -> Option<u16> {
    (1..=0xFEu16).find(|k| self::name(*k).is_some_and(|n| n.eq_ignore_ascii_case(name)))
}

impl Combo {
    pub const fn with(ctrl: bool, alt: bool, shift: bool, key: u16) -> Combo {
        Combo { ctrl, alt, shift, win: false, key }
    }
    /// Only Ctrl, Alt, Shift or Win: the user is not done yet.
    pub fn modifier(key: u16) -> bool {
        matches!(key, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
    }
    /// Whether it can be taken without being in the way: what is needed for typing has to have Ctrl, Alt or Win with it.
    pub fn good(&self) -> bool {
        let alone = matches!(self.key, 0x2C | 0x13 | 0x91 | 0x70..=0x87);
        name(self.key).is_some() && (alone || self.ctrl || self.alt || self.win)
    }
}
impl std::fmt::Display for Combo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Some(k) = name(self.key) else { return Ok(()) };
        for (on, n) in [(self.win, "Win"), (self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")] {
            if on {
                write!(f, "{n} + ")?;
            }
        }
        f.write_str(&k)
    }
}
impl From<Combo> for String {
    fn from(c: Combo) -> String {
        c.to_string()
    }
}
impl From<String> for Combo {
    /// Whatever it does not understand is no shortcut at all.
    fn from(s: String) -> Combo {
        let mut c = Combo::default();
        // "Num +" has the sign in it.
        for p in s.split(" + ").map(str::trim) {
            match p.to_lowercase().as_str() {
                "win" => c.win = true,
                "ctrl" => c.ctrl = true,
                "alt" => c.alt = true,
                "shift" => c.shift = true,
                _ => c.key = key(p).unwrap_or(0),
            }
        }
        if c.good() {
            c
        } else {
            Combo::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combos_read_and_write() {
        for k in 1..=0xFEu16 {
            let c = Combo { ctrl: true, win: k % 2 == 0, shift: k % 3 == 0, alt: false, key: k };
            if c.good() {
                assert_eq!(Combo::from(c.to_string()), c, "{c}");
            }
        }
        assert_eq!(Combo::with(true, true, false, 0x50).to_string(), "Ctrl + Alt + P");
        assert_eq!(Combo::from("ctrl + shift + f9".to_string()), Combo::with(true, false, true, 0x78));
        assert_eq!(Combo::from("bobagem".to_string()), Combo::default());
    }
    #[test]
    fn typing_is_left_alone() {
        assert!(!Combo::with(false, false, false, 0x50).good() && !Combo::with(false, false, true, 0x50).good());
        assert!(Combo::with(false, false, false, 0x2C).good() && Combo::with(false, false, false, 0x78).good());
        assert!(!Combo::with(true, true, false, 0x11).good());
    }
}
