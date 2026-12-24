//! The last run after it ended: numbers, what went well and what went wrong. Everything is measured against public runs or taken from the run itself, nothing is guessed.
use crate::{data::*, engine::*, tune};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// lines under "went well" and "went wrong", most telling first
const LINES: usize = 5;

/// everybody starts with boots
const START: i32 = 500;

/// Gold that went into something other than items after each shop: augments (many parts are sold with one inside), lives, re-rolls.
/// Taken from what was paid and what the bag is worth, so it needs no price of a single purchase.
fn beside(shops: &[ShopLog]) -> Vec<i32> {
    let start = shops.first().map(|s| if s.round > 2 { (s.worth - (s.gold - s.left).max(0)).max(START) } else { START }).unwrap_or(0); let (mut paid, mut most) = (0, 0);
    shops.iter().map(|s| { paid += (s.gold - s.left).max(0); most = most.max(paid + start - s.worth); most }).collect()
}
/// Every stage has one shop. Two in a row for the same one mean that the sign with the next stage was not readable.
/// One far ahead of a later one was misread and only its place in the row counts.
fn rounds(shops: &[ShopLog]) -> Vec<i32> { let mut v: Vec<i32> = Vec::new(); for (i, s) in shops.iter().enumerate() { let wrong = shops[i + 1..].iter().any(|l| l.round + 2 < s.round); let r = match v.last() { None if wrong => 2, Some(l) if wrong || s.round <= *l => (*l + if [4, 9].contains(l) { 2 } else { 1 }).min(14), _ => s.round }; v.push(r); } v }

/// Where an augment sits at the end: its item, or the only item of the bag that was built from it.
fn holder(d: &Data, bag: &[String], on: Option<&str>) -> Option<usize> {
    fn inside(d: &Data, id: &str, part: &str, deep: usize) -> bool { deep > 0 && d.parts(id).iter().any(|p| *p == part || inside(d, p, part, deep - 1)) }
    let on = on?; if let Some(i) = bag.iter().position(|b| b == on) { return Some(i); } let v: Vec<usize> = (0..bag.len()).filter(|i| inside(d, &bag[*i], on, 4)).collect(); if v.len() == 1 { Some(v[0]) } else { None }
}

/// value of everything in the bag
pub fn worth(d: &Data, bag: &[String]) -> i32 { bag.iter().map(|i| d.cost(i)).sum() }

pub fn recap(d: &Data, r: &Run, past: &[Past], thing: &dyn Fn(&str) -> Value) -> Value {
    let rounds = rounds(&r.shops); let won = r.won.unwrap_or(false); let hero = d.name(&r.hero); let g = |n: i32| d.gold(n); let pts = |i: &str| d.item_points(&r.hero, i, r.diff.max(1));
    let list = |v: &[String]| { let mut n: Vec<String> = v.iter().map(|i| d.name(i)).collect(); let last = n.pop().unwrap_or_default(); if n.is_empty() { last } else { d.say("{a} and {b}", &[("a", &n.join(if d.lang == "zh" { "、" } else { ", " })), ("b", &last)]) } };
    let (mut good, mut bad): (Vec<(f64, String)>, Vec<(f64, String)>) = Default::default();

    // items: the best and the weakest of what was finished
    let mut done: Vec<String> = r.items.iter().filter(|i| d.target(i)).cloned().collect(); done.sort_by(|a, b| pts(b).total_cmp(&pts(a))); done.dedup();
    let top: Vec<String> = done.iter().filter(|i| pts(i) >= tune::RECAP_STRONG).take(3).cloned().collect(); if !top.is_empty() { good.push((3.0, d.say("{items}: among the items that win most on {hero}.", &[("items", &list(&top)), ("hero", &hero)]))); }
    let weak: Vec<String> = done.iter().rev().filter(|i| pts(i) <= -tune::RECAP_WEAK && d.cost(i) >= tune::BIG).take(2).cloned().collect(); if !weak.is_empty() { bad.push((3.0, d.say("{items}: public runs with it on {hero} won less often than with other items for the same gold.", &[("items", &list(&weak)), ("hero", &hero)]))); }
    let loose: Vec<String> = r.items.iter().filter(|i| !d.target(i) && d.cost(i) > 0 && d.item(i).is_some()).cloned().collect(); let lost = worth(d, &loose); if lost >= tune::RECAP_IDLE { bad.push((2.0, d.say("{g} gold was still in parts at the end: {items}.", &[("g", &g(lost)), ("items", &list(&loose))]))); }
    let goals: Vec<String> = r.build.as_ref().map(|b| b.goals.iter().map(|g| g.id.clone()).collect()).unwrap_or_default(); let fin = goals.iter().filter(|i| r.items.contains(i)).count();
    if goals.len() >= 3 && fin == goals.len() { good.push((2.0, d.say("Every item of the last plan was finished, {n} of {m}.", &[("n", &fin.to_string()), ("m", &goals.len().to_string())]))); }
    else if r.round >= 12 && goals.len() >= 3 && fin + 2 <= goals.len() { bad.push((2.5, d.say("Only {n} of {m} planned items were finished.", &[("n", &fin.to_string()), ("m", &goals.len().to_string())]))); }

    // Item value after the last shop against the middle public run. Only praise: public runs come without the gold in their augments, so less in items says nothing about the player.
    let rows: Vec<(i32, i32, i32)> = r.shops.iter().zip(&rounds).filter(|(s, _)| s.worth > 0).map(|(s, n)| (*n, s.worth, d.held(r.diff, *n, 2) as i32)).filter(|x| x.2 > 0).collect();
    let late: Vec<&(i32, i32, i32)> = rows.iter().filter(|x| x.0 >= 4).collect();
    if let Some(x) = late.last() { if x.0 >= 8 && x.1 as f64 >= 1.05 * x.2 as f64 { good.push((4.0, d.say("Your items were worth {a} gold after the last shop, more than in most public runs ({b} in the middle).", &[("a", &g(x.1)), ("b", &g(x.2))]))); } }

    // gold carried out of a shop that did not finish anything in the next one
    let idle = r.shops.windows(2).zip(&rounds).filter(|(w, _)| w[0].left >= tune::RECAP_IDLE && !w[1].bought.iter().any(|b| d.target(b))).map(|(w, n)| (w[0].left, *n)).chain(r.shops.last().zip(rounds.last()).filter(|(s, _)| s.left >= tune::RECAP_IDLE).map(|(s, n)| (s.left, *n))).max();
    if let Some((left, round)) = idle { bad.push((3.5, d.say("You left the shop before {round} with {g} gold, and it didn't finish an item in the next shop either.", &[("round", &stage(d, round)), ("g", &g(left))]))); }

    // deaths, only when they were counted
    if r.counted { let n = r.deaths.len(); let mut by: BTreeMap<i32, usize> = BTreeMap::new(); for x in &r.deaths { *by.entry(*x).or_default() += 1; }
        if n <= 2 && r.round >= 8 { good.push((3.5, if n == 0 { d.tr("You never died.") } else { d.say("You died only {n} times.", &[("n", &n.to_string())]) })); }
        else if let Some((round, k)) = by.iter().max_by_key(|(r, k)| (**k, **r)).filter(|_| n >= 5) { bad.push((3.8, if *k >= 3 { d.say("You died {n} times, most often in {round} ({k}).", &[("n", &n.to_string()), ("round", &stage(d, *round)), ("k", &k.to_string())]) } else { d.say("You died {n} times.", &[("n", &n.to_string())]) })); } }

    // souvenirs
    let mut so: Vec<(f64, &String)> = r.souvs.iter().map(|s| (d.souv_points(&r.hero, s), s)).collect(); so.sort_by(|a, b| b.0.total_cmp(&a.0));
    if let Some((p, s)) = so.first() { if *p >= tune::RECAP_WEAK { good.push((2.5, d.say("{name}: a souvenir that wins more than most on {hero}.", &[("name", &d.name(s)), ("hero", &hero)]))); } }
    if let Some((p, s)) = so.last() { if *p <= -tune::RECAP_WEAK { bad.push((1.5, d.say("{name}: a souvenir that wins less than most on {hero}.", &[("name", &d.name(s)), ("hero", &hero)]))); } }

    let pick = |mut v: Vec<(f64, String)>| { v.sort_by(|a, b| b.0.total_cmp(&a.0)); v.into_iter().take(LINES).map(|x| x.1).collect::<Vec<_>>() };
    let same: Vec<&Past> = past.iter().filter(|p| p.hero == r.hero).collect(); let spent: i32 = r.shops.iter().map(|s| (s.gold - s.left).max(0)).sum();
    let beside = beside(&r.shops); let mut sum = 0; let paid: Vec<i32> = r.shops.iter().map(|s| { sum += (s.gold - s.left).max(0); sum }).collect();
    json!({"won": won, "hero": thing(&r.hero), "diff": if r.diff_sure { d.diff(r.diff) } else { String::new() }, "mins": r.clock / 60, "level": r.level, "round": r.round, "t": r.t0,
        "good": pick(good), "bad": pick(bad), "items": r.items.iter().map(|i| thing(i)).collect::<Vec<_>>(), "souvenirs": r.souvs.iter().map(|i| thing(i)).collect::<Vec<_>>(),
        "augments": r.augs.iter().map(|a| { let mut o = thing(&a.id); o["tier"] = d.tr(TIERS[a.tier.min(4)]).into(); o["rank"] = a.tier.min(4).into(); o["on"] = holder(d, &r.items, a.on.as_deref()).into(); o }).collect::<Vec<_>>(), "mates": r.mates.iter().map(|i| thing(i)).collect::<Vec<_>>(),
        "deaths": if r.counted { json!(r.deaths.len()) } else { Value::Null }, "spent": spent, "rolls": r.shops.iter().map(|s| s.rolls).sum::<i32>(), "worth": worth(d, &r.items), "beside": beside.last().copied().unwrap_or(0),
        "runs": same.len(), "wins": same.iter().filter(|p| p.won).count(),
        "shops": r.shops.iter().enumerate().map(|(i, s)| { let mut b = s.bought.clone(); b.dedup(); json!({"round": rounds[i], "beside": beside[i], "paid": paid[i], "gold": s.gold, "left": s.left, "worth": s.worth, "public": if s.worth > 0 { d.held(r.diff, rounds[i], 2) as i32 } else { 0 }, "bought": b.iter().map(|i| thing(i)).collect::<Vec<_>>()}) }).collect::<Vec<_>>()})
}
/// a round the way Dota names it
pub fn stage(d: &Data, r: i32) -> String {
    match r { 15.. => d.tr("Encore"), 14 => d.tr("Grand Finale"), 5 | 10 => d.say("Sideshow {n}", &[("n", &(r / 5).to_string())]),
        r => { let (s, n) = (((r - 1) / 5 + 1).to_string(), (r - 1) % 5 + 1); if n == 4 { if d.lang == "en" { format!("Stage {s}-Finale") } else { d.say("Stage {s}: Finale", &[("s", &s)]) } } else { d.say("Stage {s}-{n}", &[("s", &s), ("n", &n.to_string())]) } } }
}
