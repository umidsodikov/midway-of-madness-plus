//! The target build: the strongest set of items this run can really pay for, kept for the whole run.
use crate::{data::*, tune};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// what the build and the shop plan need to know about the run
#[derive(Debug, Clone, Default)]
pub struct Ctx { pub hero: String, /// 1 = Clown ... 5 = Puppet King, 6+ = Insanity
    pub diff: i32, /// the fight that comes next, 1 to 14
    pub round: i32, pub bag: Vec<String>, pub gold: i32, pub factor: f64, /// items on offer or pinned now
    pub offered: HashSet<String>, /// limited offers that can be paid now
    pub deals: HashMap<String, i32>, pub team: Vec<String>, pub mate_items: Vec<String>, /// collecting new antiques / souvenirs
    pub want_ant: bool, pub want_souv: bool, pub coll: HashSet<String>, pub scepter: bool, pub shard: bool, pub souvs: Vec<String>, pub augs: Vec<OwnAug>, pub cap: usize }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OwnAug { pub id: String, pub tier: usize, pub on: Option<String> }

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Goal { pub id: String, pub points: f64, /// gold still to pay at list price
    pub need: i32, /// share already paid
    pub share: f64, /// round by which it should be finished
    pub by: i32, pub new: bool }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Build { /// finished items to aim for, in buying order
    pub goals: Vec<Goal>, /// cheap items for free slots
    pub fill: Vec<Goal>, /// only with gold left over
    pub extra: Vec<Goal>, /// next best choices
    pub alt: Vec<Goal>, /// list value the run can still put into items
    pub budget: i32, pub cost: i32, pub score: f64 }

/// gold still needed for `id` with the items in `bag` (used parts are taken out of the bag), and the parts still missing
pub fn need(d: &Data, id: &str, bag: &mut Vec<String>, miss: &mut Vec<String>) -> i32 {
    if let Some(i) = bag.iter().position(|b| b == id) { bag.swap_remove(i); return 0; }
    let Some(it) = d.item(id) else { return 0 };
    if it.variants.is_empty() || it.variants[0].is_empty() { miss.push(id.into()); return it.cost; }
    let mut best: Option<(i32, Vec<String>, Vec<String>)> = None;
    for v in &it.variants { let (mut b, mut m) = (bag.clone(), Vec::new()); let mut c = it.recipe; for p in v { c += need(d, p, &mut b, &mut m); } if best.as_ref().is_none_or(|x| c < x.0) { best = Some((c, b, m)); } }
    let (c, b, m) = best.unwrap(); *bag = b; miss.extend(m); c
}
pub fn need_only(d: &Data, id: &str, bag: &[String]) -> i32 { need(d, id, &mut bag.to_vec(), &mut Vec::new()) }

/// two items that should not be in one build: one is part of the other, both are boots, they do the same job
pub fn clash(d: &Data, a: &str, b: &str) -> bool {
    a == b || d.inside(a, b) || d.inside(b, a) || (d.boots(a) && d.boots(b))
        || d.t["OVERLAP"].as_array().into_iter().flatten().any(|g| { let has = |x: &str| g["ids"].as_array().is_some_and(|v| v.iter().any(|i| i == x)); has(a) && has(b) })
}
/// a teammate already gives this aura
pub fn team_has(d: &Data, id: &str, mates: &[String]) -> bool {
    d.t["TEAM_AURA"].as_array().into_iter().flatten().any(|g| { let has = |x: &str| g["ids"].as_array().is_some_and(|v| v.iter().any(|i| i == x)); has(id) && mates.iter().any(|m| has(m)) })
}

/// list value that can still go into items from now to the last shop
pub fn left_to_spend(d: &Data, c: &Ctx) -> i32 {
    let r = c.round.clamp(1, 14); let later = (d.held(c.diff, 14, 1) - d.held(c.diff, r, 1)).max(0.0) * d.hero_eco(&c.hero);
    // the starting gold is already part of what round 1 players hold
    let hand = if r == 1 && c.bag.is_empty() { (c.gold - 600).max(0) } else { c.gold };
    ((hand as f64 * tune::GOLD_TO_ITEMS / c.factor.max(0.5)) + later) as i32
}

fn worth(d: &Data, c: &Ctx, id: &str, share: f64) -> Option<f64> {
    let it = d.item(id)?; let started = share >= tune::STARTED; let here = c.offered.contains(id) || c.deals.contains_key(id);
    if share < 1.0 {
        if !it.heroes.is_empty() && !it.heroes.contains(&c.hero) { return None; }
        if team_has(d, id, &c.mate_items) { return None; }
        if c.deals.is_empty() && it.cost == 0 { return None; }
    }
    let mut p = d.item_points(&c.hero, id, c.diff) + tune::FINISH_POINTS + tune::STARTED_POINTS * (share * 2.0).min(1.0) + if d.boots(id) { tune::BOOTS_POINTS } else { 0.0 };
    // hardly anyone on this hero finishes it: the general result says little here
    p -= tune::UNUSUAL_POINTS * (1.0 - d.usual(&c.hero, id)) * (1.0 - share);
    if share < 1.0 && !here { let ch = d.reach(&c.hero, id, c.round, share > 0.0); if ch < if started { tune::MIN_CHANCE * 0.6 } else { tune::MIN_CHANCE } { return None; } p *= 0.25 + 0.75 * ch; }
    if c.want_ant && d.antiques.iter().any(|a| a == id) && !c.coll.contains(id) { p += tune::COLLECT_ANTIQUE; }
    Some(p)
}
fn is_new(d: &Data, c: &Ctx, id: &str) -> bool { d.antiques.iter().any(|a| a == id) && !c.coll.contains(id) }

struct Cand { id: String, p: f64, need: i32, share: f64, new: bool }
fn cands(d: &Data, c: &Ctx) -> Vec<Cand> {
    let mut v: Vec<Cand> = d.items.keys().filter(|i| d.target(i)).filter_map(|id| {
        let mut n = need_only(d, id, &c.bag); let cost = d.cost(id).max(1); let share = (1.0 - n as f64 / cost as f64).clamp(0.0, 1.0);
        if let Some(p) = c.deals.get(id) { n = n.min((*p as f64 / c.factor) as i32); }
        worth(d, c, id, share).map(|p| Cand { id: id.clone(), p, need: n, share, new: is_new(d, c, id) }) }).collect();
    v.sort_by(|a, b| b.p.total_cmp(&a.p).then(a.id.cmp(&b.id))); v
}
/// parts can only be used once: price the whole set against one bag
fn set_need(d: &Data, c: &Ctx, ids: &[&str]) -> i32 { let mut bag = c.bag.clone(); let mut o: Vec<&&str> = ids.iter().collect(); o.sort_by_key(|i| need_only(d, i, &c.bag)); o.iter().map(|i| { let n = need(d, i, &mut bag, &mut Vec::new()); c.deals.get(**i).map(|p| n.min((*p as f64 / c.factor) as i32)).unwrap_or(n) }).sum() }

fn score_set(c: &Ctx, s: &[&Cand]) -> f64 { let new = s.iter().filter(|x| x.new).count(); s.iter().map(|x| x.p).sum::<f64>() - if c.want_ant && new > 1 { (new - 1) as f64 * tune::COLLECT_ANTIQUE } else { 0.0 } }

/// late in the run a new item is only added when it will very likely still be offered
fn sure_soon(d: &Data, c: &Ctx, x: &Cand) -> bool { x.share >= 1.0 || c.offered.contains(&x.id) || c.deals.contains_key(&x.id) || d.reach(&c.hero, &x.id, c.round + 1, x.share > 0.0) >= tune::ADD_CHANCE }

pub fn choose(d: &Data, c: &Ctx, old: Option<&Build>) -> Build {
    let all = cands(d, c); let budget = left_to_spend(d, c);
    // boots first (or none), then a beam over the other items
    let boots: Vec<Option<&Cand>> = { let mut b: Vec<Option<&Cand>> = all.iter().filter(|x| d.boots(&x.id)).take(7).map(Some).collect(); if !all.iter().any(|x| d.boots(&x.id) && x.share >= 1.0) { b.push(None); } b };
    let mut pool: Vec<&Cand> = all.iter().filter(|x| !d.boots(&x.id) && (x.p > tune::WORTH_A_SLOT || x.share >= 1.0)).take(48).collect();
    for x in all.iter().filter(|x| x.share >= tune::STARTED && !d.boots(&x.id)) { if !pool.iter().any(|p| p.id == x.id) { pool.push(x); } }
    let bad: HashMap<(usize, usize), bool> = (0..pool.len()).flat_map(|i| (0..i).map(move |j| (j, i))).map(|(j, i)| ((j, i), clash(d, &pool[j].id, &pool[i].id))).collect();
    let mut best: (f64, Vec<&Cand>) = (f64::MIN, vec![]);
    for b in &boots {
        let (b0, s0) = b.map(|x| (x.need, x.p.max(0.5))).unwrap_or((0, 0.0)); if b0 > budget { continue; }
        let mut beam: Vec<(f64, i32, Vec<usize>)> = vec![(s0, b0, vec![])];
        for i in 0..pool.len() {
            if b.is_some_and(|b| clash(d, &b.id, &pool[i].id)) { continue; }
            let mut add = Vec::new();
            for (s, n, v) in &beam { if v.len() < tune::MAX_BIG && n + pool[i].need <= budget && !v.iter().any(|j| bad[&(*j, i)]) { let mut w = v.clone(); w.push(i); add.push((s + pool[i].p, n + pool[i].need, w)); } }
            beam.extend(add); beam.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))); beam.truncate(500);
        }
        let mut fits = 0;
        for (_, _, v) in &beam { if fits >= 12 { break; } let mut s: Vec<&Cand> = v.iter().map(|i| pool[*i]).collect(); if let Some(b) = b { s.push(b); }
            let ids: Vec<&str> = s.iter().map(|x| x.id.as_str()).collect(); if set_need(d, c, &ids) > budget { continue; } fits += 1;
            let sc = score_set(c, &s); if sc > best.0 { best = (sc, s); } }
    }
    // keep the shown build unless something is clearly better or it can't be paid any more
    if let Some(o) = old { if !o.goals.is_empty() {
        let mut keep: Vec<&Cand> = o.goals.iter().filter_map(|g| all.iter().find(|x| x.id == g.id).filter(|x| x.share >= 1.0 || !team_has(d, &x.id, &c.mate_items))).collect();
        let had = o.goals.len(); for x in all.iter().filter(|x| x.share >= 1.0) { if keep.len() <= tune::MAX_BIG && !keep.iter().any(|k| clash(d, &k.id, &x.id)) { keep.push(x); } }
        while keep.len() > 1 && set_need(d, c, &keep.iter().map(|x| x.id.as_str()).collect::<Vec<_>>()) > budget * 21 / 20 { let i = keep.iter().enumerate().filter(|(_, x)| x.need > 0).min_by(|a, b| (a.1.p / a.1.need as f64).total_cmp(&(b.1.p / b.1.need as f64))).map(|x| x.0); let Some(i) = i else { break }; keep.remove(i); }
        // gold for one more item: add the best that fits
        loop { let ids: Vec<&str> = keep.iter().map(|x| x.id.as_str()).collect(); if ids.iter().filter(|i| !d.boots(i)).count() >= tune::MAX_BIG { break; }
            let Some(x) = all.iter().find(|x| x.p > tune::WORTH_A_SLOT && sure_soon(d, c, x) && !keep.iter().any(|k| clash(d, &k.id, &x.id)) && { let mut v = ids.clone(); v.push(&x.id); set_need(d, c, &v) <= budget }) else { break }; keep.push(x); }
        let ks = score_set(c, &keep); if keep.len() + 1 >= had.min(4) && best.0 - ks < tune::SWITCH_POINTS { best = (ks, keep); }
    } }
    let mut set = best.1;
    // buying order: finished, then started, then the most points for the gold; the shown order stays for items that were there
    let was = |id: &str| old.and_then(|o| o.goals.iter().position(|g| g.id == id)).unwrap_or(99);
    set.sort_by(|a, b| { let k = |x: &Cand| (x.share < 1.0, x.share < tune::STARTED); k(a).cmp(&k(b)).then(was(&a.id).cmp(&was(&b.id)))
        .then(((b.p + 1.0) / (b.need.max(400) as f64)).total_cmp(&((a.p + 1.0) / (a.need.max(400) as f64)))) });
    let mut bag = c.bag.clone(); let (mut sum, r0) = (0, c.round.clamp(1, 14)); let hand = c.gold as f64 * tune::GOLD_TO_ITEMS / c.factor.max(0.5);
    let goal = |x: &Cand, n: i32, by: i32| Goal { id: x.id.clone(), points: (x.p * 10.0).round() / 10.0, need: n, share: 1.0 - n as f64 / d.cost(&x.id).max(1) as f64, by, new: x.new };
    let mut goals = Vec::new();
    for x in &set { let n = need(d, &x.id, &mut bag, &mut Vec::new()); sum += n;
        let by = (r0..=14).find(|r| hand + (d.held(c.diff, *r, 1) - d.held(c.diff, r0, 1)) * d.hero_eco(&c.hero) >= sum as f64).unwrap_or(14); goals.push(goal(x, n, if n == 0 { 0 } else { by })); }
    let ok = |x: &Cand| !set.iter().any(|s| clash(d, &s.id, &x.id));
    let mut extra: Vec<Goal> = Vec::new(); let mut alt = Vec::new();
    for x in all.iter().filter(|x| x.p > tune::WORTH_A_SLOT && x.share < 1.0 && ok(x)) { if x.need > budget - sum && extra.len() < 3 && !extra.iter().any(|e| clash(d, &e.id, &x.id)) { extra.push(goal(x, x.need, 15)); } else if alt.len() < 6 { alt.push(goal(x, x.need, 15)); } }
    // cheap items for the slots that stay free; owned ones first
    let free = 6usize.saturating_sub(set.len()); let mut fill: Vec<Goal> = Vec::new(); let mut rest = budget - sum;
    let mut small: Vec<(&Item, f64, bool)> = d.items.values().filter(|i| i.cost >= 400 && i.cost < tune::BIG && !d.boots(&i.id) && !i.id.contains("dark_carnival") && !i.id.contains("affix_gear") && !i.id.ends_with("aghanims_shard") && (d.item_runs(&c.hero, &i.id) >= 100.0))
        .map(|i| (i, d.item_points(&c.hero, &i.id, c.diff), bag.contains(&i.id))).filter(|x| x.1 > 0.0 || x.2).collect();
    small.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.total_cmp(&a.1)).then(a.0.id.cmp(&b.0.id)));
    for (i, p, own) in small { if fill.len() >= free { break; } let n = if own { 0 } else { i.cost }; if n > rest || goals.iter().any(|g| clash(d, &g.id, &i.id)) { continue; } rest -= n; fill.push(Goal { id: i.id.clone(), points: (p * 10.0).round() / 10.0, need: n, share: own as i32 as f64, by: 14, new: false }); }
    Build { goals, fill, extra, alt, budget, cost: sum, score: best.0 }
}
impl Build { pub fn has(&self, id: &str) -> bool { self.goals.iter().any(|g| g.id == id) } pub fn open(&self) -> impl Iterator<Item = &Goal> { self.goals.iter().filter(|g| g.need > 0) } }
