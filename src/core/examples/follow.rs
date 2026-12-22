//! Plays made-up runs in which the player does exactly what the app says. Shops are drawn from how often items really showed up in
//! public runs, gold from what players of that difficulty really had. Shows whether the advice alone leads to finished builds.
//! usage: follow <data folder> [runs per hero and difficulty]
use mom_core::{data::*, engine::*, game::*, plan::*, read::*, build::*, tune};
use std::collections::*;
struct Rng(u64); impl Rng { fn f(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % 1_000_000) as f64 / 1e6 } }
fn upper(d: &Data, id: &str) -> String { d.name(id).to_uppercase() }
fn main() {
    let a: Vec<String> = std::env::args().collect(); let n: u64 = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(3); let show = a.get(3).cloned(); let heroes = Data::from_dir(a[1].as_ref()).heroes();
    let jobs: Vec<(String, i32, u64)> = heroes.iter().flat_map(|h| [3, 5, 7].into_iter().flat_map(move |df| (0..n).map(move |i| (h.clone(), df, i)))).filter(|j| show.as_ref().is_none_or(|s| j.0.ends_with(s.as_str()) && j.2 == 0)).collect();
    let k = std::thread::available_parallelism().map(|x| x.get() - 4).unwrap_or(4).max(1); let next = std::sync::atomic::AtomicUsize::new(0); let out = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| for _ in 0..k { s.spawn(|| { let mut e = Engine::new(Data::from_dir(a[1].as_ref()), Profile::default(), Run::default(), None);
        loop { let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let Some(j) = jobs.get(i) else { break }; let r = play(&mut e, &j.0, j.1, j.2, show.is_some()); out.lock().unwrap().push((j.clone(), r)); } }); });
    let v = out.into_inner().unwrap();
    for df in [3, 5, 7] { let r: Vec<&Res> = v.iter().filter(|x| x.0.1 == df).map(|x| &x.1).collect(); let c = r.len() as f64; if c == 0.0 { continue; } let av = |f: &dyn Fn(&Res) -> f64| r.iter().map(|x| f(x)).sum::<f64>() / c;
        println!("difficulty {df}: {} runs | build at the end {:.1} items, finished {:.1}, whole build finished in {:.0}% of runs before the final boss | first build {:.0}, items held {:.0}, gold earned {:.0}, left {:.0} | changes {:.1} | steps not possible {:.0} | big items finished {:.1}", r.len(), av(&|x| x.goals as f64), av(&|x| x.done as f64), 100.0 * av(&|x| (x.goals == x.done) as i32 as f64), av(&|x| x.first as f64), av(&|x| x.held as f64), av(&|x| x.gold as f64), av(&|x| x.left as f64), av(&|x| x.changes as f64), av(&|x| x.bad as f64) * c, av(&|x| x.big as f64)); }
    let mut w: Vec<_> = v.iter().filter(|x| x.1.goals > x.1.done).collect(); w.sort_by_key(|x| std::cmp::Reverse(x.1.goals - x.1.done)); for x in w.iter().take(8) { println!("   {} d{} #{}: {}/{} {:?}", x.0.0, x.0.1, x.0.2, x.1.done, x.1.goals, x.1.miss); }
}
#[derive(Default)] struct Res { goals: usize, done: usize, big: usize, first: i32, held: i32, gold: i32, left: i32, changes: i32, bad: u32, miss: Vec<String> }

fn play(e: &mut Engine, hero: &str, df: i32, seed: u64, show: bool) -> Res {
    let mut rng = Rng(0x9E3779B97F4A7C15 ^ (seed + 1) * 7919 ^ (df as u64) << 40 ^ hero.bytes().fold(7u64, |a, b| a.wrapping_mul(131).wrapping_add(b as u64)) << 8); for _ in 0..9 { rng.f(); }
    let mut res = Res::default(); let mut g = Game { event: true, id: format!("sim{hero}{df}{seed}"), state: "game_in_progress".into(), hero: hero.into(), level: 1, gold: 600, alive: true, ..Default::default() }; let mut t = 1_000_000i64;
    e.p.diff = df; e.game(t, g.clone()); res.first = e.run.build.as_ref().map(|b| b.cost).unwrap_or(0); let targets: Vec<String> = e.d.items.keys().filter(|i| e.d.buildable(i)).cloned().collect(); let last = e.d.last(df).min(13); let mut tot = 600;
    for r in 1..=last {
        let inc = ((e.d.held(df, r, 1) - if r > 1 { e.d.held(df, r - 1, 1) } else { 600.0 }).max(200.0) * e.d.hero_eco(hero) / tune::GOLD_TO_ITEMS) as i32; g.gold += inc; tot += inc; g.level = 1 + r * 2; t += 120_000;
        // what this round's shop and its re-rolls bring up
        let mut deck: Vec<String> = targets.iter().filter(|i| !g.items.contains(i) && (e.d.items[*i].heroes.is_empty() || e.d.items[*i].heroes.contains(&g.hero))).filter(|i| { let p = e.d.parts(i).iter().any(|p| g.items.contains(p)); rng.f() < e.d.chance(&g.hero, i, r, p) }).cloned().collect();
        for i in (1..deck.len()).rev() { let j = (rng.f() * (i + 1) as f64) as usize; deck.swap(i, j.min(i)); }
        let mut pinned: Vec<String> = e.run.shops.last().map(|_| vec![]).unwrap_or_default(); if let Some(p) = &e.run.build { let _ = p; } pinned.append(&mut PINS.with(|p| p.borrow_mut().remove(&g.id).unwrap_or_default()));
        let mut free = 2; let mut cost = 47 + r * 14; let mut looks = 0; let mut cols: Vec<String> = pinned.iter().filter(|p| !g.items.contains(p)).cloned().collect(); let f = 1.0 + (r % 4) as f64 * 0.01; let mut life = true;
        deck.truncate(15); while cols.len() < 5 { match deck.pop() { Some(c) => if !cols.contains(&c) { cols.push(c) }, None => break } }
        loop { looks += 1; if looks > 40 { break; }
            // the shop as text
            let mut ls = vec![]; let mut pins = vec![]; let mut l = |s: String, x: f64, y: f64| { let w = s.len() as f64 * 0.0045; ls.push(Line { s, x, y, w, h: 0.012, ..Default::default() }); };
            for (i, c) in cols.iter().enumerate() { let x = 0.14 + 0.118 * i as f64; let n = upper(&e.d, c); let w = n.len() as f64 * 0.0045; l(n, x - w / 2.0, 0.1156); let mut bag = g.items.clone(); let mut tot = (e.d.items[c].recipe as f64 * f).round() as i32; let mut y = 0.278;
                for p in e.d.parts(c) { let own = bag.iter().position(|b| b == p).map(|k| { bag.remove(k); }).is_some(); l(upper(&e.d, p), x - 0.0262, y); if own { l("OWNED".into(), x - 0.0262, y + 0.017); } else { let v = (e.d.cost(p) as f64 * f).round() as i32; tot += v; l(mom_core::text::gold(v), x - 0.0262, y + 0.017); } y += 0.11; }
                if e.d.items[c].recipe > 0 { l(mom_core::text::gold((e.d.items[c].recipe as f64 * f).round() as i32), x - 0.0262, y + 0.012); } let s = format!("TOTAL: {}", mom_core::text::gold(tot)); let w = s.len() as f64 * 0.0045; l(s, x - w / 2.0, 0.234); pins.push(Pin { x, on: pinned.contains(c), aug: false }); }
            l("LIVES".into(), 0.80, 0.668); if life { l("680".into(), 0.802, 0.766); } l(if free > 0 { format!("Re-roll Shop FREE ({free})") } else { format!("Re-roll Shop {cost}") }, 0.499, 0.817); l(if r > 5 { "STAGE 2-1".into() } else { String::from("x") }, 0.1, 0.01);
            let sc = Screen { ar: 16.0 / 9.0, lines: ls, pins, icons: vec![] }; e.run.round = r; for _ in 0..3 { t += 400; e.game(t, g.clone()); e.screen(t, &sc, &Extra::default(), None); }
            let Some(s) = &e.shop else { break }; let Some(st) = s.plan.iter().find(|s| !s.done && (s.buys() || (s.kind == Kind::Pin && !pinned.contains(&s.id)))).cloned() else { break };
            if show { println!("[r{r} {}g] {}   | shop: {}", g.gold, e.say(&st), cols.iter().map(|c| e.d.name(c)).collect::<Vec<_>>().join(", ")); }
            if st.price > g.gold { res.bad += 1; eprintln!("too dear: {} with {}", e.say(&st), g.gold); break; } g.gold -= st.price; t += 1500;
            match st.kind { Kind::Item | Kind::Finish => { let mut b = g.items.clone(); need(&e.d, &st.id, &mut b, &mut Vec::new()); b.push(st.id.clone()); g.items = b; cols.retain(|c| *c != st.id); } Kind::Part => { let price = cols.iter().any(|c| e.d.parts(c).contains(&st.id)); if !price { res.bad += 1; eprintln!("part not there: {} in {:?}, plan {:?}", e.say(&st), cols, s.why); } g.items.push(st.id.clone()); }
                Kind::Pin => pinned.push(st.id.clone()), Kind::Life => life = false,
                Kind::Reroll => { if free > 0 { free -= 1; } else { cost += 30; } cols.retain(|c| pinned.contains(c)); while cols.len() < 5 { match deck.pop() { Some(c) => if !cols.contains(&c) { cols.push(c) }, None => break } } if cols.len() <= pinned.len() && deck.is_empty() && free == 0 { break; } }
                _ => res.bad += 1 }
            if g.items.len() > 9 { res.bad += 1; eprintln!("no slot: {} {:?}", e.say(&st), g.items); }
        }
        pinned.retain(|p| !g.items.contains(p)); PINS.with(|p| p.borrow_mut().insert(g.id.clone(), pinned)); e.game(t + 100, g.clone()); if show { if let Some(b) = &e.run.build { println!("   = build {} | budget {} | bag {}", b.goals.iter().map(|x| format!("{}{}", e.d.name(&x.id), if x.need == 0 { "*" } else { "" })).collect::<Vec<_>>().join(", "), b.budget, g.items.iter().map(|x| e.d.name(x)).collect::<Vec<_>>().join(", ")); } } e.close(t + 200);
    }
    if let Some(b) = &e.run.build { res.goals = b.goals.len(); res.done = b.goals.iter().filter(|x| g.items.contains(&x.id)).count(); res.miss = b.goals.iter().filter(|x| !g.items.contains(&x.id)).map(|x| e.d.name(&x.id)).collect(); }
    res.big = g.items.iter().filter(|i| e.d.target(i)).count(); res.held = g.items.iter().map(|i| e.d.cost(i)).sum(); res.gold = tot; res.left = g.gold; res.changes = e.run.changes; res
}
thread_local! { static PINS: std::cell::RefCell<HashMap<String, Vec<String>>> = std::cell::RefCell::new(HashMap::new()); }
