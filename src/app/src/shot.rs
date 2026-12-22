//! A picture in memory: blue, green, red, alpha, line by line.
pub struct Shot { pub w: i32, pub h: i32, pub bgra: Vec<u8> }
impl Shot {
    /// a part of the picture; the sides are fractions of it
    pub fn part(&self, p: (f64, f64, f64, f64)) -> Shot {
        let (x, y) = ((p.0 * self.w as f64) as i32, (p.1 * self.h as f64) as i32); let (w, h) = (((p.2 - p.0) * self.w as f64) as i32, ((p.3 - p.1) * self.h as f64) as i32);
        Shot { w, h, bgra: (y..y + h).flat_map(|y| { let o = ((y * self.w + x) * 4) as usize; self.bgra[o..o + w as usize * 4].iter().copied() }).collect() }
    }
    /// the same picture in another size, with soft edges
    pub fn sized(&self, k: f64) -> Shot {
        let (w, h) = ((self.w as f64 * k).round() as i32, (self.h as f64 * k).round() as i32); let mut out = vec![255u8; (w * h * 4) as usize];
        let at = |v: i32, n: i32| { let p = ((v as f64 + 0.5) / k - 0.5).clamp(0.0, (n - 1) as f64); let i = p as i32; (i as usize, (i + 1).min(n - 1) as usize, ((p - i as f64) * 256.0) as u32) }; let xs: Vec<_> = (0..w).map(|x| at(x, self.w)).collect(); let row = self.w as usize * 4;
        for (y, line) in out.chunks_exact_mut(w as usize * 4).enumerate() { let (y0, y1, fy) = at(y as i32, self.h); let (a, b) = (&self.bgra[y0 * row..(y0 + 1) * row], &self.bgra[y1 * row..(y1 + 1) * row]);
            for (p, (x0, x1, fx)) in line.chunks_exact_mut(4).zip(&xs) { for c in 0..3 { let g = |r: &[u8]| r[x0 * 4 + c] as u32 * (256 - fx) + r[x1 * 4 + c] as u32 * fx; p[c] = ((g(a) * (256 - fy) + g(b) * fy) >> 16) as u8; } } }
        Shot { w, h, bgra: out }
    }
    #[inline] pub fn px(&self, x: i32, y: i32) -> (f32, f32, f32) { let o = ((y.clamp(0, self.h - 1) * self.w + x.clamp(0, self.w - 1)) * 4) as usize; (self.bgra[o + 2] as f32, self.bgra[o + 1] as f32, self.bgra[o] as f32) }
    /// a saved screenshot, scaled the way `grab` scales the screen; `cut` = Dota's part (x, width)
    pub fn open(path: &str, cut: Option<(u32, u32)>, max: i32) -> Option<Shot> {
        let img = image::open(path).ok()?.to_rgba8(); let (cx, sw) = cut.map(|(x, w)| (x, w.min(img.width().saturating_sub(x)))).unwrap_or((0, img.width())); let sh = img.height();
        let k = if max > 0 { (max as f64 / sw.max(sh) as f64).min(1.0) } else { 1.0 }; let (w, h) = ((sw as f64 * k).round() as i32, (sh as f64 * k).round() as i32); let mut bgra = vec![255u8; (w * h * 4) as usize];
        for y in 0..h { for x in 0..w { let (x0, x1, y0, y1) = ((x as f64 / k) as u32, ((x + 1) as f64 / k).ceil() as u32, (y as f64 / k) as u32, ((y + 1) as f64 / k).ceil() as u32); let mut s = [0u32; 3]; let mut n = 0;
            for yy in y0..y1.min(sh) { for xx in x0..x1.min(sw) { let p = img.get_pixel(cx + xx, yy); for c in 0..3 { s[c] += p[c] as u32; } n += 1; } } let o = ((y * w + x) * 4) as usize; for c in 0..3 { bgra[o + 2 - c] = (s[c] / n.max(1)) as u8; } } }
        Some(Shot { w, h, bgra })
    }
}
