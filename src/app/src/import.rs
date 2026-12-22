//! Taking over the collection, achievements and past runs of older versions (before 2.0.0). The old files are copied first and only the copy is read.
use crate::{data_dir, hub, log, root_dir};
use mom_core::{ach, data::HERO, engine::{Past, Profile}};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn old_dir() -> Option<PathBuf> { let r = root_dir(); let mut v = vec![r.join("data")]; if let Some(p) = r.parent() { v.push(p.join("data")); } v.into_iter().find(|d| d.join("settings.json").is_file()) }
fn json_of(p: &Path) -> Value { std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null) }
fn hero(h: &str) -> String { if h.starts_with(HERO) { h.into() } else { format!("{HERO}{h}") } }
fn words(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(|s| s.to_string())).collect() }

/// what the old files say, added to `p`; nothing already there is lost. Returns (runs, collected, achievements)
pub fn take(p: &mut Profile, set: &Value, got: &Value) -> (usize, usize, usize) {
    // every value of the old settings is itself a piece of JSON text
    let k = |n: &str| set[n].as_str().and_then(|t| serde_json::from_str::<Value>(t).ok()).unwrap_or_else(|| set[n].clone()); let (c0, r0) = (p.coll.len(), p.past.len());
    for (i, v) in k("coll").as_object().into_iter().flatten() { if v == true || v == 1 { p.coll.insert(i.clone()); } } for i in got["souvenirs"].as_object().into_iter().flatten() { p.coll.insert(i.0.clone()); } for i in got["items"].as_object().into_iter().flatten().filter(|i| i.0.starts_with("item_dc_")) { p.coll.insert(i.0.clone()); }
    let od = k("myOD"); let add = |p: &mut Profile, e: Past| if !e.id.is_empty() && !p.past.iter().any(|x| x.id == e.id) { p.past.push(e); };
    for h in k("history").as_array().into_iter().flatten() { let id = h["m"].as_str().map(|s| s.to_string()).unwrap_or_else(|| h["m"].to_string()); let o = &od[&id]; let o = if o["err"].is_null() { o } else { &Value::Null };
        // the old app counted difficulties from 0
        add(p, Past { won: h["win"] == true, hero: hero(h["hero"].as_str().unwrap_or("")), t: h["t"].as_i64().unwrap_or(0), diff: h["diff"].as_i64().map(|d| d as i32 + 1), level: h["lvl"].as_i64().unwrap_or(0) as i32, items: words(&h["items"]), souvs: words(&h["souvs"]), mins: (o["dur"].as_i64().unwrap_or(0) / 60) as i32, id, planned: vec![] }); }
    for (id, o) in od.as_object().into_iter().flatten().filter(|x| x.1["err"].is_null()) { add(p, Past { id: id.clone(), won: o["win"] == true, hero: hero(o["hero"].as_str().unwrap_or("")), t: o["t"].as_i64().unwrap_or(0) * 1000, diff: None, level: o["lvl"].as_i64().unwrap_or(0) as i32, items: words(&o["items"]), souvs: vec![], mins: (o["dur"].as_i64().unwrap_or(0) / 60) as i32, planned: vec![] }); }
    p.past.sort_by_key(|x| x.t);
    for (h, v) in k("achAuto").as_object().into_iter().flatten() { if v["lv"].as_i64().unwrap_or(0) >= 5 { p.hand.entry(hero(h)).or_insert(true); } } for (h, v) in k("achMan").as_object().into_iter().flatten() { if let Some(b) = v.as_bool() { p.hand.insert(hero(h), b); } }
    let l = |v: &Value| words(v); let old: Vec<_> = p.ach.values().map(|a| (a.title.clone(), a.n, a.m, a.at, a.done.clone(), a.todo.clone())).chain(k("achGame").as_object().into_iter().flatten().map(|(k, v)| { let t = match k.as_str() { "heroes" | "antiques" | "souvenirs" | "all" => k.clone(), _ => v["t"].as_str().unwrap_or(k).to_string() }; (t, v["n"].as_i64().unwrap_or(0), v["m"].as_i64().unwrap_or(0), v["at"].as_i64().unwrap_or(0), l(&v["done"]), l(&v["todo"])) }).collect::<Vec<_>>()).collect(); p.ach = ach::tidy(old);
    if p.mode.is_empty() { p.mode = k("mode").as_str().unwrap_or("win").into(); } if p.diff == 0 { p.diff = k("diff").as_i64().map(|d| d as i32 + 1).unwrap_or(1).clamp(1, 15); }
    (p.past.len() - r0, p.coll.len() - c0, p.ach.len())
}
fn copy() -> Option<(Value, Value, PathBuf)> { let o = old_dir()?; let c = data_dir().join("from_v39"); std::fs::create_dir_all(&c).ok()?; std::fs::copy(o.join("settings.json"), c.join("settings.json")).ok()?; let mut got = json_of(&o.join("collected.json")); if let Some(m) = got.as_object_mut() { m.remove("acct"); let _ = std::fs::write(c.join("collected.json"), Value::Object(m.clone()).to_string()); } Some((json_of(&c.join("settings.json")), got, o)) }
/// at the very first start
pub fn first(p: &mut Profile) { p.from = "new".into(); if let Some((s, g, _)) = copy() { let n = take(p, &s, &g); p.from = "v39".into(); log(&format!("taken over from the old version: {} runs, {} collected, {} achievements", n.0, n.1, n.2)); } let d = data_dir().join("profile.json"); if let Ok(t) = serde_json::to_string(p) { hub::save(&d, &t); } }
/// the button in the settings
pub fn again() -> Value { match copy() { Some((s, g, _)) => { let n = hub::with(|e| { e.dirty = true; take(&mut e.p, &s, &g) }); json!({"ok": true, "runs": n.0, "collected": n.1}) } None => json!({"ok": false}) } }

#[cfg(test)]
mod t { use super::*;
    #[test] fn takes_everything_once_and_cleans_the_doubles() {
        let s = json!({"coll": "{\"item_dc_apex\":true,\"item_dc_x\":false}", "history": "[{\"m\":\"1\",\"hero\":\"npc_dota_hero_kez\",\"win\":true,\"diff\":4,\"t\":5000,\"items\":[\"item_boots\"]}]", "myOD": "{\"1\":{\"win\":true,\"dur\":1800,\"hero\":\"kez\"},\"2\":{\"win\":false,\"dur\":600,\"hero\":\"mars\",\"t\":3},\"3\":{\"err\":\"x\"}}",
            "achAuto": "{\"kez\":{\"lv\":5}}", "achGame": "{\"progress 31 earn 80 upgrade points\":{\"n\":57,\"m\":80,\"at\":1,\"t\":\"PROGRESS 31 Earn 80 upgrade points\"},\"earn 80 upgrade points\":{\"n\":64,\"m\":80,\"at\":2,\"t\":\"Earn 80 upgrade points\"}}", "diff": "4"});
        let mut p = Profile::default(); take(&mut p, &s, &json!({"acct": 5, "items": {"item_dc_y": {}, "item_blink": {}}, "souvenirs": {}})); assert_eq!(p.past.len(), 2); assert_eq!((p.past[1].diff, p.past[1].mins), (Some(5), 30)); assert_eq!(p.coll.len(), 2); assert_eq!(p.ach.len(), 1); assert_eq!(p.ach.values().next().unwrap().n, 64); assert_eq!(p.diff, 5);
        take(&mut p, &s, &Value::Null); assert_eq!((p.past.len(), p.ach.len()), (2, 1)); }
}
/// --import <old data folder> <out.json>: what would be taken over, for a check
pub fn cli(from: &str, out: &str) { let d = Path::new(from); let mut p = Profile::default(); let n = take(&mut p, &json_of(&d.join("settings.json")), &json_of(&d.join("collected.json"))); let _ = std::fs::write(out, serde_json::to_string(&p).unwrap_or_default()); println!("{n:?}"); }
