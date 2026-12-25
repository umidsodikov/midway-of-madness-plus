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
struct Ref { id: String, /// its place in a list sorted by id (souvenirs) and by name (heroes)
    rank: [usize; 2], col: Vec<f32>, lum: Vec<f32> }
#[derive(Clone, Copy, PartialEq)]
enum Kind { Hero, Antique, Souvenir }
static MISSED: AtomicBool = AtomicBool::new(false);
static REFS: [OnceLock<Vec<Ref>>; 3] = [const { OnceLock::new() }; 3];
static LOADING: AtomicBool = AtomicBool::new(false);
const BG: (f32, f32, f32) = (24.0, 29.0, 32.0);   // the tooltip's background, #181d20

/// part of the picture that is compared: the middle, so frames, borders and round corners stay out
fn inner(k: Kind) -> (f64, f64) { match k { Kind::Hero => (0.08, 0.92), Kind::Antique => (0.08, 0.92), Kind::Souvenir => (0.2, 0.8) } }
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
/// Dota makes what you don't have yet grey by taking the strongest of the three colours
fn luma(v: &[f32]) -> Vec<f32> { v.chunks_exact(3).map(|c| c[0].max(c[1]).max(c[2])).collect() }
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
    let d = crate::hub::data(); let order = [0, 1].map(|by| { let mut v: Vec<(String, &String)> = src.iter().map(|s| (if by == 0 { s.0.to_uppercase() } else { d.en(&s.0).to_uppercase() }, &s.0)).collect(); v.sort(); v.into_iter().enumerate().map(|(i, x)| (x.1, i)).collect::<std::collections::HashMap<&String, usize>>() });
    src.iter().filter_map(|(id, file, url)| {
        let img = picture(file, url)?; let (w, h) = (img.width() as f64, img.height() as f64);
        let raw = sample(k, |u, v| { let p = img.get_pixel(((u * w) as u32).min(img.width() - 1), ((v * h) as u32).min(img.height() - 1)); let a = p[3] as f32 / 255.0;
            (p[0] as f32 * a + BG.0 * (1.0 - a), p[1] as f32 * a + BG.1 * (1.0 - a), p[2] as f32 * a + BG.2 * (1.0 - a)) });
        let l = luma(&raw); Some(Ref { id: id.clone(), rank: [order[0][id], order[1][id]], col: norm(&raw), lum: norm(&l) })
    }).collect()
}
fn refs(k: Kind) -> Option<&'static Vec<Ref>> {
    let c = &REFS[k as usize];
    if c.get().is_none() && !LOADING.swap(true, Ordering::Relaxed) {
        std::thread::spawn(move || { let v = load(k); crate::log(&format!("achievement reader: {} pictures ready", v.len())); let _ = REFS[k as usize].set(v); LOADING.store(false, Ordering::Relaxed); });
    }
    if c.get().is_none() { MISSED.store(true, Ordering::Relaxed); } c.get()
}
/// A list was on the screen while its pictures were still being loaded: the same screen is worth another look.
pub fn missed() -> bool { MISSED.swap(false, Ordering::Relaxed) }
pub fn warm_blocking() { for k in [Kind::Hero, Kind::Antique, Kind::Souvenir] { let _ = REFS[k as usize].set(load(k)); } }

/// "Progress 58 / 186" -> (58, 186)
fn progress(s: &str) -> Option<(i64, i64)> {
    let t = s.trim(); if !t.to_lowercase().starts_with("progress") { return None; }
    // the thin slash is often read as an apostrophe or as nothing: then two numbers with a gap between them will do
    let Some((a, b)) = t.get(8..)?.split_once('/') else { let v: Vec<&str> = t.get(8..)?.split(|c: char| !(c.is_ascii_digit() || c == 'O' || c == 'o')).filter(|x| !x.is_empty()).collect(); /* "22 1 22": the slash became a 1 that stands alone */ let ([a, b] | [a, "1", b]) = v[..] else { return None }; if a.len() > 3 || b.len() > 3 { return None; } let n = |x: &str| x.to_lowercase().replace('o', "0").parse::<i64>().ok(); let (a, b) = (n(a)?, n(b)?);
        // "201 31": the slash became a 1
        let a = if a > b + 10 && a % 10 == 1 { a / 10 } else { a }; return if b > 0 && a <= b + 10 { Some((a, b)) } else { None }; };
    let num = |x: &str| { let d: String = x.chars().filter_map(|c| match c { 'O' | 'o' => Some('0'), 'l' | 'I' | '|' => Some('1'), c if c.is_ascii_digit() => Some(c), _ => None }).collect(); d.parse::<i64>().ok() };
    let (a, b) = (num(a)?, num(b)?); if b > 0 { Some((a, b)) } else { None }
}

struct Grid { ids: Vec<(String, bool)> }
/// how many pixels one unit of Dota's style file is, taken from the list itself: a saved picture can be cut out, made smaller, or have a window edge around it.
/// The middle of the progress line stays where it is, every size around `u` is tried on the first row.
fn size_of(s: &Shot, k: Kind, px: f64, mid: f64, u: f64) -> Option<(f32, f64)> {
    let r = refs(k)?; if r.len() < 2 { return None; } let (w, h, ox, sx, _) = cells(k); let cols = (676.0 / sx).floor() as usize - 1;
    let fit = |u: f64, dx: f64, dy: f64| { let (mut t, mut n) = (0.0, 0); for c in 0..cols { let (x0, y0) = (px + (ox - 1.0 + c as f64 * sx + dx) * u, mid + (24.5 + ox + dy) * u); if x0 < 0.0 || y0 < 0.0 || x0 + w * u >= s.w as f64 || y0 + h * u >= s.h as f64 { return f32::MAX; }
        let f = sample(k, |a, b| s.px((x0 + a * w * u) as i32, (y0 + b * h * u) as i32)); let l = luma(&f); let grey = chroma(&f) < 7.0; let (fc, fl) = (norm(&f), norm(&l)); t += r.iter().map(|q| if grey { dist(&fl, &q.lum) } else { dist(&fc, &q.col) }).fold(f32::MAX, f32::min); n += 1; } t / n as f32 };
    let mut best = (f32::MAX, u, 0.0, 0.0);
    for i in -34..=34 { let v = u * 1.0075f64.powi(i); for dy in -2..=2 { for dx in -1..=1 { let (dx, dy) = (dx as f64 * 2.0, dy as f64 * 2.0); let d = fit(v, dx, dy); if d < best.0 { best = (d, v, dx, dy); } } } }
    let c = best; for i in -5..=5 { let v = c.1 * (1.0 + i as f64 * 0.0015); for dy in -1..=1 { for dx in -1..=1 { let (dx, dy) = (c.2 + dx as f64, c.3 + dy as f64); let d = fit(v, dx, dy); if d < best.0 { best = (d, v, dx, dy); } } } }
    if best.0 < 0.4 { Some((best.0, best.1)) } else { None }
}
/// width and height of a picture in the list, its margin, and the steps to the next one
fn cells(k: Kind) -> (f64, f64, f64, f64, f64) { match k { Kind::Hero => (40.0, 40.0, 2.0, 44.0, 44.0), Kind::Antique => (44.0, 32.0, 2.0, 48.0, 36.0), Kind::Souvenir => (36.0, 36.0, 8.0, 52.0, 52.0) } }
/// `m`: how many the list should have
fn read_grid(s: &Shot, k: Kind, left: f64, top: f64, u: f64, m: usize) -> Option<Grid> {
    let r = refs(k)?; if r.is_empty() { return None; }
    let (w, h, ox, sx, sy) = cells(k);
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
        (b.0, b.1, b2.0, b2.1, grey) };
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
    // row by row until a row has no known picture
    let mut raw: Vec<(Vec<f32>, Cell)> = Vec::new();
    for row in 0..40 { let (mut good, mut bad, mut line) = (0, 0, Vec::new());
        for c in 0..cols { if let Some(f) = cell(c, row, dx, dy).filter(|f| !empty(f)) { let x = find(&f); if x.0 > 0.6 { bad += 1; } else { good += 1; } line.push((f, Cell { d: x.0, i: x.1, i2: x.3, lead: x.2 - x.0, on: !x.4 })); } }
        if good == 0 || (bad > good * 2 && raw.len() + line.len() != m) { break; }   // below the list: other things on the screen
        raw.extend(line); if raw.len() == m { break; }
    }
    if raw.is_empty() { return None; }
    let far: Vec<Vec<f32>> = raw.iter().map(|(f, c)| if c.on { let f = norm(f); r.iter().map(|q| dist(&f, &q.col)).collect() } else { let f = norm(&luma(f)); r.iter().map(|q| dist(&f, &q.lum)).collect() }).collect();
    let raw: Vec<Cell> = raw.into_iter().map(|x| x.1).collect(); let ids = [0, 1].into_iter().filter_map(|by| in_order(r, by, &raw, &far)).min_by_key(|x| x.0).map(|x| x.1).unwrap_or_else(|| one_by_one(&raw)); Some(Grid { ids: ids.into_iter().map(|(i, on)| (r[i].id.clone(), on)).collect() })
}
/// one picture of the list: its distance to the closest known one, which that is, the runner-up and its lead, and whether you have it (in colour)
struct Cell { d: f32, i: usize, i2: usize, lead: f32, on: bool }
/// The list is sorted: first what you have, then the rest, both sorted. So a picture that is hard to tell has to stand between its neighbours.
/// Gives how many clear ones are out of order too; `None` when it is too many.
fn in_order(r: &[Ref], by: usize, raw: &[Cell], far: &[Vec<f32>]) -> Option<(usize, Vec<(usize, bool)>)> {
    let clear = |on: bool| raw.iter().filter(|c| c.on == on && c.d < 0.4 && c.lead > 0.12).map(|c| r[c.i].rank[by]).collect::<Vec<_>>(); let (mut n, mut wrong) = (0, 0); for on in [true, false] { let v = clear(on); n += v.len(); wrong += v.windows(2).filter(|w| w[0] >= w[1]).count(); }
    if n < 6 || wrong * 20 > n { return None; }
    let mut all: Vec<usize> = (0..r.len()).collect(); all.sort_by_key(|i| r[*i].rank[by]); let mut out: Vec<(usize, bool)> = Vec::new();
    for on in [true, false] { let rows: Vec<usize> = (0..raw.len()).filter(|i| raw[*i].on == on).collect(); let free: Vec<usize> = all.iter().copied().filter(|i| !out.iter().any(|o| o.0 == *i)).collect(); if rows.is_empty() { continue; } if rows.len() > free.len() { return None; }
        // the cheapest way to put every cell on a picture, each one further down the list than the one before
        let w = free.len(); let mut cost = vec![0f32; w + 1]; let mut took = vec![vec![false; w + 1]; rows.len()];
        for (a, row) in rows.iter().enumerate() { let mut next = vec![f32::MAX; w + 1]; for b in 1..=w { let here = if cost[b - 1] == f32::MAX { f32::MAX } else { cost[b - 1] + far[*row][free[b - 1]] }; if here < next[b - 1] { next[b] = here; took[a][b] = true; } else { next[b] = next[b - 1]; } } cost = next; }
        let mut b = w; let mut got = Vec::new(); for a in (0..rows.len()).rev() { while b > 0 && !took[a][b] { b -= 1; } if b == 0 { return None; } if far[rows[a]][free[b - 1]] < 0.8 { got.push((free[b - 1], on)); } b -= 1; } got.reverse(); out.extend(got); }
    // two souvenirs can share one picture: when they could just as well stand the other way round, neither is claimed
    let fits = |v: &[(usize, bool)]| [true, false].iter().all(|on| v.iter().filter(|x| x.1 == *on).map(|x| r[x.0].rank[by]).collect::<Vec<_>>().windows(2).all(|w| w[0] < w[1])); let mut drop = Vec::new();
    for a in 0..r.len() { for b in 0..a { if dist(&r[a].col, &r[b].col) > 0.02 { continue; } let on = |i: usize| out.iter().find(|x| x.0 == i).map(|x| x.1); if on(a) == on(b) { continue; } let other: Vec<_> = out.iter().map(|x| (if x.0 == a { b } else if x.0 == b { a } else { x.0 }, x.1)).collect(); if fits(&other) { drop.extend([a, b]); } } }
    out.retain(|x| !drop.contains(&x.0)); Some((wrong, out))
}
/// every picture by itself, where the order is of no help. Of two that share a picture the second one found is the other of the pair; when only one of them is earned, neither is claimed.
fn one_by_one(raw: &[Cell]) -> Vec<(usize, bool)> {
    let mut ids: Vec<(usize, bool)> = Vec::new(); let mut seen: std::collections::HashMap<usize, usize> = Default::default(); let mut drop = std::collections::HashSet::new();
    for c in raw.iter().filter(|c| c.d <= 0.6) { let mut id = c.i;
        if let Some(&at) = seen.get(&c.i) { if c.lead > 0.02 || seen.contains_key(&c.i2) { drop.insert(at); continue; } id = c.i2; if ids[at].1 != c.on { drop.insert(at); drop.insert(ids.len()); } }
        seen.insert(id, ids.len()); ids.push((id, c.on)); }
    let mut n = 0; ids.retain(|_| { n += 1; !drop.contains(&(n - 1)) }); ids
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

/// how high the reader's box around "Progress 93 / 184" is, in units of the style file
#[cfg(windows)] const TEXT: f64 = 13.0;
/// the boxes of the Linux reader are 8.5 to 12.7 high: this is their middle, so that `size_of` reaches both ends
#[cfg(not(windows))] const TEXT: f64 = 10.4;
/// the size found last on a screen of this shape
static KEPT: std::sync::Mutex<Option<((i32, i32), f64)>> = std::sync::Mutex::new(None);
/// the plain dark ground of a tooltip is left of the list, so a search is worth it
fn on_list(s: &Shot, px: f64, mid: f64, u: f64) -> bool { [18.0, 30.0, 42.0].iter().filter(|dy| { let (x, y) = ((px - 5.0 * u) as i32, (mid + **dy * u) as i32); if x < 0 || y < 0 || x >= s.w || y >= s.h { return false; } let c = s.px(x, y); (c.0 - BG.0).abs().max((c.1 - BG.1).abs()).max((c.2 - BG.2).abs()) < 14.0 }).count() >= 2 }
fn key_of(k: Option<Kind>, tl: &str, title: &str) -> String { match k { Some(Kind::Hero) if tl.contains("unlock") => "unlock", Some(Kind::Hero) => "heroes", Some(Kind::Antique) => "antiques", Some(Kind::Souvenir) => "souvenirs", None if tl.contains("every achievement") => "all", None => title }.into() }
/// A picture from a file: its text and the lists in it. `None`: it can't be opened or read.
pub fn from_file(b: &[u8], r: &crate::ocr::Reader) -> Option<Vec<Seen>> {
    let i = image::load_from_memory(b).ok()?; let k = i.width().max(i.height()) as f64 / 3840f64.min(crate::ocr::most() as f64); let i = if k > 1.0 { i.resize((i.width() as f64 / k) as u32, (i.height() as f64 / k) as u32, image::imageops::FilterType::Triangle) } else { i };
    let i = i.to_rgba8(); let mut s = Shot { w: i.width() as i32, h: i.height() as i32, bgra: i.into_raw() }; s.bgra.chunks_exact_mut(4).for_each(|p| p.swap(0, 2)); if s.w < 60 || s.h < 60 { return None; }
    for k in [Kind::Hero, Kind::Antique, Kind::Souvenir] { REFS[k as usize].get_or_init(|| load(k)); }
    // small letters are read better enlarged
    let mut out = None; for k in [1.0, 2.0, 1.5, 3.0] { if k > 1.0 && s.w.max(s.h) as f64 * k > 4100f64.min(crate::ocr::most() as f64) { continue; } let big; let s = if k > 1.0 { big = s.sized(k); &big } else { &s };
        let Ok(l) = crate::ocr::lines(r, s) else { continue }; let v = read(s, &l, r, true); let done = v.iter().any(|x| !x.3.is_empty() || !x.4.is_empty()); if done || out.is_none() { out = Some(v); } if done { break; } } out
}

/// (title, done, of, what is done, what is open)
pub type Seen = (String, i64, i64, Vec<String>, Vec<String>);
/// every "Progress n / m" on the screen with its title; the list tooltips also give what is in them
pub fn scan(s: &Shot, lines: &[Line], r: &crate::ocr::Reader) -> Vec<Seen> { read(s, lines, r, false) }
/// The same for the live screen, with a second look at twice the size: the progress line of a list is small and grey, and on many screens it is not read at once.
pub fn live(s: &Shot, lines: &[Line], r: &crate::ocr::Reader) -> Vec<Seen> {
    let v = scan(s, lines, r); if v.iter().any(|x| !x.3.is_empty() || !x.4.is_empty()) || !tooltip(s) || s.w.max(s.h) * 2 > crate::ocr::most() { return v; }
    let mut v = v; for k in [2.0, 1.5] { let b = s.sized(k); let Ok(l) = crate::ocr::lines(r, &b) else { continue }; let mut n = scan(&b, &l, r); let done = n.iter().any(|x| !x.3.is_empty() || !x.4.is_empty()); n.extend(v); v = n; if done { return v; } }
    // for the log: what stood there when a list was open but could not be read
    static SAID: std::sync::Mutex<String> = std::sync::Mutex::new(String::new()); let say = lines.iter().map(|l| l.s.trim()).filter(|s| { let s = s.to_lowercase(); s.starts_with("prog") || s.contains("antique") }).take(8).collect::<Vec<_>>().join(" | ");
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner()); if !say.is_empty() && !MISSED.load(Ordering::Relaxed) && *said != say { crate::log(&format!("achievement list not read: {say}")); *said = say; } v
}
/// a good part of the screen has the plain ground of a tooltip with a list
fn tooltip(s: &Shot) -> bool { let mut n = 0; for y in 0..45 { for x in 0..80 { let c = s.px((2 * x + 1) * s.w / 160, (2 * y + 1) * s.h / 90); if (c.0 - BG.0).abs().max((c.1 - BG.1).abs()).max((c.2 - BG.2).abs()) < 6.0 { n += 1; } } } n > 36 }
/// `saved`: a picture from a file, where the size of things has to be found out first
pub fn read(s: &Shot, lines: &[Line], r: &crate::ocr::Reader, saved: bool) -> Vec<Seen> {
    let (w, h) = (s.w as f64, s.h as f64); let u = h / 1080.0;
    let mut out = Vec::new();
    for p in lines { let Some((n, m)) = progress(&p.s) else { continue };
        let (px, py) = (p.x * w, p.y * h); let u = if saved { p.h * h / TEXT } else { u };
        let mut t: Vec<&Line> = lines.iter().filter(|l| (l.x * w - px).abs() < 8.0 * u && l.y * h < py - 4.0 * u && l.y * h > py - 66.0 * u).collect();
        t.sort_by(|a, b| a.y.total_cmp(&b.y));
        // the Linux reader can break a line at the badge in it ("Defeat Cogliacci on" and "5 Puppet King Difficulty ..."): what goes on right behind a piece belongs to it
        #[cfg(not(windows))] let t: Vec<&Line> = t.into_iter().flat_map(|l| { let mut v = vec![l]; while let Some(n) = { let e = v[v.len() - 1]; let end = (e.x + e.w) * w; lines.iter().find(|n| ((n.y + n.h / 2.0 - e.y - e.h / 2.0) * h).abs() < 5.0 * u && n.x * w > end - 4.0 * u && n.x * w < end + 30.0 * u && n.x > e.x) } { v.push(n); } v }).collect();
        let title = t.iter().map(|l| if l.raw.is_empty() { l.s.trim() } else { l.raw.trim() }).collect::<Vec<_>>().join(" "); let title = r.title(&title); let tl = title.to_lowercase();
        if title.is_empty() && !saved { continue; }
        let kind = if tl.contains("every hero") { Some(Kind::Hero) } else if tl.contains("different antique") { Some(Kind::Antique) } else if tl.contains("every souvenir") { Some(Kind::Souvenir) } else { None };
        // the title could not be read, but there is a list: its pictures tell which one it is
        let kind = if kind.is_none() && saved && on_list(s, px, py + p.h * h / 2.0, u) { [Kind::Hero, Kind::Antique, Kind::Souvenir].into_iter().filter_map(|k| size_of(s, k, px, py + p.h * h / 2.0, u).map(|x| (x.0, k))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1) } else { kind }; if title.is_empty() && kind.is_none() { continue; }
        let (mut done, mut todo) = (vec![], vec![]);
        // the list starts 24.5 px under the middle of the progress line
        if let Some(k) = kind { let mid = py + p.h * h / 2.0; let at = |u: f64| read_grid(s, k, px - 1.0 * u, mid + 24.5 * u, u, m as usize); let all = |g: &Option<Grid>| g.as_ref().is_some_and(|g| g.ids.len() as i64 * 10 >= m.min(200) * 8);
            // Dota can draw its picture smaller than its window, with black next to it
            let shape = (s.w, s.h); let kept = *KEPT.lock().unwrap_or_else(|e| e.into_inner()); let known = if saved { None } else { Some(kept.filter(|x| x.0 == shape).map_or(u, |x| x.1)) };
            let mut g = known.and_then(&at); if !all(&g) && refs(k).is_some() && on_list(s, px, mid, known.unwrap_or(u)) { if let Some(v) = size_of(s, k, px, mid, u) { let v = v.1; let n = at(v); if n.as_ref().map_or(0, |n| n.ids.len()) > g.as_ref().map_or(0, |g| g.ids.len()) { if !saved { *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some((shape, v)); } g = n; } } }
            // a handful of a long list is something else on the screen that looks a little like one
            if let Some(g) = g.filter(|g| g.ids.len() as i64 * 3 >= m.min(200)) { let l = |on: bool| g.ids.iter().filter(|x| x.1 == on).map(|x| x.0.clone()).collect::<Vec<_>>(); (done, todo) = (l(true), l(false));
                // antiques you have never built are tents without a name: once all of yours are found, the others are what is missing
                if k == Kind::Antique { todo = if done.len() as i64 == n { refs(k).into_iter().flatten().filter(|r| !done.contains(&r.id)).map(|r| r.id.clone()).collect() } else { vec![] }; } } }
        // both lists of heroes are read whole, so with all of them there the pictures count better than a badly read number
        let n = if kind == Some(Kind::Hero) && (done.len() + todo.len()) as i64 == m { done.len() as i64 } else { n };
        // without a clean slash the count has to agree with the pictures
        if kind.is_some() && !p.s.contains('/') && (done.len() as i64 - n).abs() > 1 { continue; }
        // without a title the length tells which list of heroes it is
        let key = if kind == Some(Kind::Hero) && tl.is_empty() && m == 22 { "unlock".into() } else { key_of(kind, &tl, &title) };
        out.push((key, n, m, done, todo));
    }
    out
}
#[cfg(test)] mod t { use super::progress;
    #[test] fn a_slash_that_was_not_read() { for (s, v) in [("Progress 23 / 22", Some((23, 22))), ("Progress 23,' 22", Some((23, 22))), ("PROGRESS 20 31", Some((20, 31))), ("PROGRESS 65 f 80", Some((65, 80))), ("PROGRESS I2/ 3l", Some((12, 31))), ("PROGRESS 201 31", Some((20, 31))), ("Progress 22 1 22", Some((22, 22))), ("PROGRESS 184", None), ("PROGRESS 9 3 184", None), ("Progress", None), ("PROGRESS 93184", None)] { assert_eq!(progress(s), v, "{s}"); } } }
