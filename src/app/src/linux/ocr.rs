//! Dota's texts from a picture, turned into the lines the reader works with. The networks are inside the program, so nothing has to be installed.
use crate::{capture::Shot, nn::{Eyes, Piece}};
use mom_core::{read::*, tongue::Tongue};
use std::sync::{Arc, Mutex};

const DET: &[u8] = include_bytes!("../../res/linux/PP-OCRv6_det_small.onnx");
/// Latin letters and Chinese signs / Russian and Latin letters
const REC: &[u8] = include_bytes!("../../res/linux/PP-OCRv6_rec_small.onnx"); const ABC: &str = include_str!("../../res/linux/letters.txt");
const RU: &[u8] = include_bytes!("../../res/linux/eslav_PP-OCRv5_rec_mobile.onnx"); const RU_ABC: &str = include_str!("../../res/linux/letters_ru.txt");
/// height of the small picture in which text is looked for; the letters are then read in the full one. 540 misses short words, 720 takes a third longer and finds no more.
const HIGH: f64 = 630.0;
/// A list cut out of a screenshot can be taller than wide, which no screen is. It gets the width of a 16:9 screen, or its text would be too small to find.
fn wide(w: f64, h: f64) -> i32 { (HIGH * if w < h * 1.2 { 16.0 / 9.0 } else { w / h }) as i32 }

pub struct Reader { e: Arc<Eyes>, tongue: Option<Arc<Tongue>>, ru: bool }
pub fn reader(game: &str, tongue: Option<Arc<Tongue>>) -> Result<Reader, String> {
    // the networks stay in memory once: they do not depend on the names, which change with the app's data
    static LAST: Mutex<Option<(bool, Arc<Eyes>)>> = Mutex::new(None); let ru = game == "ru"; let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let e = match l.as_ref() { Some((r, e)) if *r == ru => e.clone(), _ => { let e = Arc::new(if ru { Eyes::new(DET, &[(RU, RU_ABC), (REC, ABC)])? } else { Eyes::new(DET, &[(REC, ABC)])? }); e.warm(2000, 1125, (HIGH * 16.0 / 9.0) as i32); *l = Some((ru, e.clone())); e } };
    Ok(Reader { e, tongue, ru })
}
impl Reader { /// how wide the picture of the screen should be at most
    pub fn width(&self) -> i32 { 2000 }
    pub fn title(&self, s: &str) -> String { self.tongue.as_ref().and_then(|t| t.title(s)).map(String::from).unwrap_or_else(|| s.into()) } }

/// the longest side of a picture that is read
pub fn most() -> i32 { 8000 }

pub fn lines(r: &Reader, s: &Shot) -> Result<Vec<Line>, String> {
    let (w, h) = (s.w as f64, s.h as f64); let r4 = |v: f64| (v * 10000.0).round() / 10000.0;
    // The pieces have a margin around the letters, measured on shop names. The rest of the app counts from the letters themselves, as Windows reports them.
    let line = |p: Piece| { let (x, y, pw, m) = (p.x as f64, p.y as f64, p.w as f64, p.h as f64); let side = (0.23 * m).min(pw / 4.0); Line { s: p.s, x: r4((x + side) / w), y: r4((y + 0.28 * m) / h), w: r4((pw - 2.0 * side) / w), h: r4(0.49 * m / h), ..Default::default() } };
    // a picture this high is the enlarged one of a second look (`achread::live`): it helps only when the text is looked for in a larger picture too
    let k = if s.h > 1650 { 1.5 } else { 1.0 }; let mut v = r.e.read(s, (wide(w, h) as f64 * k) as i32)?.into_iter().map(|v| v.into_iter().map(line).collect::<Vec<_>>()); let first = v.next().unwrap_or_default();
    Ok(match &r.tongue { Some(t) => t.both(first, if r.ru { v.next().unwrap_or_default() } else { vec![] }), None => first })
}
/// A line of small text that always stands in the same place, read there without looking for it. `y` = top of the letters, `x` = how far the line can reach,
/// `mid` = where its middle is. Letters are 0.009 of the height. Gives the line with nothing read yet and what each reader made of it.
fn placed(r: &Reader, s: &Shot, y: f64, x: (f64, f64), mid: (f64, f64)) -> Option<(Line, Vec<String>)> {
    let (w, h) = (s.w as f64, s.h as f64); let x0 = (x.0 * w) as i32; let (y0, y1) = (((y + 0.0015) * h).round() as i32, ((y + 0.0075) * h).round() as i32);
    let col: Vec<f32> = (x0..(x.1 * w) as i32).map(|x| (y0..=y1).map(|y| { let c = s.px(x, y); c.0 * 0.3 + c.1 * 0.59 + c.2 * 0.11 }).fold(0.0, f32::max)).collect();
    let (a, b) = ((mid.0 * w) as usize - x0 as usize, (mid.1 * w) as usize - x0 as usize); let top = col.get(a..b)?.iter().copied().fold(0.0, f32::max); if top < 90.0 { return None; }
    let at = a + col[a..b].iter().position(|c| *c == top)?; let lit = |i: &usize| col[*i] > top * 0.6; let gap = (0.011 * w) as usize;
    let mut l = at; while let Some(i) = (l.saturating_sub(gap)..l).find(lit) { l = i; } let mut e = at; while let Some(i) = (e + 1..(e + 1 + gap).min(col.len())).rev().find(lit) { e = i; }
    let side = 0.0045 * h; let (l, e) = (x0 as f64 + l as f64, x0 as f64 + e as f64 + 1.0); let t = r.e.one(s, [(l - side) as i32, ((y - 0.0045) * h).round() as i32, (e + side).ceil() as i32, ((y + 0.014) * h).round() as i32]).ok()?;
    Some((Line { x: l / w, y, w: (e - l) / w, h: 0.009, ..Default::default() }, t))
}
fn known(r: &Reader, at: &Line, t: &[String]) -> Option<Line> {
    let v = |i: usize| t.get(i).filter(|s| !s.is_empty()).map(|s| Line { s: s.clone(), ..at.clone() }).into_iter().collect::<Vec<_>>();
    let v = match &r.tongue { Some(k) => k.both(v(0), if r.ru { v(1) } else { vec![] }), None => v(0) }; v.into_iter().find(|l| l.s.chars().any(char::is_alphabetic))
}
/// A second look at the hero's name above the portrait. Souvenirs count only when it was read, and on a screen under 900 lines and for names of two Chinese signs it is often not found.
/// On a 16:10 screen the shop's picture stands a little further right.
pub fn name(r: &Reader, s: &Shot) -> Option<Line> {
    let (at, t) = placed(r, s, 0.8525, (0.27, 0.41), (0.312, 0.352))?;
    if let Some(n) = r.tongue.as_ref().filter(|k| k.lang == "zh").and_then(|k| k.hero(t.first()?)) { return Some(Line { s: n.to_uppercase(), raw: t[0].clone(), ..at }); }
    known(r, &at, &t)
}
/// A second look at the stage under the sign at the top ("UP NEXT: STAGE 1-2"): often only pieces of it are found, or nothing.
pub fn stage(r: &Reader, s: &Shot) -> Option<Line> { let (at, t) = placed(r, s, 0.0667, (0.39, 0.61), (0.465, 0.535))?; known(r, &at, &t) }
#[cfg(test)]
mod t { use super::wide;
    #[test] fn a_tall_cut_out_is_not_shrunk() { assert_eq!(wide(1920.0, 1080.0), 1120); assert_eq!(wide(1280.0, 1024.0), 787); assert_eq!(wide(1050.0, 1390.0), 1120); }
}
