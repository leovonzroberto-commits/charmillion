//! What a film of the screen is made of: its size, its colours and its sound.
use std::collections::VecDeque;

pub const FPS: u32 = 30;
/// Samples a second, on each of two channels.
pub const RATE: u32 = 48_000;

/// Sizes have to be even, or no encoder takes them.
pub fn even(v: i32) -> i32 {
    v & !1
}
/// Bits a second: enough for words to stay sharp.
pub fn bits(w: u32, h: u32) -> u32 {
    ((w as u64 * h as u64 * FPS as u64) / 9).clamp(2_500_000, 24_000_000) as u32
}

/// BGRA, from the top down, to NV12 with the colours of HD video. Both sizes are even.
pub fn nv12(bgra: &[u8], w: usize, h: usize, out: &mut Vec<u8>) {
    out.resize(w * h * 3 / 2, 0);
    if w == 0 || h == 0 || bgra.len() < w * h * 4 {
        return;
    }
    let (luma, chroma) = out.split_at_mut(w * h);
    // In a few pieces at once: at full size one processor would not be fast enough.
    let rows = (h / 2).div_ceil(4).max(1);
    std::thread::scope(|s| {
        for ((px, y), c) in bgra[..w * h * 4].chunks(w * 4 * 2 * rows).zip(luma.chunks_mut(w * 2 * rows)).zip(chroma.chunks_mut(w * rows)) {
            s.spawn(move || piece(px, y, c, w));
        }
    });
}
fn piece(px: &[u8], luma: &mut [u8], chroma: &mut [u8], w: usize) {
    for (line, y) in px.chunks_exact(w * 4).zip(luma.chunks_exact_mut(w)) {
        for (p, y) in line.chunks_exact(4).zip(y) {
            *y = ((p[0] as u32 * 4064 + p[1] as u32 * 40254 + p[2] as u32 * 11966 + (16 << 16) + 32768) >> 16) as u8;
        }
    }
    for (two, c) in px.chunks_exact(w * 8).zip(chroma.chunks_exact_mut(w)) {
        let (a, b) = two.split_at(w * 4);
        for ((a, b), c) in a.chunks_exact(8).zip(b.chunks_exact(8)).zip(c.chunks_exact_mut(2)) {
            let sum = |k: usize| a[k] as i32 + a[k + 4] as i32 + b[k] as i32 + b[k + 4] as i32;
            let (bl, g, r) = (sum(0), sum(1), sum(2));
            // Four pixels in one, hence two bits more.
            c[0] = ((bl * 28784 - g * 22189 - r * 6596 + (128 << 18) + (1 << 17)) >> 18) as u8;
            c[1] = ((r * 28784 - g * 26145 - bl * 2639 + (128 << 18) + (1 << 17)) >> 18) as u8;
        }
    }
}

/// Puts the sound of the computer and of the microphone into one, always as long as the film is so far: a source says
/// nothing at all while it is silent.
pub struct Mixer {
    sources: Vec<VecDeque<i16>>,
    /// Frames, each a sample for left and one for right.
    written: u64,
}
impl Mixer {
    pub fn new(sources: usize) -> Mixer {
        Mixer { sources: (0..sources).map(|_| VecDeque::new()).collect(), written: 0 }
    }
    pub fn feed(&mut self, source: usize, stereo: impl IntoIterator<Item = i16>) {
        if let Some(q) = self.sources.get_mut(source) {
            q.extend(stereo);
        }
    }
    /// It was switched off: what it still had to say is not wanted any more.
    pub fn forget(&mut self, source: usize) {
        self.sources.get_mut(source).into_iter().for_each(|q| q.clear());
    }
    /// Everything up to this moment of the film: where it begins, in frames, and the samples.
    pub fn take(&mut self, until: u64) -> (u64, Vec<i16>) {
        let (from, n) = (self.written, until.saturating_sub(self.written) as usize * 2);
        let mut out = vec![0i16; n];
        for q in &mut self.sources {
            for (o, s) in out.iter_mut().zip(q.drain(..n.min(q.len()))) {
                *o = o.saturating_add(s);
            }
            // Its clock runs faster than ours. A little may wait, more would be heard as an echo of the picture.
            let (most, keep) = (RATE as usize * 2 * 2 / 5, RATE as usize * 2 / 10);
            if q.len() > most {
                q.drain(..q.len() - keep);
            }
        }
        self.written += n as u64 / 2;
        (from, out)
    }
}

/// "0:07", "12:30", "1:02:03"
pub fn time(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn one(b: u8, g: u8, r: u8) -> (u8, u8, u8) {
        let mut v = vec![];
        nv12(&[b, g, r, 255].repeat(16 * 6), 16, 6, &mut v);
        assert_eq!(v.len(), 144);
        assert!(v[..96].iter().all(|y| *y == v[0]) && v[96..].chunks(2).all(|c| c == &v[96..98]));
        (v[0], v[96], v[97])
    }
    #[test]
    fn colours_of_hd_video() {
        assert_eq!(one(255, 255, 255), (235, 128, 128));
        assert_eq!(one(0, 0, 0), (16, 128, 128));
        // Red, green and blue as BT.709 has them.
        let near = |a: (u8, u8, u8), b: (i32, i32, i32)| (a.0 as i32 - b.0).abs() < 2 && (a.1 as i32 - b.1).abs() < 2 && (a.2 as i32 - b.2).abs() < 2;
        assert!(near(one(0, 0, 255), (63, 102, 240)), "{:?}", one(0, 0, 255));
        assert!(near(one(0, 255, 0), (173, 42, 26)), "{:?}", one(0, 255, 0));
        assert!(near(one(255, 0, 0), (32, 240, 118)), "{:?}", one(255, 0, 0));
    }
    #[test]
    fn every_line_is_where_it_was() {
        let (w, h) = (8, 14);
        let px: Vec<u8> = (0..h).flat_map(|y| [y as u8 * 10, y as u8 * 10, y as u8 * 10, 0].repeat(w)).collect();
        let mut v = vec![];
        nv12(&px, w, h, &mut v);
        let mid: Vec<u8> = (0..h).map(|y| v[y * w]).collect();
        assert!(mid.windows(2).all(|p| p[0] < p[1]), "{mid:?}");
        nv12(&[], 0, 0, &mut v);
        assert!(v.is_empty());
    }
    #[test]
    fn sound_is_as_long_as_the_film() {
        let mut m = Mixer::new(2);
        m.feed(0, [100; 2000]);
        m.feed(1, [30_000; 400]);
        m.feed(0, [10_000; 0]);
        let (at, v) = m.take(500);
        assert_eq!((at, v.len(), v[0], v[399], v[400]), (0, 1000, 30_100, 30_100, 100));
        // Nobody says anything: silence.
        let (at, v) = m.take(2000);
        assert_eq!((at, v.len(), v[999], v[1000]), (500, 3000, 100, 0));
        assert_eq!(m.take(1000), (2000, vec![]));
        m.feed(0, [i16::MAX; 20]);
        m.feed(1, [i16::MAX; 20]);
        assert_eq!(m.take(2010).1, vec![i16::MAX; 20]);
        // One that runs ahead is brought back.
        m.feed(0, vec![1; 48_000 * 2]);
        m.take(2020);
        assert_eq!(m.sources[0].len(), 9600);
    }
    #[test]
    fn sizes_and_times() {
        assert_eq!((even(1367), even(768)), (1366, 768));
        assert_eq!((bits(1920, 1080), bits(100, 100), bits(7680, 4320)), (6_912_000, 2_500_000, 24_000_000));
        assert_eq!((time(7), time(750), time(3723)), ("0:07".into(), "12:30".into(), "1:02:03".into()));
    }
}
