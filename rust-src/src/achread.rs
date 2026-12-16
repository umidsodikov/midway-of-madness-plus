// v39.2: reads the achievement tooltips of the event's own Achievements screen. Steam keeps no Dota achievements, but Dota
// shows them: hold the mouse over "Collect every souvenir" and the tooltip lists every souvenir, the earned ones in colour and
// the rest dark grey. Sizes come from the tooltip's own style file (in pixels of a 1080-high screen): 12 px side padding,
// heroes 40 x 40, antiques 44 x 32, souvenirs a 36 px circle in a 48 px frame, 2 px margin around each.
use crate::ocr::{Line, Shot};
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
    let mut bytes = std::fs::read(&f).ok();
    if bytes.is_none() {
        if let Ok(r) = ureq::get(url).timeout(std::time::Duration::from_secs(20)).call() {
            let mut b = Vec::new();
            if std::io::Read::read_to_end(&mut r.into_reader(), &mut b).is_ok() && !b.is_empty() { let _ = std::fs::write(&f, &b); bytes = Some(b); }
        }
    }
    bytes.and_then(|b| image::load_from_memory(&b).ok()).map(|i| i.to_rgba8())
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

/// every "Progress n / m" on the screen with its title; the list tooltips also give what is in them
pub fn scan(s: &Shot, lines: &[Line]) -> Option<Vec<(String, String)>> {
    let (w, h) = (s.w as f64, s.h as f64); let u = h / 1080.0;
    let q = |t: &str| serde_json::to_string(t).unwrap_or_else(|_| "\"\"".into());
    let mut out = Vec::new();
    for p in lines { let Some((n, m)) = progress(&p.s) else { continue };
        let (px, py) = (p.x * w, p.y * h);
        let mut t: Vec<&Line> = lines.iter().filter(|l| (l.x * w - px).abs() < 8.0 * u && l.y * h < py - 4.0 * u && l.y * h > py - 66.0 * u).collect();
        t.sort_by(|a, b| a.y.total_cmp(&b.y));
        let title = t.iter().map(|l| l.s.trim()).collect::<Vec<_>>().join(" "); let tl = title.to_lowercase();
        if title.is_empty() { continue; }
        let kind = if tl.contains("every hero") && !tl.contains("unlock") { Some(Kind::Hero) } else if tl.contains("different antique") { Some(Kind::Antique) } else if tl.contains("every souvenir") { Some(Kind::Souvenir) } else { None };
        let mut key = title.clone();   // one entry per list, however its title was read
        let mut e = format!("\"t\":{},\"n\":{},\"m\":{}", q(&title), n, m);
        if let Some(k) = kind { key = ["heroes", "antiques", "souvenirs"][k as usize].into();
            // the list starts 24.5 px under the middle of the progress line
            if let Some(g) = read_grid(s, k, px - 1.0 * u, py + p.h * h / 2.0 + 24.5 * u, u) {
                let l = |on: bool| g.ids.iter().filter(|x| x.1 == on).map(|x| q(&x.0)).collect::<Vec<_>>().join(",");
                e += &format!(",\"k\":\"{}\",\"done\":[{}],\"todo\":[{}],\"d\":{:.2},\"loose\":{}", match k { Kind::Hero => "heroes", Kind::Antique => "antiques", Kind::Souvenir => "souvenirs" }, l(true), l(false), g.d, g.loose);
            }
        } else if tl.contains("every achievement") {
            // two columns of names; earned ones are nearly white, the others grey
            let mut a = Vec::new();
            for l in lines { let (x, y) = (l.x * w, l.y * h); if x < px - 4.0 * u || x > px + 690.0 * u || y < py + 18.0 * u || y > py + 420.0 * u { continue; }
                let mut v: Vec<f32> = Vec::new();
                for yy in (y as i32)..((y + l.h * h) as i32).min(s.h - 1) { for xx in (x as i32)..((x + l.w * w) as i32).min(s.w - 1) { let o = ((yy * s.w + xx) * 4) as usize; v.push((s.bgra[o] as f32 + s.bgra[o + 1] as f32 + s.bgra[o + 2] as f32) / 3.0); } }
                if v.is_empty() { continue; } v.sort_by(f32::total_cmp);
                a.push(format!("[{},{}]", q(&l.s), v[(v.len() - 1) * 98 / 100] as i32));
            }
            e += &format!(",\"k\":\"all\",\"list\":[{}]", a.join(","));
        }
        out.push((key, e));
    }
    if out.is_empty() { None } else { Some(out) }
}

/// the latest reading of every tooltip seen since the start. A reading counts once two screen reads in a row agree, so a tooltip
/// that is still fading in is never used; "at" is when it was read.
pub fn seen(s: &Shot, lines: &[Line]) -> Option<String> {
    use std::sync::Mutex;
    static SEEN: Mutex<(Vec<(String, String)>, Vec<(String, String, u64)>)> = Mutex::new((Vec::new(), Vec::new()));
    let now = scan(s, lines).unwrap_or_default();
    let mut g = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    for e in &now { if !g.0.contains(e) { continue; }
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        match g.1.iter_mut().find(|x| x.0 == e.0) {
            Some(x) => { if x.1 != e.1 || at > x.2 + 60_000 { x.1 = e.1.clone(); x.2 = at; } }
            None => { crate::log(&format!("achievement read: {}", e.0)); g.1.push((e.0.clone(), e.1.clone(), at)); }
        }
        if g.1.len() > 60 { g.1.remove(0); }
    }
    g.0 = now;
    if g.1.is_empty() { None } else { Some(format!("[{}]", g.1.iter().map(|x| format!("{{{},\"at\":{}}}", x.1, x.2)).collect::<Vec<_>>().join(","))) }
}
