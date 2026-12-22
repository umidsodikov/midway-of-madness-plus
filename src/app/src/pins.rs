//! The round pin buttons of a shop, found by their colour.
use crate::shot::Shot;
use mom_core::{read::*, text::norm};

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
