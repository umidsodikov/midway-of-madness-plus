//! Everything the app knows about the current run, fed by events with a time, asked for one view. No screen, no window, no clock in here.
use crate::{ach, advise::*, augs::{self, Place}, build::*, data::*, game::*, plan::*, read::*, recap, shop::*, text::*, tongue, tune};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const FEATURES: [(&str, bool, &str, &str, &str); 30] = [
    ("marks", true, "In the shop", "Marks on Dota's shop", "Draws BUY 1, 2, 3 and PIN on the shop itself. Clicks go through to Dota."),
    ("skip_marks", false, "In the shop", "Mark what to skip", "Also labels columns that are not for your build."),
    ("lives", true, "In the shop", "Suggest extra lives", "Suggests a life when it is worth the gold."),
    ("rerolls", true, "In the shop", "Suggest re-rolls", "Says when a re-roll is worth its price."),
    ("icon_match", true, "In the shop", "Item picture matching", "Uses the item's picture when its name can't be read."),
    ("reward_pick", true, "During the run", "Reward rounds", "Which reward to take from the clowns and from Crumpy."),
    ("skill_popup", true, "During the run", "Skill pop-up", "Shows the skill to learn when a point is free, also in the shop."),
    ("boss_prep", true, "During the run", "Boss preparation", "What the next boss rounds do and what helps."),
    ("backstage", true, "During the run", "Backstage timer", "Time left and what is still to buy."),
    ("team_bars", true, "During the run", "Team strengths", "Wave clear, boss damage, control and sustain of your team."),
    ("mate_read", true, "During the run", "Read teammates' items", "Click a teammate to let the app see their items."),
    ("team_items", true, "During the run", "Team items", "Your teammates' items, and buttons for what the team already has, so the app does not suggest it to you."),
    ("more_options", true, "During the run", "More options", "Under Building: the other items to build, each with its parts."),
    ("late_items", true, "During the run", "Late-game items that win", "Win rates of finished items on your hero in public runs. Costly items look better there, because won runs last longer."),
    ("recap", true, "During the run", "Last run", "While nothing is running: how the last run went, what was good and what was not."),
    ("hero_tips", true, "During the run", "Hero tips", "Short tips for your hero."),
    ("pick_popup", true, "Hero pick", "Hero pop-up", "The 3 best heroes while heroes are being picked."),
    ("pick_list", true, "Hero pick", "Hero list", "The longer list in the window."),
    ("ach_pick", true, "Hero pick", "Achievement heroes", "Marks heroes you still need for the Puppet King achievement. They go first only when they are about as good."),
    ("ach_read", true, "Collection", "Read achievements", "Copies your progress when you point at an achievement in Dota."),
    ("auto_collect", true, "Collection", "Tick my collection", "Marks antiques and souvenirs you finish in a run."),
    ("antique_text", true, "Collection", "What things do", "Bonuses and effects of items, augments and souvenirs when you point at them, and of the antique you click in the collection."),
    ("my_stats", true, "Collection", "Match details from OpenDota", "Fills in your past runs. Only the match number is sent."),
    ("overlay", false, "App", "Big overlay", "The whole plan in a window over the game."),
    ("compact", false, "App", "Compact window", "Only the next purchase, skill and reward."),
    ("hotkeys", true, "App", "Hotkeys", "Keys to show or hide things during a game."),
    ("auto_exit", true, "App", "Close with Dota", "The app closes shortly after Dota does."),
    ("update_check", true, "App", "Look for updates", "Tells you when a new version is out."),
    ("auto_update", false, "App", "Install updates by itself", "When Dota is closed, a new version is downloaded and the app starts again with it."),
    ("daily_data", true, "App", "Refresh event data", "Gets the newest item and hero data."),
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Past { pub id: String, pub hero: String, pub won: bool, pub t: i64, #[serde(default)] pub diff: Option<i32>, #[serde(default)] pub level: i32, #[serde(default)] pub items: Vec<String>, #[serde(default)] pub souvs: Vec<String>, #[serde(default)] pub mins: i32, #[serde(default)] pub planned: Vec<String> }
/// kept between runs
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile { pub set: BTreeMap<String, bool>, pub text: BTreeMap<String, String>, pub coll: BTreeSet<String>, pub ach: ach::Book, pub past: Vec<Past>, /// Puppet King wins ticked by hand
    pub hand: BTreeMap<String, bool>, pub diff: i32, pub setup: bool, pub from: String, /// the run that ended last, for the look back at it
    pub last: Option<Run> }
impl Profile { pub fn on(&self, k: &str) -> bool { self.set.get(k).copied().unwrap_or_else(|| FEATURES.iter().find(|f| f.0 == k).map(|f| f.1).unwrap_or(false)) } }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShopLog { pub t: i64, pub round: i32, pub gold: i32, pub left: i32, pub bought: Vec<String>, pub rolls: i32, /// value of all items after this shop
    #[serde(default)] pub worth: i32 }
/// one match
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Run { pub id: String, pub hero: String, pub diff: i32, /// difficulty was read from the screen
    pub diff_sure: bool, /// the fight that is on or comes next
    pub round: i32, pub t0: i64, pub build: Option<Build>, pub souvs: Vec<String>, /// those already put into the collection: what is unticked by hand stays so
    pub saved: Vec<String>, pub augs: Vec<OwnAug>, pub mates: Vec<String>, pub mate_items: BTreeMap<String, Vec<String>>, /// team items ticked (true) or unticked (false) by hand, by the key of the group
    pub team_has: BTreeMap<String, bool>, pub factor: f64, pub shops: Vec<ShopLog>,
    pub won: Option<bool>, pub level: i32, pub items: Vec<String>, pub base: Vec<String>, pub gift: i32, pub scepter: bool, pub shard: bool, /// first build shown, for the summary
    pub first: Vec<String>, pub clock: i32, /// changes of the build with their reason
    pub changes: i32, /// the round of every death, and whether they were counted from the start
    pub deaths: Vec<i32>, pub counted: bool, /// the ultimate was seen ahead of its level
    pub early: bool }

/// extra things a look at the screen can hold besides text
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Extra { /// heroes in the pick bar: (slot, hero, only hovered)
    pub allies: Vec<(usize, String, bool)>, /// heroes whose portrait in the pick row is not grey or locked; empty = not read
    pub can: Vec<String>, /// red hearts under your portrait
    pub lives: Option<i32>, /// portraits at the top during the run, own first
    pub team: Vec<String>, /// items of the selected unit
    pub inv: Vec<String>, /// the souvenirs of the selected hero, from the row next to the gold; "a|b" when two share one picture
    pub souvs: Vec<String>, /// (title, n, m, done, todo)
    pub ach: Vec<(String, i64, i64, Vec<String>, Vec<String>)> }

#[derive(Default)]
pub struct Engine { pub d: Data, pub p: Profile, pub run: Run, pub shop: Option<Shop>, pub g: Game, pub t: i64, pub reward: Option<(i64, Reward)>, reward_wait: String, timer: Option<(i64, i32)>, seat: HashMap<usize, (String, i32)>, pub allies: Vec<String>, pub can: Vec<String>, seen_ach: Vec<(String, i64, i64)>, team_wait: Vec<String>, round_wait: i32, /// when the round changed last (0 = not followed from the start)
    round_at: i64, mate_wait: String, souv_wait: Vec<(String, u32, i64)>, /// closed at (a late look at the old shop must not open it again)
    closed: i64, pub dirty: bool, pub log: Vec<String>, /// Dota's own language when it could be found out ("" = not known)
    pub dota: String }

/// how long after the shop closed a purchase still belongs to it (ms)
const LATE: i64 = 2_500;
/// no fight with its shop is over sooner (ms): a stage that far ahead was misread
const FIGHT: i64 = 45_000;
const STAGE: [[i32; 4]; 4] = [[0; 4], [1, 2, 3, 4], [6, 7, 8, 9], [11, 12, 13, 14]];
/// "UP NEXT: STAGE 2-3" -> (round, still backstage)
pub fn round_of(sc: &Screen) -> Option<(i32, bool)> {
    let top: Vec<String> = sc.lines.iter().filter(|l| l.y < 0.1 && l.x > 0.28 && l.x < 0.72).map(|l| l.s.to_uppercase().replace('|', "I")).collect(); let up = top.iter().any(|t| t.replace(' ', "").contains("UPNEXT"));
    for t in &top { let n: String = t.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect(); if n.contains("COMPL") { continue; }
        if let Some(i) = ["STAGE", "STACE", "5TAGE", "ST4GE", "STA6E", "TAGE", "TACE", "STAG", "STAC", "STA"].iter().find_map(|k| n.find(k).map(|i| i + k.len())) { let r: Vec<char> = n[i..].chars().filter(|c| *c != '-').collect(); let dig = |c: Option<&char>| c.and_then(|c| match c { 'I' | 'L' => Some(1), 'Z' => Some(2), c => c.to_digit(10) }).filter(|v| (1..=3).contains(v)).map(|v| v as usize);
            let Some(s) = dig(r.first()) else { continue }; let rest: String = r[1..].iter().collect(); // only pieces of "FINALE" are readable at times: "FLU", "LE"
            if rest.starts_with('F') || rest.len() >= 2 && rest.ends_with('E') { return Some((STAGE[s][3], up)); } if let Some(k) = dig(r.get(1)) { return Some((STAGE[s][k - 1], up)); } }
        if let Some(i) = n.find("SIDESH") { return Some((if n[i..].ends_with('2') { 10 } else { 5 }, up)); }
        // a worn "STAGE 1: FINALE" also ends with FINALE: only what is left of GRAND makes it the last one
        if ["GRANDF", "ANDFIN", "RANDF", "GRANF", "CRANF"].iter().any(|k| n.contains(k)) { return Some((14, up)); } if let Some(i) = n.find("FINAL") { if let Some(s) = n[..i].chars().last().and_then(|c| c.to_digit(10)).filter(|s| (1..=3).contains(s)) { return Some((STAGE[s as usize][3], up)); } } if n.contains("ENCORE") || n.contains("ENC0RE") { return Some((15, up)); } }
    None
}
/// "5 PUPPET KING" -> 5
pub fn diff_of(sc: &Screen) -> Option<i32> {
    let ls: Vec<&Line> = sc.lines.iter().filter(|l| l.x < 0.14 && l.y > 0.03 && l.y < 0.1).collect();
    for l in &ls { let t = l.s.to_uppercase().replace('0', "O"); let w = ["CLOWN", "JOKER", "JESTER", "HARLEQ", "PUPPET", "INSAN"].iter().position(|w| t.contains(w)); let Some(w) = w else { continue };
        let near = ls.iter().filter(|x| (x.y - l.y).abs() < 0.012 && x.x <= l.x).flat_map(|x| x.s.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<i32>().ok()).collect::<Vec<_>>()).find(|n| (1..=15).contains(n));
        return Some(if w == 5 { near.filter(|n| *n >= 6).unwrap_or(6) } else { w as i32 + 1 }); }
    None
}

/// The columns of a shop always stand in the same places, three of them or four; a title only says roughly which one it is. Fractions of a 16:9 screen.
const THREE: [f64; 3] = [0.2628, 0.4203, 0.5773];
const FOUR: [f64; 4] = [0.1844, 0.3417, 0.499, 0.6563];
impl Shop { /// four columns: everything right of them stands further out
    fn wide(&self) -> bool { self.now.cols.iter().any(|c| column(c.x).is_some_and(|m| FOUR.contains(&m))) } }
fn column(x: f64) -> Option<f64> { THREE.into_iter().chain(FOUR).find(|m| (m - x).abs() < 0.03) }

impl Engine {
    pub fn new(d: Data, p: Profile, run: Run, shop: Option<Shop>) -> Engine { let mut p = p; if p.diff == 0 { p.diff = 1; } let mut e = Engine { d, p, run, shop, ..Default::default() }; e.speak(); e.settle(); e }
    /// newer event data
    pub fn renew(&mut self, d: Data) { self.d = d; self.speak(); }
    /// the languages: what is chosen in the settings, else Dota's own
    pub fn speak(&mut self) {
        let own = |k: &str| self.p.text.get(k).map(|s| s.as_str()).unwrap_or(""); let game = if tongue::GAME.iter().any(|g| g.0 == own("game_lang")) { own("game_lang") } else if self.dota.is_empty() { "en" } else { &self.dota }.to_string();
        let lang = if tongue::LANGS.contains(&own("lang")) { own("lang") } else if game == "latam" { "es" } else { &game }.to_string(); if lang != self.d.lang || game != self.d.game { self.d.speak(&lang, &game); }
    }
    fn note(&mut self, s: String) { self.log.push(s); }

    pub fn ctx(&self) -> Ctx {
        let mut offered = HashSet::new(); let mut deals = HashMap::new();
        if let Some(s) = &self.shop { for c in &s.now.cols { if c.sure || c.pinned == Some(true) { offered.insert(c.id.clone()); } } for o in s.now.offers.iter().filter(|o| o.lto && o.sure && self.d.item(&o.id).is_some()) { if o.price <= self.g.gold { deals.insert(o.id.clone(), o.price); } } }
        Ctx { hero: self.run.hero.clone(), diff: self.run.diff.max(1), round: self.run.round.clamp(1, 14), bag: self.g.items.clone(), gold: self.g.gold, factor: if self.run.factor > 0.0 { self.run.factor } else { 1.0 }, offered, deals, team: self.run.mates.clone(),
            mate_items: self.team_items(), coll: self.p.coll.iter().cloned().collect(),
            scepter: self.run.scepter || self.g.scepter || self.g.items.iter().any(|i| i == "item_ultimate_scepter"), shard: self.run.shard || self.g.shard, souvs: self.run.souvs.clone(), augs: self.run.augs.clone(), cap: 9 }
    }
    /// what the teammates have: read from the screen, corrected by the buttons
    fn team_items(&self) -> Vec<String> {
        let mut v: Vec<String> = self.run.mate_items.values().flatten().cloned().collect(); if !self.p.on("team_items") { return v; }
        for g in self.d.t["TEAM_AURA"].as_array().into_iter().flatten() { let ids: Vec<&str> = g["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_str()).collect(); match self.run.team_has.get(g["k"].as_str().unwrap_or("")) { Some(true) => v.push(ids[0].into()), Some(false) => v.retain(|i| !ids.contains(&i.as_str())), None => {} } }
        v
    }
    fn rebuild(&mut self, why: &str) { if self.run.won.is_some() { return; }
        if self.run.hero.is_empty() { return; } let c = self.ctx(); let b = choose(&self.d, &c, self.run.build.as_ref());
        let ids = |b: &Build| { let mut v: Vec<String> = b.goals.iter().map(|g| g.id.clone()).collect(); v.sort(); v };
        if let Some(o) = &self.run.build { if ids(o) != ids(&b) { self.run.changes += 1; self.log.push(format!("build changed ({why}): {:?} -> {:?}", ids(o), ids(&b))); } } else { self.run.first = ids(&b); self.log.push(format!("build: {:?}, budget {}, cost {}", self.run.first, b.budget, b.cost)); }
        self.run.build = Some(b); self.dirty = true;
    }

    // ---- events ----
    pub fn game(&mut self, t: i64, g: Game) {
        self.t = t; let old = std::mem::replace(&mut self.g, g); let g = self.g.clone();
        if !g.event { return; }
        if g.picking() && !old.picking() { self.seat.clear(); self.allies.clear(); self.can.clear(); }
        if !g.id.is_empty() && !g.hero.is_empty() && (g.id != self.run.id || (g.hero != self.run.hero && self.run.shops.is_empty())) {
            let mates = self.allies.iter().filter(|a| **a != g.hero).take(3).cloned().collect();
            self.run = Run { id: g.id.clone(), hero: g.hero.clone(), diff: self.p.diff.max(1), round: 1, t0: t, factor: 1.0, mates, counted: g.clock < 90, ..Default::default() }; self.round_at = if self.run.counted { t } else { 0 }; self.shop = None; self.reward = None; self.timer = None; self.note(format!("run {} started: {}", g.id, g.hero)); self.dirty = true;
        }
        if g.id != self.run.id || self.run.won.is_some() { return; }
        self.run.clock = self.run.clock.max(g.clock); self.run.level = self.run.level.max(g.level); if g.live() && !g.items.is_empty() { self.run.items = g.items.clone(); }
        if old.alive && !g.alive && old.id == g.id && g.live() { let r = self.run.round; self.run.deaths.push(r); self.dirty = true; }
        if g.level > 0 && g.skills.iter().any(|s| s.ult && self.run.base.contains(&s.name) && s.level > g.level / 6) { self.run.early = true; }
        self.run.scepter |= g.scepter; self.run.shard |= g.shard;
        for s in &g.souvs { self.got_souv(s); }
        // the hero's own four skills, before Scepter and Shard add more
        if self.run.base.is_empty() && g.level >= 1 && !g.scepter && !g.shard { let u: Vec<&Skill> = g.skills.iter().filter(|s| s.ult).collect(); let b: Vec<&Skill> = g.skills.iter().filter(|s| !s.ult).take(3).collect(); if b.len() == 3 && !u.is_empty() { self.run.base = b.iter().map(|s| s.name.clone()).chain(u.first().map(|s| s.name.clone())).collect(); } }
        if g.alive { let spent: i32 = g.skills.iter().filter(|s| self.run.base.contains(&s.name)).map(|s| s.level).sum(); let over = spent + g.attr - g.level; if over > self.run.gift { self.run.gift = over; } }
        if self.run.build.is_none() && g.live() { self.rebuild("start"); }
        if self.p.on("auto_collect") && self.run.round >= 2 { for i in &g.items { if self.d.antiques.contains(i) && self.p.coll.insert(i.clone()) { self.log.push(format!("collected {i}")); self.dirty = true; } } }
        if self.shop.is_some() && (g.gold != old.gold || g.items != old.items) { let mut s = self.shop.take().unwrap(); let other = s.bought(&self.d, g.gold, &g.items); self.learn_bought(&s); self.shop = Some(s); self.dirty = true;
            if other { self.rebuild("bought something else"); self.replan(true, "you bought something else"); } else if let Some(b) = self.run.build.clone() { let mut b = b; let mut bag = g.items.clone(); for x in b.goals.iter_mut() { x.need = need(&self.d, &x.id, &mut bag, &mut Vec::new()); x.share = 1.0 - x.need as f64 / self.d.cost(&x.id).max(1) as f64; } self.run.build = Some(b); } }
        // bought with the last click before the shop closed: Dota reports it a moment later
        if self.shop.is_none() && t - self.closed < LATE && g.gold < old.gold && old.id == g.id { if let Some(l) = self.run.shops.last_mut() { let count = |v: &[String], x: &String| v.iter().filter(|i| *i == x).count(); let mut new: Vec<String> = Vec::new(); for i in &g.items { if count(&g.items, i) > count(&old.items, i) + count(&new, i) { new.push(i.clone()); } } l.left = g.gold; l.worth = recap::worth(&self.d, &g.items); l.bought.extend(new); self.dirty = true; } }
        if let Some(w) = g.won { if g.state == "post_game" || g.won != old.won { self.finish(w); } }
    }
    fn learn_bought(&mut self, s: &Shop) {
        for st in s.plan.iter().filter(|s| s.done) { match st.kind { Kind::Souvenir => { let id = st.id.clone(); self.got_souv(&id) } Kind::Augment => if !self.run.augs.iter().any(|a| a.id == st.id && a.tier == st.tier) { self.run.augs.push(OwnAug { id: st.id.clone(), tier: st.tier, on: st.on.clone() }); } Kind::Item if st.id == "item_aghanims_shard" => self.run.shard = true, _ => {} } }
        for b in &s.bought { if self.d.souvs.contains_key(b) { let b = b.clone(); self.got_souv(&b); } }
    }
    fn got_souv(&mut self, id: &str) { if !self.d.souvs.contains_key(id) || self.run.souvs.iter().any(|s| s == id) { return; } self.run.souvs.push(id.into()); self.log.push(format!("souvenir: {id}")); self.dirty = true; self.collect_souvs(); }
    /// a souvenir counts for the collection once the first boss is beaten, as in the game
    fn collect_souvs(&mut self) { if !self.p.on("auto_collect") || (self.run.round < 5 && self.run.won != Some(true)) { return; } for s in &self.run.souvs { if self.run.saved.contains(s) { continue; } self.run.saved.push(s.clone()); if self.p.coll.insert(s.clone()) { self.log.push(format!("collected {s}")); self.dirty = true; } } }
    /// Every souvenir you have stands next to your gold, wherever it came from: a visitor, the shop or a prize.
    /// The row belongs to the selected hero, so it counts only when your own name is read above the portrait. It is cut a moment after the picture with
    /// the name, and effects pass over it, so three such looks in a row have to agree.
    fn read_souvs(&mut self, x: &Extra, sc: &Screen) {
        let names: Vec<String> = sc.lines.iter().filter(|l| l.y > 0.8 && l.x > 0.25 && l.x < 0.5).map(|l| norm(&l.s)).filter(|n| n.len() > 2).collect();
        let is = |h: &String| { let h = norm(&self.d.en(h)); names.iter().any(|n| close(n, &h).is_some()) }; let part = |h: &String| { let h = norm(&self.d.en(h)); names.iter().any(|n| n.len() > 3 && h.contains(n.as_str())) };
        if self.run.mates.iter().any(is) { self.souv_wait.clear(); return; }
        if !is(&self.run.hero) && (!part(&self.run.hero) || self.run.mates.iter().any(part)) { return; }
        let suits = |i: &str| self.d.souvs.get(i).is_some_and(|v| v.core.contains(&self.run.hero) || v.flex.contains(&self.run.hero));
        let now: Vec<String> = x.souvs.iter().filter_map(|s| match s.split_once('|') { None => Some(s.clone()), Some((a, b)) => match (suits(a), suits(b)) { (true, false) => Some(a.into()), (false, true) => Some(b.into()), _ => None } }).collect();
        // nobody has the same souvenir twice: that is something else on the screen
        if (1..now.len()).any(|i| now[..i].contains(&now[i])) { return; }
        self.souv_wait = now.into_iter().map(|s| { let w = self.souv_wait.iter().find(|w| w.0 == s); (s, w.map_or(0, |w| w.1) + 1, w.map_or(self.t, |w| w.2)) }).collect();
        for (s, n, since) in self.souv_wait.clone() { if n >= 3 && self.t - since >= 1000 { self.got_souv(&s); } }
    }
    fn finish(&mut self, won: bool) {
        self.close(self.t); self.run.won = Some(won); self.collect_souvs(); let r = &self.run;
        let e = Past { id: r.id.clone(), hero: r.hero.clone(), won, t: self.t, diff: if r.diff_sure { Some(r.diff) } else { None }, level: r.level, items: r.items.clone(), souvs: r.souvs.clone(), mins: r.clock / 60, planned: r.build.as_ref().map(|b| b.goals.iter().map(|g| g.id.clone()).collect()).unwrap_or_default() };
        self.note(format!("run {} ended: {}", e.id, if won { "won" } else { "lost" })); if won && e.diff.unwrap_or(0) >= 5 { self.p.hand.remove(&e.hero); } self.p.past.retain(|p| p.id != e.id); self.p.past.push(e); self.p.last = Some(self.run.clone()); self.dirty = true;
    }

    /// one look at the screen; `shop`: the fast watcher's word on whether the shop is up (None = go by the text)
    pub fn screen(&mut self, t: i64, sc: &Screen, x: &Extra, shop: Option<bool>) {
        self.t = t;
        if self.g.picking() && !x.can.is_empty() { self.can = x.can.clone(); }
        if self.g.picking() { for (s, h, hover) in &x.allies { if *hover && self.g.state != "strategy_time" { continue; } let e = self.seat.entry(*s).or_default(); if e.0 == *h { e.1 += 1; } else { *e = (h.clone(), 1); } }
            let mut v: Vec<(usize, String)> = self.seat.iter().filter(|(_, e)| e.1 >= 2 && e.0 != self.g.hero).map(|(s, e)| (*s, e.0.clone())).collect(); v.sort(); let v: Vec<String> = v.into_iter().map(|x| x.1).collect(); if v != self.allies { self.allies = v; if self.run.id == self.g.id && self.run.mates.len() < 3 { self.run.mates = self.allies.iter().take(3).cloned().collect(); } } }
        if self.p.on("ach_read") { let mut now = Vec::new(); for (title, n, m, d, o) in &x.ach { let k = (title.clone(), *n, *m); if (self.seen_ach.contains(&k) || whole(*n, *m, d, o)) && ach::add(&mut self.p.ach, title, *n, *m, t, d, o) { self.dirty = true; } now.push(k); } self.seen_ach = now; self.coll_from_ach(); self.settle(); }
        if self.run.id.is_empty() || self.run.id != self.g.id || !self.g.live() { return; }
        if let Some(d) = diff_of(sc) { if d != self.run.diff || !self.run.diff_sure { let changed = d != self.run.diff; self.run.diff = d; self.run.diff_sure = true; self.p.diff = d; self.dirty = true; if changed && self.shop.is_none() { self.rebuild("difficulty read"); } } }
        // the number behind SIDESHOW is often not readable: after Stage 2 has begun it is the second one
        let mut round_open = false; if let Some((r, _)) = round_of(sc) { let r = if r == 5 && self.run.round >= 8 { 10 } else { r }; let quick = self.round_at > 0 && t - self.round_at < FIGHT * (r - self.run.round - 2) as i64; if r != self.run.round && !quick && (r > self.run.round || self.round_wait == r) && (r - self.run.round <= 2 || self.round_wait == r) { let far = (r - self.run.round).abs() > 2; self.run.round = r; self.round_at = t; self.dirty = true;
            // the app was started in the middle of a run: the first plan was made for round 1
            if far && self.shop.as_ref().is_some_and(|s| s.bought.is_empty() && s.made > 0) { self.rebuild("round read"); self.replan(true, "round read"); } } self.round_wait = r; round_open = r != self.run.round && !quick; }
        if let Some(l) = sc.lines.iter().find(|l| l.y < 0.06 && l.x > 0.42 && l.x < 0.58 && l.s.trim().len() <= 5 && l.s.contains([':', '.'])) { let v: Vec<i32> = l.s.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect(); if v.len() == 2 && v[0] < 5 && v[1] < 60 { self.timer = Some((t, v[0] * 60 + v[1])); } }
        self.read_team(x, sc); self.read_feed(sc); self.read_souvs(x, sc); self.collect_souvs();
        let text_open = read_open(sc); let open = shop.unwrap_or(text_open);
        if open && text_open && t >= self.closed { self.look(t, sc, round_open); } else if !open { self.close(t); }
        if !open && self.p.on("reward_pick") { let r = reward(&self.d, sc, &self.ctx());
            // a tooltip over one of the cards: what was read before still stands while the same visitor is there
            let fewer = self.reward.as_ref().is_some_and(|(_, o)| { let there = norm(&o.npc); let has = sc.lines.iter().any(|l| l.y > 0.25 && l.y < 0.4 && norm(&l.s).contains(&there)); match &r { None => has, Some(n) => n.npc == o.npc && n.opts.len() < o.opts.len() && n.opts.iter().all(|x| o.opts.iter().any(|y| y.id == x.id)) } });
            match r { _ if fewer => self.reward.as_mut().unwrap().0 = t, Some(r) => { let k = r.opts.iter().map(|o| o.id.as_str()).collect::<Vec<_>>().join("|"); if self.reward_wait == k || self.reward.is_none() { self.reward = Some((t, r)); } self.reward_wait = k; } None => { if self.reward.as_ref().is_some_and(|r| t - r.0 > 900) { self.reward = None; } self.reward_wait.clear(); } } } else { self.reward = None; }
    }
    /// Achievements from a picture the player added. It can be older than what is known, so it only adds. Gives back what was read.
    pub fn picture(&mut self, t: i64, v: &[(String, i64, i64, Vec<String>, Vec<String>)]) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        for (title, n, m, done, todo) in v.iter().filter(|x| !x.3.is_empty() || !x.4.is_empty()) {
            let mut one = ach::Book::new(); if !ach::add(&mut one, title, *n, *m, t, done, todo) { continue; } let Some(a) = one.into_values().next() else { continue }; let read = known(&a); let mut new = 0;
            if self.p.ach.get(&a.key).is_none_or(|o| a.n >= o.n) { let at = t.max(self.p.ach.get(&a.key).map_or(0, |o| o.at)); ach::add(&mut self.p.ach, title, *n, *m, at, done, todo); }
            // more coloured pictures than the game counts: the list was not read well enough to tick anything
            if a.done.len() as i64 <= a.n + 1 && matches!(a.key.as_str(), "antiques" | "souvenirs") { for i in &a.done { if self.p.coll.insert(i.clone()) { new += 1; } } }
            self.dirty = true; self.note(format!("picture: {} {}/{}, {read} read, {new} new", a.key, a.n, a.m)); let v = json!({"key": a.key, "n": a.n, "m": a.m, "read": read, "new": new});
            match out.iter_mut().find(|o| o["key"] == v["key"]) { Some(o) => if o["read"].as_u64() < v["read"].as_u64() { *o = v }, None => out.push(v) }
        } out
    }
    /// A hero unticked by hand stays so only until Dota's own list has it as done.
    fn settle(&mut self) { if let Some(a) = self.p.ach.get("heroes").filter(|a| a.done.len() as i64 <= a.n) { for h in &a.done { if self.p.hand.get(h) == Some(&false) { self.p.hand.remove(h); self.dirty = true; } } } }
    /// The progress read from Dota. Souvenirs and antiques are the same as in the collection, whichever way something got there; antiques come last.
    fn ach_rows(&self) -> Vec<Value> {
        // a finished one has no progress in Dota's list any more, only "COMPLETE!" behind a title that is crossed out. The wins the app saw tell as well, and who won with every hero has unlocked them all.
        let king = self.king(); let all = self.d.heroes(); let won = all.iter().filter(|h| king.contains(*h)).count() as i64; let n = |a: &ach::Ach| match a.key.as_str() { "heroes" => a.n.max(won.min(a.m)), "unlock" if won == all.len() as i64 => a.m, _ => a.n };
        let mut v: Vec<Value> = self.p.ach.values().filter(|a| !matches!(a.key.as_str(), "antiques" | "souvenirs")).map(|a| json!({"key": a.key, "title": self.d.tr(&a.title), "n": n(a), "m": a.m, "read": known(a)})).collect();
        let mut row = |key: &str, title: &str, all: Vec<&String>, m: i64| { let have = all.iter().filter(|i| self.p.coll.contains(**i)).count() as i64; let (mut n, mut m, mut read) = (have, m, 0);
            if let Some(a) = self.p.ach.get(key) { m = a.m; read = known(a);
                // Dota's number can be newer than its list: then some are missing in the collection and nobody knows which
                if a.done.len() as i64 != a.n || a.done.len() + a.todo.len() < a.m as usize { n = a.n.max(have); if read > 0 { read = read.min((m - (n - have)).max(0) as usize); } } }
            v.push(json!({"key": key, "title": self.d.tr(title), "n": n, "m": m, "read": read})); };
        let souvs: Vec<&String> = self.d.souvs.values().filter(|s| s.pool).map(|s| &s.id).collect(); let m = souvs.len() as i64;
        row("souvenirs", "Collect every souvenir", souvs, m); row("antiques", "Build different antiques", self.d.antiques.iter().collect(), 22); v
    }
    fn coll_from_ach(&mut self) { for k in ["antiques", "souvenirs"] { if let Some(a) = self.p.ach.get(k) { if a.at == self.t && !a.done.is_empty() && (a.done.len() + a.todo.len()) as i64 * 10 >= a.m * 9 && (a.done.len() as i64 - a.n).abs() <= 3 { for i in &a.done { self.p.coll.insert(i.clone()); } if a.done.len() as i64 >= a.n && a.done.len() + a.todo.len() >= a.m as usize { for i in &a.todo { self.p.coll.remove(i); } } } } } }
    fn read_team(&mut self, x: &Extra, sc: &Screen) {
        let mates: Vec<String> = x.team.iter().filter(|h| **h != self.run.hero).cloned().collect();
        if !mates.is_empty() && mates == self.team_wait { let mut add = false; let set = |v: &[String]| v.iter().cloned().collect::<BTreeSet<_>>();
            // all three portraits read: they win over what the pick screen said
            if mates.len() == 3 && set(&mates).len() == 3 && set(&mates) != set(&self.run.mates) { self.run.mates = mates.clone(); let m = mates.clone(); self.run.mate_items.retain(|k, _| m.contains(k)); add = true; }
            for m in mates.iter() { if self.run.mates.len() < 3 && !self.run.mates.contains(m) { self.run.mates.push(m.clone()); add = true; } } if add { self.dirty = true; } } self.team_wait = mates;
        if !self.p.on("mate_read") || x.inv.is_empty() { return; }
        // the name above the selected portrait says whose items these are
        let who = sc.lines.iter().filter(|l| l.y > 0.8 && l.x > 0.25 && l.x < 0.5).find_map(|l| { let n = norm(&l.s); self.run.mates.iter().find(|m| close(&n, &norm(&self.d.en(m))).is_some()).cloned() }); let Some(who) = who else { return };
        let k = format!("{who}{:?}", x.inv); if k == self.mate_wait && self.run.mate_items.get(&who) != Some(&x.inv) { self.run.mate_items.insert(who, x.inv.clone()); self.dirty = true; if self.shop.is_none() { self.rebuild("teammate's items"); } } self.mate_wait = k;
    }
    /// "<you> received a <souvenir> souvenir!"
    fn read_feed(&mut self, sc: &Screen) { let me = norm(&self.g.me); if me.len() < 2 { return; } let mut got = Vec::new();
        for l in &sc.lines { let low = l.s.to_lowercase(); let Some((who, rest)) = low.split_once("received a") else { continue }; if !norm(who).contains(&me) { continue; } let n = norm(rest.trim_start_matches('n').split("souven").next().unwrap_or("")); if let Some(id) = find(&n, self.d.souvs.values().map(|v| (v.key.as_str(), v.id.as_str()))) { got.push(id.to_string()); } } for g in got { self.got_souv(&g); } }

    fn look(&mut self, t: i64, sc: &Screen, round_open: bool) {
        let r = read(&self.d, sc, &self.run.hero, &self.g.items, self.run.factor); if !r.open { return; }
        if self.shop.is_none() { self.shop = Some(Shop::new(t, self.g.gold, &self.g.items)); self.reward = None; }
        let plain = r.cols.iter().filter(|c| c.sure).count(); if plain >= 2 { self.run.factor = r.factor; }
        // augments under parts you own are yours
        for c in &r.cols { for p in c.parts.iter().filter(|p| p.owned) { if let Some(a) = &p.aug { if !self.run.augs.iter().any(|x| x.id == a.id && x.on.as_deref() == Some(&p.id)) { if let Some(x) = self.run.augs.iter_mut().find(|x| x.id == a.id && x.on.is_none()) { x.on = Some(p.id.clone()); } else { self.run.augs.push(OwnAug { id: a.id.clone(), tier: a.tier, on: Some(p.id.clone()) }); } } } } }
        let mut s = self.shop.take().unwrap(); let first = s.made == 0; let ch = s.look(&self.d, t, &r); // a new round that still needs a second look: a plan made now would change a moment later
        let ready = s.ready() && !(first && round_open && !s.late());
        // a price that was read wrong only matters when it is on the plan
        let fix = ch.price.iter().any(|id| s.plan.iter().any(|p| !p.done && (p.id == *id || p.col.as_deref() == Some(id)) && { let now = s.now.cols.iter().find(|c| c.id == p.id).map(|c| c.total).or_else(|| s.now.offers.iter().find(|o| o.id == p.id).map(|o| o.price)); p.price > 0 && now.is_none_or(|n| (n - p.price).abs() > 3) }));
        self.shop = Some(s);
        if !ready { return; }
        if first { self.rebuild("new shop"); self.replan(true, "new shop"); }
        else if ch.rolled { self.rebuild("re-rolled"); self.replan(true, "re-rolled"); }
        else if fix { self.replan(true, "a price was corrected"); }
        else if ch.new { self.replan(false, "more was read"); }
    }
    fn replan(&mut self, fresh: bool, why: &str) {
        let c = self.ctx(); let (Some(mut s), Some(b)) = (self.shop.take(), self.run.build.clone()) else { return };
        let mut now = s.now.clone(); if !self.p.on("lives") { now.life = None; } if !self.p.on("rerolls") && now.reroll.is_some_and(|r| r.0 > 0) { now.reroll = None; }
        std::mem::swap(&mut s.now, &mut now); s.make(&self.d, self.t, &c, &b, fresh, why); std::mem::swap(&mut s.now, &mut now);
        self.log.push(format!("plan ({why}), gold {}: {}", c.gold, s.plan.iter().map(|p| self.say(p)).collect::<Vec<_>>().join("; "))); self.shop = Some(s); self.dirty = true;
    }
    /// the shop is gone from the screen
    pub fn close(&mut self, t: i64) { self.t = self.t.max(t); self.closed = t; if let Some(s) = self.shop.take() { if s.made > 0 { let same = self.run.shops.last().is_some_and(|l| l.round == self.run.round && s.opened - l.t < 90_000); let l = ShopLog { t: s.opened, round: self.run.round, gold: s.gold0, left: self.g.gold, bought: s.bought.clone(), rolls: s.rolls, worth: recap::worth(&self.d, &self.g.items) };
        if same { let o = self.run.shops.last_mut().unwrap(); o.bought.extend(l.bought); o.left = l.left; o.worth = l.worth; o.rolls += l.rolls; } else { self.run.shops.push(l); } } self.dirty = true; } self.reward = None; }

    // ---- words ----
    pub fn say(&self, s: &Step) -> String { let d = &self.d; let n = d.name(&s.id); let g = d.gold(s.price); let aim = s.goal.as_ref().map(|g| d.name(g)).unwrap_or_default(); let on = s.on.as_ref().map(|i| d.name(i)).unwrap_or_default();
        let t = match s.kind {
            Kind::Item if s.goal.is_none() => "Buy {n} ({g})", Kind::Item | Kind::Part => "Buy {n} ({g}) for {aim}", Kind::Finish => "Finish {n} ({g})", Kind::Augment => if s.on.is_some() { "Buy {n} augment ({g}): put it in {on}, {why}" } else { "Buy {n} augment ({g}): any item" },
            Kind::Souvenir => "Buy {n} ({g})", Kind::Life => "Buy a life ({g})", Kind::Pin => "Pin {n}",
            Kind::Reroll => if s.price == 0 { "Re-roll (free)" } else { "Re-roll ({g})" }, Kind::Later => "Then finish {n}: {g} more", Kind::Save => "Save {g} for {aim}" };
        d.say(t, &[("n", &n), ("g", &g), ("aim", &aim), ("on", &on), ("why", &s.why)]) }

    // ---- what to show ----
    fn icon(&self, id: &str) -> String { let i = &self.d.icons; for k in ["items", "souvenirs", "heroes", "abilities", "event_affixes"] { if let Some(p) = i[k][id].as_str() { return p.into(); } }
        if let Some(a) = self.d.affix(id) { for k in ["item_affixes", "abilities", "souvenirs"] { for x in [&a.id, &a.target] { if let Some(p) = i[k][x.as_str()].as_str() { return p.into(); } } } } String::new() }
    fn thing(&self, id: &str) -> Value { json!({"id": id, "name": self.d.name(id), "icon": self.icon(id), "cost": self.d.cost(id)}) }
    fn goal(&self, g: &Goal) -> Value { let mut v = self.thing(&g.id); v["need"] = g.need.into(); v["share"] = ((g.share * 100.0).round()).into(); v["points"] = g.points.into(); v["by"] = g.by.into(); v["new"] = g.new.into(); v["antique"] = self.d.antiques.contains(&g.id).into();
        let (cost, left, p) = (self.d.gold(self.d.cost(&g.id)), self.d.gold(g.need), (g.points.abs().round() as i32).to_string()); let mut t = vec![self.d.say(if g.need > 0 && g.share > 0.0 { "{cost} gold, {left} left" } else { "{cost} gold" }, &[("cost", &cost), ("left", &left)]), if p == "0" { self.d.tr("Wins about as often as other items for the same gold") } else { self.d.say(if g.points > 0.0 { "About {n} more wins in 100 runs than with other items for the same gold" } else { "About {n} fewer wins in 100 runs than with other items for the same gold" }, &[("n", &p)]) }]; if g.new { t.push(self.d.tr("Still missing in your collection")); } if g.need > 0 && (1..15).contains(&g.by) { t.push(self.d.say("Should be done by round {n}", &[("n", &g.by.to_string())])); } v["tip"] = t.join("\n").into(); v }
    /// an item with its parts, priced against what is in the bag
    fn made(&self, mut o: Value, id: &str, bag: &[String]) -> Value { let mut bag = bag.to_vec(); let mut parts = Vec::new(); for p in self.d.parts(id) { let had = bag.contains(p); let n = need(&self.d, p, &mut bag, &mut Vec::new()); let mut o = self.thing(p); o["have"] = (had || n == 0).into(); o["need"] = n.into(); parts.push(o); }
        o["parts"] = parts.into(); o["recipe"] = self.d.items.get(id).map(|i| i.recipe).unwrap_or(0).into(); o }
    /// how an item is built: the item with its parts, then every missing part that is built itself; an item that is there already is shown from the start
    fn how(&self, id: &str, bag: &[String]) -> Vec<Value> { let bag = if need_only(&self.d, id, bag) == 0 { &[] } else { bag }; let mut ids = vec![id.to_string()]; let mut i = 0; while i < ids.len() { for p in self.d.parts(&ids[i]).to_vec() { if !self.d.parts(&p).is_empty() && !ids.contains(&p) && need_only(&self.d, &p, bag) > 0 { ids.push(p); } } i += 1; }
        ids.iter().map(|x| { let mut o = self.thing(x); let n = need_only(&self.d, x, bag); o["need"] = n.into(); o["share"] = (100 - 100 * n / self.d.cost(x).max(1)).clamp(0, 100).into(); self.made(o, x, bag) }).collect() }
    /// what every item, augment and souvenir in `v` does, by its id; an augment with its tier: "id@2"
    fn explain(&self, mut v: Value) -> Value { if !self.p.on("antique_text") { return v; }
        fn walk(e: &Engine, v: &Value, o: &mut serde_json::Map<String, Value>) { match v { Value::Array(a) => a.iter().for_each(|x| walk(e, x, o)), Value::Object(m) => { if let Some(id) = m.get("id").and_then(|i| i.as_str()) { let r = m.get("rank").and_then(|r| r.as_u64()); let k = r.map(|r| format!("{id}@{r}")).unwrap_or_else(|| id.into()); if !o.contains_key(&k) { let t = e.d.does(id, r.unwrap_or(0) as usize); if !t.is_empty() { o.insert(k, t.into()); } } } m.values().for_each(|x| walk(e, x, o)) } _ => {} } }
        let mut o = Default::default(); walk(self, &v, &mut o); v["does"] = o.into(); v }
    fn step(&self, s: &Step) -> Value { let mut v = if s.kind == Kind::Life { json!({"id": "life", "name": self.d.tr("Extra life"), "icon": ""}) } else if s.kind == Kind::Reroll { json!({"id": "reroll", "name": self.d.tr("Re-roll"), "icon": ""}) } else { self.thing(&s.id) };
        v["kind"] = serde_json::to_value(s.kind).unwrap(); v["price"] = s.price.into(); v["done"] = s.done.into(); v["lto"] = s.lto.into(); v["tier"] = self.d.tr(TIERS[s.tier.min(4)]).into(); if s.kind == Kind::Augment { v["rank"] = s.tier.min(4).into(); } v["say"] = self.say(s).into(); v["why"] = s.why.clone().into();
        if let Some(g) = &s.goal { v["goal"] = self.thing(g); } if let Some(o) = &s.on { v["on"] = self.thing(o); } if s.kind == Kind::Augment { if let Some(a) = self.d.affix(&s.id) { v["stats"] = a.stats.iter().map(|x| format!("{} {}{}", x.show.to_lowercase(), x.tiers[s.tier.min(4)], if x.pct { "%" } else { "" })).collect::<Vec<_>>().join(", ").into(); } } v }
    /// labels on Dota's own shop: position (16:9 fractions, middle of the label), size and text
    pub fn marks(&self) -> Vec<Value> {
        let mut v = Vec::new(); let Some(s) = &self.shop else { return v }; if s.made == 0 || !self.p.on("marks") { return v; }
        // a re-roll is shown when nothing is left to buy before it
        let todo = s.plan.iter().any(|p| p.buys() && p.kind != Kind::Reroll && !p.done);
        let mut n = 0; let mut used = HashSet::new(); let wide = s.wide();
        for p in &s.plan { let col = p.col.as_ref().and_then(|c| s.now.cols.iter().find(|x| x.id == *c)); let offer = s.now.offers.iter().find(|o| o.id == p.id); if p.buys() && p.kind != Kind::Reroll { n += 1; }
            let mid = |x: f64| column(x).unwrap_or(x);
            let head = |c: &Column| (mid(c.x), 0.197, 0.05, 0.066); let card = |x: f64, y: f64| (x, y + 0.011, 0.142, 0.052);
            let (pos, text) = match p.kind { Kind::Finish if offer.is_none() => (col.map(head).or_else(|| s.now.craft.iter().position(|x| (x - p.price).abs() <= 2).and_then(|i| s.now.craft_at.get(i)).map(|c| (c.0, c.1, 0.086, 0.05))), self.d.say("FINISH {n}", &[("n", &n.to_string())])), Kind::Item if offer.is_none() => (col.map(head), self.d.say("BUY {n}", &[("n", &n.to_string())])), Kind::Part => (col.and_then(|c| c.parts.iter().find(|x| x.id == p.id && x.y > 0.0).map(|x| card(mid(c.x), x.y))), self.d.say("BUY {n}", &[("n", &n.to_string())])),
                Kind::Item | Kind::Finish | Kind::Souvenir | Kind::Augment => (offer.map(|o| card(o.x, o.y)), self.d.say("BUY {n}", &[("n", &n.to_string())])), Kind::Pin => (col.filter(|c| c.pinned != Some(true)).map(|c| (mid(c.x), 0.146, 0.03, 0.026)), self.d.tr("PIN")), Kind::Reroll => (Some((0.536, 0.824, 0.112, 0.036)), self.d.tr("RE-ROLL")), Kind::Life => (Some((if wide { 0.8155 } else { 0.737 }, 0.738, 0.142, 0.1)), self.d.say("BUY {n}", &[("n", &n.to_string())])), _ => (None, String::new()) };
            if p.kind == Kind::Reroll && (todo || p.done) { continue; }
            let at = match p.kind { Kind::Reroll | Kind::Pin => "right", Kind::Item | Kind::Finish if offer.is_none() => "left", _ => "in" };
            if let Some((x, y, w, h)) = pos { if p.kind != Kind::Pin { if let Some(c) = &p.col { used.insert(c.clone()); } } v.push(json!({"kind": if p.done { "done" } else if p.kind == Kind::Pin { "pin" } else { "buy" }, "text": if p.done { "\u{2713}".into() } else { text }, "x": x, "y": y, "w": w, "h": h, "id": p.id, "at": at})); } }
        for c in s.now.cols.iter() { if !c.sure && c.total > 0 { v.push(json!({"kind": "unsure", "text": "?", "x": column(c.x).unwrap_or(c.x), "y": 0.197, "w": 0.05, "h": 0.066, "id": c.id, "at": "left"})); } else if self.p.on("skip_marks") && !used.contains(&c.id) && !s.plan.iter().any(|p| p.col.as_deref() == Some(&c.id)) && c.total > 0 { v.push(json!({"kind": "skip", "text": self.d.tr("skip"), "x": column(c.x).unwrap_or(c.x), "y": 0.197, "w": 0.05, "h": 0.066, "id": c.id, "at": "left"})); } }
        // a shop without anything to buy says so, next to the gold
        if !v.iter().any(|m| m["kind"] == "buy" || m["kind"] == "pin") && !todo { let t = s.plan.iter().find(|p| p.kind == Kind::Save).or_else(|| s.plan.iter().find(|p| p.kind == Kind::Later)).map(|p| self.say(p)).unwrap_or_else(|| self.d.tr("Nothing to buy now"));
            v.push(json!({"kind": "note", "text": t, "x": 0.5, "y": 0.824, "w": 0.0, "h": 0.03, "id": "", "at": "note"})); }
        v
    }
    pub fn skills(&self) -> Skills {
        let mut early = self.run.souvs.iter().filter_map(|s| self.d.souvs.get(s)).filter(|v| v.desc.contains("can be learned at level 1") && v.core.contains(&self.run.hero)).map(|v| if v.desc.contains("+1 max level") { 4 } else { 3 }).max();
        // the souvenir was missed, but the ultimate is ahead of its level
        if early.is_none() && self.run.early { early = Some(3); }
        skills(&self.d, &self.g, &self.run.base, self.run.gift, early) }
    /// heroes with a win on Puppet King or higher
    pub fn king(&self) -> HashSet<String> { let mut v: HashSet<String> = self.p.ach.get("heroes").map(|a| a.done.iter().cloned().collect()).unwrap_or_default(); for p in &self.p.past { if p.won && p.diff.unwrap_or(0) >= 5 { v.insert(p.hero.clone()); } } for (h, on) in &self.p.hand { if *on { v.insert(h.clone()); } else { v.remove(h); } } v }
    pub fn picks(&self) -> Vec<Pick> { let mut rec: HashMap<String, (f64, f64)> = HashMap::new(); let d = self.p.diff; for p in &self.p.past { let w = match p.diff { None => 0.5, Some(x) if x >= d => 1.0, Some(x) => (1.0 - 0.3 * (d - x) as f64).max(0.15) }; let e = rec.entry(p.hero.clone()).or_default(); e.1 += w; if p.won { e.0 += w; } }
        let need = if self.p.on("ach_pick") && self.p.diff >= 5 { let k = self.king(); self.d.heroes().into_iter().filter(|h| !k.contains(h)).collect() } else { HashSet::new() }; let mut v = picks(&self.d, &self.allies, self.p.diff, &rec, &need); if !self.can.is_empty() { v.retain(|p| self.can.contains(&p.id)); } v }
    pub fn shop_open(&self) -> bool { self.shop.is_some() }

    pub fn view(&self, t: i64) -> Value { self.explain(self.now(t)) }
    fn now(&self, t: i64) -> Value {
        let r = &self.run; let mine = !r.hero.is_empty() && self.g.id == r.id && r.won.is_none(); let live = mine && (self.g.live() || (self.g.picking() && !self.g.hero.is_empty())); let playing = self.g.event && self.g.won.is_none() && !self.g.state.is_empty() && self.g.state != "post_game" && !(self.g.id == r.id && r.won.is_some()); let pick = self.g.picking() && self.g.hero.is_empty();
        let mut v = json!({"lang": self.d.lang, "game": self.d.game, "state": if live { "run" } else if pick { "pick" } else if r.won.is_some() && self.g.event && self.g.id == r.id { "done" } else { "idle" }, "shop": self.shop.is_some(), "wide": self.shop.as_ref().is_some_and(|s| s.wide()), "compact": self.p.on("compact"), "set": FEATURES.iter().map(|f| (f.0.to_string(), Value::from(self.p.on(f.0)))).collect::<serde_json::Map<_, _>>()});
        if pick { let p = self.picks(); v["pick"] = json!({"allies": self.allies.iter().map(|a| self.thing(a)).collect::<Vec<_>>(), "best": p.iter().take(8).map(|x| { let mut o = self.thing(&x.id); o["score"] = x.score.into(); o["why"] = x.why.clone().into(); o["need"] = x.need.into(); o }).collect::<Vec<_>>()}); }
        // nothing is running: the run that ended last
        if !live && !pick && !playing && self.p.on("recap") { if let Some(l) = Some(r).filter(|r| r.won.is_some()).into_iter().chain(&self.p.last).max_by_key(|r| r.t0) { v["recap"] = recap::recap(&self.d, l, &self.p.past, &|i| self.thing(i)); } }
        if r.hero.is_empty() { return v; }
        // Dota forgets the bag when a run is over
        let bag = if r.won.is_some() { &r.items } else { &self.g.items };
        v["hero"] = self.thing(&r.hero); v["diff"] = json!({"n": r.diff, "name": self.d.diff(r.diff), "sure": r.diff_sure}); v["round"] = r.round.into(); v["gold"] = self.g.gold.into(); v["level"] = self.g.level.into();
        if let Some(b) = &r.build {
            v["build"] = json!({"goals": b.goals.iter().map(|g| self.goal(g)).collect::<Vec<_>>(), "fill": b.fill.iter().map(|g| self.goal(g)).collect::<Vec<_>>(), "extra": b.extra.iter().map(|g| self.goal(g)).collect::<Vec<_>>(), "alt": b.alt.iter().map(|g| self.goal(g)).collect::<Vec<_>>(), "budget": b.budget, "cost": b.goals.iter().map(|g| g.need).sum::<i32>()});
            let made = |g: &Goal| self.made(self.goal(g), &g.id, bag);
            if let Some(g) = b.open().next() { v["building"] = made(g); }
            // the rest of the build first, then what else suits the hero
            if self.p.on("more_options") { v["options"] = b.open().skip(1).chain(b.alt.iter().chain(&b.extra).filter(|g| g.need > 0)).take(tune::MORE_OPTIONS).map(made).collect::<Vec<_>>().into(); } }
        if self.p.on("late_items") { v["late"] = self.d.late.get(&r.hero).into_iter().flatten().map(|(id, win, share)| { let mut o = self.thing(id); o["win"] = (win.round() as i32).into(); o["share"] = (share.round() as i32).into(); o["have"] = bag.contains(id).into(); o["how"] = self.how(id, bag).into(); o }).collect::<Vec<_>>().into(); }
        if let Some(s) = &self.shop {
            v["plan"] = json!({"ready": s.made > 0, "steps": s.plan.iter().map(|p| self.step(p)).collect::<Vec<_>>()});
            let c = self.ctx(); let mut o: Vec<Value> = s.now.cols.iter().map(|c| { let mut o = self.thing(&c.id); o["total"] = c.total.into(); o["sure"] = c.sure.into(); o["pinned"] = c.pinned.into(); o["kind"] = "item".into(); o["for"] = r.build.as_ref().is_some_and(|b| b.goals.iter().any(|g| g.id == c.id || self.d.inside(&c.id, &g.id))).into(); o["left"] = c.parts.iter().filter(|p| !p.owned).count().into(); o }).collect();
            for x in &s.now.offers { let mut o_ = self.thing(&x.id); o_["total"] = x.price.into(); o_["sure"] = x.sure.into(); o_["lto"] = x.lto.into(); o_["tier"] = self.d.tr(TIERS[x.tier.min(4)]).into(); o_["kind"] = if self.d.affix(&x.id).is_some() { "augment" } else if self.d.souvs.contains_key(&x.id) { "souvenir" } else { "item" }.into();
                if self.d.affix(&x.id).is_some() { o_["rank"] = x.tier.min(4).into(); o_["tip"] = match augs::place(&self.d, &c, &x.id) { Place::Any => self.d.tr("Works in any item"), Place::Item(i, w) => self.d.say("Best in {name}: {why}", &[("name", &self.d.name(&i)), ("why", &w)]), Place::Nothing(w) => self.d.say("Skip: {why}", &[("why", &w)]) }.into(); } o.push(o_); }
            v["offers"] = o.into(); }
        if let Some((at, rw)) = &self.reward { if t - at < 2500 { let mut o = serde_json::to_value(rw).unwrap(); for x in o["opts"].as_array_mut().unwrap() { let id = x["id"].as_str().unwrap_or("").to_string(); x["icon"] = self.icon(&id).into(); } o["npc"] = self.d.tr(if rw.npc == "Life Broker" { "Asmodeal" } else { &rw.npc }).into(); v["reward"] = o; } }
        if let Some((at, left)) = self.timer { let l = left as i64 - (t - at) / 1000; if t - at < 6000 && l >= 0 && self.p.on("backstage") { v["timer"] = l.into(); } }
        let all: Vec<String> = std::iter::once(r.hero.clone()).chain(r.mates.iter().cloned()).collect(); let (bars, low) = team(&self.d, &all);
        v["team"] = json!({"heroes": all.iter().map(|h| { let mut o = self.thing(h); o["role"] = self.d.tr(match self.d.role(h) { "front" => "Frontline", "heal" => "Support", "rphys" => "Ranged attacker", "magic" => "Caster", _ => "" }).into(); o["items"] = r.mate_items.get(h).map(|v| v.iter().map(|i| self.thing(i)).collect::<Vec<_>>()).unwrap_or_default().into(); o }).collect::<Vec<_>>(), "bars": BARS.iter().zip(bars).map(|(n, b)| json!({"name": self.d.tr(n), "v": (b * 100.0).round()})).collect::<Vec<_>>(), "gap": if all.len() > 1 && bars[low] < 0.5 { self.d.tr(BARS[low]) } else { String::new() }});
        if self.p.on("team_items") { let now = self.team_items(); v["team"]["has"] = self.d.t["TEAM_AURA"].as_array().into_iter().flatten().map(|g| { let ids: Vec<&str> = g["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_str()).collect(); let who: Vec<(&String, &String)> = r.mate_items.iter().flat_map(|(h, i)| i.iter().filter(|i| ids.contains(&i.as_str())).map(move |i| (h, i))).collect();
            let mut o = self.thing(who.first().map(|w| w.1.as_str()).unwrap_or(ids[0])); if who.is_empty() { o["name"] = ids.iter().map(|i| self.d.name(i)).collect::<Vec<_>>().join(" / ").into(); } o["key"] = g["k"].clone(); o["on"] = now.iter().any(|i| ids.contains(&i.as_str())).into(); o["who"] = who.iter().map(|w| self.d.name(w.0)).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ").into(); o }).collect::<Vec<_>>().into(); }
        if self.p.on("boss_prep") { let next = [4, 5, 9, 10, 14].into_iter().find(|b| *b >= r.round).unwrap_or(14); v["boss"] = json!({"round": next, "now": next == r.round, "list": self.d.t["BOSSES"].as_array().into_iter().flatten().filter(|b| b["r"] == next).map(|b| { let x = |k: &str| self.d.tip(b[k].as_str().unwrap_or("")); json!({"name": x("n"), "stats": x("st"), "does": x("m"), "tip": x("tip")}) }).collect::<Vec<_>>()}); }
        let s = self.skills(); let ab = |n: &str| json!({"id": n, "name": self.d.official(n).or_else(|| self.d.official(&format!("{n}_dc"))).unwrap_or_else(|| skill_name(&r.hero, n)), "icon": self.d.icons["abilities"][n].as_str().or(self.d.icons["abilities"][format!("{n}_dc")].as_str()).unwrap_or("")});
        v["skills"] = json!({"free": s.free, "next": s.next.as_ref().map(|n| ab(n)), "plan": s.plan.iter().map(|(l, n)| { let mut o = if n.is_empty() { json!({"id": "", "name": self.d.tr("Attributes"), "icon": ""}) } else { ab(n) }; o["at"] = (*l).into(); o }).collect::<Vec<_>>(), "list": s.list.iter().filter(|x| r.base.contains(&x.name)).map(|x| { let mut o = ab(&x.name); o["level"] = x.level.into(); o }).collect::<Vec<_>>()});
        if self.p.on("hero_tips") { v["tips"] = self.d.t["GUIDE"][self.d.short(&r.hero)]["tips"].as_array().into_iter().flatten().map(|t| self.d.tip(t.as_str().unwrap_or(""))).collect::<Vec<_>>().into(); }
        v["items"] = bag.iter().map(|i| self.thing(i)).collect::<Vec<_>>().into(); v["souvenirs"] = r.souvs.iter().map(|i| self.thing(i)).collect::<Vec<_>>().into();
        v["augments"] = r.augs.iter().map(|a| { let mut o = self.thing(&a.id); o["rank"] = a.tier.min(4).into(); o["tier"] = self.d.tr(TIERS[a.tier.min(4)]).into(); if let Some(x) = &a.on { o["on"] = self.d.name(x).into(); } o }).collect::<Vec<_>>().into();
        v["shops"] = r.shops.iter().map(|s| json!({"round": s.round, "gold": s.gold, "left": s.left, "rolls": s.rolls, "bought": s.bought.iter().map(|b| self.thing(b)).collect::<Vec<_>>()})).collect::<Vec<_>>().into();
        if let Some(w) = r.won { let fin: Vec<String> = r.items.iter().filter(|i| self.d.target(i)).cloned().collect(); v["summary"] = json!({"won": w, "mins": r.clock / 60, "level": r.level, "items": fin.iter().map(|i| self.thing(i)).collect::<Vec<_>>(), "planned": r.build.as_ref().map(|b| b.goals.len()).unwrap_or(0), "finished": r.build.as_ref().map(|b| b.goals.iter().filter(|g| r.items.contains(&g.id)).count()).unwrap_or(0), "spent": r.shops.iter().map(|s| s.gold - s.left).sum::<i32>()}); }
        v
    }
    /// collection, achievements and past runs, only needed when their tabs are open
    pub fn book(&self) -> Value { self.explain(self.pages()) }
    fn pages(&self) -> Value {
        let mut all_s: Vec<&Souv> = self.d.souvs.values().filter(|s| s.pool).collect(); all_s.sort_by(|a, b| a.name.cmp(&b.name));
        let king = self.king(); let has = |i: &str| self.p.coll.contains(i); let text = self.p.on("antique_text");
        let (say, fill) = odds(&self.d, self.p.diff); let say = self.d.say(say, &fill.iter().map(|(k, v)| (*k, v.as_str())).collect::<Vec<_>>());
        json!({"note": {"title": self.d.tr(ODDS_TITLE), "text": say}, "antiques": self.d.antiques.iter().filter(|a| self.d.item(a).is_some()).map(|a| { let mut o = self.thing(a); if text { o["gives"] = self.d.gives(a).into(); o["about"] = self.d.about(a).trim().into(); } o["have"] = has(a).into(); o["parts"] = self.d.parts(a).iter().map(|p| self.thing(p)).collect::<Vec<_>>().into(); o["recipe"] = self.d.items[a].recipe.into(); let mut h: Vec<(f64, &String)> = self.d.items[a].heroes.iter().map(|h| (self.d.item_runs(h, a) / 100.0 * 0.2 + self.d.item_points(h, a, 5), h)).collect(); h.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1))); o["heroes"] = h.iter().take(8).map(|h| self.thing(h.1)).collect::<Vec<_>>().into(); o }).collect::<Vec<_>>(),
            "souvenirs": all_s.iter().map(|s| { let mut o = self.thing(&s.id); o["have"] = has(&s.id).into(); o["core"] = s.core.clone().into(); o["flex"] = s.flex.clone().into(); o }).collect::<Vec<_>>(),
            "heroes": self.d.heroes().iter().map(|h| { let mut o = self.thing(h); o["king"] = king.contains(h).into(); let p: Vec<&Past> = self.p.past.iter().filter(|p| p.hero == *h).collect(); o["runs"] = p.len().into(); o["wins"] = p.iter().filter(|p| p.won).count().into(); o }).collect::<Vec<_>>(),
            "achievements": self.ach_rows(),
            "past": self.p.past.iter().rev().map(|p| { let mut o = serde_json::to_value(p).unwrap(); o["hero"] = self.thing(&p.hero); o["items"] = p.items.iter().filter(|i| self.d.cost(i) >= 1000).map(|i| self.thing(i)).collect::<Vec<_>>().into(); o["souvs"] = p.souvs.iter().map(|i| self.thing(i)).collect::<Vec<_>>().into(); o["diff_name"] = p.diff.map(|d| self.d.diff(d).into()).unwrap_or(Value::Null); o }).collect::<Vec<_>>(),
            "features": FEATURES.iter().map(|f| json!({"key": f.0, "on": self.p.on(f.0), "group": f.2, "name": self.d.tr(f.3), "text": self.d.tr(f.4)})).collect::<Vec<_>>(), "text": self.p.text})
    }
    /// a click in the window
    pub fn act(&mut self, what: &str, key: &str, val: &Value) -> bool {
        match what {
            "set" => { let on = val == true; self.p.set.insert(key.into(), on); } "text" => { self.p.text.insert(key.into(), val.as_str().unwrap_or("").chars().take(300).collect()); if matches!(key, "lang" | "game_lang") { self.speak(); self.replan(true, "language changed"); } }
            "coll" => { if val == true { self.p.coll.insert(key.into()); } else { self.p.coll.remove(key); } } "king" => { self.p.hand.insert(key.into(), val == true); }
            "diff" => { let d = val.as_i64().unwrap_or(1).clamp(1, 15) as i32; self.p.diff = d; if self.run.won.is_none() { self.run.diff = d; self.run.diff_sure = true; } self.rebuild("difficulty set"); }
            "mate" => { if let Some(i) = self.run.mates.iter().position(|m| m == key) { self.run.mates.remove(i); self.run.mate_items.remove(key); } else if self.run.mates.len() < 3 && key.starts_with(HERO) { self.run.mates.push(key.into()); } }
            "teamhas" => { if !self.d.t["TEAM_AURA"].as_array().into_iter().flatten().any(|g| g["k"] == key) { return false; } self.run.team_has.insert(key.into(), val == true); self.rebuild("team item set"); if self.shop.is_some() { self.replan(true, "team item set"); } }
            "ally" => { if let Some(i) = self.allies.iter().position(|m| m == key) { self.allies.remove(i); } else if self.allies.len() < 3 { self.allies.push(key.into()); } }
            "souv" => { if let Some(i) = self.run.souvs.iter().position(|m| m == key) { self.run.souvs.remove(i); } else { self.got_souv(key); } }
            "rescan" => { let t = self.t; let g = self.g.gold; let b = self.g.items.clone(); if self.shop.is_some() { self.shop = Some(Shop::new(t, g, &b)); } }
            "forget" => { self.p.past.retain(|p| p.id != key); } "setup" => self.p.setup = val == true, _ => return false }
        self.dirty = true; true
    }
}
pub fn read_open(sc: &Screen) -> bool { let mut tot = 0; for l in &sc.lines { let n = norm(&l.s); if n.contains("rerollshop") || n.contains("reroiishop") || n.contains("limitedtimeoffer") || (n.contains("roll") && n.contains("shop")) { return true; } if n.starts_with("total") && l.y < 0.3 { tot += 1; } } tot >= 2 }
pub fn skill_name(hero: &str, id: &str) -> String { let h = hero.trim_start_matches(HERO); let s = id.trim_start_matches(h).trim_start_matches('_').trim_end_matches("_dc"); s.split('_').map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ") }
const _: f64 = tune::GOLD_BAR;
/// every picture of a list was found and as many are in colour as the number above says: one look is enough
fn whole(n: i64, m: i64, done: &[String], todo: &[String]) -> bool { m > 9 && done.len() as i64 == n && (done.len() + todo.len()) as i64 == m }
/// how much of a list is known: once everything you have is found, the rest is what you don't have
fn known(a: &ach::Ach) -> usize { let r = a.done.len() + a.todo.len(); if r > 0 && a.done.len() as i64 == a.n { a.m as usize } else { r } }
