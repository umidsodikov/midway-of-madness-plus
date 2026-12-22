//! What to do in this shop, in order, paid with the gold in hand. The planner spends the gold step by step, so nothing on the list is out of reach.
use crate::{augs::{self, Place}, build::*, data::*, read::*, tune};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { /// click the icon at the top of the column: buys everything that is missing
    Item, /// one part
    Part, /// all parts are there: the top icon (or the craftable strip) completes it
    Finish, Augment, Souvenir, Life, Pin, Reroll, /// not a purchase: what is still missing for an item
    Later, /// keep the gold
    Save }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step { pub kind: Kind, pub id: String, pub price: i32, /// column (item id) where the click goes
    pub col: Option<String>, /// the item a part is for
    pub goal: Option<String>, #[serde(default)] pub lto: bool, #[serde(default)] pub tier: usize, /// item to put an augment in
    pub on: Option<String>, #[serde(default)] pub why: String, #[serde(default)] pub done: bool }
impl Step {
    fn new(kind: Kind, id: &str, price: i32) -> Step { Step { kind, id: id.into(), price, col: None, goal: None, lto: false, tier: 0, on: None, why: String::new(), done: false } }
    pub fn buys(&self) -> bool { !matches!(self.kind, Kind::Pin | Kind::Later | Kind::Save) }
}

/// parts that are in the bag and would be used up by completing `id`
fn used(d: &Data, id: &str, bag: &[String]) -> usize { let mut b = bag.to_vec(); need(d, id, &mut b, &mut Vec::new()); bag.len() - b.len() }

struct Sim<'a> { d: &'a Data, c: Ctx, steps: Vec<Step> }
impl Sim<'_> {
    fn room(&self) -> usize { self.c.cap.saturating_sub(self.c.bag.len()) }
    fn pay(&mut self, s: Step) { self.c.gold -= s.price; self.steps.push(s); }
    fn complete(&mut self, id: &str) { let mut b = self.c.bag.clone(); need(self.d, id, &mut b, &mut Vec::new()); b.push(id.into()); self.c.bag = b; }
    fn planned(&self, col: &str) -> bool { self.steps.iter().any(|s| s.col.as_deref() == Some(col) && s.buys()) }
}

/// `before`: steps already shown for this shop; they stay and only their gold is taken off
pub fn plan(d: &Data, ctx: &Ctx, build: &Build, shop: &ShopRead, before: &[Step]) -> Vec<Step> {
    let mut s = Sim { d, c: ctx.clone(), steps: vec![] };
    for b in before.iter().filter(|b| !b.done && b.buys()) { s.c.gold -= b.price; match b.kind { Kind::Item | Kind::Finish => { let id = b.id.clone(); s.complete(&id) } Kind::Part => s.c.bag.push(b.id.clone()), _ => {} } }
    let start = s.c.gold; let seen = |x: &str| before.iter().any(|b| b.buys() && (b.id == x || b.col.as_deref() == Some(x)));
    let cols: Vec<&Column> = shop.cols.iter().filter(|c| c.sure).collect(); let goals: Vec<&Goal> = build.open().collect();

    // 1. finish what can be finished now: the build's items, and the ready-made parts they are built from
    let finish = |s: &mut Sim, top: bool| for g in &goals {
        let mut ids: Vec<(&Column, bool)> = cols.iter().filter(|c| c.id == g.id).map(|c| (*c, true)).collect(); if !top { ids = cols.iter().filter(|c| c.id != g.id && d.inside(&c.id, &g.id)).map(|c| (*c, false)).collect(); }
        for (c, own) in ids { if s.c.bag.contains(&g.id) || seen(&c.id) || s.planned(&c.id) || c.total > s.c.gold { continue; }
            let mut miss = Vec::new(); need(d, &g.id, &mut s.c.bag.clone(), &mut miss); if !own && s.c.bag.contains(&c.id) { continue; }
            if s.room() + used(d, &c.id, &s.c.bag) < 1 { continue; }
            let all = c.parts.iter().all(|p| p.owned); let mut st = Step::new(if all { Kind::Finish } else { Kind::Item }, &c.id, c.total); st.col = Some(c.id.clone()); if !own { st.goal = Some(g.id.clone()); }
            s.pay(st); s.complete(&c.id); }
        if top && !s.c.bag.contains(&g.id) { if let Some(p) = s.c.deals.get(&g.id).copied() { if p <= s.c.gold && s.room() > 0 && !seen(&g.id) { let mut st = Step::new(Kind::Item, &g.id, p); st.lto = true; s.pay(st); s.c.bag.push(g.id.clone()); } } }
        // every part is in the bag but no column shows the item: the "craftable from inventory" strip sells the rest
        if top && !s.c.bag.contains(&g.id) && !cols.iter().any(|c| c.id == g.id) { let it = &d.items[&g.id]; let p = (it.recipe as f64 * shop.factor).round() as i32; let mut miss = Vec::new(); let n = need(d, &g.id, &mut s.c.bag.clone(), &mut miss);
            if miss.is_empty() && n == it.recipe && p <= s.c.gold && shop.craft.iter().any(|x| (x - p).abs() <= 2) && !seen(&g.id) { let mut st = Step::new(Kind::Finish, &g.id, p); st.why = d.tr("in \"Craftable from inventory\" at the bottom"); s.pay(st); s.complete(&g.id); } }
    };
    finish(&mut s, true); finish(&mut s, false);

    // 2. augments, souvenirs and lives that give clearly more for the gold than items do
    let item_rate = goals.first().map(|g| 1000.0 * (g.points.clamp(0.0, 12.0)) / d.cost(&g.id).max(1) as f64 + 0.8).unwrap_or(1.0);
    let extras = |s: &mut Sim, bar: f64, keep: i32| loop {
        let mut o: Vec<(f64, Step)> = Vec::new();
        for x in shop.offers.iter().filter(|x| x.sure && x.price <= s.c.gold - keep && !seen(&x.id) && !s.steps.iter().any(|t| t.id == x.id)) {
            if d.affix(&x.id).is_some() { let p = augs::points(d, &s.c, &x.id, x.tier, x.pen.is_some()); let mut st = Step::new(Kind::Augment, &x.id, x.price); st.tier = x.tier;
                match augs::place(d, &s.c, &x.id) { Place::Item(i, w) => { st.on = Some(i); st.why = w; } Place::Any => {} Place::Nothing(_) => continue } o.push((p, st)); }
            else if x.id == "item_aghanims_shard" { if !s.c.shard { let mut st = Step::new(Kind::Item, &x.id, x.price); st.col = Some(x.id.clone()); o.push((tune::SHARD_POINTS, st)); } }
            else if d.souvs.contains_key(&x.id) { let mut st = Step::new(Kind::Souvenir, &x.id, x.price); st.lto = x.lto; o.push((augs::souvenir(d, &s.c, &x.id), st)); }
        }
        // a life is there after a free re-roll too, a good item column is not: re-roll first
        if let Some(p) = shop.life.filter(|_| !shop.reroll.is_some_and(|r| r.0 == 0 && s.c.gold >= tune::FREE_REROLL_KEEP) || shop.cols.is_empty()) { if p <= s.c.gold - keep && !before.iter().chain(&s.steps).any(|t| t.kind == Kind::Life) { let v = tune::LIFE_POINTS[2] * if s.c.diff <= 2 { 0.5 } else { 1.0 }; o.push((v, Step::new(Kind::Life, "life", p))); } }
        let best = o.into_iter().map(|(p, st)| (1000.0 * p / st.price.max(250) as f64, p, st)).filter(|x| x.1 > 0.0 && x.0 >= bar).max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, _, st)) = best else { break }; if st.kind == Kind::Augment { s.c.augs.push(OwnAug { id: st.id.clone(), tier: st.tier, on: st.on.clone() }); } if st.kind == Kind::Souvenir { s.c.souvs.push(st.id.clone()); } if st.id == "item_aghanims_shard" { s.c.shard = true; } s.pay(st);
    };
    extras(&mut s, (item_rate * 1.5).max(tune::GOLD_BAR), 0);

    // 3. parts: the first item of the build that has something on offer gets the gold, the next one only when the first has nothing left to buy
    let mut later: Option<Step> = None;
    for g in &goals {
        if s.c.bag.contains(&g.id) || later.is_some() { continue; }
        let mut miss = Vec::new(); need(d, &g.id, &mut s.c.bag.clone(), &mut miss);
        // where each missing part can be bought: its own column first
        let mut open: Vec<(i32, bool, &Column, &Part)> = Vec::new();
        for c in cols.iter().filter(|c| !s.planned(&c.id) || c.id == g.id) { for p in c.parts.iter().filter(|p| !p.owned && p.price > 0 && !seen(&p.id)) { if miss.contains(&p.id) { open.push((p.price, c.id == g.id || d.inside(&c.id, &g.id), c, p)); } } }
        open.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
        let mut n = 0; let mut left = 0;
        for (price, _, c, p) in open {
            let Some(k) = miss.iter().position(|m| *m == p.id) else { continue };
            // a part must leave room to complete the item, and the last free slot is kept for it
            if price > s.c.gold || s.room() < 1 { if price > s.c.gold { left += 1; } continue; }
            miss.swap_remove(k); let mut st = Step::new(Kind::Part, &p.id, price); st.col = Some(c.id.clone()); st.goal = Some(g.id.clone()); st.tier = p.aug.as_ref().map(|a| a.tier).unwrap_or(0); s.pay(st); s.c.bag.push(p.id.clone()); n += 1;
        }
        if let Some(c) = cols.iter().find(|c| c.id == g.id) {
            if c.pinned != Some(true) && !before.iter().any(|b| b.kind == Kind::Pin && b.id == g.id) { let mut st = Step::new(Kind::Pin, &g.id, 0); st.col = Some(g.id.clone()); s.steps.push(st); }
            let rest = need_only(d, &g.id, &s.c.bag); let mut st = Step::new(Kind::Later, &g.id, (rest as f64 * shop.factor).round() as i32); st.col = Some(g.id.clone()); later = Some(st);
        } else if n > 0 || left > 0 { let rest = need_only(d, &g.id, &s.c.bag); later = Some(Step::new(Kind::Later, &g.id, (rest as f64 * shop.factor).round() as i32)); }
    }
    // other build items on offer are worth a pin
    for g in &goals { if s.c.bag.contains(&g.id) { continue; } if let Some(c) = cols.iter().find(|c| c.id == g.id && c.pinned != Some(true)) { if !before.iter().chain(&s.steps).any(|t| t.kind == Kind::Pin && t.id == c.id) { let mut st = Step::new(Kind::Pin, &c.id, 0); st.col = Some(c.id.clone()); s.steps.push(st); } } }

    // 4. what is left: anything good, unless that gold would finish the item in the next shop
    let r = s.c.round.clamp(1, 13); let income = ((d.held(s.c.diff, r + 1, 1) - d.held(s.c.diff, r, 1)).max(500.0) * shop.factor) as i32;
    let keep = later.as_ref().map(|l| if l.price <= s.c.gold + income { (l.price - income).clamp(0, s.c.gold) } else { 0 }).unwrap_or(0);
    let bar = if s.c.round >= 13 { tune::LAST_BAR } else { tune::GOLD_BAR }; extras(&mut s, bar, keep);
    // a cheap filler for a free slot in the last shops
    if s.c.round >= 11 && keep == 0 && s.c.bag.len() < 6 { for g in &build.fill { if g.need == 0 || s.c.bag.contains(&g.id) { continue; } if let Some(c) = cols.iter().find(|c| c.id == g.id && c.total <= s.c.gold && !seen(&c.id) && !s.planned(&c.id)) { let mut st = Step::new(Kind::Item, &c.id, c.total); st.col = Some(c.id.clone()); s.pay(st); s.complete(&c.id); } } }

    // 5. re-roll or save
    if !before.iter().any(|b| matches!(b.kind, Kind::Reroll | Kind::Save) && !b.done) {
        let on_offer = goals.iter().any(|g| !s.c.bag.contains(&g.id) && cols.iter().any(|c| c.id == g.id || (d.inside(&c.id, &g.id) && !s.c.bag.contains(&c.id))));
        match shop.reroll {
            Some((0, _)) if s.c.gold >= tune::FREE_REROLL_KEEP => s.steps.push(Step { why: d.tr("free, pinned columns stay"), ..Step::new(Kind::Reroll, "reroll", 0) }),
            Some((c, _)) if !on_offer && !goals.is_empty() && keep == 0 && s.c.gold - c >= tune::REROLL_KEEP && c as f64 <= tune::REROLL_SHARE * if s.c.round >= 13 { 2.0 } else { 1.0 } * s.c.gold as f64 => s.pay(Step { why: d.tr("nothing for your build here"), ..Step::new(Kind::Reroll, "reroll", c) }),
            _ => if s.c.gold >= 100 { if let Some(l) = later.as_ref().filter(|l| !before.iter().chain(&s.steps).any(|t| t.kind == Kind::Part && t.goal.as_deref() == Some(&l.id))) { s.steps.push(Step { why: d.say("{g} gold still missing", &[("g", &d.gold(l.price))]), goal: Some(l.id.clone()), ..Step::new(Kind::Save, &l.id, s.c.gold) }); } }
        }
    }
    // with nothing bought for it in this shop, "save" already says it
    let saving = s.steps.iter().any(|t| t.kind == Kind::Save);
    if let Some(l) = later.filter(|_| !saving) { if !before.iter().any(|b| b.kind == Kind::Later && b.id == l.id) { let at = s.steps.iter().position(|x| matches!(x.kind, Kind::Reroll | Kind::Save)).unwrap_or(s.steps.len()); s.steps.insert(at, l); } }
    debug_assert!(s.c.gold >= 0 || start < 0);
    s.steps
}
