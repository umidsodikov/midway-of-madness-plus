//! The smaller decisions: which hero, which skill, which reward, how the team stands.
use crate::{augs, build::Ctx, data::*, game::*, read::*, text::*, tune};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Pick { pub id: String, pub score: f64, pub why: Vec<String>, pub need: bool }
/// heroes for the pick screen, best first. `record`: own (weighted wins, weighted runs) per hero; `need`: heroes an achievement still needs
pub fn picks(d: &Data, allies: &[String], diff: i32, record: &HashMap<String, (f64, f64)>, need: &HashSet<String>) -> Vec<Pick> {
    let base = d.event["baseline_winrate"].as_f64().unwrap_or(0.0); let st = |h: &str| -> Vec<f64> { d.t["STRENGTH"][d.short(h)].as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(1.0)).collect()).unwrap_or(vec![1.0; 4]) };
    let (bars, low) = team(d, allies); let mut v: Vec<Pick> = d.heroes().into_iter().filter(|h| !allies.contains(h)).map(|h| {
        let e = &d.event["heroes"][&h]; let mut why: Vec<(f64, String)> = Vec::new();
        // learned from every public run, lost ones too, at equal difficulty and team experience; the plain win rates are only used without it
        if let Some((own, with)) = d.team_points(&h, allies, diff) {
            why.push((own, if own >= 0.0 { d.tr("wins more runs than most") } else { d.tr("loses more runs than most") }));
            for (a, x) in allies.iter().zip(with) { why.push((x, d.say(if x >= 0.0 { "good with {name}" } else { "weaker with {name}" }, &[("name", &d.name(a))]))); }
        } else {
        if let Some(w) = e["winrate"].as_f64() { why.push((((w - base) * 0.6).clamp(-8.0, 8.0), if w >= base { d.tr("strong in event runs") } else { d.tr("weak in event runs") })); }
        for a in allies { if let Some(s) = e["synergies"].as_array().into_iter().flatten().find(|s| s["partner"] == a.as_str()) { let n = s["games"].as_f64().unwrap_or(0.0); let x = s["synergy_delta"].as_f64().unwrap_or(0.0) * n / (n + 500.0); why.push((x, d.say(if x >= 0.0 { "good with {name}" } else { "weaker with {name}" }, &[("name", &d.name(a))]))); } }
        }
        if !allies.is_empty() {
            if bars[low] < 0.5 { let x = (st(&h)[low] - 1.5) * tune::GAP_POINTS; if x > 0.0 { why.push((x, d.say("adds {bar}", &[("bar", &d.tr(BARS[low]).to_lowercase())]))); } }
            let has = |r: &str| allies.iter().any(|a| d.role(a) == r);
            for (r, t) in [("front", "team has no frontliner"), ("heal", "team has no healer")] { if !has(r) && d.role(&h) == r { why.push((tune::GAP_POINTS, d.tr(t))); } }
        }
        if let Some((w, n)) = record.get(&h).filter(|r| r.1 >= 1.5) { let x = ((w / n - 0.5) * 6.0 * n / (n + 4.0)).clamp(-3.0, 3.0); why.push((x, if x >= 0.0 { d.tr("you do well on it") } else { d.tr("you lost more on it") })); }
        let nd = need.contains(&h); if nd { why.push((tune::STILL_NEEDED, d.tr("needed for the achievement"))); }
        let score = (why.iter().map(|w| w.0).sum::<f64>() * 10.0).round() / 10.0; why.retain(|w| w.0.abs() >= 0.4); why.sort_by(|a, b| b.0.total_cmp(&a.0));
        Pick { id: h, score, why: why.into_iter().filter(|w| w.0 > 0.0 || score < 0.0 || w.0 <= -1.0).map(|w| w.1).take(3).collect(), need: nd } }).collect();
    v.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.id.cmp(&b.id))); v
}
/// what to expect on a difficulty: the text and what goes into its {placeholders}. The win rates come with the model, so they follow its daily training
pub fn odds(d: &Data, diff: i32) -> (&'static str, Vec<(&'static str, String)>) {
    let r = &d.model["rates"]; let k = diff.clamp(1, 8).to_string(); let n = |v: &serde_json::Value| v[0].as_f64().filter(|x| (0.0..=100.0).contains(x)).map(|x| x.round() as i32);
    let (Some(runs), Some(all), Some(top)) = (n(&r["runs"]["by_diff"][&k]), n(&r["by_diff"][&k]["all"]), n(&r["by_diff"][&k]["top"])) else { return (ODDS_PLAIN, vec![]) };
    let name = if diff >= 8 { d.tr("level 8 and up") } else { d.diff(diff.max(1)) };
    (ODDS, vec![("name", name), ("runs", runs.to_string()), ("all", all.to_string()), ("top", top.to_string()), ("lost", (100 - top).to_string())])
}
pub const ODDS_TITLE: &str = "No guide wins every run.";
pub const ODDS: &str = "On {name}, {runs}% of public runs are won. Among players who reached the final boss there, {all}% won. Of those whose items, souvenirs and augments our model rates best, {top}% won, so about {lost} in 100 still lost. How you play, your team and luck count too.";
pub const ODDS_PLAIN: &str = "Midway of Madness Plus follows what won most often in public runs, but even the best-rated choices often lose. How you play, your team and luck count too.";
pub const BARS: [&str; 4] = ["Wave clear", "Boss damage", "Control", "Sustain"];
/// how much of each strength the team has (0 to 1) and which is lowest
pub fn team(d: &Data, heroes: &[String]) -> ([f64; 4], usize) {
    let mut b = [0.0; 4]; for h in heroes { if let Some(a) = d.t["STRENGTH"][d.short(h)].as_array() { for i in 0..4 { b[i] += a[i].as_f64().unwrap_or(1.0) / 3.0 / heroes.len().max(1) as f64; } } }
    let low = (0..4).min_by(|a, b2| b[*a].total_cmp(&b[*b2])).unwrap_or(0); (b, low)
}

// ---- skills ----
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Skills { pub free: i32, pub next: Option<String>, /// (hero level, skill)
    pub plan: Vec<(i32, String)>, pub list: Vec<Skill> }
fn bare(s: &str) -> &str { s.trim_end_matches("_dc") }
/// `early`: a souvenir lets the ultimate be learned at level 1, up to this many ranks. The next ranks then come at 6, 12 and 18
fn learnable(ult: bool, rank: i32, lvl: i32, early: Option<i32>) -> bool { if ult { let r: &[i32] = match early { Some(m) => &[1, 6, 12, 18][..m.clamp(1, 4) as usize], None => &[6, 12, 18] }; (rank as usize) < r.len() && lvl >= r[rank as usize] } else { rank < 4 && lvl > 2 * rank } }
/// `base`: the hero's own four skills, seen before Scepter or Shard added others; `gift`: levels that cost no point
pub fn skills(d: &Data, g: &Game, base: &[String], gift: i32, early_ult: Option<i32>) -> Skills {
    let own: Vec<&Skill> = g.skills.iter().filter(|s| base.contains(&s.name)).collect(); if own.len() < base.len() || own.len() < 4 { return Skills { list: g.skills.clone(), ..Default::default() }; }
    let order: Vec<String> = d.skills[&g.hero]["o"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(|s| bare(s).to_string())).collect();
    let mut rank: HashMap<&str, i32> = own.iter().map(|s| (s.name.as_str(), s.level)).collect(); let spent: i32 = own.iter().map(|s| s.level).sum(); let free = (g.level - spent - g.attr + gift).max(0);
    let next = |rank: &HashMap<&str, i32>, lvl: i32| -> Option<String> {
        let ok = |s: &&&Skill| learnable(s.ult, rank[s.name.as_str()], lvl, early_ult);
        // with such a souvenir the ultimate comes first: the order below is from runs without it
        if early_ult.is_some() { if let Some(s) = own.iter().filter(ok).find(|s| s.ult) { return Some(s.name.clone()); } }
        // the order that won most, as far as it goes
        let mut n: HashMap<&str, i32> = HashMap::new();
        for o in &order { let k = n.entry(o.as_str()).or_insert(0); *k += 1; if let Some(s) = own.iter().find(|s| bare(&s.name) == o) { if rank[s.name.as_str()] < *k && ok(&s) { return Some(s.name.clone()); } } }
        if let Some(s) = own.iter().filter(ok).find(|s| s.ult) { return Some(s.name.clone()); }
        own.iter().filter(ok).max_by_key(|s| (rank[s.name.as_str()], order.iter().filter(|o| *o == bare(&s.name)).count())).map(|s| s.name.clone())
    };
    let now = if free > 0 { next(&rank, g.level) } else { None };
    let (mut plan, mut lvl, mut pts) = (Vec::new(), g.level, free);
    for _ in 0..6 { if pts <= 0 { lvl += 1; pts = 1; } if lvl > 30 { break; } let s = next(&rank, lvl); if let Some(n) = &s { if let Some(o) = own.iter().find(|o| o.name == *n) { *rank.get_mut(o.name.as_str()).unwrap() += 1; } } plan.push((lvl, s.unwrap_or_default())); pts -= 1; }
    Skills { free, next: now, plan, list: g.skills.clone() }
}

// ---- reward rounds ----
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Opt { pub id: String, pub name: String, pub score: f64, pub why: String, pub x: f64, pub y: f64, pub icon: String }
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Reward { pub npc: String, pub opts: Vec<Opt>, /// nothing is clearly better
    pub close: bool }
const NPC: [(&str, &str, &str, &str); 7] = [("event_npc_tiny_", "Tubby", "Tubby", ""), ("event_npc_tonko_", "Tonko", "Keeno", ""), ("event_npc_glass_cannon", "Bashy", "Bashy", "glass_cannon"), ("event_npc_splashy_", "Splashy", "Splashy", ""), ("event_npc_zappy_", "Zappy", "Zappy", ""), ("event_npc_life_broker_", "LifeBroker", "Life Broker", "trade_shop_discount"), ("event_npc_", "", "", "")];

/// Visitors who offer a service or a gamble: (title of the card, visitor, visitor and option in the measured results, name, what it does)
const CARDS: [(&str, &str, &str, &str, &str, &str); 11] = [
    ("scrapitem", "Recycleseus", "Scrappy", "scrap", "Scrap Item", "only with an item your build doesn't need"), ("tuneaugments", "Smitty", "AugmentTuner", "reroll", "Tune Augments", "best with augments of skills you hardly use"),
    ("duplicateaugment", "Ditto", "Ditto", "duplicate", "Duplicate Augment", "best with an item that holds good augments"), ("fillaugmentslots", "Shifty", "AugmentSmith", "fill", "Fill Augment Slots", ""),
    ("reachforthechest", "Fortuna", "OgreMagi", "random_gold", "Reach for the Chest", "more gold than the safe option in most runs"), ("safeoption", "Fortuna", "OgreMagi", "gain", "Safe Option", ""),
    ("taketheegg", "Eggmund", "EggKeeper", "take_egg", "Take the Egg", "less healing, gold for the team after the next boss"), ("turnintheegg", "Eggmund", "EggKeeper", "turn_in_egg", "TURN IN THE EGG", "gold for the team now"),
    ("doubleornothing", "Eggmund", "EggKeeper", "double_or_nothing", "Double or Nothing", "twice the gold if nobody breaks it"),
    ("purchasethetome", "Rubick", "Rubick", "buy_item_dark_carnival_tome_of_aghanim", "Purchase the Tome", ""), ("purchasethescroll", "Rubick", "Rubick", "buy_item_dark_carnival_scroll_of_aghanim", "Purchase the Scroll", "")];

fn measured(d: &Data, npc: &str, opt: &str, hero: &str) -> Option<(f64, f64)> { let e = &d.rewards[npc][opt]; let v = e["v"].as_f64()?; Some((e["h"][hero].as_f64().unwrap_or(v), e["n"].as_f64().unwrap_or(0.0))) }

pub fn reward(d: &Data, sc: &Screen, c: &Ctx) -> Option<Reward> {
    let k = if sc.ar > 0.5 { sc.ar / (16.0 / 9.0) } else { 1.0 };
    let ls: Vec<(String, &Line)> = sc.lines.iter().map(|l| (norm(&l.s), l)).filter(|(n, l)| n.len() >= 4 && l.y > 0.15 && l.y < 0.85).collect();
    if ls.iter().any(|l| l.0.contains("rerollshop") || l.0.contains("limitedtimeoffer")) { return None; }
    let has = |t: &str| ls.iter().any(|l| l.0.contains(t)); let title = |s: &str| { let up = s.chars().filter(|c| c.is_ascii_uppercase()).count(); let lo = s.chars().filter(|c| c.is_ascii_lowercase()).count(); up >= 3 && lo * 4 <= up };
    let at = |l: &Line| (0.5 + (l.x + l.w / 2.0 - 0.5) * k, l.y); let mk = |id: &str, name: String, score: f64, why: String, l: &Line| { let (x, y) = at(l); Opt { id: id.into(), name, score: (score * 10.0).round() / 10.0, why, x, y, icon: String::new() } };
    let done = |npc: &str, mut o: Vec<Opt>| { if o.len() < 2 { return None; } o.sort_by(|a, b| b.score.total_cmp(&a.score)); let close = o[0].score - o[1].score < 0.4; Some(Reward { npc: npc.into(), close, opts: o }) };
    let runs = |n: f64| d.say("{n} runs", &[("n", &d.gold(n as i32))]);
    // a free souvenir: Crumpy, or the door prize
    {
        let mut o: Vec<Opt> = Vec::new();
        for (n, l) in &ls { if !title(&l.s) || l.y < 0.33 || l.y > 0.46 { continue; }
            if n.contains("souvenir") && n.contains("augment") { let v = if c.souvs.is_empty() { -1.0 } else { measured(d, "SouvenirDealer", "souvenir_augment", &c.hero).map(|m| m.0).unwrap_or(1.0) }; if !o.iter().any(|x| x.id == "augment") { o.push(mk("augment", d.tr("Souvenir augment"), v, if c.souvs.is_empty() { d.tr("you have no souvenir for it") } else { d.tr("for a souvenir you have") }, l)); } continue; }
            let Some(id) = find(n, d.souvs.values().map(|v| (v.key.as_str(), v.id.as_str()))) else { continue }; if o.iter().any(|x| x.id == id) { continue; }
            let m = measured(d, "SouvenirDealer", &format!("relic:{}", id.trim_start_matches(REL)), &c.hero); let new = !c.coll.contains(id);
            let s = if c.souvs.iter().any(|s| s == id) { -5.0 } else { m.map(|m| m.0 * m.1 / (m.1 + 600.0)).unwrap_or(0.0) * 0.5 + d.souv_points(&c.hero, id) * 0.5 + (augs::souvenir(d, c, id) - tune::SOUVENIR_POINTS - d.souv_points(&c.hero, id)).max(0.0) };
            let e = &d.t["ECON_SOUV"][id]["why"]; let mut why = if let Some(w) = e.as_str() { d.tr(w) } else { m.map(|m| runs(m.1)).unwrap_or_default() }; if new { if !why.is_empty() { why += " · "; } why += &d.tr("new for your collection"); } o.push(mk(id, d.name(id), s, why, l)); }
        // the choices stand in one row; a list of souvenirs somewhere else on screen does not
        let row = o.len() >= 2 && o.len() <= 4 && o.iter().all(|x| (x.y - o[0].y).abs() < 0.015) && o.iter().any(|x| x.id != "augment");
        if row && let Some(r) = done(if has("crumpy") || has("freesouvenir") { "Crumpy" } else { "Door Prize" }, o) { return Some(r); }
    }
    // Pogo's augment tools
    let tool = |n: &str| ls.iter().find(|l| close(&l.0, n).is_some()).map(|l| l.1);
    let t = [("random_affix", "Random Augment", tool("randomaugment")), ("buy", "Augment Upgrader", tool("augmentupgrader")), ("buy_cleanse_tool", "Augment Cleanser", tool("augmentcleanser"))];
    if t.iter().filter(|x| x.2.is_some()).count() >= 2 {
        let curse = c.augs.iter().any(|a| a.id.contains("eldritch")); let mut o = Vec::new();
        for (k, name, l) in t { let Some(l) = l else { continue }; let mut v = measured(d, "ScrollDealer", k, &c.hero).map(|m| m.0).unwrap_or(0.0); let mut why = "";
            if k == "buy" && c.augs.is_empty() { v = -6.0; why = "you have no augment to upgrade"; } else if k == "buy" { why = "raises an augment by one rarity"; } else if k == "buy_cleanse_tool" { if curse { v += 6.0; why = "removes a weakness you carry"; } else { v = -7.0; why = "you have no weakness to remove"; } } else if c.augs.is_empty() { why = "a first augment"; } o.push(mk(k, d.tr(name), v, d.tr(why), l)); }
        return done("Pogo", o);
    }
    // Asmodeal trades a life for an item
    if let Some(leave) = ls.iter().find(|l| l.0 == "leave") { if has("maxlife") || has("fleamarket") || has("odeal") {
        let mut o = vec![mk("leave", d.tr("Leave"), 0.0, d.tr("keep your life"), leave.1)];
        for (n, l) in ls.iter().filter(|l| (l.1.y - leave.1.y).abs() < 0.015 && l.0 != "leave") { if let Some(id) = find(n, d.names.iter().map(|(a, b)| (a.as_str(), b.as_str()))) {
            let v = if id == "item_dark_carnival_unwavering_condition" { measured(d, "LifeBroker", "trade_unwavering_condition", &c.hero).map(|m| m.0).unwrap_or(-3.0) } else { d.item_points(&c.hero, id, c.diff) + d.cost(id) as f64 / 1000.0 * 0.8 - tune::LIFE_POINTS[1] }; o.push(mk(id, d.name(id), v, d.tr("costs 1 max life"), l)); } }
        if o.len() > 1 { return done("Asmodeal", o); }
    } }
    // two traders whose offers have a price, a life or gold; walking away costs nothing
    if let Some(leave) = ls.iter().find(|l| l.0 == "leave") {
        let mut o = vec![mk("leave", d.tr("Leave"), 0.0, String::new(), leave.1)]; let mut who = "Asmodeal"; let price = |l: &Line| ls_price(sc, l);
        for (n, l) in &ls { if n == "gold" && title(&l.s) && (l.y - leave.1.y).abs() < 0.015 && has("maxlife") { o.push(mk("gold", d.tr("Gold"), measured(d, "LifeBroker", "trade_gold", &c.hero).map(|m| m.0).unwrap_or(-0.5), d.tr("costs 1 max life"), l)); }
            else if n.contains("hexedbargain") && title(&l.s) { let m = measured(d, "LifeBroker", "trade_shop_discount", &c.hero).unwrap_or((0.0, 0.0)); o.push(mk("hexed", d.tr("Hexed Bargain"), m.0, d.tr("cheaper shops, costs 1 max life"), l)); }
            else if n.contains("itemcharge") && title(&l.s) { who = "Doozy"; o.push(mk("charge", d.tr("Item charge"), measured(d, "Doozy", "item_extra_charge", &c.hero).map(|m| m.0).unwrap_or(-1.0), String::new(), l)); }
            else if n.contains("augmentamplifier") && title(&l.s) && !o.iter().any(|x| x.id == "amplifier") { who = "Doozy"; let p = price(l); let ok = p > 0 && p <= c.gold && c.augs.len() >= 3; o.push(mk("amplifier", d.tr("Augment Amplifier"), if ok { measured(d, "Doozy", "universal_amplifier", &c.hero).map(|m| m.0).unwrap_or(0.0) } else { -1.0 }, if ok { d.say("makes your {n} augments stronger", &[("n", &c.augs.len().to_string())]) } else if p > c.gold { d.tr("you can't pay it") } else { d.tr("you have few augments") }, l)); } }
        if o.len() > 1 { return done(who, o); }
    }
    // a service for gold or an item, the chest and the egg
    {
        let mut o: Vec<Opt> = Vec::new(); let mut who = "";
        for (n, l) in ls.iter().filter(|l| title(&l.1.s) && l.1.y > 0.38 && l.1.y < 0.46) {
            let Some(k) = CARDS.iter().find(|k| n.contains(k.0) || close(n, k.0).is_some()) else { continue }; if o.iter().any(|x| x.id == k.3) || !who.is_empty() && who != k.1 { continue; } who = k.1;
            let mut v = measured(d, k.2, k.3, &c.hero).map(|m| m.0).unwrap_or(0.0); let mut why = k.5; let mid = l.x + l.w / 2.0;
            let price = sc.lines.iter().filter(|x| x.y > l.y && x.y < l.y + 0.24 && (x.x + x.w / 2.0 - mid).abs() < 0.03 && x.s.chars().all(|c| c.is_ascii_digit() || ",. ".contains(c))).flat_map(|x| numbers(&x.s)).find(|n| *n >= 100).unwrap_or(0);
            if price > c.gold { v = -3.0; why = "you can't pay it"; } else if k.3 == "scrap" { /* the item is gone afterwards */ v -= 1.0; }
            o.push(mk(k.3, d.tr(k.4), v, d.tr(why), l)); }
        if !o.is_empty() { if let Some(l) = ls.iter().find(|l| l.0 == "leave" && l.1.y > 0.38 && l.1.y < 0.46) { let why = if who == "Recycleseus" { "keep your items" } else if o.iter().any(|x| x.score <= -3.0) { "you can't pay it" } else { "" }; o.push(mk("leave", d.tr("Leave"), 0.0, d.tr(why), l.1)); } return done(who, o); }
    }
    // the clowns: an effect with a downside, or gold
    let mut o: Vec<Opt> = Vec::new(); let mut npc = ("", "");
    for (n, l) in &ls { let key = n.trim_end_matches("augment");
        for a in d.affixes.iter().filter(|a| a.pool == "EventNPC") { /* the card leaves out whose effect it is: "COOLDOWN REDUCTION" for "Keeno's Cooldown Reduction" */ let own = a.key.trim_start_matches("keenos").trim_start_matches("zappys"); let card = own != a.key && title(&l.s) && l.y > 0.38 && l.y < 0.46 && close(key, own).is_some();
            if !card && close(key, &a.key).is_none_or(|e| e > 0 && a.key.len() < 9) || o.iter().any(|x| x.id == a.id) { continue; }
            // "Plunge: +STR / −AGI" and its mirror differ by a few letters: only an exact read counts
            if a.short.contains("splashy") && key != a.key { continue; }
            let Some(p) = NPC.iter().find(|p| a.short.starts_with(p.0)) else { continue }; npc = (p.1, p.2); let opt = if p.3.is_empty() { a.short.trim_start_matches(p.0).to_string() } else { p.3.to_string() };
            let m = measured(d, p.1, &opt, &c.hero).unwrap_or((0.0, 0.0)); o.push(mk(&a.id, d.name(&a.id), m.0, d.about(&a.id).replace('\n', ", "), l)); } }
    // Splashy's two cards only differ in the text under the title: "Gain 30 Strength and lose 20 Agility"
    for (n, l) in &ls { let kind = if n.starts_with("plungeaug") { "plunge" } else if n.starts_with("splashaug") { "splash" } else { continue }; let mid = l.x + l.w / 2.0;
        let mut below: Vec<&Line> = sc.lines.iter().filter(|x| x.y > l.y && x.y < l.y + 0.07 && (x.x + x.w / 2.0 - mid).abs() < 0.06).collect(); below.sort_by(|a, b| a.y.total_cmp(&b.y)); let txt = below.iter().map(|x| x.s.to_lowercase()).collect::<Vec<_>>().join(" ");
        let mut at: Vec<(usize, &str)> = [("streng", "str"), ("agil", "agi"), ("intel", "int")].iter().filter_map(|(w, k)| txt.find(w).map(|i| (i, *k))).collect(); at.sort(); if at.len() != 2 { continue; }
        let opt = format!("{kind}_{}_{}", at[0].1, at[1].1); let Some(m) = measured(d, "Splashy", &opt, &c.hero) else { continue }; npc = ("Splashy", "Splashy"); let up = |k: &str| match k { "str" => "Strength", "agi" => "Agility", _ => "Intelligence" }; o.push(mk(&opt, d.tr(if kind == "plunge" { "Plunge" } else { "Splash" }), m.0, d.say("more {a}, less {b}", &[("a", &d.tr(up(at[0].1))), ("b", &d.tr(up(at[1].1)))]), l)); }
    if o.is_empty() { return None; }
    if let Some((_, l)) = ls.iter().find(|l| l.0.contains("takethegold") || l.0.contains("takegold")) { let amount = ls.iter().filter(|x| x.1.y > l.y && x.1.y < l.y + 0.07 && (x.1.x - l.x).abs() < 0.08).flat_map(|x| numbers(&x.1.s)).find(|n| *n >= 100).unwrap_or(0);
        let m = measured(d, npc.0, if npc.0 == "LifeBroker" { "trade_gold" } else { "gold" }, &c.hero).unwrap_or((0.0, 0.0)); o.push(mk("gold", if amount > 0 { d.say("{g} gold", &[("g", &d.gold(amount))]) } else { d.tr("The gold") }, m.0, d.tr("goes into your build"), l)); }
    done(npc.1, o)
}
/// the number right under a title
fn ls_price(sc: &Screen, l: &Line) -> i32 { sc.lines.iter().filter(|x| x.y > l.y && x.y < l.y + 0.045 && (x.x + x.w / 2.0 - l.x - l.w / 2.0).abs() < 0.05).flat_map(|x| numbers(&x.s)).find(|n| *n >= 100).unwrap_or(0) }
