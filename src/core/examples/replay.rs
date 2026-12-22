//! Plays recorded games through the engine and checks the promises that must always hold.
//! usage: replay <data folder> <games.jsonl> <shop_ocr_log.jsonl> [match id to print]
//! The recorded players followed the advice of their time, so what they bought is theirs; the checks are about the advice, not about them.
use mom_core::{data::*, engine::*, game::*, plan::*, read::*, build::*};
use std::collections::*;
fn main() {
    let a: Vec<String> = std::env::args().collect(); let d = Data::from_dir(a[1].as_ref()); let want = a.get(4).cloned();
    let mut ev: Vec<(i64, u8, serde_json::Value)> = Vec::new();
    for l in std::fs::read_to_string(&a[2]).unwrap().lines() { if let Ok(v) = serde_json::from_str::<serde_json::Value>(l) { ev.push((v["t"].as_i64().unwrap_or(0) * 1000, 0, v)); } }
    for l in std::fs::read_to_string(&a[3]).unwrap().lines() { if let Ok(v) = serde_json::from_str::<serde_json::Value>(l) { ev.push((v["t"].as_i64().unwrap_or(0) * 1000 + 500, 1, v)); } }
    ev.sort_by_key(|e| (e.0, e.1));
    let mut e = Engine::new(d, Profile { diff: 2, ..Default::default() }, Run::default(), None); let mut last_screen = 0i64; let mut bad: BTreeMap<&str, u32> = BTreeMap::new(); let mut ex: Vec<String> = Vec::new();
    let (mut plans, mut shops, mut changes, mut why) = (0u32, 0u32, 0u32, BTreeMap::<String, u32>::new()); let mut kinds: BTreeMap<String, u32> = BTreeMap::new(); let mut seen_made = (0i64, 0i64); let mut runs: BTreeMap<String, (String, i32, Vec<String>, Vec<String>, i32, i32, Vec<String>)> = BTreeMap::new(); let mut unready = 0;
    let mut kept: Vec<Step> = Vec::new(); let clock = std::time::Instant::now(); let mut slow = 0f64; let mut looks = 0;
    let mut fail = |k: &'static str, s: String| { *bad.entry(k).or_default() += 1; if ex.len() < 12 { ex.push(format!("{k}: {s}")); } };
    for (t, k, v) in &ev {
        if last_screen > 0 && t - last_screen > 12_000 && e.shop.is_some() { if e.shop.as_ref().unwrap().made == 0 { unready += 1; } e.close(last_screen + 6_000); }
        if *k == 0 {
            let g = Game { event: true, id: v["m"].as_str().unwrap_or("").into(), state: v["st"].as_str().unwrap_or("").to_lowercase(), won: match v["win"].as_str() { Some("radiant") => Some(true), Some("dire") => Some(false), _ => None }, clock: v["c"].as_i64().unwrap_or(0) as i32, hero: v["h"].as_str().filter(|h| !h.is_empty()).map(|h| format!("{HERO}{h}")).unwrap_or_default(), level: v["l"].as_i64().unwrap_or(0) as i32, gold: v["g"].as_i64().unwrap_or(0) as i32, alive: true,
                items: v["items"].as_array().into_iter().flatten().filter_map(|x| x[1].as_str().map(String::from)).collect(), souvs: v["b"].as_array().into_iter().flatten().filter_map(|x| x.as_str().and_then(|n| n.find("dark_carnival_relic_").map(|k| format!("item_{}", &n[k..])))).collect(), shard: v["b"].as_array().is_some_and(|b| b.iter().any(|x| x.as_str().is_some_and(|s| s.contains("aghanims_shard")))), ..Default::default() };
            e.game(*t, g);
        } else { let Ok(mut s) = serde_json::from_value::<Screen>(v.clone()) else { continue }; s.ar = 16.0 / 9.0; let t1 = std::time::Instant::now(); e.screen(*t, &s, &Extra::default(), None); slow = slow.max(t1.elapsed().as_secs_f64() * 1000.0); looks += 1; last_screen = *t; }
        if want.as_ref() == Some(&e.run.id) { for l in &e.log { println!("[{} r{} d{} {}g] {l}", (t - e.run.t0) / 1000, e.run.round, e.run.diff, e.g.gold); } } e.log.clear();
        if let Some(b) = &e.run.build { runs.insert(e.run.id.clone(), (e.run.hero.clone(), e.run.diff, b.goals.iter().map(|g| g.id.clone()).collect(), e.run.items.clone(), e.run.changes, b.budget, e.run.first.clone())); }
        let (Some(s), Some(b)) = (&e.shop, &e.run.build) else { continue }; if s.made == 0 { continue; }
        // ---- the promises ----
        let d = &e.d; if (s.opened, s.made) != seen_made {
            if s.opened != seen_made.0 { shops += 1; } else { *why.entry(s.why.clone()).or_default() += 1; if s.why == "more was read" { let same = kept.iter().filter(|k| k.buys() && k.kind != Kind::Reroll).all(|k| s.plan.iter().any(|p| p.id == k.id && p.price == k.price && p.kind == k.kind)); if !same { fail("shown step vanished", format!("{:?}", s.why)); } } else { changes += 1; } }
            seen_made = (s.opened, s.made); plans += 1; let mut gold = e.g.gold; let mut bag = e.g.items.clone(); let mut ids = HashSet::new();
            for p in s.plan.iter().filter(|p| !p.done) { *kinds.entry(format!("{:?}", p.kind)).or_default() += 1;
                if p.buys() { gold -= p.price; if gold < 0 { fail("not affordable", format!("{} with {} gold at {t}", e.say(p), e.g.gold)); } }
                if p.buys() && p.kind != Kind::Part && !ids.insert(p.id.clone()) { fail("same thing twice", e.say(p)); }
                match p.kind { Kind::Item | Kind::Finish if p.id != "item_aghanims_shard" => { if d.boots(&p.id) && bag.iter().any(|i| d.boots(i) && !d.inside(i, &p.id)) && !e.run.items.is_empty() && !b.has(&p.id) && p.goal.is_none() { fail("second boots", e.say(p)); } if bag.contains(&p.id) && p.goal.is_none() { fail("already owned", e.say(p)); } need(d, &p.id, &mut bag, &mut Vec::new()); bag.push(p.id.clone()); }
                    Kind::Part => { bag.push(p.id.clone()); let g = p.goal.clone().unwrap_or_default(); if !s.plan.iter().any(|x| x.id == g && matches!(x.kind, Kind::Later | Kind::Item | Kind::Finish)) { fail("parts without the finishing step", e.say(p)); } }
                    Kind::Augment => if let Some(on) = &p.on { let a = d.affix(&p.id).unwrap(); if a.pool != "Item" { fail("augment tied to an item for no reason", e.say(p)); } if !bag.contains(on) { fail("augment for an item not owned", e.say(p)); } }, _ => {} }
                if bag.len() > e.g.items.len().max(9) && matches!(p.kind, Kind::Item | Kind::Part | Kind::Finish) { fail("no slot", e.say(p)); }
                let real = s.now.cols.iter().any(|c| c.id == p.id || p.col.as_deref() == Some(&c.id)) || s.now.offers.iter().any(|o| o.id == p.id) || matches!(p.kind, Kind::Life | Kind::Reroll | Kind::Save | Kind::Later) || !p.why.is_empty(); if !real { fail("not in the shop", e.say(p)); } }
            if bag.iter().filter(|i| d.boots(i)).count() > 1 && e.g.items.iter().filter(|i| d.boots(i)).count() <= 1 { fail("second boots", format!("{:?}", bag)); }
        } kept = s.plan.clone();
    }
    println!("{} runs, {shops} shops, {plans} plans ({unready} shops never read well enough), {looks} looks, {:.1} ms at most, {:.1} s in all", runs.len(), slow, clock.elapsed().as_secs_f64());
    println!("made again after the first plan: {changes} for a reason {why:?}"); println!("steps: {kinds:?}"); println!("broken promises: {bad:?}"); for x in ex { println!("   {x}"); }
    let mut ch: Vec<i32> = runs.values().map(|r| r.4).collect(); ch.sort(); let full: Vec<_> = runs.iter().filter(|r| r.1.3.iter().map(|i| e.d.cost(i)).sum::<i32>() > 18_000).collect();
    println!("build changes per run: middle {}, most {}", ch.get(ch.len() / 2).unwrap_or(&0), ch.last().unwrap_or(&0));
    let mut first = Vec::new(); let mut real = Vec::new(); for r in &full { first.push(r.1.6.iter().map(|i| e.d.cost(i)).sum::<i32>()); real.push(r.1.3.iter().map(|i| e.d.cost(i)).sum::<i32>()); } let over = first.iter().zip(&real).filter(|(a, b)| a > b).count(); let med = |v: &Vec<i32>| { let mut v = v.clone(); v.sort(); v.get(v.len() / 2).copied().unwrap_or(0) };
    println!("{} full runs: first build costs {} (middle), items really held at the end {}; first build dearer than that in {over}", full.len(), med(&first), med(&real));
}
