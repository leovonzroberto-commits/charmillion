//! The night light of Windows: a few bytes in the registry, which Windows itself watches.
//! Not documented, so anything that does not look exactly as expected is left alone.

const FLAG: usize = 18;
const ON: u8 = 0x15;
const OFF: u8 = 0x13;

fn known(b: &[u8]) -> bool {
    b.len() > 24 && b.starts_with(&[0x43, 0x42, 0x01, 0x00])
}
pub fn on(b: &[u8]) -> Option<bool> {
    match b.get(FLAG) {
        Some(&ON) if known(b) && b[23..25] == [0x10, 0x00] => Some(true),
        Some(&OFF) if known(b) => Some(false),
        _ => None,
    }
}
/// What to write to switch it over.
pub fn switched(b: &[u8]) -> Option<Vec<u8>> {
    let was = on(b)?;
    let mut v = b.to_vec();
    if was {
        v.drain(23..25);
        v[FLAG] = OFF;
    } else {
        v.splice(23..23, [0x10, 0x00]);
        v[FLAG] = ON;
    }
    // The time of the change: without a later one Windows takes no notice.
    let n = (10..15).find(|n| v[*n] != 0xff)?;
    v[n] += 1;
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let mut off = vec![0x43, 0x42, 0x01, 0x00, 0x0a, 0x02, 0x01, 0x00, 0x2a, 0x06, 0xff, 0xa1, 0xb2, 0x93, 0x06, 0x2a, 0x2b, 0x0e, 0x13, 0x43, 0x42, 0x01, 0x00];
        off.extend([0xd0, 0x0a, 0x02, 0xc6, 0x14, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff, 0xea, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00]);
        assert_eq!((off.len(), on(&off)), (41, Some(false)));
        let lit = switched(&off).unwrap();
        assert_eq!((lit.len(), on(&lit), lit[11]), (43, Some(true), 0xa2));
        let back = switched(&lit).unwrap();
        assert_eq!((back.len(), on(&back), &back[23..]), (41, Some(false), &off[23..]));
        assert!(on(&[]).is_none() && switched(&[0x13; 41]).is_none() && switched(&off[..20]).is_none());
    }
}
