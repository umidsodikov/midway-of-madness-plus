//! What is drawn over the game: `layout` turns the view into tiles (no window, no clock), `paint` turns one tile into a picture.
use crate::{capture::Shot, pics};
use mom_core::tongue::{tr, trf};
use serde_json::Value;
use windows::{core::PCWSTR, Win32::{Foundation::*, Graphics::Gdi::*}};

/// colours are 0xAARRGGBB
#[derive(Debug, Clone, PartialEq)]
pub enum Op { Box { x: f32, y: f32, w: f32, h: f32, r: f32, fill: u32, line: u32, lw: f32 }, Text { x: f32, y: f32, w: f32, h: f32, s: String, px: f32, bold: bool, color: u32, mid: bool, lines: usize }, Pic { x: f32, y: f32, w: f32, h: f32, src: String } }
#[derive(Debug, Clone, PartialEq)]
pub struct Tile { pub x: i32, pub y: i32, pub w: i32, pub h: i32, /// belongs to the open shop: gone the moment the shop is
    pub shop: bool, pub ops: Vec<Op> }

const GREEN: u32 = 0xFF4ADE80; const VIOLET: u32 = 0xFFC4A1FF; const AMBER: u32 = 0xFFFBBF24; const GREY: u32 = 0xFF9CA3AF; const INK: u32 = 0xFF0B0F14; const PANEL: u32 = 0xF0141019; const EDGE: u32 = 0xFF6B4FA0; const WHITE: u32 = 0xFFF4F1FA; const SOFT: u32 = 0xFFB9B2C8;

pub fn layout(v: &Value, marks: &[Value], a: RECT, big: bool) -> Vec<Tile> {
    let (aw, ah) = ((a.right - a.left) as f32, (a.bottom - a.top) as f32); let u = ah / 1080.0; let mut out = Vec::new();
    // Dota's layout is built around the middle of the screen in units of its height
    let sx = |x: f64| a.left as f32 + aw / 2.0 + (x as f32 - 0.5) * ah * 16.0 / 9.0; let sy = |y: f64| a.top as f32 + y as f32 * ah; let f = |m: &Value, k: &str| m[k].as_f64().unwrap_or(0.0); let s = |m: &Value, k: &str| m[k].as_str().unwrap_or("").to_string();
    let lang = v["lang"].as_str().unwrap_or("en"); let t_ = |en: &str| tr(lang, en); let tile = |x: f32, y: f32, w: f32, h: f32, shop: bool, ops: Vec<Op>| Tile { x: x.round() as i32, y: y.round() as i32, w: w.ceil() as i32, h: h.ceil() as i32, shop, ops };
    for m in marks {
        let kind = s(m, "kind"); let c = match kind.as_str() { "buy" => GREEN, "pin" => VIOLET, "unsure" => AMBER, _ => GREY }; let t = s(m, "text"); let mut px = if kind == "skip" || kind == "done" { 13.0 } else { 16.0 } * u; let mut ph = px * 1.5;
        // between two columns there is only this much room: longer words get smaller letters
        if matches!(m["at"].as_str(), Some("left" | "right")) { while text_w(&t, px, true) + px * 0.9 > 98.0 * u && px > 11.0 * u { px -= 0.5 * u; } }
        // on a card a longer word goes small into the lower corner, clear of the name and the price
        let inside = !matches!(m["at"].as_str(), Some("left" | "right")); let long = inside && text_w(&t, px, true) + px * 0.9 > 64.0 * u; if long { while text_w(&t, px, true) + px * 0.9 > 64.0 * u && px > 11.0 * u { px -= 0.5 * u; } ph = px * 1.5; }
        let pw = text_w(&t, px, true) + px * 0.9; let (w, h) = (f(m, "w") as f32 * ah * 16.0 / 9.0, f(m, "h") as f32 * ah); let (x0, y0) = (sx(f(m, "x")) - w / 2.0, sy(f(m, "y")) - h / 2.0);
        let frame = kind == "buy"; let fr = |x: f32, y: f32| Op::Box { x: x + 1.5 * u, y: y + 1.5 * u, w: w - 3.0 * u, h: h - 3.0 * u, r: 5.0 * u, fill: 0, line: c, lw: 3.0 * u };
        let pill = |x: f32, y: f32| vec![Op::Box { x, y, w: pw, h: ph, r: ph / 2.0, fill: c, line: INK, lw: 1.5 * u }, Op::Text { x, y, w: pw, h: ph, s: t.clone(), px, bold: true, color: INK, mid: true, lines: 1 }];
        let gap = 3.0 * u; let mut ops = Vec::new();
        match m["at"].as_str().unwrap_or("in") {
            "left" => { let d = pw + gap; if frame { ops.push(fr(d, 0.0)); } ops.extend(pill(0.0, (h - ph) / 2.0)); out.push(tile(x0 - d, y0, w + d, h, true, ops)); }
            "right" => { if frame { ops.push(fr(0.0, 0.0)); } let hh = h.max(ph); ops.extend(pill(w + gap, (hh - ph) / 2.0)); out.push(tile(x0, y0, w + gap + pw, hh, true, ops)); }
            _ => { if frame { ops.push(fr(0.0, 0.0)); } ops.extend(pill(w - pw - 5.0 * u, if long { h - ph - 5.0 * u } else { (h - ph) / 2.0 })); out.push(tile(x0, y0, w, h, true, ops)); }
        }
    }
    let on = |k: &str| v["set"][k] == true;
    // which skill to learn, in the free place left of the hero's portrait
    if on("skill_popup") && v["state"] == "run" && v["skills"]["free"].as_i64().unwrap_or(0) > 0 { if let Some(n) = v["skills"]["next"].as_object() { let n = Value::Object(n.clone()); let (w, h) = (268.0 * u, 74.0 * u);
        let ops = vec![Op::Box { x: 1.0, y: 1.0, w: w - 2.0, h: h - 2.0, r: 8.0 * u, fill: PANEL, line: AMBER, lw: 2.0 * u }, Op::Pic { x: 10.0 * u, y: 10.0 * u, w: 54.0 * u, h: 54.0 * u, src: s(&n, "icon") }, Op::Text { x: 74.0 * u, y: 10.0 * u, w: w - 82.0 * u, h: 18.0 * u, s: t_("Learn"), px: 14.0 * u, bold: false, color: AMBER, mid: false, lines: 1 }, Op::Text { x: 74.0 * u, y: 28.0 * u, w: w - 82.0 * u, h: 40.0 * u, s: s(&n, "name"), px: 17.0 * u, bold: true, color: WHITE, mid: false, lines: 2 }];
        out.push(tile(sx(0.1235), sy(0.905), w, h, false, ops)); } }
    if on("pick_popup") && v["state"] == "pick" { if let Some(b) = v["pick"]["best"].as_array().filter(|b| !b.is_empty()) {
        let (w, rh) = (290.0 * u, 74.0 * u); let h = 40.0 * u + rh * b.len().min(3) as f32 + 6.0 * u; let mut ops = vec![Op::Box { x: 1.0, y: 1.0, w: w - 2.0, h: h - 2.0, r: 8.0 * u, fill: PANEL, line: EDGE, lw: 2.0 * u }, Op::Text { x: 12.0 * u, y: 10.0 * u, w: w - 20.0 * u, h: 24.0 * u, s: t_("Best picks for this team"), px: 16.0 * u, bold: true, color: AMBER, mid: false, lines: 1 }];
        for (i, p) in b.iter().take(3).enumerate() { let y = 40.0 * u + rh * i as f32; ops.push(Op::Pic { x: 12.0 * u, y: y + 6.0 * u, w: 96.0 * u, h: 54.0 * u, src: s(p, "icon") }); ops.push(Op::Text { x: 118.0 * u, y: y + 5.0 * u, w: w - 126.0 * u, h: 22.0 * u, s: s(p, "name"), px: 17.0 * u, bold: true, color: WHITE, mid: false, lines: 1 }); ops.push(Op::Text { x: 118.0 * u, y: y + 27.0 * u, w: w - 126.0 * u, h: 36.0 * u, s: p["why"][0].as_str().unwrap_or("").into(), px: 13.5 * u, bold: false, color: SOFT, mid: false, lines: 2 }); }
        out.push(tile(sx(0.838), sy(0.31), w, h, false, ops)); } }
    if on("reward_pick") { if let Some(o) = v["reward"]["opts"].as_array().filter(|o| !o.is_empty()) { let even = v["reward"]["close"] == true; let p = &o[0]; if p["x"].as_f64().unwrap_or(0.0) > 0.0 {
        let why = if even { t_("All about the same") } else { s(p, "why") }; let w = 250.0 * u; let h = if why.is_empty() { 34.0 * u } else { 62.0 * u };
        let mut ops = vec![Op::Box { x: 1.0, y: 1.0, w: w - 2.0, h: h - 2.0, r: 8.0 * u, fill: PANEL, line: if even { GREY } else { GREEN }, lw: 2.5 * u }, Op::Text { x: 4.0 * u, y: 5.0 * u, w: w - 8.0 * u, h: 24.0 * u, s: if even { t_("Any is fine") } else { t_("TAKE THIS") }, px: 17.0 * u, bold: true, color: if even { GREY } else { GREEN }, mid: true, lines: 1 }];
        if !why.is_empty() && !even { ops.push(Op::Text { x: 8.0 * u, y: 29.0 * u, w: w - 16.0 * u, h: 32.0 * u, s: why, px: 13.0 * u, bold: false, color: WHITE, mid: true, lines: 2 }); }
        out.push(tile(sx(p["x"].as_f64().unwrap_or(0.5)) - w / 2.0, (sy(p["y"].as_f64().unwrap_or(0.4) - 0.125) - h).max(a.top as f32), w, h, false, ops)); } } }
    if on("backstage") && v["shop"] == true { if let Some(l) = v["timer"].as_i64().filter(|l| *l <= 20) { let n = v["plan"]["steps"].as_array().map(|a| a.iter().filter(|x| x["done"] != true && matches!(x["kind"].as_str(), Some("item" | "part" | "finish" | "augment" | "souvenir"))).count()).unwrap_or(0);
        if n > 0 { let (w, h) = (300.0 * u, 34.0 * u); out.push(tile(sx(0.5) - w / 2.0, sy(0.086), w, h, true, vec![Op::Box { x: 1.0, y: 1.0, w: w - 2.0, h: h - 2.0, r: h / 2.0, fill: PANEL, line: AMBER, lw: 2.0 * u }, Op::Text { x: 0.0, y: 0.0, w, h, s: trf(lang, "{l} seconds left, {n} still to buy", &[("l", &l.to_string()), ("n", &n.to_string())]), px: 16.0 * u, bold: true, color: AMBER, mid: true, lines: 1 }])); } } }
    if big && v["state"] == "run" { out.extend(plan_panel(v, sx(0.829), sy(0.13), u).into_iter().map(|(x, y, w, h, o)| tile(x, y, w, h, false, o))); }
    out
}
type Panel = (f32, f32, f32, f32, Vec<Op>);
/// the big overlay: the whole plan while the shop is open, otherwise what is being built
fn plan_panel(v: &Value, x: f32, y: f32, u: f32) -> Option<Panel> {
    let w = 300.0 * u; let rh = 46.0 * u; let mut rows: Vec<(String, String, u32)> = Vec::new(); let g = |m: &Value, k: &str| m[k].as_str().unwrap_or("").to_string();
    let lang = v["lang"].as_str().unwrap_or("en"); let title = if v["shop"] == true && v["plan"]["ready"] == true { for s in v["plan"]["steps"].as_array()?.iter() { let d = s["done"] == true; rows.push((g(s, "icon"), format!("{}{}", if d { "\u{2713} " } else { "" }, g(s, "say")), if d { GREY } else if s["kind"] == "pin" { VIOLET } else if matches!(s["kind"].as_str(), Some("later" | "save")) { AMBER } else { WHITE })); } tr(lang, "This shop") }
        else { let b = &v["building"]; if b.is_null() { return None; } rows.push((g(b, "icon"), trf(lang, "{name}: {g} gold to go", &[("name", &g(b, "name")), ("g", &b["need"].to_string())]), WHITE)); for p in b["parts"].as_array().into_iter().flatten() { let h = p["have"] == true; rows.push((g(p, "icon"), format!("{}{}", if h { "\u{2713} " } else { "" }, g(p, "name")), if h { GREY } else { WHITE })); } tr(lang, "Building") };
    if rows.is_empty() { rows.push((String::new(), tr(lang, "Nothing worth buying here"), SOFT)); }
    let h = 38.0 * u + rh * rows.len() as f32 + 6.0 * u; let mut ops = vec![Op::Box { x: 1.0, y: 1.0, w: w - 2.0, h: h - 2.0, r: 8.0 * u, fill: PANEL, line: EDGE, lw: 2.0 * u }, Op::Text { x: 12.0 * u, y: 8.0 * u, w: w - 20.0 * u, h: 24.0 * u, s: title, px: 16.0 * u, bold: true, color: AMBER, mid: false, lines: 1 }];
    for (i, (ic, t, c)) in rows.into_iter().enumerate() { let yy = 38.0 * u + rh * i as f32; if !ic.is_empty() { ops.push(Op::Pic { x: 10.0 * u, y: yy + 4.0 * u, w: 50.0 * u, h: 36.0 * u, src: ic }); } ops.push(Op::Text { x: 68.0 * u, y: yy + 3.0 * u, w: w - 76.0 * u, h: 40.0 * u, s: t, px: 14.5 * u, bold: false, color: c, mid: false, lines: 2 }); }
    Some((x, y, w, h, ops))
}

// ---- painting: straight BGRA with premultiplied alpha, the way layered windows want it ----
/// Chinese signs are not in Segoe UI; asking for their font keeps Windows from picking a Japanese one
fn cjk(s: &str) -> bool { s.chars().any(|c| ('\u{2e80}'..='\u{ffef}').contains(&c)) }
fn font(px: f32, bold: bool, zh: bool) -> HFONT { let n: Vec<u16> = if zh { "Microsoft YaHei UI\0" } else { "Segoe UI\0" }.encode_utf16().collect(); unsafe { CreateFontW(-(px.round() as i32).max(1), 0, 0, 0, if bold { 700 } else { 500 }, 0, 0, 0, DEFAULT_CHARSET.0 as u32, OUT_TT_PRECIS.0 as u32, CLIP_DEFAULT_PRECIS.0 as u32, ANTIALIASED_QUALITY.0 as u32, 0, PCWSTR(n.as_ptr())) } }
struct Dc(HDC, HFONT, HGDIOBJ);
impl Dc { fn new(px: f32, bold: bool, zh: bool) -> Dc { unsafe { let d = CreateCompatibleDC(None); let f = font(px, bold, zh); let o = SelectObject(d, f); Dc(d, f, o) } } fn w(&self, s: &str) -> f32 { let v: Vec<u16> = s.encode_utf16().collect(); let mut z = SIZE::default(); unsafe { let _ = GetTextExtentPoint32W(self.0, &v, &mut z); } z.cx as f32 } }
impl Drop for Dc { fn drop(&mut self) { unsafe { SelectObject(self.0, self.2); let _ = DeleteObject(self.1); let _ = DeleteDC(self.0); } } }
pub fn text_w(s: &str, px: f32, bold: bool) -> f32 { Dc::new(px, bold, cjk(s)).w(s) }

/// where a line may break: at spaces, and in Chinese after every sign except in front of a closing mark. (a space stood in front, the piece)
fn pieces(s: &str) -> Vec<(bool, String)> {
    let mut v: Vec<(bool, String)> = Vec::new();
    for w in s.split_whitespace() { let mut first = true; let mut last = ' '; for c in w.chars() { let close = "，。：；！？）》」”、".contains(c); if first || ((cjk(&c.to_string()) || cjk(&last.to_string())) && !close && !"（《「“".contains(last)) { v.push((first, c.to_string())); } else { v.last_mut().unwrap().1.push(c); } first = false; last = c; } }
    v
}
struct Canvas { w: i32, h: i32, p: Vec<u8> }
impl Canvas {
    fn mix(&mut self, x: i32, y: i32, c: u32, cov: f32) { if x < 0 || y < 0 || x >= self.w || y >= self.h { return; } let a = (c >> 24) as f32 / 255.0 * cov; if a <= 0.0 { return; } let o = ((y * self.w + x) * 4) as usize; let src = [(c & 255) as f32, (c >> 8 & 255) as f32, (c >> 16 & 255) as f32, 255.0]; for (i, v) in src.iter().enumerate() { self.p[o + i] = (v * a + self.p[o + i] as f32 * (1.0 - a)).round().min(255.0) as u8; } }
    fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: u32, line: u32, lw: f32) {
        let (cx, cy, hw, hh) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0); let r = r.min(hw).min(hh);
        for py in (y - 1.0) as i32..=(y + h + 1.0) as i32 { for px in (x - 1.0) as i32..=(x + w + 1.0) as i32 { let (dx, dy) = (((px as f32 + 0.5 - cx).abs() - hw + r), ((py as f32 + 0.5 - cy).abs() - hh + r)); let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r; let out = (0.5 - d).clamp(0.0, 1.0); if out <= 0.0 { continue; } let inn = (0.5 - d - lw).clamp(0.0, 1.0); if fill >> 24 > 0 { self.mix(px, py, fill, out); } if line >> 24 > 0 && lw > 0.0 { self.mix(px, py, line, out - inn); } } }
    }
    fn text(&mut self, x: f32, y: f32, w: f32, h: f32, s: &str, px: f32, bold: bool, color: u32, mid: bool, lines: usize) {
        let d = Dc::new(px, bold, cjk(s)); let mut v: Vec<String> = Vec::new(); let mut cur = String::new();
        if lines > 1 { for (gap, wd) in pieces(s) { let wd = wd.as_str(); let t = if cur.is_empty() { wd.to_string() } else if gap { format!("{cur} {wd}") } else { format!("{cur}{wd}") }; if cur.is_empty() || d.w(&t) <= w { cur = t; } else { v.push(std::mem::replace(&mut cur, wd.into())); } } if !cur.is_empty() { v.push(cur); } } else { v.push(s.into()); }
        if v.len() > lines { let rest = v[lines - 1..].join(if cjk(s) { "" } else { " " }); v.truncate(lines - 1); v.push(rest); }
        for l in v.iter_mut() { if d.w(l) > w { while !l.is_empty() && d.w(&format!("{}\u{2026}", l.trim_end())) > w { l.pop(); } *l = format!("{}\u{2026}", l.trim_end()); } }
        let (iw, ih) = (w.ceil() as i32, h.ceil() as i32); if iw <= 0 || ih <= 0 { return; }
        unsafe {
            let mut tm = TEXTMETRICW::default(); let _ = GetTextMetricsW(d.0, &mut tm); let lh = tm.tmHeight; let mut bi = BITMAPINFO::default(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: iw, biHeight: -ih, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }; let mut bits = std::ptr::null_mut();
            let Ok(b) = CreateDIBSection(d.0, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else { return }; let o = SelectObject(d.0, b); SetTextColor(d.0, COLORREF(0xFFFFFF)); SetBkColor(d.0, COLORREF(0)); SetBkMode(d.0, TRANSPARENT); let y0 = if mid { (ih - lh * v.len() as i32) / 2 } else { 0 };
            for (i, l) in v.iter().enumerate() { let t: Vec<u16> = l.encode_utf16().collect(); let tx = if mid { (iw - d.w(l) as i32) / 2 } else { 0 }; let _ = TextOutW(d.0, tx, y0 + lh * i as i32, &t); } let _ = GdiFlush();
            let m = std::slice::from_raw_parts(bits as *const u8, (iw * ih * 4) as usize); for yy in 0..ih { for xx in 0..iw { let c = m[((yy * iw + xx) * 4 + 1) as usize]; if c > 0 { self.mix(x.round() as i32 + xx, y.round() as i32 + yy, color, c as f32 / 255.0); } } }
            SelectObject(d.0, o); let _ = DeleteObject(b);
        }
    }
    fn pic(&mut self, x: f32, y: f32, w: f32, h: f32, p: &pics::Pic) {
        // whole picture inside the box, middle; every target pixel is the average of what falls on it
        let k = (w / p.w as f32).min(h / p.h as f32); let (tw, th) = (p.w as f32 * k, p.h as f32 * k); let (x0, y0) = ((x + (w - tw) / 2.0).round() as i32, (y + (h - th) / 2.0).round() as i32);
        for ty in 0..th as i32 { for tx in 0..tw as i32 { let (a0, a1, b0, b1) = ((tx as f32 / k) as i32, (((tx + 1) as f32 / k).ceil() as i32).min(p.w), (ty as f32 / k) as i32, (((ty + 1) as f32 / k).ceil() as i32).min(p.h)); let mut c = [0f32; 4]; let mut n = 0.0; for sy in b0..b1 { for sx in a0..a1 { let o = ((sy * p.w + sx) * 4) as usize; let a = p.rgba[o + 3] as f32; for i in 0..3 { c[i] += p.rgba[o + i] as f32 * a; } c[3] += a; n += 1.0; } }
            if c[3] > 0.0 { let q = |i: usize| (c[i] / c[3]) as u32; self.mix(x0 + tx, y0 + ty, 0xFF000000 | q(0) << 16 | q(1) << 8 | q(2), c[3] / n / 255.0); } } }
    }
}
/// `again` is called when a picture that was still missing has arrived
pub fn paint(t: &Tile, again: fn()) -> Shot {
    let mut c = Canvas { w: t.w, h: t.h, p: vec![0; (t.w * t.h * 4).max(0) as usize] };
    for o in &t.ops { match o { Op::Box { x, y, w, h, r, fill, line, lw } => c.rrect(*x, *y, *w, *h, *r, *fill, *line, *lw), Op::Text { x, y, w, h, s, px, bold, color, mid, lines } => c.text(*x, *y, *w, *h, s, *px, *bold, *color, *mid, *lines), Op::Pic { x, y, w, h, src } => if let Some(p) = pics::pic(src, again) { c.pic(*x, *y, *w, *h, &p); } } }
    Shot { w: c.w, h: c.h, bgra: c.p }
}
/// tiles put on top of a screenshot, for looking at them without the game
pub fn over(img: &mut image::RgbaImage, tiles: &[Tile]) {
    for t in tiles { let s = paint(t, || {}); for y in 0..s.h { for x in 0..s.w { let (gx, gy) = (t.x + x, t.y + y); if gx < 0 || gy < 0 || gx >= img.width() as i32 || gy >= img.height() as i32 { continue; } let o = ((y * s.w + x) * 4) as usize; let a = s.bgra[o + 3] as u32; if a == 0 { continue; } let p = img.get_pixel_mut(gx as u32, gy as u32); for i in 0..3 { p[i] = (s.bgra[o + 2 - i] as u32 + p[i] as u32 * (255 - a) / 255).min(255) as u8; } } } }
}
