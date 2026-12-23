//! The open shop, put together from many looks at the screen. A look can miss a column or misread a number; what was read for sure stays.
use crate::{build::*, data::*, plan::*, read::*};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Shop { pub opened: i64, pub seen: i64, pub now: ShopRead, pub plan: Vec<Step>, pub made: i64, /// re-rolls seen
    pub rolls: i32, looks: u32, gold: i32, bag: Vec<String>, /// a changed offer, waiting for a second look
    #[serde(skip)] wait: Vec<(String, i32)>, /// looks in a row that missed a column
    #[serde(skip)] miss: std::collections::HashMap<String, u32>, /// why the plan was last made
    pub why: String, /// gold when the shop opened
    pub gold0: i32, pub bought: Vec<String> }

/// pixels differ a little from look to look
const SAME_X: f64 = 0.05;

impl Shop {
    pub fn new(t: i64, gold: i32, bag: &[String]) -> Shop { Shop { opened: t, seen: t, gold, gold0: gold, bag: bag.to_vec(), ..Default::default() } }

    /// take in one look. Returns true when what is on offer changed.
    pub fn look(&mut self, d: &Data, t: i64, r: &ShopRead) -> Change {
        self.seen = t; self.looks += 1; self.now.open = true; self.now.factor = r.factor; self.now.unread = r.unread;
        let mut ch = Change::default(); let mut wait = Vec::new();
        // a number that does not add up counts when two looks in a row agree on it
        let mut twice = |k: &str, v: i32, w: &Vec<(String, i32)>| { wait.push((k.to_string(), v)); w.iter().any(|(a, b)| a == k && *b == v) };
        let mut cols: Vec<Column> = r.cols.iter().map(|c| { let mut c = c.clone(); if !c.sure && c.parts.iter().filter(|p| p.seen).count() * 2 >= c.parts.len() && twice(&c.id, c.total, &self.wait) { c.sure = c.shown == 0 || (c.shown - c.total).abs() <= 3; } c }).collect();
        let offers: Vec<Offer> = r.offers.iter().map(|o| { let mut o = o.clone(); if !o.sure && o.price > 0 && o.price < d.cost(&o.id).max(2400) * 3 / 2 && twice(&o.id, o.price, &self.wait) { o.sure = d.cost(&o.id) == 0 || o.price > d.cost(&o.id) / 4; } o }).collect();
        // a different item where another one was: the shop was re-rolled
        let rolled = !self.now.cols.is_empty() && cols.iter().any(|c| c.sure && !self.now.cols.iter().any(|o| o.id == c.id) && self.now.cols.iter().any(|o| (o.x - c.x).abs() < SAME_X && !cols.iter().any(|n| n.id == o.id)) && twice(&format!("new {}", c.id), 1, &self.wait));
        // or the re-roll button moved on (one free roll less, a higher price) and a column that was there is not
        let step = match (self.now.reroll, r.reroll) { (Some(a), Some(b)) => (b.1 < a.1 || b.0 > a.0) && r.unread == 0 && !cols.is_empty() && self.now.cols.iter().any(|o| !cols.iter().any(|n| n.id == o.id) && o.total > 0), _ => false };
        let rolled = rolled || (step && twice("roll", 1, &self.wait));
        if rolled { ch.rolled = true; self.rolls += 1; let keep: Vec<Column> = self.now.cols.iter().filter(|o| cols.iter().any(|n| n.id == o.id)).cloned().collect(); self.now.cols = keep; self.now.offers.retain(|o| offers.iter().any(|n| n.id == o.id)); }
        // a column that stays away for four looks is not there any more
        if r.cols.len() + r.unread > 0 || r.reroll.is_some() { let mut gone = Vec::new(); for o in &self.now.cols { let m = self.miss.entry(o.id.clone()).or_insert(0); if cols.iter().any(|c| c.id == o.id) { *m = 0; } else { *m += 1; if *m >= 4 && r.unread == 0 { gone.push(o.id.clone()); } } }
            for g in gone { self.miss.remove(&g); self.now.cols.retain(|c| c.id != g); if self.plan.iter().any(|s| !s.done && s.buys() && s.col.as_deref() == Some(&g)) { ch.rolled = true; } } }
        for c in cols.drain(..) {
            match self.now.cols.iter_mut().find(|o| o.id == c.id) {
                Some(o) => { let pin = c.pinned.or(o.pinned); let x = c.x;
                    if c.sure { if !o.sure { ch.new = true; } else if (o.total - c.total).abs() > 3 { ch.price.push(c.id.clone()); }
                        let ys: Vec<f64> = o.parts.iter().map(|p| p.y).collect(); *o = c; for (p, y) in o.parts.iter_mut().zip(ys) { if p.y == 0.0 { p.y = y; } } }
                    // a long column can be scrolled, and its cards change their height: the places always follow the last look
                    else { for p in o.parts.iter_mut() { if let Some(n) = c.parts.iter().find(|n| n.id == p.id && n.y > 0.0) { p.y = n.y; } } }
                    o.pinned = pin; o.x = x; }
                // in the middle of a re-roll that has not been confirmed yet, wait
                None => if c.sure && !self.now.cols.iter().any(|o| (o.x - c.x).abs() < SAME_X) || self.now.cols.len() < 5 && !self.now.cols.iter().any(|o| (o.x - c.x).abs() < SAME_X) { if c.sure { ch.new = true; } self.now.cols.push(c); }
            }
        }
        self.now.cols.sort_by(|a, b| a.x.total_cmp(&b.x));
        for o in offers { match self.now.offers.iter_mut().find(|x| x.id == o.id) { Some(x) => if o.sure { if !x.sure { ch.new = true; } else if (x.price - o.price).abs() > 3 { ch.price.push(o.id.clone()); } *x = o; }, None => { if o.sure { ch.new = true; } self.now.offers.push(o); } } }
        if r.life.is_some() { if self.now.life.is_none() { ch.new = true; } self.now.life = r.life; } if r.life_max { self.now.life = None; self.now.life_max = true; }
        if r.reroll.is_some() && (!step || rolled) { self.now.reroll = r.reroll; } if !r.craft.is_empty() { self.now.craft = r.craft.clone(); self.now.craft_at = r.craft_at.clone(); } self.now.aug_pin = r.aug_pin.or(self.now.aug_pin);
        self.wait = wait; ch
    }
    /// enough was read to decide: everything adds up, or this is the third look
    pub fn ready(&self) -> bool { !self.now.cols.is_empty() && ((self.now.unread == 0 && self.now.cols.iter().all(|c| c.sure)) || self.looks >= 3) || (self.looks >= 3 && self.now.offers.iter().any(|o| o.sure)) }

    /// three looks have been enough time to wait for anything
    pub fn late(&self) -> bool { self.looks >= 3 }

    /// gold or bag changed: tick off what was bought. Returns true when something else was bought than planned.
    pub fn bought(&mut self, d: &Data, gold: i32, bag: &[String]) -> bool {
        if gold == self.gold && bag.len() == self.bag.len() && bag.iter().all(|b| self.bag.contains(b)) { return false; }
        let drop = self.gold - gold; let count = |v: &[String], x: &str| v.iter().filter(|i| *i == x).count(); let mut other = false; let mut paid = 0;
        let mut fresh: Vec<String> = Vec::new(); for b in bag { if count(bag, b) > count(&self.bag, b) + count(&fresh, b) { fresh.push(b.clone()); } }
        for f in &fresh { self.bought.push(f.clone());
            let hit = self.plan.iter_mut().find(|s| !s.done && s.id == *f && matches!(s.kind, Kind::Item | Kind::Part | Kind::Finish));
            if let Some(s) = hit { s.done = true; paid += s.price; let g = s.id.clone(); self.plan.iter_mut().filter(|s| matches!(s.kind, Kind::Later | Kind::Pin) && s.id == g).for_each(|s| s.done = true); } else { other = true; }
            // the bought part or column is no longer for sale
            if let Some(c) = self.now.cols.iter_mut().find(|c| c.id == *f) { c.parts.iter_mut().for_each(|p| { p.owned = true; p.price = 0; }); c.recipe = 0; c.total = 0; c.sure = false; }
            for c in self.now.cols.iter_mut() { if let Some(p) = c.parts.iter_mut().find(|p| p.id == *f && !p.owned) { c.total -= p.price; p.owned = true; p.price = 0; } }
        }
        // no new item: an augment, a souvenir, a life or a re-roll of about that price
        if drop - paid > 5 { let rest = drop - paid;
            if let Some(s) = self.plan.iter_mut().find(|s| !s.done && s.price > 0 && (s.price - rest).abs() <= 3 && matches!(s.kind, Kind::Augment | Kind::Souvenir | Kind::Life | Kind::Reroll | Kind::Part)) { s.done = true; let id = s.id.clone(); let k = s.kind; if k != Kind::Reroll { self.now.offers.retain(|o| o.id != id); } if k == Kind::Life { self.now.life = None; } self.bought.push(id); }
            else if let Some(o) = self.now.offers.iter().find(|o| o.sure && (o.price - rest).abs() <= 3).map(|o| o.id.clone()) { self.now.offers.retain(|x| x.id != o); self.bought.push(o); other = true; }
            else if fresh.is_empty() || rest > 40 { other |= self.now.reroll.is_none_or(|r| (r.0 - rest).abs() > 3) || self.plan.iter().any(|s| !s.done && s.buys()); } }
        let _ = d; self.gold = gold; self.bag = bag.to_vec(); other
    }
    /// make the plan (new = from scratch, else add steps for what appeared later)
    pub fn make(&mut self, d: &Data, t: i64, ctx: &Ctx, b: &Build, fresh: bool, why: &str) {
        let done: Vec<Step> = self.plan.iter().filter(|s| s.done && s.buys()).cloned().collect();
        if fresh { let mut p = done.clone(); let n = plan(d, ctx, b, &self.now, &[]); p.extend(n.into_iter().filter(|s| !(s.kind == Kind::Life && done.iter().any(|x| x.kind == Kind::Life)))); self.plan = p; }
        else { let add = plan(d, ctx, b, &self.now, &self.plan); let at = self.plan.iter().position(|s| matches!(s.kind, Kind::Later | Kind::Reroll | Kind::Save)).unwrap_or(self.plan.len());
            // a purchase found later replaces "save" and "re-roll"; steps already shown stay as they are
            if add.iter().any(|s| s.buys() && s.kind != Kind::Reroll) { self.plan.retain(|s| s.done || !matches!(s.kind, Kind::Save | Kind::Reroll)); }
            let at = at.min(self.plan.len()); for (i, s) in add.into_iter().enumerate() { let k = if s.buys() && s.kind != Kind::Reroll { (at + i).min(self.plan.len()) } else { self.plan.len() }; self.plan.insert(k, s); } }
        self.made = t; self.why = why.into(); self.gold = ctx.gold; self.bag = ctx.bag.clone();
    }
}
#[derive(Debug, Default)]
pub struct Change { pub rolled: bool, pub new: bool, pub price: Vec<String> }
