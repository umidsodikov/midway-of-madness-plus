//! Where Dota's layout stands on a screen of any shape, and a picture of it in the usual 16:9 shape, which is all the readers know.
//! From Dota's own style files: everything is sized by the height of the screen. The shop, the visitors, the clock and the hero's panel stand
//! around the middle; the portraits and the difficulty keep to the left edge, the chosen hero on the pick screen to the right edge.
use crate::{capture::RECT, shot::Shot, sign};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Dota runs in 16:9 and the picture is stretched over a screen of another shape
static STRETCHED: AtomicBool = AtomicBool::new(false);
/// whether the shop on screen has four columns
static FOUR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn four() -> bool { FOUR.load(std::sync::atomic::Ordering::Relaxed) }
/// from one column of the shop to the next, on a 16:9 screen
const COLUMN: f64 = 302.0 / 1920.0;
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part { /// the menu, where things can be anywhere
    Menu, Pick, Run, Shop }
#[derive(Clone, Copy)]
pub struct Place { pub a: RECT, /// how wide the 16:9 layout is on this screen
    pub full: f64, /// how far the shop stands to the right of its usual place
    pub shop: f64 }

impl Place {
    pub fn of(a: RECT) -> Place { Place::with(a, STRETCHED.load(Relaxed)) }
    pub fn with(a: RECT, stretched: bool) -> Place {
        let (w, h) = ((a.right - a.left) as f64, (a.bottom - a.top) as f64); if stretched { return Place { a, full: w, shop: 0.0 }; }
        // on a 16:10 screen Dota moves the shop: 20 instead of 54 units left of the middle
        let ar = w / h.max(1.0); Place { a, full: h * 16.0 / 9.0, shop: if ar > 1.56 && ar < 1.69 { 34.0 / 1080.0 * h } else { 0.0 } }
    }
    fn w(&self) -> f64 { (self.a.right - self.a.left) as f64 } fn h(&self) -> f64 { (self.a.bottom - self.a.top) as f64 }
    /// the screen has the shape the readers know
    pub fn plain(&self) -> bool { let f = self.h() * 16.0 / 9.0; (self.w() - f).abs() < f * 0.012 }
    /// from the 16:9 layout to the screen: things around the middle, things that keep to the right edge
    pub fn mid(&self, x: f64) -> f64 { self.a.left as f64 + self.w() / 2.0 + (x - 0.5) * self.full }
    pub fn right(&self, x: f64) -> f64 { self.a.right as f64 - (1.0 - x) * self.full }
    /// the row of heroes on the pick screen, over the whole width, when the screen is not 16:9; and how high the screen is
    pub fn row_of_heroes(&self, grab: &dyn Fn(RECT, i32) -> Option<Shot>) -> Option<(Shot, f64)> {
        let h = self.h(); if self.plain() || (self.full - self.w()).abs() < 1.0 || self.full > self.w() { return None; }
        let y = |v: f64| self.a.top + (v * h).round() as i32; let at = crate::iconmatch::ROW_AT; grab(RECT { left: self.a.left, top: y(at.0), right: self.a.right, bottom: y(at.1) }, 0).map(|s| (s, h))
    }
    /// your souvenirs, next to the gold in the lower right corner
    pub fn souvenirs(&self) -> RECT { let (x, y) = (self.full / 1920.0, self.h() / 1080.0); let m = self.a.right as f64 - 350.0 * x; let r = |v: f64| v.round() as i32; let (w, h) = crate::achread::ROW; RECT { left: r(m - w / 2.0 * x).max(self.a.left), top: r(self.a.bottom as f64 - h * y), right: r(m + w / 2.0 * x), bottom: self.a.bottom } }
    /// the strip with the SHOP sign; with a fourth column the shop is wider and the sign stands half a column further out
    pub fn sign(&self, wide: bool) -> RECT { let (h, t) = (self.h(), self.a.top as f64); let m = self.mid(0.5) + self.shop - if wide { COLUMN / 2.0 * self.full } else { 0.0 }; let r = |v: f64| v.round() as i32; let (left, right) = (r(m - 0.657 * 9.0 / 16.0 * self.full), r(m - 0.583 * 9.0 / 16.0 * self.full));
        // on a nearly square screen the sign is cut off: the strip stays on the screen
        let over = (self.a.left - left).max(0); RECT { left: left + over, top: r(t + 0.176 * h), right: right + over, bottom: r(t + 0.407 * h) } }
    /// on 16:10 and narrower the pick screen's player row stands 34 units nearer to the edge
    fn row(&self) -> f64 { if self.full > self.w() * 1.05 { 34.0 / 1080.0 * self.h() } else { 0.0 } }
    /// how far down the plan list starts: on a narrow screen it would cover the augments, so it goes under the offer
    pub fn list(&self) -> f64 { if self.full > self.w() * 1.05 { 0.42 } else { 0.13 } }
    /// Dota's picture as it would be on a 16:9 screen, at most `max` wide. `grab` copies a part of the screen.
    pub fn shot(&self, part: Part, max: i32, grab: &dyn Fn(RECT, i32) -> Option<Shot>) -> Option<Shot> {
        if self.plain() { return grab(self.a, max); } let (w, h) = (self.w(), self.h());
        if part == Part::Menu { return grab(self.a, ((max as f64 * (w / self.full).max(1.0)) as i32).min(crate::ocr::most())); }
        if (self.full - w).abs() < 1.0 { return Some(squeeze(grab(self.a, 0)?, max)); }
        let k = (max as f64 / self.full).min(1.0); let (ow, oh) = ((self.full * k).round() as i32, (h * k).round() as i32); let mut out = Shot { w: ow, h: oh, bgra: [0, 0, 0, 255].repeat((ow * oh) as usize) };
        // what stands around the middle
        let x0 = self.mid(0.0) + if part == Part::Shop { self.shop } else { 0.0 }; let (l, r) = (x0.round().max(self.a.left as f64), (x0 + self.full).round().min(self.a.right as f64)); let mid = RECT { left: l as i32, top: self.a.top, right: r as i32, bottom: self.a.bottom };
        put(&mut out, &grab(mid, max_of(&mid, k))?, ((l - x0) * k).round() as i32);
        // the upper left corner: the players and the difficulty
        let (cw, ch) = if part == Part::Pick { (0.39, 0.075) } else { (0.262, 0.1) }; let c = RECT { left: self.a.left, top: self.a.top, right: self.a.left + (cw * self.full).round() as i32, bottom: self.a.top + (ch * h).round() as i32 };
        let aside = if part == Part::Pick { self.row() * k } else { 0.0 }; put(&mut out, &grab(c, max_of(&c, k))?, aside.round() as i32); Some(out)
    }
}
fn max_of(r: &RECT, k: f64) -> i32 { if k > 0.999 { 0 } else { (((r.right - r.left).max(r.bottom - r.top)) as f64 * k).round() as i32 } }
fn put(out: &mut Shot, s: &Shot, x: i32) { for y in 0..s.h.min(out.h) { let (a, b) = (x.max(0), (x + s.w).min(out.w)); if b <= a { return; } let (o, i) = (((y * out.w + a) * 4) as usize, ((y * s.w + a - x) * 4) as usize); let n = ((b - a) * 4) as usize; out.bgra[o..o + n].copy_from_slice(&s.bgra[i..i + n]); } }
/// a stretched picture back in its own shape: every point is the mean of what it covers
fn squeeze(s: Shot, max: i32) -> Shot {
    let h = if max > 0 { s.h.min(max * 9 / 16) } else { s.h }.max(1); let w = (h * 16 + 8) / 9; let mut out = Shot { w, h, bgra: vec![255; (w * h * 4) as usize] };
    let cut = |i: i32, n: i32, of: i32| { let a = (i as i64 * of as i64 / n as i64) as i32; (a, (((i + 1) as i64 * of as i64 + n as i64 - 1) / n as i64).max(a as i64 + 1).min(of as i64) as i32) }; let xs: Vec<_> = (0..w).map(|x| cut(x, w, s.w)).collect();
    for y in 0..h { let (y0, y1) = cut(y, h, s.h); for (x, (x0, x1)) in xs.iter().enumerate() { let mut t = [0u32; 3]; for yy in y0..y1 { for xx in *x0..*x1 { let o = ((yy * s.w + xx) * 4) as usize; for c in 0..3 { t[c] += s.bgra[o + c] as u32; } } } let n = ((y1 - y0) * (x1 - x0)) as u32; let o = (y as usize * w as usize + x) * 4; for c in 0..3 { out.bgra[o + c] = (t[c] / n) as u8; } } }
    out
}
/// The strip with the SHOP sign. While no shop is known, both ways Dota can fill a screen that is not 16:9 are looked at; the sign tells which it is.
pub fn strip(a: RECT, open: bool, grab: &dyn Fn(RECT, i32) -> Option<Shot>) -> Option<sign::Sig> {
    let was = STRETCHED.load(Relaxed); // one picture with both places the sign can have; the better one counts
    let look = |s: bool| { let p = Place::with(a, s); let (n, w) = (p.sign(false), p.sign(true)); let both = RECT { left: w.left.min(n.left), ..n }; let shot = grab(both, 0)?; let all = (both.right - both.left) as f64;
        let cut = |r: RECT| sign::sig(&shot.part(((r.left - both.left) as f64 / all, 0.0, (r.right - both.left) as f64 / all, 1.0))); let (n, w) = (cut(n), cut(w)); if sign::is(&w) || sign::is(&n) { FOUR.store(sign::sign(&w) < sign::sign(&n), std::sync::atomic::Ordering::Relaxed); } Some(if sign::is(&w) && sign::sign(&w) < sign::sign(&n) { w } else { n }) };
    let now = look(was)?;
    if open || Place::with(a, false).plain() || sign::is(&now) { return Some(now); }
    match look(!was) { Some(o) if sign::is(&o) => { STRETCHED.store(!was, Relaxed); crate::log(if was { "Dota's picture fits the screen" } else { "Dota's picture is stretched over the screen" }); Some(o) } _ => Some(now) }
}

#[cfg(test)]
mod t { use super::*;
    fn r(w: i32, h: i32) -> RECT { RECT { left: 0, top: 0, right: w, bottom: h } }
    /// a made-up screen: every point says where it is
    fn screen(q: RECT, _: i32) -> Option<Shot> { let (w, h) = (q.right - q.left, q.bottom - q.top); Some(Shot { w, h, bgra: (0..h).flat_map(|y| (0..w).flat_map(move |x| { let v = q.left + x; [(v % 251) as u8, (v / 251) as u8, ((q.top + y) % 251) as u8, 255] })).collect() }) }
    fn x_of(s: &Shot, x: i32, y: i32) -> i32 { let o = ((y * s.w + x) * 4) as usize; s.bgra[o] as i32 + s.bgra[o + 1] as i32 * 251 }
    #[test] fn the_middle_stays_the_middle_and_edges_stay_edges() {
        for (w, h) in [(3440, 1440), (2560, 1080), (3840, 1600), (5120, 1440)] { let p = Place::with(r(w, h), false); assert!((p.mid(0.5) - w as f64 / 2.0).abs() < 0.01); assert!((p.right(1.0) - w as f64).abs() < 0.01); assert!((p.mid(1.0) - p.mid(0.0) - h as f64 * 16.0 / 9.0).abs() < 0.01); assert!(!p.plain());
            let s = p.shot(Part::Run, 8000, &screen).unwrap(); assert_eq!((s.w, s.h), ((h as f64 * 16.0 / 9.0).round() as i32, h)); let left = p.mid(0.0).round() as i32;
            assert_eq!(x_of(&s, 10, 20), 10, "the corner comes from the edge"); assert_eq!(x_of(&s, 10, h / 2), left + 10); assert_eq!(x_of(&s, s.w / 2, 20), left + s.w / 2); }
    }
    #[test] fn a_usual_screen_is_taken_as_it_is() { for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160), (1366, 768)] { let p = Place::with(r(w, h), false); assert!(p.plain()); let s = p.shot(Part::Shop, 0, &screen).unwrap(); assert_eq!((s.w, s.h), (w, h)); assert_eq!(p.shop, 0.0); } }
    #[test] fn a_narrow_screen_gets_edges() { let p = Place::with(r(1920, 1200), false); assert!((p.shop - 37.78).abs() < 0.1); let s = p.shot(Part::Run, 8000, &screen).unwrap(); assert_eq!((s.w, s.h), (2133, 1200)); assert_eq!(x_of(&s, 1000, 600), 1000 - (2133 - 1920 + 1) / 2); }
    #[test] fn the_sign_strip_is_never_off_the_screen() { for (w, h) in [(1280, 1024), (1024, 768), (1920, 1200), (2560, 1080), (5120, 1440)] { for wide in [false, true] { let s = Place::with(r(w, h), false).sign(wide); assert!(s.left >= 0 && s.right <= w && s.right > s.left, "{w}x{h}"); } } }
    #[test] fn the_player_row_on_16_10() { let s = Place::with(r(1920, 1200), false).shot(Part::Pick, 8000, &screen).unwrap(); assert_eq!(x_of(&s, 138, 10), 100); }
    #[test] fn a_stretched_picture_gets_its_shape_back() { let p = Place::with(r(3440, 1440), true); assert_eq!(p.full, 3440.0); assert!((p.mid(0.25) - 860.0).abs() < 0.01); let s = p.shot(Part::Shop, 2000, &screen).unwrap(); assert!((s.w as f64 / s.h as f64 - 16.0 / 9.0).abs() < 0.01 && s.w <= 2001); }
}
