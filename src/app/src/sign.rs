//! Is the shop on screen? A small strip with the SHOP sign is looked at about 30 times a second, so that marks go the moment the shop does.
use crate::shot::Shot;
const SIGN_REF: [f32; 192] = [-20.6,-28.0,-25.8,-29.2,-27.7,-24.4,-23.5,-28.7,-22.9,-21.8,46.7,112.4,81.2,-24.6,-23.4,-28.7,-21.8,-20.8,67.0,67.8,-17.2,-21.9,-23.5,-30.6,-21.1,-20.6,-16.9,61.6,68.5,-26.4,-22.8,-31.2,-19.0,-18.3,26.0,27.8,59.2,-26.1,-23.6,-31.6,-18.8,-17.8,-13.9,-5.0,-21.6,-22.7,-23.9,-29.0,-17.7,11.6,55.8,-27.0,43.6,13.0,-25.7,-29.4,-15.1,11.5,86.7,-23.5,86.5,20.5,-23.9,-29.2,-17.5,9.9,96.2,64.3,96.3,3.3,-25.6,-31.6,-17.5,2.3,54.3,-27.3,54.8,-1.7,-24.9,-30.3,-17.9,7.6,52.0,-21.9,44.9,12.9,-23.9,-31.1,-18.7,-18.5,-20.5,-20.2,-26.6,-23.6,-23.5,-31.0,-21.9,-10.0,74.0,87.5,80.1,2.3,-23.7,-28.6,-22.0,64.3,38.6,-19.2,37.3,97.7,-25.2,-28.6,-20.6,71.8,5.5,-21.7,-28.1,99.8,-27.5,-30.2,-21.1,28.6,55.1,-3.9,21.8,32.7,-25.3,-29.2,-17.6,-22.1,7.3,16.9,4.9,-24.6,-23.3,-28.5,-18.9,-21.7,14.5,19.1,-27.3,-22.3,-24.2,-28.8,-17.9,-20.2,89.7,72.1,116.9,-16.5,-25.9,-29.1,-19.1,-19.8,76.9,2.4,92.8,-1.9,-24.2,-31.3,-20.2,-18.2,60.9,46.4,9.0,-24.4,-24.4,-29.8,-19.4,-17.9,42.3,11.3,-22.2,-22.6,-25.8,-30.2,-20.2,-10.2,-1.1,-9.7,-23.5,-10.6,-15.6,-27.9,-20.7,-33.3,-13.7,-18.8,3.5,-38.8,-30.5,-28.1];
/// shop screenshots: 0 to 1, everything else seen: 30 and more
const SIGN_MAX: f32 = 12.0;
/// the picture of the strip changed this much since the shop was last read: something else is there now
const CHANGE: f32 = 18.0;
pub type Sig = [f32; 192];

/// 8 x 24 grey values, overall brightness taken out
pub fn sig(s: &Shot) -> Sig {
    let mut v = [0f32; 192]; for j in 0..24 { for i in 0..8 { let mut t = 0.0; for dy in 0..4 { for dx in 0..4 { let (r, g, b) = s.px(((i as f64 + (dx as f64 + 0.5) / 4.0) / 8.0 * s.w as f64) as i32, ((j as f64 + (dy as f64 + 0.5) / 4.0) / 24.0 * s.h as f64) as i32); t += (r + g + b) / 3.0; } } v[j * 8 + i] = t / 16.0; } }
    let m = v.iter().sum::<f32>() / 192.0; for x in v.iter_mut() { *x -= m; } v
}
pub fn dist(a: &Sig, b: &Sig) -> f32 { a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / 192.0 }
pub fn sign(s: &Sig) -> f32 { dist(s, &SIGN_REF) }
pub fn is(s: &Sig) -> bool { sign(s) < SIGN_MAX }

/// decides from strips and text reads whether the shop is open. No screen and no clock in here.
#[derive(Default)]
pub struct Watch { /// the sign and the text agreed on an open shop once: the sign can be trusted on this screen
    pub trusted: bool, pub open: bool, learned: Option<Sig>, off: u32, /// text of a shop, but no sign: how often in a row
    lost: u32 }
impl Watch {
    /// a new strip. Some(false) = the shop just went away, Some(true) = it just came up
    pub fn strip(&mut self, s: &Sig) -> Option<bool> {
        let up = sign(s) < SIGN_MAX;
        let here = if self.trusted || up { up } else { self.learned.as_ref().is_some_and(|l| dist(s, l) < CHANGE) };
        if here { self.off = 0; if !self.open && (up || self.learned.is_some()) { self.open = true; return Some(true); } None }
        else { self.off += 1; if self.open && self.off >= 2 { self.open = false; return Some(false); } None }
    }
    /// what a full text read said about a picture taken when the watch said `then`
    pub fn text(&mut self, shop: bool, strip: &Sig) -> Option<bool> {
        if shop && sign(strip) < SIGN_MAX { self.trusted = true; }
        // the sign was found before, but this shop has it somewhere else
        if shop && !self.open && self.trusted { self.lost += 1; if self.lost >= 2 { self.trusted = false; } } else { self.lost = 0; }
        if shop && !self.trusted && !self.open { self.open = true; self.off = 0; self.learned = Some(*strip); return Some(true); }
        if !shop && self.open && !self.trusted && self.learned.is_some() { self.open = false; self.learned = None; return Some(false); }
        None
    }
}
#[cfg(test)]
mod t {
    use super::*;
    fn flat(v: f32) -> Sig { let mut s = [v; 192]; for i in 0..96 { s[i] = -v; } s }
    #[test] fn known_sign_opens_and_closes_within_two_looks() { let mut w = Watch::default(); assert_eq!(w.strip(&SIGN_REF), Some(true)); w.text(true, &SIGN_REF); assert!(w.trusted); assert_eq!(w.strip(&flat(40.0)), None); assert_eq!(w.strip(&flat(40.0)), Some(false)); }
    #[test] fn a_shop_with_its_sign_elsewhere_opens_at_the_second_look() { let mut w = Watch::default(); w.strip(&SIGN_REF); w.text(true, &SIGN_REF); let a = flat(40.0); w.strip(&a); w.strip(&a); assert!(!w.open); assert_eq!(w.text(true, &a), None); assert_eq!(w.text(true, &a), Some(true)); w.strip(&a); assert!(w.open); }
    #[test] fn unknown_screen_learns_the_strip() { let mut w = Watch::default(); let a = flat(40.0); assert_eq!(w.strip(&a), None); assert_eq!(w.text(true, &a), Some(true)); assert_eq!(w.strip(&a), None); let b = flat(-40.0); w.strip(&b); assert_eq!(w.strip(&b), Some(false)); assert_eq!(w.strip(&a), Some(true)); }
}
