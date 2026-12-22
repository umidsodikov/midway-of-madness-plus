//! Windows' own text recognition, turned into the lines the reader works with; and the round pin buttons.
use crate::capture::Shot;
use mom_core::{read::*, text::norm, tongue::Tongue};
use std::sync::Arc;
use windows::{core::HSTRING, Globalization::Language, Graphics::Imaging::*, Media::Ocr::OcrEngine, Security::Cryptography::CryptographicBuffer};

/// Windows' reader for the language Dota runs in, and what puts its text into English words
pub struct Reader { e: OcrEngine, /// a second reader: for the English names in a Russian Dota, and for the numbers in a Chinese one
    latin: Option<OcrEngine>, tongue: Option<Arc<Tongue>>, /// Chinese signs need a larger picture, and a look at single parts: one engine each, because an engine reads one picture at a time
    big: bool, more: Vec<OcrEngine> }
/// Windows' names for the languages that can read Dota's language, best first. The English reader knows Spanish letters well enough, and every Windows can have it.
pub fn wants(game: &str) -> &'static [&'static str] { match game { "ru" => &["ru", "ru-RU"], "zh" => &["zh-Hans-CN", "zh-Hans", "zh-CN"], "es" | "latam" => &["en-US", "en-GB", "es-ES", "es-MX", "es"], _ => &["en-US"] } }
pub fn reader(game: &str, tongue: Option<Arc<Tongue>>) -> windows::core::Result<Reader> {
    let first = |v: &[&str]| v.iter().find_map(|w| { let l = Language::CreateLanguage(&HSTRING::from(*w)).ok()?; if OcrEngine::IsLanguageSupported(&l).unwrap_or(false) { OcrEngine::TryCreateFromLanguage(&l).ok() } else { None } });
    if let Some(e) = first(wants(game)) { return Ok(Reader { e, latin: if matches!(game, "ru" | "zh") { first(&["en-US", "en-GB", "es-ES", "de-DE", "fr-FR"]) } else { None }, tongue, big: game == "zh", more: if game == "zh" { PARTS.iter().filter_map(|_| first(wants(game))).collect() } else { vec![] } }); }
    // any Latin alphabet will do for English and Spanish, but not for the others
    if matches!(game, "ru" | "zh") { return Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, format!("no reader for {game}"))); } OcrEngine::TryCreateFromUserProfileLanguages().map(|e| Reader { e, latin: None, tongue, big: false, more: vec![] })
}
impl Reader { /// how wide the picture of the screen should be at most
    pub fn width(&self) -> i32 { if self.big { 3072 } else { 2000 } }
    pub fn title(&self, s: &str) -> String { self.tongue.as_ref().and_then(|t| t.title(s)).map(String::from).unwrap_or_else(|| s.into()) } }

/// where short names stand: the difficulty, the round, the three columns of a shop, what is right of them, and the choices of a visitor (left, top, right, bottom)
const PARTS: [(f64, f64, f64, f64); 7] = [(0.0, 0.035, 0.16, 0.1), (0.42, 0.04, 0.58, 0.095), (0.19, 0.09, 0.337, 0.78), (0.345, 0.09, 0.495, 0.78), (0.503, 0.09, 0.655, 0.78), (0.665, 0.09, 0.835, 0.78), (0.3, 0.36, 0.8, 0.48)];
pub fn lines(e: &Reader, s: &Shot) -> windows::core::Result<Vec<Line>> {
    // the reader for numbers does best with letters of the usual size
    let less; let digits = if e.big && s.w > 2100 { less = s.sized(2000.0 / s.w as f64); &less } else { s };
    let large; let s = if e.big && s.w > 0 && s.w < 3000 { large = s.sized(3072.0 / s.w as f64); &large } else { s };
    let b = CryptographicBuffer::CreateFromByteArray(&s.bgra)?; let bmp = SoftwareBitmap::CreateCopyFromBuffer(&b, BitmapPixelFormat::Bgra8, s.w, s.h)?; let one = e.e.RecognizeAsync(&bmp)?; let two = match &e.latin { Some(l) if e.big => { let b = CryptographicBuffer::CreateFromByteArray(&digits.bgra)?; let m = SoftwareBitmap::CreateCopyFromBuffer(&b, BitmapPixelFormat::Bgra8, digits.w, digits.h)?; Some(l.RecognizeAsync(&m)?) } Some(l) => Some(l.RecognizeAsync(&bmp)?), None => None };
    let mut jobs = Vec::new(); for (p, e) in PARTS.into_iter().zip(&e.more) { let c = s.part(p); let b = CryptographicBuffer::CreateFromByteArray(&c.bgra)?; let m = SoftwareBitmap::CreateCopyFromBuffer(&b, BitmapPixelFormat::Bgra8, c.w, c.h)?; jobs.push((e.RecognizeAsync(&m)?, c, p)); }
    let mut out = found(one.get()?, s)?;
    if let (false, Some(t)) = (jobs.is_empty(), &e.tongue) { let mut more = Vec::new(); for (j, c, p) in jobs { let (kw, kh) = (c.w as f64 / s.w as f64, c.h as f64 / s.h as f64); more.extend(found(j.get()?, &c)?.into_iter().map(|l| Line { x: p.0 + l.x * kw, y: p.1 + l.y * kh, w: l.w * kw, h: l.h * kh, ..l })); } out = t.parts(out, more); }
    Ok(match &e.tongue { Some(t) => t.both(out, match two { Some(r) => found(r.get()?, if e.big { digits } else { s })?, None => vec![] }), None => out })
}
fn found(r: windows::Media::Ocr::OcrResult, s: &Shot) -> windows::core::Result<Vec<Line>> {
    let (w, h) = (s.w as f64, s.h as f64); let mut out = Vec::new();
    for l in r.Lines()? { let (mut x1, mut y1, mut x2, mut y2) = (f64::MAX, f64::MAX, 0f64, 0f64); for wd in l.Words()? { let r = wd.BoundingRect()?; x1 = x1.min(r.X as f64); y1 = y1.min(r.Y as f64); x2 = x2.max((r.X + r.Width) as f64); y2 = y2.max((r.Y + r.Height) as f64); }
        if x1 < f64::MAX { let r4 = |v: f64| (v * 10000.0).round() / 10000.0; out.push(Line { s: l.Text()?.to_string_lossy(), x: r4(x1 / w), y: r4(y1 / h), w: r4((x2 - x1) / w), h: r4((y2 - y1) / h), ..Default::default() }); } }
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
