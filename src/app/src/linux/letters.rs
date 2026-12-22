//! Letters for the marks and pop-ups: how wide a text is, and which pixels it covers. The font is inside the program; only Chinese signs come from the system.
use ab_glyph::{Font, FontRef, FontVec, GlyphId, PxScale, ScaleFont, point};
use std::sync::OnceLock;

fn own() -> &'static [FontRef<'static>; 3] { static F: OnceLock<[FontRef<'static>; 3]> = OnceLock::new(); F.get_or_init(|| [&include_bytes!("../../res/linux/NotoSans-Regular.ttf")[..], &include_bytes!("../../res/linux/NotoSans-Bold.ttf")[..], &include_bytes!("../../res/linux/NotoSansSymbols2.ttf")[..]].map(|b| FontRef::try_from_slice(b).expect("font"))) }
/// the system's font for Simplified Chinese (normal, bold)
fn zh(bold: bool) -> Option<&'static FontVec> {
    static F: OnceLock<[Option<FontVec>; 2]> = OnceLock::new();
    F.get_or_init(|| ["medium", "bold"].map(|w| { let o = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}", &format!("sans:lang=zh-cn:weight={w}")]).output().ok()?; let t = String::from_utf8(o.stdout).ok()?; let (f, i) = t.split_once('\n')?;
        let f = FontVec::try_from_vec_and_index(std::fs::read(f).ok()?, i.trim().parse::<u32>().ok()? & 0xFFFF).ok()?; if f.glyph_id('的').0 == 0 { crate::log("no Chinese font found; please install Noto Sans CJK"); return None; } Some(f) }))[bold as usize].as_ref()
}
/// a font at one size
struct Sized { f: &'static dyn Glyphs, k: f32 }
trait Glyphs: Sync { fn id(&self, c: char) -> GlyphId; fn adv(&self, g: GlyphId, px: f32) -> f32; fn draw(&self, g: GlyphId, px: f32, x: f32, y: f32, o: &mut dyn FnMut(i32, i32, f32)); }
/// `px` is the height of the letters' square, the way Windows counts it
fn scale(f: &impl Font, px: f32) -> PxScale { PxScale::from(px * f.height_unscaled() / f.units_per_em().unwrap_or(1000.0)) }
impl<F: Font + Sync> Glyphs for F {
    fn id(&self, c: char) -> GlyphId { self.glyph_id(c) }
    fn adv(&self, g: GlyphId, px: f32) -> f32 { self.as_scaled(scale(self, px)).h_advance(g) }
    fn draw(&self, g: GlyphId, px: f32, x: f32, y: f32, o: &mut dyn FnMut(i32, i32, f32)) { if let Some(l) = self.outline_glyph(g.with_scale_and_position(scale(self, px), point(x, y))) { let b = l.px_bounds(); l.draw(|a, c, v| o(b.min.x as i32 + a as i32, b.min.y as i32 + c as i32, v)); } }
}
pub struct Face { v: Vec<Sized>, px: f32 }
impl Face {
    pub fn new(px: f32, bold: bool, cjk: bool) -> Face {
        let o = own(); let px = px.round().max(1.0); let main = Sized { f: &o[bold as usize], k: 1.0 }; let mut v = vec![main, Sized { f: &o[2], k: 0.9 }]; if cjk { if let Some(z) = zh(bold) { v.insert(1, Sized { f: z, k: 1.0 }); } } Face { v, px }
    }
    /// the first font that knows the letter
    fn of(&self, c: char) -> (&Sized, GlyphId) { self.v.iter().map(|s| (s, s.f.id(c))).find(|g| g.1.0 != 0).unwrap_or((&self.v[0], GlyphId(0))) }
    pub fn w(&self, s: &str) -> f32 { s.chars().map(|c| { let (f, g) = self.of(c); f.f.adv(g, self.px * f.k) }).sum::<f32>().ceil() }
    /// height of a line, and where the letters stand in it
    pub fn line(&self) -> i32 { (self.px * 1.33).round() as i32 }
    /// how much of every pixel of a w x h picture is covered (0 to 255) by these texts: (left, top, text)
    pub fn cover(&self, w: i32, h: i32, t: &[(i32, i32, &str)]) -> Vec<u8> {
        let mut out = vec![0u8; (w * h) as usize];
        for (x, y, s) in t { let (mut x, base) = (*x as f32, *y as f32 + (self.px * 1.05).round()); for c in s.chars() { let (f, g) = self.of(c); let px = self.px * f.k; f.f.draw(g, px, x, base, &mut |a, b, v| if a >= 0 && b >= 0 && a < w && b < h { let o = &mut out[(b * w + a) as usize]; *o = o.saturating_add((v * 255.0) as u8); }); x += f.f.adv(g, px); } }
        out
    }
}
#[cfg(test)]
mod t { use super::*;
    /// every sign the app's own texts use must be in the fonts that come with it
    #[test] fn all_signs_are_there() { let f = Face::new(16.0, true, false); let t = include_str!("../../../core/data/phrases.json"); let mut miss: Vec<char> = t.chars().filter(|c| !c.is_control() && !('\u{2e80}'..='\u{ffef}').contains(c) && f.of(*c).1.0 == 0).collect(); miss.extend("\u{2713}\u{2026}\u{2605}".chars().filter(|c| f.of(*c).1.0 == 0)); miss.sort(); miss.dedup(); assert!(miss.is_empty(), "{miss:?}"); }
    #[test] fn width_is_sensible() { let f = Face::new(16.0, true, false); let w = f.w("BUY 1"); assert!(w > 35.0 && w < 60.0, "{w}"); }
}
