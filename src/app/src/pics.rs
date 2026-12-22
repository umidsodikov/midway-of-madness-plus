//! Pictures of items, heroes and skills: from the data folder, or fetched once from the event site.
use crate::iconmatch::ICON_BASE;
use std::{collections::HashMap, path::Path, sync::{Arc, Mutex, OnceLock}, time::Duration};

pub fn get(file: &Path, url: &str) -> Option<Vec<u8>> {
    if let Ok(b) = std::fs::read(file) { if !b.is_empty() { return Some(b); } }
    let r = ureq::get(url).set("User-Agent", crate::AGENT).timeout(Duration::from_secs(20)).call().ok()?; let mut b = Vec::new(); std::io::Read::read_to_end(&mut std::io::Read::take(r.into_reader(), 5_000_000), &mut b).ok()?;
    if b.is_empty() { return None; } let _ = std::fs::write(file, &b); Some(b)
}
/// file name in the cache and the address of a picture from the icon list ("icons/items/x.png")
fn place(rel: &str) -> Option<(std::path::PathBuf, String)> {
    if rel.contains("..") || !rel.starts_with("icons/") { return None; } let dir = crate::data_dir().join("icons"); let _ = std::fs::create_dir_all(&dir);
    // hero pictures come from Valve: the site's own are .webp, which the drawing code can't open
    if let Some(h) = rel.strip_prefix("icons/heroes/npc_dota_hero_").and_then(|n| n.split('.').next()) { return Some((dir.join(format!("heroes_{h}.png")), format!("https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes/{h}.png"))); }
    Some((dir.join(rel[6..].replace(['/', '\\'], "_")), format!("{ICON_BASE}{rel}")))
}
pub fn bytes(rel: &str) -> Option<Vec<u8>> { let (f, u) = place(rel)?; get(&f, &u) }

pub struct Pic { pub w: i32, pub h: i32, pub rgba: Vec<u8> }
type Cache = Mutex<HashMap<String, Option<Arc<Pic>>>>;
/// a decoded picture, or None while it is still being fetched (`then` runs when it is there)
pub fn pic(rel: &str, then: fn()) -> Option<Arc<Pic>> {
    static C: OnceLock<Cache> = OnceLock::new(); let c = C.get_or_init(Default::default); if rel.is_empty() { return None; }
    { let mut g = c.lock().unwrap_or_else(|e| e.into_inner()); if let Some(p) = g.get(rel) { return p.clone(); } g.insert(rel.into(), None); }
    let load = |rel: &str| bytes(rel).and_then(|b| image::load_from_memory(&b).ok()).map(|i| { let i = i.to_rgba8(); Arc::new(Pic { w: i.width() as i32, h: i.height() as i32, rgba: i.into_raw() }) });
    if place(rel).is_some_and(|p| p.0.is_file()) { let p = load(rel); c.lock().unwrap_or_else(|e| e.into_inner()).insert(rel.into(), p.clone()); return p; }
    let r = rel.to_string(); std::thread::spawn(move || { let p = load(&r); c.lock().unwrap_or_else(|e| e.into_inner()).insert(r, p); then(); }); None
}
