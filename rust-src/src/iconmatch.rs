// v28: item-picture matching, a backup for the text reader. Every shop card shows the item's picture left of its name.
// For each name-like line the reader finds, the picture next to it is compared with the item pictures (same art as the
// wiki serves, cached in data/icons). The page uses the match only when the text itself didn't give a known item.
use crate::ocr::{Line, Shot};
use std::sync::{Mutex, OnceLock};

const GX: usize = 6; const GY: usize = 4;
type Fp = [f32; GX * GY * 3];
static FPS: OnceLock<Mutex<Vec<(String, Fp)>>> = OnceLock::new();
const ICON_BASE: &str = "https://midway-of-madness-wiki.pages.dev/";

/// colour grid of a picture: the inner part only (frame, gem marks and the bottom edge left out)
fn grid(px: impl Fn(f64, f64) -> (f32, f32, f32)) -> Fp {
    let mut f = [0f32; GX * GY * 3];
    for gy in 0..GY { for gx in 0..GX {
        let (mut r, mut g, mut b, mut n) = (0f32, 0f32, 0f32, 0f32);
        for sy in 0..4 { for sx in 0..4 {
            let u = 0.10 + 0.80 * ((gx as f64) + (sx as f64 + 0.5) / 4.0) / GX as f64;
            let v = 0.08 + 0.72 * ((gy as f64) + (sy as f64 + 0.5) / 4.0) / GY as f64;
            let (pr, pg, pb) = px(u, v); r += pr; g += pg; b += pb; n += 1.0;
        } }
        let i = (gy * GX + gx) * 3; f[i] = r / n; f[i + 1] = g / n; f[i + 2] = b / n;
    } }
    // take out overall brightness so a darker or brighter screen still matches
    let m = f.iter().sum::<f32>() / f.len() as f32;
    for x in f.iter_mut() { *x -= m; }
    f
}

fn dist(a: &Fp, b: &Fp) -> f32 { a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32 }

fn load_all() -> Vec<(String, Fp)> {
    let man = std::fs::read_to_string(crate::data_dir().join("icons_manifest.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let Some(items) = man.as_ref().and_then(|m| m["items"].as_object()) else { return Vec::new() };
    let dir = crate::data_dir().join("icons");
    let _ = std::fs::create_dir_all(&dir);
    let mut out = Vec::new();
    for (id, rel) in items {
        let Some(rel) = rel.as_str() else { continue };
        if id.starts_with("item_recipe") || rel.is_empty() { continue; }
        let file = dir.join(rel.trim_start_matches("icons/").replace(['/', '\\'], "_"));
        let mut bytes = std::fs::read(&file).ok();
        if bytes.is_none() {
            if let Ok(r) = ureq::get(&format!("{}{}", ICON_BASE, rel)).timeout(std::time::Duration::from_secs(20)).call() {
                let mut b = Vec::new();
                if std::io::Read::read_to_end(&mut r.into_reader(), &mut b).is_ok() && !b.is_empty() { let _ = std::fs::write(&file, &b); bytes = Some(b); }
            }
        }
        let Some(img) = bytes.and_then(|b| image::load_from_memory(&b).ok()) else { continue };
        let img = img.to_rgba8();
        let (w, h) = (img.width() as f64, img.height() as f64);
        let fp = grid(|u, v| { let p = img.get_pixel(((u * w) as u32).min(img.width() - 1), ((v * h) as u32).min(img.height() - 1)); let a = p[3] as f32 / 255.0;
            (p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a) });
        out.push((id.clone(), fp));
        // v32: Treads of Ermacor change colour with the stat they are set to, like Power Treads: add the other two colours
        if id == "item_treads_of_ermacor" {
            let rot = |f: &Fp, k: usize| { let mut g = *f; for c in 0..GX * GY { for j in 0..3 { g[c * 3 + j] = f[c * 3 + (j + k) % 3]; } } g };
            out.push((id.clone(), rot(&fp, 1))); out.push((id.clone(), rot(&fp, 2)));
        }
    }
    // v32: Power Treads show the stat they are set to (red / green / blue); the wiki picture is only one of them
    for v in ["str", "agi", "int"] {
        let file = dir.join(format!("items_item_power_treads_{}.png", v));
        let mut bytes = std::fs::read(&file).ok();
        if bytes.is_none() {
            if let Ok(r) = ureq::get(&format!("https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/items/power_treads_{}.png", v)).timeout(std::time::Duration::from_secs(20)).call() {
                let mut b = Vec::new();
                if std::io::Read::read_to_end(&mut r.into_reader(), &mut b).is_ok() && !b.is_empty() { let _ = std::fs::write(&file, &b); bytes = Some(b); }
            }
        }
        let Some(img) = bytes.and_then(|b| image::load_from_memory(&b).ok()) else { continue };
        let img = img.to_rgba8();
        let (w, h) = (img.width() as f64, img.height() as f64);
        out.push(("item_power_treads".to_string(), grid(|u, v| { let p = img.get_pixel(((u * w) as u32).min(img.width() - 1), ((v * h) as u32).min(img.height() - 1)); let a = p[3] as f32 / 255.0;
            (p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a) })));
    }
    out
}

/// build the picture list in the background (downloads missing pictures once)
pub fn warm() {
    std::thread::spawn(|| { let v = load_all(); crate::log(&format!("picture matching ready ({} items)", v.len())); let _ = FPS.set(Mutex::new(v)); });
}
pub fn warm_blocking() { let _ = FPS.set(Mutex::new(load_all())); }

fn name_like(s: &str) -> bool {
    let letters = s.chars().filter(|c| c.is_ascii_alphabetic()).count();
    letters >= 4 && !s.chars().any(|c| c.is_ascii_digit() || c == ':') && s.chars().filter(|c| c.is_ascii_lowercase()).count() * 3 < letters
}

/// matches for the name-like lines: [{"i": line index, "id": item, "d": distance}]
pub fn scan(shot: &Shot, lines: &[Line]) -> Option<String> {
    if !crate::config::on("icon_match") { return None; }
    let fps = FPS.get()?.lock().ok()?;
    if fps.is_empty() { return None; }
    let (w, h) = (shot.w as f64, shot.h as f64);
    let k = h / 2160.0;
    let mut parts = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if !name_like(&l.s) { continue; }
        // picture box of a shop card, measured on 4K: 143 px left of the name, 13 px above it, 125 x 91
        let (x0, y0, iw, ih) = (l.x * w - 143.0 * k, l.y * h - 13.0 * k, 125.0 * k, 91.0 * k);
        if x0 < 0.0 || y0 < 0.0 || x0 + iw >= w || y0 + ih >= h { continue; }
        let fp = grid(|u, v| { let (px, py) = ((x0 + u * iw) as i32, (y0 + v * ih) as i32); let o = ((py * shot.w + px) * 4) as usize;
            (shot.bgra[o + 2] as f32, shot.bgra[o + 1] as f32, shot.bgra[o] as f32) });
        // a flat area (no picture there) can't be matched
        if fp.iter().map(|x| x.abs()).sum::<f32>() / fp.len() as f32 <= 6.0 { continue; }
        let mut best = (f32::MAX, ""); let mut second = f32::MAX;
        for (id, f) in fps.iter() { let d = dist(&fp, f); if d < best.0 { if id != best.1 { second = best.0; } best = (d, id); } else if d < second && id != best.1 { second = d; } }
        if best.0 < 15.0 && second - best.0 > 2.0 { parts.push(format!("{{\"i\":{},\"id\":\"{}\",\"d\":{:.1}}}", i, best.1, best.0)); }
    }
    if parts.is_empty() { None } else { Some(format!("[{}]", parts.join(","))) }
}

/// v30: the selected unit's inventory at the bottom of the screen (6 slots and 3 backpack slots), matched to items.
/// Click a teammate and their items show there; the page knows whose they are from the hero name above the portrait.
/// Measured on 4K, relative to the screen centre and scaled by height: first slot 294 px right of centre, 1885 px down,
/// 121 x 91, slots 132 px apart, rows 97.5 px apart; backpack row at 2079 px, 66 px high.
pub fn inventory(shot: &Shot) -> Option<String> {
    if !crate::config::on("icon_match") { return None; }
    let fps = FPS.get()?.lock().ok()?;
    if fps.is_empty() { return None; }
    let (w, h) = (shot.w as f64, shot.h as f64);
    let k = h / 2160.0;
    let cx = w / 2.0;
    let mut out = Vec::new();
    for slot in 0..9 {
        let (col, row) = (slot % 3, slot / 3);
        let x0 = cx + (294.0 + 132.0 * col as f64) * k;
        let (y0, ih) = if row < 2 { ((1885.0 + 97.5 * row as f64) * k, 91.0 * k) } else { (2079.0 * k, 66.0 * k) };
        let iw = 121.0 * k;
        if x0 + iw >= w || y0 + ih >= h { out.push("null".to_string()); continue; }
        let fp = grid(|u, v| { let (px, py) = ((x0 + u * iw) as i32, (y0 + v * ih) as i32); let o = ((py * shot.w + px) * 4) as usize;
            (shot.bgra[o + 2] as f32, shot.bgra[o + 1] as f32, shot.bgra[o] as f32) });
        if fp.iter().map(|x| x.abs()).sum::<f32>() / fp.len() as f32 <= 6.0 { out.push("null".to_string()); continue; }
        let mut best = (f32::MAX, ""); let mut second = f32::MAX;
        for (id, f) in fps.iter() { let d = dist(&fp, f); if d < best.0 { if id != best.1 { second = best.0; } best = (d, id); } else if d < second && id != best.1 { second = d; } }
        out.push(if best.0 < 15.0 && second - best.0 > 1.5 { format!("\"{}\"", best.1) } else { "null".to_string() });
    }
    if out.iter().all(|x| x == "null") { None } else { Some(format!("[{}]", out.join(","))) }
}
