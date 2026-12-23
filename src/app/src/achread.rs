//! Reads achievements from Dota's Achievements screen.
//! Reads the achievement tooltips of the event's own Achievements screen. Steam keeps no Dota achievements, but Dota
// shows them: hold the mouse over "Collect every souvenir" and the tooltip lists every souvenir, the earned ones in colour and
// the rest dark grey. Sizes come from the tooltip's own style file (in pixels of a 1080-high screen): 12 px side padding,
// heroes 40 x 40, antiques 44 x 32, souvenirs a 36 px circle in a 48 px frame, 2 px margin around each.
use crate::capture::Shot;
use mom_core::read::Line;
use std::sync::{atomic::{AtomicBool, Ordering}, OnceLock};

const N: usize = 6;
const LEN: usize = N * N * 3;
struct Ref { id: String, col: Vec<f32>, lum: Vec<f32>, mean: f32 }
#[derive(Clone, Copy, PartialEq)]
enum Kind { Hero, Antique, Souvenir }
static REFS: [OnceLock<Vec<Ref>>; 3] = [const { OnceLock::new() }; 3];
static LOADING: AtomicBool = AtomicBool::new(false);
const BG: (f32, f32, f32) = (24.0, 29.0, 32.0);   // the tooltip's background, #181d20

/// part of the picture that is compared: the middle, so frames, borders and round corners stay out
fn inner(k: Kind) -> (f64, f64) { match k { Kind::Hero => (0.08, 0.92), Kind::Antique => (0.08, 0.92), Kind::Souvenir => (0.17, 0.83) } }
fn sample(k: Kind, px: impl Fn(f64, f64) -> (f32, f32, f32)) -> Vec<f32> {
    let (a, b) = inner(k); let mut f = vec![0f32; LEN];
    for gy in 0..N { for gx in 0..N { let i = (gy * N + gx) * 3;
        for sy in 0..4 { for sx in 0..4 {
            let u = a + (b - a) * (gx as f64 + (sx as f64 + 0.5) / 4.0) / N as f64;
            let v = a + (b - a) * (gy as f64 + (sy as f64 + 0.5) / 4.0) / N as f64;
            let (r, g, bl) = px(u, v); f[i] += r / 16.0; f[i + 1] += g / 16.0; f[i + 2] += bl / 16.0;
        } } } }
    f
}
fn norm(v: &[f32]) -> Vec<f32> {
    let m = v.iter().sum::<f32>() / v.len() as f32;
    let sd = (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32).sqrt().max(0.5);
    v.iter().map(|x| (x - m) / sd).collect()
}
fn luma(v: &[f32]) -> Vec<f32> { v.chunks_exact(3).map(|c| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]).collect() }
fn mean(v: &[f32]) -> f32 { v.iter().sum::<f32>() / v.len() as f32 }
fn chroma(v: &[f32]) -> f32 { v.chunks_exact(3).map(|c| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])).sum::<f32>() / (v.len() / 3) as f32 }
fn dist(a: &[f32], b: &[f32]) -> f32 { a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32 }

fn picture(file: &str, url: &str) -> Option<image::RgbaImage> {
    let dir = crate::data_dir().join("icons"); let _ = std::fs::create_dir_all(&dir);
    let f = dir.join(file);
    crate::pics::get(&f, url).and_then(|b| image::load_from_memory(&b).ok()).map(|i| i.to_rgba8())
}
fn load(k: Kind) -> Vec<Ref> {
    let js = |f: &str| std::fs::read_to_string(crate::data_dir().join(f)).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or_default();
    let man = js("icons_manifest.json");
    let mut src: Vec<(String, String, String)> = Vec::new();   // id, file in data/icons, address
    let wiki = |id: &str, rel: &str| (id.to_string(), rel.trim_start_matches("icons/").replace(['/', '\\'], "_"), format!("{}{}", crate::iconmatch::ICON_BASE, rel));
    match k {
        Kind::Hero => for h in crate::iconmatch::POOL { src.push((format!("npc_dota_hero_{}", h), format!("heroicon_{}.png", h), format!("https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes/icons/{}.png", h))); },
        Kind::Antique => { let items = js("items.json"); for i in items.as_array().into_iter().flatten() {
            // the lower Necronomicons are parts, and Vambrace is listed with the antiques although its category says otherwise
            let id = i["id"].as_str().unwrap_or(""); if (i["category"] != "antique" && id != "item_dc_vambrace") || ["item_necronomicon", "item_necronomicon_2", "item_necronomicon_3"].contains(&id) { continue; }
            { if let Some(rel) = man["items"][id].as_str() { src.push(wiki(id, rel)); } } } }
        Kind::Souvenir => for (id, rel) in man["souvenirs"].as_object().into_iter().flatten() { if let Some(rel) = rel.as_str() { src.push(wiki(id, rel)); } },
    }
    src.iter().filter_map(|(id, file, url)| {
        let img = picture(file, url)?; let (w, h) = (img.width() as f64, img.height() as f64);
        let raw = sample(k, |u, v| { let p = img.get_pixel(((u * w) as u32).min(img.width() - 1), ((v * h) as u32).min(img.height() - 1)); let a = p[3] as f32 / 255.0;
            (p[0] as f32 * a + BG.0 * (1.0 - a), p[1] as f32 * a + BG.1 * (1.0 - a), p[2] as f32 * a + BG.2 * (1.0 - a)) });
        let l = luma(&raw); Some(Ref { id: id.clone(), col: norm(&raw), lum: norm(&l), mean: mean(&l) })
    }).collect()
}
fn refs(k: Kind) -> Option<&'static Vec<Ref>> {
    let c = &REFS[k as usize];
    if c.get().is_none() && !LOADING.swap(true, Ordering::Relaxed) {
        std::thread::spawn(move || { let v = load(k); crate::log(&format!("achievement reader: {} pictures ready", v.len())); let _ = REFS[k as usize].set(v); LOADING.store(false, Ordering::Relaxed); });
    }
    c.get()
}
pub fn warm_blocking() { for k in [Kind::Hero, Kind::Antique, Kind::Souvenir] { let _ = REFS[k as usize].set(load(k)); } }

/// "Progress 58 / 186" -> (58, 186)
fn progress(s: &str) -> Option<(i64, i64)> {
    let t = s.trim(); if !t.to_lowercase().starts_with("progress") { return None; }
    let (a, b) = t[8..].split_once('/')?;
    let num = |x: &str| { let d: String = x.chars().filter_map(|c| match c { 'O' | 'o' => Some('0'), 'l' | 'I' | '|' => Some('1'), c if c.is_ascii_digit() => Some(c), _ => None }).collect(); d.parse::<i64>().ok() };
    let (a, b) = (num(a)?, num(b)?); if b > 0 { Some((a, b)) } else { None }
}

struct Grid { ids: Vec<(String, bool)>, d: f32, loose: usize }
fn read_grid(s: &Shot, k: Kind, left: f64, top: f64, u: f64) -> Option<Grid> {
    let r = refs(k)?; if r.is_empty() { return None; }
    let (w, h, ox, sx, sy) = match k { Kind::Hero => (40.0, 40.0, 2.0, 44.0, 44.0), Kind::Antique => (44.0, 32.0, 2.0, 48.0, 36.0), Kind::Souvenir => (36.0, 36.0, 8.0, 52.0, 52.0) };
    let cell = |c: usize, row: usize, dx: f64, dy: f64| -> Option<Vec<f32>> {
        let (x0, y0) = (left + (ox + c as f64 * sx + dx) * u, top + (ox + row as f64 * sy + dy) * u);
        if x0 < 0.0 || y0 < 0.0 || x0 + w * u >= s.w as f64 || y0 + h * u >= s.h as f64 { return None; }
        Some(sample(k, |a, b| { let o = (((y0 + b * h * u) as i32 * s.w + (x0 + a * w * u) as i32) * 4) as usize; (s.bgra[o + 2] as f32, s.bgra[o + 1] as f32, s.bgra[o] as f32) }))
    };
    let empty = |f: &[f32]| f.chunks_exact(3).map(|c| (c[0] - BG.0).abs().max((c[1] - BG.1).abs()).max((c[2] - BG.2).abs())).fold(0f32, f32::max) < 9.0;
    // best picture, its distance and the runner-up's; a grey cell is compared without colour
    let find = |f: &[f32]| { let l = luma(f); let grey = chroma(f) < 7.0; let (fc, fl) = (norm(f), norm(&l));
        let mut b = (f32::MAX, 0usize); let mut b2 = (f32::MAX, 0usize);
        for (i, q) in r.iter().enumerate() { let d = if grey { dist(&fl, &q.lum) } else { dist(&fc, &q.col) }; if d < b.0 { b2 = b; b = (d, i); } else if d < b2.0 { b2 = (d, i); } }
        (b.0, b.1, b2.0, b2.1, mean(&l) / r[b.1].mean.max(1.0), grey) };
    let cols = (676.0 / sx).floor() as usize;
    // line the grid up on the first row: text boxes are a pixel or two off
    let mut best = (f32::MAX, 0.0, 0.0);
    for iy in -4..=4 { for ix in -4..=4 { let (dx, dy) = (ix as f64, iy as f64);
        let mut t = 0.0; let mut n = 0.0; for c in 0..6 { match cell(c, 0, dx, dy) { Some(f) if !empty(&f) => { t += find(&f).0; n += 1.0; } _ => {} } }
        if n >= 3.0 && t / n < best.0 { best = (t / n, dx, dy); } } }
    if best.0 > 0.6 { return None; }
    let (dx, dy) = (best.1, best.2);
    // the last column can wrap when the row fits exactly (13 souvenirs = 676 px)
    let cols = match cell(cols - 1, 0, dx, dy) { Some(f) if !empty(&f) && find(&f).0 < 0.6 => cols, _ => cols - 1 };
    // row by row until a row has no known picture; a cell that can't be told stays out, it doesn't end the list
    let mut raw: Vec<(usize, usize, f32, bool)> = Vec::new(); let mut loose = 0;   // picture, runner-up, runner-up's lead, earned
    let mut sum = 0.0;
    for row in 0..40 { let (mut good, mut bad) = (Vec::new(), 0);
        for c in 0..cols { match cell(c, row, dx, dy) { Some(f) if !empty(&f) => { let (d, i, d2, i2, ratio, grey) = find(&f); if d > 0.6 { bad += 1; } else { good.push((i, i2, d2 - d, !(ratio < 0.68 && grey))); sum += d; } } _ => {} } }
        if good.is_empty() { break; }
        if bad > good.len() * 2 { break; }   // below the list: other things on the screen
        loose += good.iter().filter(|g| g.2 < 0.04).count(); raw.extend(good);
    }
    if raw.is_empty() { return None; }
    // two souvenirs share one picture: the second one found is the other of the pair; when only one of them is earned, neither is claimed
    let mut g = Grid { ids: Vec::new(), d: sum / raw.len() as f32, loose };
    let mut seen: std::collections::HashMap<usize, usize> = Default::default(); let mut drop = std::collections::HashSet::new();
    for (i, i2, lead, on) in raw { let mut id = i;
        if let Some(&at) = seen.get(&i) { if lead > 0.02 || seen.contains_key(&i2) { drop.insert(at); continue; } id = i2; if g.ids[at].1 != on { drop.insert(at); drop.insert(g.ids.len()); } }
        seen.insert(id, g.ids.len()); g.ids.push((r[id].id.clone(), on));
    }
    let mut n = 0; g.ids.retain(|_| { n += 1; !drop.contains(&(n - 1)) });
    Some(g)
}

/// The row under SOUVENIRS next to your gold: every souvenir of the selected hero, 44 apart, four in a line, the lines 72 apart and the last one at the
/// bottom (Dota's own style file, on a screen 1080 high). `s` is the cut from `Place::souvenirs`. Every cell: (picture, distance, runner-up, its lead).
pub fn row_raw(s: &Shot) -> Vec<(String, f32, String, f32)> {
    let Some(r) = refs(Kind::Souvenir) else { return vec![] }; if r.len() < 2 { return vec![]; } let (kx, ky) = (s.w as f64 / ROW.0, s.h as f64 / ROW.1);
    let cell = |x: f64, y: f64| { let mut best = (String::new(), f32::MAX, String::new(), 0.0);
        for dy in [-2.0, 0.0, 2.0] { for dx in [-2.0, 0.0, 2.0] {
            let f = norm(&sample(Kind::Souvenir, |a, b| s.px(((x + dx + (a - 0.5) * 48.0) * kx) as i32, ((y + dy + (b - 0.5) * 48.0) * ky) as i32)));
            let (mut b, mut b2) = ((f32::MAX, 0usize), (f32::MAX, 0usize)); for (i, q) in r.iter().enumerate() { let d = dist(&f, &q.col); if d < b.0 { b2 = b; b = (d, i); } else if d < b2.0 { b2 = (d, i); } }
            if b.0 < best.1 { best = (r[b.1].id.clone(), b.0, r[b2.1].id.clone(), b2.0 - b.0); } } } best };
    // the row is centred: with one more souvenir all of them move, so the longest row where every cell is a known picture is the right one
    for n in (1..=12usize).rev() { let lines = n.div_ceil(4); let first = ROW.0 / 2.0 - (n.min(4) - 1) as f64 * 22.0; let mut out = Vec::new();
        for i in 0..n { let c = cell(first + (i % 4) as f64 * 44.0, ROW.1 - 46.0 - (lines - 1 - i / 4) as f64 * 72.0); if c.1 > KNOWN || (c.3 > 0.005 && c.3 < 0.12) { break; } out.push(c); } if out.len() == n { return out; } }
    vec![]
}
/// how wide and high the cut is, and how far off a cell can be from its picture
pub const ROW: (f64, f64) = (260.0, 230.0); const KNOWN: f32 = 0.38;
/// the souvenirs in that row; "a|b" when two of them share one picture
pub fn row(s: &Shot) -> Vec<String> { row_raw(s).into_iter().map(|c| if c.3 <= 0.005 { format!("{}|{}", c.0, c.2) } else { c.0 }).collect() }

/// (title, done, of, what is done, what is open)
pub type Seen = (String, i64, i64, Vec<String>, Vec<String>);
/// every "Progress n / m" on the screen with its title; the list tooltips also give what is in them
pub fn scan(s: &Shot, lines: &[Line], r: &crate::ocr::Reader) -> Vec<Seen> {
    let (w, h) = (s.w as f64, s.h as f64); let u = h / 1080.0;
    let mut out = Vec::new();
    for p in lines { let Some((n, m)) = progress(&p.s) else { continue };
        let (px, py) = (p.x * w, p.y * h);
        let mut t: Vec<&Line> = lines.iter().filter(|l| (l.x * w - px).abs() < 8.0 * u && l.y * h < py - 4.0 * u && l.y * h > py - 66.0 * u).collect();
        t.sort_by(|a, b| a.y.total_cmp(&b.y));
        let title = t.iter().map(|l| if l.raw.is_empty() { l.s.trim() } else { l.raw.trim() }).collect::<Vec<_>>().join(" "); let title = r.title(&title); let tl = title.to_lowercase();
        if title.is_empty() { continue; }
        let kind = if tl.contains("every hero") && !tl.contains("unlock") { Some(Kind::Hero) } else if tl.contains("different antique") { Some(Kind::Antique) } else if tl.contains("every souvenir") { Some(Kind::Souvenir) } else { None };
        let (mut done, mut todo) = (vec![], vec![]);
        // the list starts 24.5 px under the middle of the progress line
        if let Some(k) = kind { if let Some(g) = read_grid(s, k, px - 1.0 * u, py + p.h * h / 2.0 + 24.5 * u, u) { let l = |on: bool| g.ids.iter().filter(|x| x.1 == on).map(|x| x.0.clone()).collect::<Vec<_>>(); (done, todo) = (l(true), l(false)); } }
        let key = match kind { Some(Kind::Hero) => "heroes".into(), Some(Kind::Antique) => "antiques".into(), Some(Kind::Souvenir) => "souvenirs".into(), None if tl.contains("every achievement") => "all".into(), None => title };
        out.push((key, n, m, done, todo));
    }
    out
}
