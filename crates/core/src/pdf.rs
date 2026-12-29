//! Several PDF files in one, and pictures as a PDF file.
use lopdf::{dictionary, Document, Object, ObjectId, Stream};

#[derive(Debug, PartialEq)]
pub enum Fault {
    /// It wants a password. Which file, counted from 0.
    Locked(usize),
    /// It is no PDF, or a broken one.
    Broken(usize),
    Other,
}

/// Every page of every file, in this order. Each keeps its own tree of pages, so that what its pages inherit stays theirs.
pub fn join(files: &[Vec<u8>]) -> Result<(Vec<u8>, usize), Fault> {
    let mut out = Document::with_version("1.7");
    let top = out.new_object_id();
    let (mut kids, mut count, mut next) = (vec![], 0, out.max_id + 1);
    for (n, f) in files.iter().enumerate() {
        let mut d = Document::load_mem(f).map_err(|e| if matches!(e, lopdf::Error::Decryption(_) | lopdf::Error::InvalidPassword | lopdf::Error::Unimplemented(_)) { Fault::Locked(n) } else { Fault::Broken(n) })?;
        if d.is_encrypted() && d.decrypt("").is_err() {
            return Err(Fault::Locked(n));
        }
        let pages = d.get_pages().len();
        if pages == 0 {
            return Err(Fault::Broken(n));
        }
        d.renumber_objects_with(next);
        next = d.max_id + 1;
        let root = d.catalog().and_then(|c| c.get(b"Pages")).and_then(Object::as_reference).map_err(|_| Fault::Broken(n))?;
        d.get_object_mut(root).and_then(Object::as_dict_mut).map_err(|_| Fault::Broken(n))?.set("Parent", top);
        kids.push(Object::Reference(root));
        count += pages;
        out.objects.extend(d.objects);
    }
    finish(out, top, kids, count, next).map(|v| (v, count))
}
fn finish(mut out: Document, top: ObjectId, kids: Vec<Object>, count: usize, next: u32) -> Result<Vec<u8>, Fault> {
    out.max_id = out.max_id.max(next);
    out.objects.insert(top, dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count as i64 }.into());
    let root = out.add_object(dictionary! { "Type" => "Catalog", "Pages" => top });
    out.trailer.set("Root", root);
    // The old catalogs lead nowhere any more.
    out.prune_objects();
    out.renumber_objects();
    let mut v = vec![];
    out.save_to(&mut v).map_err(|_| Fault::Other)?;
    Ok(v)
}
/// JPEG pictures, each on an A4 page that lies or stands like it. With their sizes in pixels.
pub fn album(pictures: &[(Vec<u8>, u32, u32)]) -> Result<Vec<u8>, Fault> {
    const EDGE: f32 = 20.0;
    let mut out = Document::with_version("1.5");
    let top = out.new_object_id();
    let mut kids = vec![];
    for (jpeg, w, h) in pictures {
        let (pw, ph) = if w > h { (842.0, 595.0) } else { (595.0f32, 842.0f32) };
        let k = ((pw - 2.0 * EDGE) / (*w).max(1) as f32).min((ph - 2.0 * EDGE) / (*h).max(1) as f32);
        let (iw, ih) = (*w as f32 * k, *h as f32 * k);
        let image = out.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => *w as i64, "Height" => *h as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode" }, jpeg.clone()).with_compression(false));
        let draw = format!("q {iw:.2} 0 0 {ih:.2} {:.2} {:.2} cm /P Do Q", (pw - iw) / 2.0, (ph - ih) / 2.0);
        let words = out.add_object(Stream::new(dictionary! {}, draw.into_bytes()));
        let page = out.add_object(dictionary! { "Type" => "Page", "Parent" => top, "MediaBox" => vec![0.into(), 0.into(), pw.into(), ph.into()], "Resources" => dictionary! { "XObject" => dictionary! { "P" => image } }, "Contents" => words });
        kids.push(Object::Reference(page));
    }
    let (n, next) = (kids.len(), out.max_id);
    finish(out, top, kids, n, next)
}

/// File names in the order people expect: "2.pdf" before "10.pdf".
pub fn in_order(a: &str, b: &str) -> std::cmp::Ordering {
    let cut = |s: &str| {
        let mut v: Vec<(u64, String)> = vec![];
        for c in s.to_lowercase().chars() {
            match (c.to_digit(10), v.last_mut()) {
                (Some(d), Some(l)) if l.1.is_empty() => l.0 = l.0.saturating_mul(10).saturating_add(d as u64),
                (Some(d), _) => v.push((d as u64, String::new())),
                (None, Some(l)) if !l.1.is_empty() => l.1.push(c),
                // Words after figures.
                (None, _) => v.push((u64::MAX, c.to_string())),
            }
        }
        v
    };
    cut(a).cmp(&cut(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn paper(texts: &[&str]) -> Vec<u8> {
        let mut d = Document::with_version("1.4");
        let top = d.new_object_id();
        let kids: Vec<Object> = texts
            .iter()
            .map(|t| {
                let c = d.add_object(Stream::new(dictionary! {}, format!("BT /F1 24 Tf 60 700 Td ({t}) Tj ET").into_bytes()));
                // The size comes from the tree.
                Object::Reference(d.add_object(dictionary! { "Type" => "Page", "Parent" => top, "Contents" => c }))
            })
            .collect();
        let f = d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
        let n = kids.len() as i64;
        d.objects.insert(top, dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => n, "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()], "Resources" => dictionary! { "Font" => dictionary! { "F1" => f } } }.into());
        let r = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => top });
        d.trailer.set("Root", r);
        let mut v = vec![];
        d.save_to(&mut v).unwrap();
        v
    }
    #[test]
    fn all_pages_in_their_order() {
        let (v, n) = join(&[paper(&["um", "dois"]), paper(&["tres"]), paper(&["um", "dois"])]).unwrap();
        assert_eq!(n, 5);
        let d = Document::load_mem(&v).unwrap();
        let text: Vec<String> = d.get_pages().keys().map(|p| d.extract_text(&[*p]).unwrap().trim().to_string()).collect();
        assert_eq!(text, ["um", "dois", "tres", "um", "dois"]);
        // One that was joined can be joined again.
        assert_eq!(join(&[v.clone(), v]).unwrap().1, 10);
    }
    #[test]
    fn what_cannot_be_read() {
        assert_eq!(join(&[paper(&["a"]), b"nada disso".to_vec()]).unwrap_err(), Fault::Broken(1));
    }
    #[test]
    fn names_with_figures() {
        let mut v = vec!["nota 10.pdf", "nota 2.pdf", "Nota 1.pdf", "anexo.pdf", "3.pdf"];
        v.sort_by(|a, b| in_order(a, b));
        assert_eq!(v, ["3.pdf", "anexo.pdf", "Nota 1.pdf", "nota 2.pdf", "nota 10.pdf"]);
    }
}
