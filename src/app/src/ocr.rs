//! Windows' own text recognition, turned into the lines the reader works with; and the round pin buttons.
use crate::capture::Shot;
use mom_core::{read::*, text::norm};
use windows::{core::HSTRING, Globalization::Language, Graphics::Imaging::*, Media::Ocr::OcrEngine, Security::Cryptography::CryptographicBuffer};

pub fn engine() -> windows::core::Result<OcrEngine> { if let Ok(en) = Language::CreateLanguage(&HSTRING::from("en-US")) { if OcrEngine::IsLanguageSupported(&en).unwrap_or(false) { if let Ok(e) = OcrEngine::TryCreateFromLanguage(&en) { return Ok(e); } } } OcrEngine::TryCreateFromUserProfileLanguages() }

pub fn lines(e: &OcrEngine, s: &Shot) -> windows::core::Result<Vec<Line>> {
    let b = CryptographicBuffer::CreateFromByteArray(&s.bgra)?; let bmp = SoftwareBitmap::CreateCopyFromBuffer(&b, BitmapPixelFormat::Bgra8, s.w, s.h)?; let r = e.RecognizeAsync(&bmp)?.get()?; let (w, h) = (s.w as f64, s.h as f64); let mut out = Vec::new();
    for l in r.Lines()? { let (mut x1, mut y1, mut x2, mut y2) = (f64::MAX, f64::MAX, 0f64, 0f64); for wd in l.Words()? { let r = wd.BoundingRect()?; x1 = x1.min(r.X as f64); y1 = y1.min(r.Y as f64); x2 = x2.max((r.X + r.Width) as f64); y2 = y2.max((r.Y + r.Height) as f64); }
        if x1 < f64::MAX { let r4 = |v: f64| (v * 10000.0).round() / 10000.0; out.push(Line { s: l.Text()?.to_string_lossy(), x: r4(x1 / w), y: r4(y1 / h), w: r4((x2 - x1) / w), h: r4((y2 - y1) / h) }); } }
    Ok(out)
}

/// A pinned button is filled bright violet, a free one is dark. It sits a fixed step above TOTAL; the one of the augments right of their title.
pub fn pins(s: &Shot, ls: &[Line]) -> Vec<Pin> {
    let (w, h) = (s.w as f64, s.h as f64); let need = (150.0 * (h / 1125.0).powi(2)).max(20.0) as i32;
    let violet = |x0: f64, x1: f64, y0: f64, y1: f64| { let mut n = 0; for y in (y0 * h) as i32..=(y1 * h) as i32 { for x in (x0 * w) as i32..=(x1 * w) as i32 { if x < 0 || y < 0 || x >= s.w || y >= s.h { continue; } let (r, g, b) = s.px(x, y); if b >= 140.0 && b - r >= 45.0 && b - g >= 60.0 { n += 1; } } } n };
    let mut v = Vec::new(); let ar = w / h / (16.0 / 9.0);
    for l in ls { let n = norm(&l.s);
        if n.starts_with("total") && l.y > 0.19 && l.y < 0.26 { let (cx, cy) = (l.x + l.w / 2.0, l.y + l.h / 2.0 - 0.0958); v.push(Pin { x: cx, on: violet(cx - 0.025 / ar, cx + 0.025 / ar, cy - 0.02, cy + 0.02) >= need, aug: false }); }
        else if n == "augments" && l.y < 0.2 { let x = l.x + l.w; let cy = l.y + l.h / 2.0; v.push(Pin { x, on: violet(x, x + 0.0197 / ar, cy - 0.02, cy + 0.02) >= need, aug: true }); } }
    v
}
