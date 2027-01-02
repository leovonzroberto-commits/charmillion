//! The icons of the bar grow under the pointer, and their neighbours make room.
//!
//! The same curves run in the compositor (`Lens`); here they are checked.

/// How far the pointer reaches, in places of the row.
pub const REACH: f32 = 2.0;
/// What an icon does: `grow` is added to its scale under the pointer, `push` is how strongly it moves away from there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swell {
    pub grow: f32,
    pub push: f32,
    pub reach: f32,
}
/// Icons of `icon` in places of `slot`, wanting to grow by `want`. They only give way as far as they must.
pub fn fit(icon: f32, slot: f32, want: f32) -> Swell {
    let reach = slot * REACH;
    // Further out the row is pressed together: no more than the gaps there allow.
    let most = (3.0 * (slot - icon) / slot).clamp(0.0, 0.7);
    let steps = (want / 0.05).round() as i32;
    for g in (1..=steps).rev() {
        for p in 0..=(most / 0.05) as i32 {
            let s = Swell { grow: g as f32 * 0.05, push: p as f32 * 0.05, reach };
            if s.clear(icon, slot) {
                return s;
            }
        }
    }
    Swell { reach, ..Swell::default() }
}
impl Swell {
    /// The scale at `d` from the pointer.
    pub fn scale(&self, d: f32) -> f32 {
        let n = (1.0 - d.abs() / self.reach).max(0.0);
        1.0 + self.grow * n * n * (3.0 - 2.0 * n)
    }
    /// How far it moves there.
    pub fn shift(&self, d: f32) -> f32 {
        let q = (1.0 - d.abs() / (2.0 * self.reach)).max(0.0);
        self.push * d * q * q
    }
    /// Whether no icon covers the next one, wherever the pointer is.
    fn clear(&self, icon: f32, slot: f32) -> bool {
        (0..24).all(|step| {
            let mut last = f32::MIN;
            (-5..=5).all(|k| {
                let d = (k as f32 - step as f32 / 24.0) * slot;
                let (x, half) = (d + self.shift(d), icon * self.scale(d) / 2.0);
                let free = x - half >= last - 0.01;
                last = x + half;
                free
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighbours_never_cover_each_other() {
        // Every model of the bar: usual, bubbles, classic, upright, dock, console.
        for (slot, icon) in (16..=32).flat_map(|i| {
            let i = i as f32;
            let dock = (i + 26.0_f32).clamp(48.0, 62.0);
            [(46.0, i), (52.0, i), (44.0, i), (dock, dock - 12.0), (82.0, (i + 10.0).min(44.0))]
        }) {
            for want in [0.4, 0.7, 1.0] {
                let s = fit(icon, slot, want);
                assert!(s.clear(icon, slot), "{s:?}");
                assert!(s.grow >= want.min(0.4) - 0.01 || icon > 30.0, "slot {slot} icon {icon} want {want}: {s:?}");
            }
        }
    }
    #[test]
    fn the_usual_sizes_grow_as_much_as_asked() {
        for want in [0.4, 0.7, 1.0] {
            let usual = fit(26.0, 46.0, want);
            assert!((usual.grow - want).abs() < 0.01 && usual.push < 0.11, "{usual:?}");
            let dock = fit(40.0, 52.0, want);
            assert!((dock.grow - want).abs() < 0.21 && dock.push > 0.0, "{dock:?}");
        }
    }
}
