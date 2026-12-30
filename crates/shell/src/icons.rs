//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image, wins};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";
/// A picture for a widget.
pub const PHOTO: &str = "foto:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// Right after signing in the disk is busy, and asking Windows for the icon of each app takes long. So those of the bar
/// are kept from the time before, for a week.
fn kept(key: &str) -> std::path::PathBuf {
    let id = key.to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    crate::app::file("icones").join(format!("{id:016x}-{}.bin", SIZE.load(Relaxed)))
}
const WEEK: u64 = 7 * 24 * 3600;
fn from_disk(key: &str) -> Option<Pixels> {
    let f = kept(key);
    let age = std::fs::metadata(&f).ok()?.modified().ok()?.elapsed().ok()?;
    let b = std::fs::read(&f).ok().filter(|_| age.as_secs() < WEEK)?;
    let n = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let (w, h) = (n(0)?, n(4)?);
    (w <= 512 && h <= 512 && b.len() == 8 + (w * h * 4) as usize).then(|| Pixels { w, h, bgra: b[8..].to_vec() })
}
fn to_disk(key: &str, p: &Pixels) {
    let f = kept(key);
    let _ = std::fs::create_dir_all(f.parent().unwrap_or(std::path::Path::new("")));
    let mut b = [p.w.to_le_bytes(), p.h.to_le_bytes()].concat();
    b.extend(&p.bgra);
    let _ = std::fs::write(f, b);
}
/// Slow; runs on a worker thread. `window` is one of the app's, if it has any.
pub fn load(key: &str, window: Option<isize>) -> Option<Pixels> {
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(PHOTO) {
        return image::load(p, 720).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    // Only what is asked for at the beginning, so that this stays small.
    let early = BEGAN.get_or_init(std::time::Instant::now).elapsed().as_secs() < 30;
    if let Some(p) = from_disk(key).filter(|_| early) {
        return Some(p);
    }
    // Without an icon in the program Windows would only give a blank one.
    let own = window.filter(|_| ext == "exe" && !apps::has_icon(key)).and_then(wins::icon);
    let icon = own.or_else(|| apps::icon(key, SIZE.load(Relaxed))).or_else(|| apps::sender_icon(key));
    if let Some(p) = icon.as_ref().filter(|_| early) {
        to_disk(key, p);
    }
    icon
}
