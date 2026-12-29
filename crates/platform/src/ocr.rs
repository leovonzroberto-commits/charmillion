//! Words in a picture, read by Windows on this computer. Nothing is sent anywhere.
use crate::image::{grown, Pixels};
use smooth_core::reading::{page, Word};
use windows::core::*;
use windows::Globalization::Language;
use windows::Graphics::Imaging::*;
use windows::Media::Ocr::*;
use windows::Storage::Streams::DataWriter;

pub enum Read {
    Text(String),
    Nothing,
    /// Windows has no language it could read.
    Language,
    Failed(String),
}
/// Takes a moment, so not on the thread of the interface.
pub fn read(p: &Pixels) -> Read {
    match once(p) {
        Ok(Some(s)) if s.trim().is_empty() => Read::Nothing,
        Ok(Some(s)) => Read::Text(s),
        Ok(None) => Read::Language,
        Err(e) => Read::Failed(format!("{:08X}", e.code().0 as u32)),
    }
}
fn engine() -> Option<OcrEngine> {
    let of = |t: &HSTRING| Language::CreateLanguage(t).and_then(|l| OcrEngine::TryCreateFromLanguage(&l)).ok();
    of(h!("pt-BR")).or_else(|| OcrEngine::TryCreateFromUserProfileLanguages().ok()).or_else(|| of(h!("pt-PT"))).or_else(|| of(h!("en-US")))
}
fn once(p: &Pixels) -> Result<Option<String>> {
    let Some(e) = engine() else { return Ok(None) };
    let most = OcrEngine::MaxImageDimension()?.max(1000);
    // Letters on a screen are small for it: twice as large they are read far better.
    let long = p.w.max(p.h);
    let k = if long * 2 <= most && long < 2200 { 2.0 } else { (most as f32 / long as f32).min(1.0) };
    let big;
    let p = if k == 1.0 { p } else { big = grown(p, k)?; &big };
    let w = DataWriter::new()?;
    w.WriteBytes(&p.bgra)?;
    let b = SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32)?;
    let found = e.RecognizeAsync(&b)?.join()?;
    let mut lines = vec![];
    for l in found.Lines()? {
        let mut v = vec![];
        for w in l.Words()? {
            let r = w.BoundingRect()?;
            v.push(Word { text: w.Text()?.to_string_lossy(), x: r.X, y: r.Y, w: r.Width, h: r.Height });
        }
        lines.push(v);
    }
    Ok(Some(page(lines)))
}
