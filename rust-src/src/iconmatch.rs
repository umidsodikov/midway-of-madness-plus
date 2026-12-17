// v28: item-picture matching, a backup for the text reader. Every shop card shows the item's picture left of its name.
// For each name-like line the reader finds, the picture next to it is compared with the item pictures (same art as the
// wiki serves, cached in data/icons). The page uses the match only when the text itself didn't give a known item.
use crate::ocr::{Line, Shot};
use std::sync::{Mutex, OnceLock};

const GX: usize = 6; const GY: usize = 4;
type Fp = [f32; GX * GY * 3];
static FPS: OnceLock<Mutex<Vec<(String, Fp)>>> = OnceLock::new();
pub const ICON_BASE: &str = "https://midway-of-madness-wiki.pages.dev/";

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

// ---- v38: hero portraits on the pick screen ----
// The pick screen's top bar shows one slot per player: an empty slot (level badge) until the hero is chosen, then
// the hero's portrait (same art as Valve's hero pictures, zoomed and shifted a little), greyed while only hovered.
// Each slot's upper part is compared with every event hero's picture at a few zooms and shifts; the colour picture
// decides, a greyed one is matched on brightness only. Measured on 4K screenshots: slot i starts 248 + 249·i px from
// the left edge of Dota's screen, 227 x 145 px. Checked on 7 pick-screen screenshots: right hero at 0.33-0.42,
// the next best and empty slots 0.48 or more.
const HX: usize = 8; const HY: usize = 5;
const HN: usize = HX * HY * 3;
type Hp = Vec<f32>;   // HN numbers, then their spread
static HEROES: OnceLock<Vec<(String, Vec<Hp>, Vec<Hp>)>> = OnceLock::new();   // name, colour fingerprints, brightness ones
const SLOT_W: f64 = 227.0; const SLOT_H: f64 = 145.0;
pub const POOL: [&str; 31] = ["arc_warden", "axe", "bex", "crystal_maiden", "dark_seer", "dawnbreaker", "dazzle", "gyrocopter", "hoodwink", "invoker",
    "keeper_of_the_light", "kez", "kunkka", "largo", "legion_commander", "lina", "marci", "mars", "mirana", "muerta", "oracle", "shredder", "snapfire",
    "sniper", "spirit_breaker", "techies", "troll_warlord", "ursa", "venomancer", "void_spirit", "windrunner"];

fn hgrid(px: &dyn Fn(f64, f64) -> Option<(f32, f32, f32)>) -> Option<Hp> {
    let mut f = vec![0f32; HN];
    for gy in 0..HY { for gx in 0..HX {
        let (mut r, mut g, mut b, mut n) = (0f32, 0f32, 0f32, 0f32);
        for sy in 0..4 { for sx in 0..4 {
            // upper middle of the slot: the level badge (right) and the info button (left) sit lower down
            let u = 0.08 + 0.62 * ((gx as f64) + (sx as f64 + 0.5) / 4.0) / HX as f64;
            let v = 0.04 + 0.54 * ((gy as f64) + (sy as f64 + 0.5) / 4.0) / HY as f64;
            let (pr, pg, pb) = px(u, v)?; r += pr; g += pg; b += pb; n += 1.0;
        } }
        let i = (gy * HX + gx) * 3; f[i] = r / n; f[i + 1] = g / n; f[i + 2] = b / n;
    } }
    Some(norm(f))
}
fn norm(mut f: Vec<f32>) -> Hp {
    let m = f.iter().sum::<f32>() / f.len() as f32;
    for x in f.iter_mut() { *x -= m; }
    let sd = (f.iter().map(|x| x * x).sum::<f32>() / f.len() as f32).sqrt().max(1.0);
    for x in f.iter_mut() { *x /= sd; }
    f.push(sd); f
}
fn luma(a: &Hp) -> Hp { norm((0..HN / 3).map(|c| 0.3 * a[c * 3] + 0.59 * a[c * 3 + 1] + 0.11 * a[c * 3 + 2]).collect()) }
fn hdist(a: &Hp, b: &Hp) -> f32 { let n = a.len() - 1; a[..n].iter().zip(b[..n].iter()).map(|(x, y)| (x - y).abs()).sum::<f32>() / n as f32 }
fn sat(a: &Hp) -> f32 { let sd = a[HN]; (0..HN / 3).map(|c| { let (r, g, b) = (a[c * 3], a[c * 3 + 1], a[c * 3 + 2]); (r - g).abs() + (g - b).abs() + (b - r).abs() }).sum::<f32>() * sd / (HN / 3) as f32 }

fn load_heroes() -> Vec<(String, Vec<Hp>, Vec<Hp>)> {
    let dir = crate::data_dir().join("icons");
    let _ = std::fs::create_dir_all(&dir);
    let mut out = Vec::new();
    for name in POOL {
        let file = dir.join(format!("heroes_{}.png", name));
        let mut bytes = std::fs::read(&file).ok();
        if bytes.is_none() {
            if let Ok(r) = ureq::get(&format!("https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes/{}.png", name)).timeout(std::time::Duration::from_secs(20)).call() {
                let mut b = Vec::new();
                if std::io::Read::read_to_end(&mut r.into_reader(), &mut b).is_ok() && !b.is_empty() { let _ = std::fs::write(&file, &b); bytes = Some(b); }
            }
        }
        let Some(img) = bytes.and_then(|b| image::load_from_memory(&b).ok()) else { continue };
        let img = img.to_rgba8();
        let (iw, ih) = (img.width() as f64, img.height() as f64);
        let (mut col, mut lum) = (Vec::new(), Vec::new());
        for si in 0..6 { let s = 1.0 + 0.1 * si as f64;
            for oxi in -6..=6 { for oyi in -4..=4 {
                let (ox, oy) = (oxi as f64 * 7.0 * iw / 256.0, oyi as f64 * 5.0 * ih / 144.0);
                let k = s * SLOT_H / ih;
                let f = hgrid(&|u, v| { let (x, y) = (u * SLOT_W, v * SLOT_H);
                    let (rx, ry) = (iw / 2.0 + ox + (x - SLOT_W / 2.0) / k, ih / 2.0 + oy + (y - SLOT_H / 2.0) / k);
                    if rx < 0.0 || ry < 0.0 || rx >= iw || ry >= ih { return None; }
                    let p = img.get_pixel(rx as u32, ry as u32); Some((p[0] as f32, p[1] as f32, p[2] as f32)) });
                if let Some(f) = f { lum.push(luma(&f)); col.push(f); }
            } } }
        out.push(("npc_dota_hero_".to_string() + name, col, lum));
    }
    out
}
pub fn warm_heroes() { std::thread::spawn(|| { let v = load_heroes(); crate::log(&format!("pick screen reader ready ({} heroes)", v.len())); let _ = HEROES.set(v); }); }
pub fn warm_heroes_blocking() { let _ = HEROES.set(load_heroes()); }

/// best hero for one slot's fingerprint: (hero, distance, second distance, only hovered, accepted).
/// v38.2: colour first, for every slot. A hovered (not locked) portrait is drawn much darker, so it has far less contrast than
/// the hero's own picture; how colourful it is says little (Sniper, Invoker, Mirana, Ursa are dull even when locked).
fn pick_match<'a>(f: &Hp, heroes: &'a [(String, Vec<Hp>, Vec<Hp>)]) -> (&'a str, f32, &'a str, f32, bool, bool) {
    let find = |probe: &Hp, lum: bool| {
        let (mut b, mut s) = ((f32::MAX, "", 1f32), (f32::MAX, ""));
        for (n, col, lu) in heroes {
            let (mut d, mut sd) = (f32::MAX, 1f32);
            for (i, g) in (if lum { lu } else { col }).iter().enumerate() { let x = hdist(probe, g); if x < d { d = x; sd = col[i][HN]; } }
            if d < b.0 { s = (b.0, b.1); b = (d, n.as_str(), sd); } else if d < s.0 { s = (d, n.as_str()); }
        }
        (b, s)
    };
    let (b, s) = find(f, false);
    if b.0 < 0.47 && s.0 - b.0 > 0.10 { return (b.1, b.0, s.1, s.0, f[HN] < 0.5 * b.2 || sat(f) < 15.0, true); }
    let (b, s) = find(&luma(f), true);
    (b.1, b.0, s.1, s.0, true, b.0 < 0.45 && s.0 - b.0 > 0.15)
}

/// heroes in the pick screen's top-bar slots: [{"s":slot,"h":npc,"d":distance,"g":greyed}] (unread slots left out)
pub fn pick_slots(shot: &Shot) -> Option<String> {
    if !crate::config::on("pick_suggest") && !crate::config::on("pick_popup") { return None; }
    let heroes = HEROES.get()?;
    if heroes.is_empty() { return None; }
    let k = shot.h as f64 / 2160.0;
    let mut parts = Vec::new();
    for i in 0..5 {
        let x0 = (248.0 + 249.0 * i as f64) * k;
        if x0 + SLOT_W * k >= shot.w as f64 { break; }
        let Some(f) = hgrid(&|u, v| { let (px, py) = ((x0 + u * SLOT_W * k) as i32, (v * SLOT_H * k) as i32); let o = ((py * shot.w + px) * 4) as usize;
            Some((shot.bgra[o + 2] as f32, shot.bgra[o + 1] as f32, shot.bgra[o] as f32)) }) else { continue };
        if f[HN] < 8.0 { continue; }   // flat: nothing there
        let (h, d, _, _, grey, ok) = pick_match(&f, heroes);
        if ok { parts.push(format!("{{\"s\":{},\"h\":\"{}\",\"d\":{:.2},\"g\":{}}}", i, h, d, grey)); }
    }
    if parts.is_empty() { None } else { Some(format!("[{}]", parts.join(","))) }
}

/// v38: for the log: every slot's best and second-best hero with their distances (also slots that weren't accepted)
pub fn pick_debug(shot: &Shot) -> String {
    let Some(heroes) = HEROES.get() else { return "heroes not loaded".into() };
    let k = shot.h as f64 / 2160.0;
    let mut out = Vec::new();
    for i in 0..5 {
        let x0 = (248.0 + 249.0 * i as f64) * k;
        if x0 + SLOT_W * k >= shot.w as f64 { break; }
        let Some(f) = hgrid(&|u, v| { let (px, py) = ((x0 + u * SLOT_W * k) as i32, (v * SLOT_H * k) as i32); let o = ((py * shot.w + px) * 4) as usize;
            Some((shot.bgra[o + 2] as f32, shot.bgra[o + 1] as f32, shot.bgra[o] as f32)) }) else { continue };
        let (h, d, h2, d2, grey, ok) = pick_match(&f, heroes);
        let t = |n: &str| n.trim_start_matches("npc_dota_hero_").to_string();
        out.push(format!("slot{} {}{} spread {:.0} sat {:.0} {} {:.2} / {} {:.2}", i, if ok { "OK" } else { "no" }, if grey { " hover" } else { "" }, f[HN], sat(&f), t(h), d, t(h2), d2));
    }
    out.join(" | ")
}
