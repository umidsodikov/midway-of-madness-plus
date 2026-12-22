//! How well saved shop texts are read. usage: readcheck <data folder> <shop_ocr_log.jsonl> <games.jsonl: {"t":seconds,"h":hero,"items":[[slot,id]]}> [show N]
use mom_core::{data::*, read::*};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let d = Data::from_dir(a[1].as_ref());
    let g: Vec<serde_json::Value> = std::fs::read_to_string(&a[3]).unwrap().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let show: usize = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(usize::MAX);
    let (mut n, mut cols, mut sure, mut unread, mut off, mut offs, mut gi, mut f, mut t0) = (0, 0, 0, 0, 0, 0, 0, 1.0, 0i64); let mut bad = 0; let t = std::time::Instant::now();
    for (i, l) in std::fs::read_to_string(&a[2]).unwrap().lines().enumerate() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(l) else { continue }; let ts = v["t"].as_i64().unwrap_or(0) * 1000; let Ok(mut s) = serde_json::from_value::<Screen>(v) else { continue }; s.ar = 16.0 / 9.0;
        while gi + 1 < g.len() && g[gi + 1]["t"].as_i64().unwrap_or(0) * 1000 <= ts { gi += 1; }
        let hero = &format!("{HERO}{}", g[gi]["h"].as_str().unwrap_or("")); let have: Vec<String> = g[gi]["items"].as_array().into_iter().flatten().filter_map(|x| x[1].as_str().map(|s| if s.starts_with("item_") { s.to_string() } else { format!("item_{s}") })).collect();
        if (ts - t0).abs() > 600_000 { f = 1.0; } t0 = ts;
        let r = read(&d, &s, hero, &have, f); if !r.open { continue; } f = r.factor; n += 1; cols += r.cols.len(); sure += r.cols.iter().filter(|c| c.sure).count(); unread += r.unread; off += r.offers.len(); offs += r.offers.iter().filter(|o| o.sure).count();
        if i == show { println!("{hero} {have:?}\n{r:#?}"); }
        if show == 999999 { for c in r.cols.iter().filter(|c| !c.sure) { bad += 1; if bad % 25 == 0 { println!("#{i} f{f} {} total {} shown {} x{:.3}: {:?} recipe {}", c.id, c.total, c.shown, c.x, c.parts.iter().map(|p| (p.id.as_str(), p.price, p.owned, p.seen)).collect::<Vec<_>>(), c.recipe); } } }
    }
    println!("{n} shop reads, {cols} columns, {:.1}% add up, {unread} without a title; {off} offers, {:.1}% with a sure price; {:.2} ms each", 100.0 * sure as f64 / cols as f64, 100.0 * offs as f64 / off as f64, t.elapsed().as_millis() as f64 / n as f64);
}
