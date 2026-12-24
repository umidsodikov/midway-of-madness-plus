//! Windows' own text recognition, turned into the lines the reader works with.
use crate::capture::Shot;
use mom_core::{read::*, tongue::Tongue};
use std::sync::Arc;
use windows::{core::HSTRING, Globalization::Language, Graphics::Imaging::*, Media::Ocr::OcrEngine, Security::Cryptography::CryptographicBuffer};

/// Windows' reader for the language Dota runs in, and what puts its text into English words
pub struct Reader { e: OcrEngine, /// a second reader: for the English names in a Russian Dota, and for the numbers in a Chinese one
    latin: Option<OcrEngine>, tongue: Option<Arc<Tongue>>, /// Chinese signs need a larger picture, and a look at single parts: one engine each, because an engine reads one picture at a time
    big: bool, more: Vec<OcrEngine> }
/// Windows' names for the languages that can read Dota's language, best first. The English reader knows Spanish letters well enough, and every Windows can have it.
pub fn wants(game: &str) -> &'static [&'static str] { match game { "ru" => &["ru", "ru-RU"], "zh" => &["zh-Hans-CN", "zh-Hans", "zh-CN"], "es" | "latam" => &["en-US", "en-GB", "es-ES", "es-MX", "es"], "pt" => &["pt-BR", "en-US", "en-GB", "pt-PT", "pt"], _ => &["en-US"] } }
pub fn reader(game: &str, tongue: Option<Arc<Tongue>>) -> windows::core::Result<Reader> {
    let first = |v: &[&str]| v.iter().find_map(|w| { let l = Language::CreateLanguage(&HSTRING::from(*w)).ok()?; if OcrEngine::IsLanguageSupported(&l).unwrap_or(false) { OcrEngine::TryCreateFromLanguage(&l).ok() } else { None } });
    if let Some(e) = first(wants(game)) { return Ok(Reader { e, latin: if matches!(game, "ru" | "zh") { first(&["en-US", "en-GB", "es-ES", "de-DE", "fr-FR"]) } else { None }, tongue, big: game == "zh", more: if game == "zh" { WIDE.iter().filter_map(|_| first(wants(game))).collect() } else { vec![] } }); }
    // any Latin alphabet will do for English and Spanish, but not for the others
    if matches!(game, "ru" | "zh") { return Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, format!("no reader for {game}"))); } OcrEngine::TryCreateFromUserProfileLanguages().map(|e| Reader { e, latin: None, tongue, big: false, more: vec![] })
}
impl Reader { /// how wide the picture of the screen should be at most
    pub fn width(&self) -> i32 { if self.big { 3072 } else { 2000 } }
    pub fn title(&self, s: &str) -> String { self.tongue.as_ref().and_then(|t| t.title(s)).map(String::from).unwrap_or_else(|| s.into()) } }

/// the longest side of a picture Windows can read
pub fn most() -> i32 { OcrEngine::MaxImageDimension().map_or(2600, |m| m as i32) }
/// where short names stand: the difficulty, the round, the three columns of a shop, what is right of them, and the choices of a visitor (left, top, right, bottom)
const PARTS: [(f64, f64, f64, f64); 7] = [(0.0, 0.035, 0.16, 0.1), (0.42, 0.04, 0.58, 0.095), (0.19, 0.09, 0.337, 0.78), (0.345, 0.09, 0.495, 0.78), (0.503, 0.09, 0.655, 0.78), (0.665, 0.09, 0.835, 0.78), (0.3, 0.36, 0.8, 0.48)];
/// the same for a shop with four columns
const WIDE: [(f64, f64, f64, f64); 8] = [PARTS[0], PARTS[1], (0.112, 0.09, 0.259, 0.78), (0.267, 0.09, 0.417, 0.78), (0.425, 0.09, 0.574, 0.78), (0.582, 0.09, 0.734, 0.78), (0.744, 0.09, 0.914, 0.78), PARTS[6]];
pub fn lines(e: &Reader, s: &Shot) -> windows::core::Result<Vec<Line>> {
    // the reader for numbers does best with letters of the usual size
    let less; let digits = if e.big && s.w > 2100 { less = s.sized(2000.0 / s.w as f64); &less } else { s };
    let large; let s = if e.big && s.w > 0 && s.w < 3000 { large = s.sized(3072.0 / s.w as f64); &large } else { s };
    let b = CryptographicBuffer::CreateFromByteArray(&s.bgra)?; let bmp = SoftwareBitmap::CreateCopyFromBuffer(&b, BitmapPixelFormat::Bgra8, s.w, s.h)?; let one = e.e.RecognizeAsync(&bmp)?; let two = match &e.latin { Some(l) if e.big => { let b = CryptographicBuffer::CreateFromByteArray(&digits.bgra)?; let m = SoftwareBitmap::CreateCopyFromBuffer(&b, BitmapPixelFormat::Bgra8, digits.w, digits.h)?; Some(l.RecognizeAsync(&m)?) } Some(l) => Some(l.RecognizeAsync(&bmp)?), None => None };
    let mut jobs = Vec::new(); let parts: &[(f64, f64, f64, f64)] = if crate::place::four() { &WIDE } else { &PARTS }; for (p, e) in parts.iter().copied().zip(&e.more) { let c = s.part(p); let b = CryptographicBuffer::CreateFromByteArray(&c.bgra)?; let m = SoftwareBitmap::CreateCopyFromBuffer(&b, BitmapPixelFormat::Bgra8, c.w, c.h)?; jobs.push((e.RecognizeAsync(&m)?, c, p)); }
    let mut out = found(one.get()?, s)?;
    if let (false, Some(t)) = (jobs.is_empty(), &e.tongue) { let mut more = Vec::new(); for (j, c, p) in jobs { let (kw, kh) = (c.w as f64 / s.w as f64, c.h as f64 / s.h as f64); more.extend(found(j.get()?, &c)?.into_iter().map(|l| Line { x: p.0 + l.x * kw, y: p.1 + l.y * kh, w: l.w * kw, h: l.h * kh, ..l })); } out = t.parts(out, more); }
    Ok(match &e.tongue { Some(t) => t.both(out, match two { Some(r) => found(r.get()?, if e.big { digits } else { s })?, None => vec![] }), None => out })
}
/// A second look at the hero's name above the portrait. Souvenirs count only when it was read, and short Chinese names are often missed on a small screen.
pub fn name(e: &Reader, s: &Shot) -> Option<Line> {
    let read = |c: Shot| -> Option<Vec<String>> { let b = CryptographicBuffer::CreateFromByteArray(&c.bgra).ok()?; let m = SoftwareBitmap::CreateCopyFromBuffer(&b, BitmapPixelFormat::Bgra8, c.w, c.h).ok()?;
        let r = if e.big { &e.e } else { e.latin.as_ref().unwrap_or(&e.e) }.RecognizeAsync(&m).ok()?.get().ok()?; Some(found(r, &c).ok()?.into_iter().map(|l| l.s).collect()) };
    let line = |s: String, raw: String| Line { s, raw, x: 0.301, y: 0.8525, w: 0.06, h: 0.012, ..Default::default() };
    if !e.big { let v = read(plate(s, 56.0, true, 1, 0.7)?)?; let s = v.into_iter().max_by_key(|s| s.len())?; return (s.chars().filter(|c| c.is_alphabetic()).count() > 2).then(|| line(s, String::new())); }
    [(56.0, true), (56.0, false), (100.0, false)].into_iter().find_map(|(high, ink)| read(plate(s, high, ink, 3, 0.7)?)?.into_iter().find_map(|l| Some(line(e.tongue.as_ref()?.hero(&l)?.to_uppercase(), l))))
}
fn found(r: windows::Media::Ocr::OcrResult, s: &Shot) -> windows::core::Result<Vec<Line>> {
    let (w, h) = (s.w as f64, s.h as f64); let mut out = Vec::new();
    for l in r.Lines()? { let (mut x1, mut y1, mut x2, mut y2) = (f64::MAX, f64::MAX, 0f64, 0f64); for wd in l.Words()? { let r = wd.BoundingRect()?; x1 = x1.min(r.X as f64); y1 = y1.min(r.Y as f64); x2 = x2.max((r.X + r.Width) as f64); y2 = y2.max((r.Y + r.Height) as f64); }
        if x1 < f64::MAX { let r4 = |v: f64| (v * 10000.0).round() / 10000.0; out.push(Line { s: l.Text()?.to_string_lossy(), x: r4(x1 / w), y: r4(y1 / h), w: r4((x2 - x1) / w), h: r4((y2 - y1) / h), ..Default::default() }); } }
    Ok(out)
}
/// the name above the portrait, cut out close, enlarged to `high` and put `times` in a row: the Chinese reader finds a short word only in a longer line
fn plate(s: &Shot, high: f64, ink: bool, times: i32, gap: f64) -> Option<Shot> {
    let c = s.part((0.27, 0.8465, 0.41, 0.8675)); if c.h < 6 { return None; } let k = high / c.h as f64; let c = c.sized(k); let lum = |x: i32, y: i32| { let p = c.px(x, y); p.0 * 0.4 + p.1 * 0.5 + p.2 * 0.1 };
    let col: Vec<f32> = (0..c.w).map(|x| (c.h / 6..c.h * 5 / 6).map(|y| lum(x, y)).fold(0.0, f32::max)).collect(); let at = |f: f64| ((f - 0.27) / 0.14 * c.w as f64) as usize;
    let (a, b) = (at(0.312), at(0.354)); let top = col.get(a..b)?.iter().copied().fold(0.0, f32::max); if top < 90.0 { return None; } let mid = a + col[a..b].iter().position(|v| *v == top)?;
    let lit = |i: &usize| col[*i] > top * 0.6; let g = (high * 0.9) as usize; let mut l = mid; while let Some(i) = (l.saturating_sub(g)..l).find(lit) { l = i; } let mut r = mid; while let Some(i) = (r + 1..(r + 1 + g).min(col.len())).rev().find(lit) { r = i; }
    let side = (high * 0.12) as i32; let (l, r) = ((l as i32 - side).max(0), (r as i32 + side).min(c.w - 1)); let step = r - l + 1 + (high * gap) as i32; let (w, h) = (step * times + side, c.h);
    let lo = { let mut v: Vec<f32> = (0..c.h).flat_map(|y| [l, r].map(|x| lum(x, y))).collect(); v.sort_by(f32::total_cmp); v[v.len() / 2] }; let mut v = vec![255u8; (w * h * 4) as usize];
    for n in 0..times { for y in 0..h { for x in l..=r { let q = ((y * w + side + n * step + x - l) * 4) as usize; if ink { let t = ((lum(x, y) - lo) / (top - lo).max(1.0)).clamp(0.0, 1.0); v[q..q + 3].fill((255.0 * (1.0 - t)) as u8); } else { let p = c.px(x, y); v[q..q + 3].copy_from_slice(&[p.2 as u8, p.1 as u8, p.0 as u8]); } } } }
    if !ink { let p = c.px(l, c.h / 2); for q in v.chunks_exact_mut(4) { if q[0] == 255 && q[1] == 255 && q[2] == 255 { q[..3].copy_from_slice(&[p.2 as u8, p.1 as u8, p.0 as u8]); } } } Some(Shot { w, h, bgra: v })
}
