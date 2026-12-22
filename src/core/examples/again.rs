//! Plays a run the app recorded (logs/events.jsonl) through the engine again and prints what it says.
//! usage: again <data folder> <events.jsonl> <player name in the game's feed, or ""> [file for the finished run]
use mom_core::{data::*, engine::*, game::*, read::*};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let mut e = Engine::new(Data::from_dir(a[1].as_ref()), Profile::default(), Run::default(), None); let mut ults: Vec<String> = Vec::new(); let mut last = String::new(); let mut t0 = 0;
    for l in std::fs::read_to_string(&a[2]).unwrap().lines() { let Ok(v) = serde_json::from_str::<serde_json::Value>(l) else { continue }; let t = v["t"].as_i64().unwrap_or(0); if t0 == 0 { t0 = t; } let i = |k: &str| v[k].as_i64().unwrap_or(0) as i32; let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        match v["k"].as_str() {
            Some("game") => { let sk: Vec<(String, i32)> = serde_json::from_value(v["skills"].clone()).unwrap_or_default(); // the fourth skill of a fresh hero is the ultimate
                if ults.is_empty() && sk.len() >= 4 { ults.push(sk[3].0.clone()); }
                e.game(t, Game { event: true, id: s("m"), state: s("s"), won: v["won"].as_bool(), clock: i("clock") * 10, hero: s("hero"), level: i("lv"), gold: i("gold"), alive: v["alive"] != false, items: serde_json::from_value(v["items"].clone()).unwrap_or_default(), skills: sk.into_iter().map(|(name, level)| Skill { ult: ults.contains(&name), name, level }).collect(), me: a[3].clone(), ..Default::default() }); }
            Some("look") => { let sc: Screen = serde_json::from_value(v["screen"].clone()).unwrap_or_default(); e.screen(t, &sc, &serde_json::from_value(v["x"].clone()).unwrap_or_default(), v["shop"].as_bool()); }
            Some("close") => e.close(t), _ => {} }
        let k = e.skills(); let now = if k.free > 0 { format!("level {}: learn {}", e.g.level, k.next.unwrap_or_default()) } else { String::new() }; if now != last { if !now.is_empty() { e.log.push(now.clone()); } last = now; }
        for x in e.log.drain(..) { println!("[{} r{}] {x}", (t - t0) / 1000, e.run.round); } }
    if let Some(f) = a.get(4) { std::fs::write(f, serde_json::to_string(&e.p.last).unwrap()).unwrap(); } println!("{}", serde_json::to_string_pretty(&e.view(e.t)["recap"]).unwrap());
}
