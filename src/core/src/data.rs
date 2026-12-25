//! Everything known before a game starts: items, augments, souvenirs (files refreshed from the wiki) and the learned tables shipped inside.
use crate::{text::norm, tongue::{self, Tongue}};
use serde_json::Value;
use std::{collections::{HashMap, HashSet}, sync::Arc};

pub const REL: &str = "item_dark_carnival_relic_";
pub const AFF: &str = "item_dark_carnival_affix_";
pub const HERO: &str = "npc_dota_hero_";
pub const TIERS: [&str; 5] = ["", "common", "uncommon", "rare", "legendary"];

#[derive(Debug, Clone, Default)]
pub struct Item { pub id: String, pub name: String, pub key: String, pub cost: i32, pub antique: bool, pub recipe: i32, pub variants: Vec<Vec<String>>, pub sockets: i32,
    pub values: HashMap<String, f64>, pub active: bool, pub cooldown: f64, pub desc: String, pub heroes: HashSet<String> }
#[derive(Debug, Clone, Default)]
pub struct Stat { pub label: String, /// the label as written, in the order of tongue::LANGS
    pub said: [String; 5], pub show: String, pub tiers: [f64; 5], pub pct: bool, /// the number is taken away: a shorter cooldown, a smaller threshold
    pub less: bool }
#[derive(Debug, Clone, Default)]
pub struct Affix { pub id: String, pub short: String, pub pool: String, pub name: String, pub key: String, pub target: String, pub hero: String, pub npc: String, pub stats: Vec<Stat>, pub desc: String }
#[derive(Debug, Clone, Default)]
pub struct Souv { pub id: String, pub name: String, pub key: String, pub cost: i32, pub core: Vec<String>, pub flex: Vec<String>, pub pool: bool, pub desc: String }

#[derive(Default)]
pub struct Data {
    pub items: HashMap<String, Item>, pub affixes: Vec<Affix>, pub aff_ix: HashMap<String, usize>, pub souvs: HashMap<String, Souv>,
    pub icons: Value, pub t: Value, pub model: Value, pub eco: Value, pub rewards: Value, pub skills: Value, pub offers: Value, pub event: Value, /// public win rate (%) and share of runs (%) of the finished items of each hero
    pub late: HashMap<String, Vec<(String, f64, f64)>>,
    /// buildable items by normalised name, for titles; every item by name, for parts
    pub names: Vec<(String, String)>, pub antiques: Vec<String>,
    /// the language of the app and of Dota ("latam" is a second kind of Spanish), set by `speak`
    pub lang: String, pub game: String, /// reads the screen when Dota is not in English
    pub tongue: Option<Arc<Tongue>>, /// (name, description) by id, in the order of tongue::LANGS
    local: HashMap<String, [(String, String); 5]>, /// what an item adds to the hero ("+15 Strength"), by id, in the same order
    gives: HashMap<String, [Vec<String>; 5]>,
}
/// the lines of an item's own numbers, in Dota's words. An item with levels has one number for each: "8 14 20"
fn adds(i: &Value) -> [Vec<String>; 5] {
    let id = s(&i["id"]); let level = id.rsplit('_').next().and_then(|x| x.parse::<usize>().ok()).unwrap_or(1).max(1); let pct = list(&i["stat_pct_keys"]);
    tongue::LANGS.map(|l| i["stat_labels_en"].as_object().into_iter().flatten().filter_map(|(k, _)| {
        let v = &i["values"][k]; let v = if v.is_object() { &v["value"] } else { v }; let v = v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
        let all: Vec<&str> = v.split_whitespace().collect(); let x: f64 = all.get(level - 1).or(all.last())?.parse().ok()?; if x == 0.0 { return None; }
        let w = s(&i[format!("stat_labels_{l}")][k]); let w = w.trim().trim_end_matches([':', '：']); if w.is_empty() { return None; }
        // a few labels are written in capitals only
        let w = calm(w);
        Some(format!("{x:+}{} {w}", if pct.contains(k) { "%" } else { "" }))
    }).collect())
}
/// "SPEAR DAMAGE" as "Spear damage"; short forms stay
fn calm(w: &str) -> String { if w.to_uppercase() != w || w.to_lowercase() == w { return w.into(); } let l: Vec<String> = w.split(' ').enumerate().map(|(i, x)| if ["HP", "AOE", "DPS", "PV", "MP", "DC"].contains(&x) { x.into() } else { let x = x.to_lowercase(); if i > 0 { x } else { let mut c = x.chars(); c.next().map(|a| a.to_uppercase().to_string() + c.as_str()).unwrap_or_default() } }).collect(); l.join(" ") }
fn said(v: &Value, k: &str) -> [String; 5] { tongue::LANGS.map(|l| s(&v[format!("{k}_{l}")])) }
/// the place of Portuguese in tongue::LANGS
const PT: usize = 4;
/// Dota's Brazilian word where the data files have an English or European one, by id or by label
fn brazil(kind: &str, k: &str) -> Option<String> { tongue::words()["pt"][kind][k].as_str().map(String::from) }
fn labels(x: &Value) -> [String; 5] { let mut a = said(x, "stat_label"); if let Some(w) = brazil("labels", &format!("{}|{}", a[0], a[PT])) { a[PT] = w; } a }
fn both(v: &Value, name: &str) -> [(String, String); 5] { let (mut a, b) = (said(v, name), said(v, "description")); if let Some(w) = brazil("names", v[if name == "name" { "id" } else { "target_id" }].as_str().unwrap_or("")) { a[PT] = w; } std::array::from_fn(|i| (a[i].clone(), b[i].clone())) }

fn s(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
fn n(v: &Value) -> f64 { v.as_f64().or_else(|| v.as_str().and_then(|x| x.split_whitespace().last().and_then(|x| x.trim_end_matches('%').parse().ok()))).unwrap_or(0.0) }
fn list(v: &Value) -> Vec<String> { v.as_array().map(|a| a.iter().map(s).collect()).unwrap_or_default() }

impl Data {
    /// `read` gives the text of a data file ("items.json", ...); missing files leave that part empty
    pub fn load(read: &dyn Fn(&str) -> Option<String>) -> Data {
        let js = |f: &str| read(f).and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null);
        let em = |t: &str| serde_json::from_str::<Value>(t).expect("built-in table");
        let mut d = Data { t: em(include_str!("../data/tables.json")), model: em(include_str!("../data/win_model.json")), eco: em(include_str!("../data/economy.json")),
            rewards: em(include_str!("../data/rewards.json")), skills: em(include_str!("../data/skills.json")), offers: em(include_str!("../data/offers.json")),
            icons: js("icons_manifest.json"), event: js("winrates.json"), ..Default::default() };
        // a newer model, trained on GitHub and downloaded as a finished file; the built-in one stays when that file is missing, broken, older or
        // learned from easier runs (`min_diff`: difficulty 1 is people farming souvenirs, so the training leaves it out)
        let m = js("win_model.json"); if m["v"] == d.model["v"] && m["kind"] == d.model["kind"] && m["runs"].as_f64() > d.model["runs"].as_f64() && m["min_diff"].as_i64() >= d.model["min_diff"].as_i64() && (m["team"].is_object() || d.model["team"].is_null()) && ["item", "souv", "aug"].iter().all(|k| m["g"][*k].as_object().is_some_and(|o| o.len() * 10 >= d.model["g"][*k].as_object().map_or(0, |b| b.len() * 9))) && m["h"].as_object().map(|o| o.len()) >= d.model["h"].as_object().map(|o| o.len()) { d.model = m; }
        for i in js("items.json").as_array().into_iter().flatten() {
            d.local.insert(s(&i["id"]), both(&i, "name")); let r = &i["recipe"]; let name = s(&i["name_en"]);
            let it = Item { id: s(&i["id"]), key: norm(&name), name, cost: n(&i["cost"]) as i32, antique: i["category"] == "antique", recipe: n(&r["recipe_cost"]) as i32,
                variants: r["variants"].as_array().map(|a| a.iter().map(list).collect()).unwrap_or_default(), sockets: n(&i["sockets"]) as i32,
                values: i["values"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), n(v))).collect()).unwrap_or_default(),
                active: s(&i["description_en"]).contains("Active:") || s(&i["description_en"]).contains("Use:"), cooldown: n(&i["cooldown"]), desc: s(&i["description_en"]), heroes: list(&i["heroes"]).into_iter().collect() };
            if it.id.is_empty() { continue; } d.gives.insert(it.id.clone(), adds(i));
            if !it.key.is_empty() { d.names.push((it.key.clone(), it.id.clone())); }
            d.items.insert(it.id.clone(), it);
        }
        d.names.sort();
        for (h, v) in d.model["late"].as_object().cloned().into_iter().flatten() {
            let mut l: Vec<(String, f64, f64)> = v.as_object().into_iter().flatten().map(|(i, x)| (i.clone(), n(&x[0]), n(&x[1]))).filter(|i| i.2 >= crate::tune::LATE_SHARE && i.1 > 0.0 && d.target(&i.0) && d.cost(&i.0) >= crate::tune::BIG).collect();
            l.sort_by(|a, b| b.1.total_cmp(&a.1)); l.truncate(crate::tune::LATE_SHOWN); d.late.insert(h.clone(), l);
        }
        for a in js("affixes.json").as_array().into_iter().flatten() {
            let id = s(&a["id"]); let name = s(&a["name_en"]); let tn = s(&a["target_name_en"]); let pool = s(&a["pool"]);
            d.local.insert(id.clone(), both(&a, if matches!(pool.as_str(), "Item" | "Eldritch" | "EventNPC") { "name" } else { "target_name" }));
            let title = if pool == "Item" || pool == "Eldritch" || pool == "EventNPC" { name.clone() } else { tn };
            let stats = a["stats"].as_array().into_iter().flatten().map(|x| { let t = &x["tiers"]; Stat { said: labels(x), label: norm(&s(&x["stat_label_en"])), show: s(&x["stat_label_en"]), pct: x["is_pct"] == true, less: x["is_penalty"] == true || matches!(s(&x["stat_label_en"]).as_str(), "Cooldown" | "Mana Cost"),
                tiers: std::array::from_fn(|k| if k == 0 { 0.0 } else { n(&t[TIERS[k]]) }) } }).collect();
            d.aff_ix.insert(id.clone(), d.affixes.len());
            d.affixes.push(Affix { short: id.trim_start_matches(AFF).to_string(), id, pool, key: norm(&title), name: title, target: s(&a["target_id"]), hero: s(&a["target_hero"]), npc: s(&a["npc_id"]), stats, desc: s(&a["description_en"]) });
        }
        for v in js("souvenirs.json").as_array().into_iter().flatten() {
            let name = s(&v["name_en"]); let id = s(&v["id"]); d.local.insert(id.clone(), both(&v, "name"));
            d.souvs.insert(id.clone(), Souv { key: norm(&name), name, cost: n(&v["cost"]) as i32, core: list(&v["heroes_core"]), flex: list(&v["heroes_flex"]), pool: v["in_pool"] != false, desc: s(&v["description_en"]), id });
        }
        d.antiques = list(&d.t["ANT_IDS"]);
        d
    }
    pub fn from_dir(dir: &std::path::Path) -> Data { Data::load(&|f| std::fs::read_to_string(dir.join(f)).ok()) }

    pub fn item(&self, id: &str) -> Option<&Item> { self.items.get(id) }
    pub fn cost(&self, id: &str) -> i32 { self.items.get(id).map(|i| i.cost).or_else(|| self.souvs.get(id).map(|v| v.cost)).unwrap_or(0) }
    pub fn affix(&self, id: &str) -> Option<&Affix> { self.aff_ix.get(id).map(|i| &self.affixes[*i]) }
    pub fn name(&self, id: &str) -> String {
        if let Some(n) = self.local(id) { return n; } self.en(id)
    }
    /// the name in the app's language, when that is not English
    fn local(&self, id: &str) -> Option<String> {
        let l = tongue::LANGS.iter().position(|l| *l == self.lang).filter(|l| *l > 0)?; let latam = l == 2 && self.game == "latam"; let k = if latam { "latam" } else { tongue::LANGS[l] };
        let own = |id: &str| tongue::words()["names"][id][k].as_str().map(String::from);
        if let Some(a) = self.local.get(id) { if latam { if let Some(n) = tongue::words()["latam"][&a[0].0].as_str() { return Some(n.into()); } } return Some(a[l].0.replace('\u{a0}', " ")).filter(|n| !n.is_empty()); }
        own(id).or_else(|| own(&format!("{HERO}{id}")))
    }
    /// a hero's skill or a boss by its id, the way Dota names it; the ids often say something else ("fire_wreath" is Starbreaker). None when Dota has no name for it
    pub fn official(&self, id: &str) -> Option<String> { self.local(id).or_else(|| tongue::words()["names"][id]["en"].as_str().map(String::from)) }
    /// the description in the app's language
    pub fn about(&self, id: &str) -> String { let a = self.local.get(id); let l = tongue::LANGS.iter().position(|l| *l == self.lang).unwrap_or(0); let t = a.map(|a| if a[l].1.is_empty() { a[0].1.clone() } else { a[l].1.clone() }).unwrap_or_default();
        // Dota's Spanish texts end with the English name
        t.lines().filter(|x| !x.starts_with("En inglés:")).collect::<Vec<_>>().join("\n").trim().to_string() }
    /// what an item, souvenir or augment does, in Dota's words. An augment's numbers are those of its tier; 0: the tier is not known, all of them
    pub fn does(&self, id: &str, tier: usize) -> String {
        let Some(a) = self.affix(id) else { let (g, t) = (self.gives(id), self.about(id)); return [g.join("\n"), t].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n\n") };
        let l = tongue::LANGS.iter().position(|l| *l == self.lang).unwrap_or(0); let tier = tier.min(4); let mut t = self.about(id);
        // "Drag this augment to an item ...": the kind of use comes first and says nothing here
        for u in ["Use: Socket", "Использование: вставить", "Uso: Engarzar", "使用：镶嵌", "Usar: Acoplar"] { if let Some(x) = t.strip_prefix(u) { t = x.trim().to_string(); } }
        if a.pool == "EventNPC" { return t; }
        // a text that lists the numbers of all tiers keeps the one that counts
        let mut told = false; if tier > 0 { for v in a.stats.iter().map(|s| s.tiers).chain([[0.0, 25.0, 50.0, 75.0, 100.0]]) { let n: Vec<String> = v[1..].iter().map(|x| x.to_string()).collect(); let some: Vec<String> = v[1..].iter().filter(|x| **x > 0.0).map(|x| format!("{x}%")).collect();
            for all in [format!("{}%", n.join(" ")), some.join(" / ")] { if some.len() > 1 && t.contains(&all) { t = t.replace(&all, &format!("{}%", a.stats.first().map_or(v[tier], |s| s.tiers[tier]))); told = true; } } } }
        let lines = a.stats.iter().filter(|_| !told).filter_map(|s| { let w = if s.said[l].is_empty() { &s.said[0] } else { &s.said[l] }; let w = w.trim().trim_end_matches([':', '：']).trim_end_matches("(%)").trim(); if w.is_empty() { return None; }
            // some labels already speak of something bad or of a limit: a plus would read wrong
            let sign = if s.less { "-" } else if ["PENALTY", "TAKEN", "THRESHOLD", "RESTORE TIME", "RESET TIME", "DELAYED"].iter().any(|x| s.show.to_uppercase().contains(x)) { "" } else { "+" };
            let v: Vec<String> = if tier > 0 { &s.tiers[tier..=tier] } else { &s.tiers[1..] }.iter().filter(|x| **x != 0.0).map(|x| format!("{sign}{x}{}", if s.pct { "%" } else { "" })).collect(); if v.is_empty() { None } else { Some(format!("{}: {}", calm(w), v.join(" / "))) } }).collect::<Vec<_>>().join("\n");
        [t, lines].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n\n") }
    /// what an item adds to the hero, one line each
    pub fn gives(&self, id: &str) -> Vec<String> { let l = tongue::LANGS.iter().position(|l| *l == self.lang).unwrap_or(0); self.gives.get(id).map(|g| g[l].clone()).unwrap_or_default() }
    pub fn tr(&self, en: &str) -> String { tongue::tr(&self.lang, en) }
    /// a phrase with {placeholders}
    pub fn say(&self, en: &str, with: &[(&str, &str)]) -> String { tongue::trf(&self.lang, en, with) }
    /// a phrase that can hold names from the game, written in English in brackets: "[Take Aim]"
    pub fn tip(&self, en: &str) -> String { let t = self.tr(en); let mut o = String::new(); let mut r = t.as_str(); while let Some((a, b)) = r.split_once('[') { let Some((n, c)) = b.split_once(']') else { break }; o.push_str(a); o.push_str(&self.known(n).unwrap_or_else(|| n.into())); r = c; } o + r }
    /// the local name of something by its English one
    pub fn known(&self, en: &str) -> Option<String> { let k = norm(en); if let Some((_, id)) = self.names.iter().find(|n| n.0 == k) { return Some(self.name(id)); } if let Some(s) = self.souvs.values().find(|s| s.key == k) { return Some(self.name(&s.id)); } tongue::words()["names"].as_object()?.iter().find(|(_, w)| w["en"].as_str().is_some_and(|e| norm(e) == k)).map(|(id, _)| self.name(id)) }
    /// a number the way the language writes it
    pub fn gold(&self, n: i32) -> String { let g = crate::text::gold(n); match self.lang.as_str() { "ru" => g.replace(',', "\u{a0}"), "es" | "pt" => g.replace(',', "."), _ => g } }
    /// the name of a difficulty, 1 to 15
    pub fn diff(&self, n: i32) -> String { let en = self.t["DIFFS"][(n - 1).max(0) as usize]["n"].as_str().unwrap_or(""); if self.lang.is_empty() || self.lang == "en" { return en.into(); } match n { ..=5 => self.tr(en), 6 => self.tr("Insanity (6)"), _ => self.say("Level {n}", &[("n", &n.to_string())]) } }
    /// the app's language and Dota's
    pub fn speak(&mut self, lang: &str, game: &str) {
        self.lang = if tongue::LANGS.contains(&lang) { lang } else { "en" }.into(); self.game = if tongue::GAME.iter().any(|g| g.0 == game) { game } else { "en" }.into(); let latam = &tongue::words()["latam"];
        let g = tongue::LANGS.iter().position(|l| *l == if self.game == "latam" { "es" } else { &self.game }).unwrap_or(0); let far = |a: &[String; 5]| { let s = if self.game == "latam" { latam[&a[0]].as_str().map(String::from).unwrap_or_else(|| a[g].clone()) } else { a[g].clone() }; if s.is_empty() { a[0].clone() } else { s } };
        let names = self.local.values().filter(|a| !a[0].0.is_empty()).map(|a| (a[0].0.clone(), far(&std::array::from_fn(|i| a[i].0.clone())))); let labels = self.affixes.iter().flat_map(|a| &a.stats).map(|x| (x.said[0].clone(), far(&x.said)));
        let mut names: Vec<(String, String)> = names.collect(); names.sort(); let mut tongue = (g > 0).then(|| Tongue::new(&self.game, names.into_iter(), labels));
        // Dota shows English where its Brazilian text is missing, and the data files have European words there: all of them are understood
        if let Some(t) = tongue.as_mut().filter(|_| g == PT) { for x in self.affixes.iter().flat_map(|a| &a.stats) { t.also(&x.said[0], &far(&x.said)); } for k in tongue::words()["pt"]["labels"].as_object().into_iter().flatten() { if let Some((_, old)) = k.0.split_once('|') { t.also(old, k.1.as_str().unwrap_or("")); } } }
        self.tongue = tongue.map(Arc::new);
        let l = tongue::LANGS.iter().position(|l| *l == self.lang).unwrap_or(0); let t = self.tongue.clone(); let keys: Vec<Vec<String>> = self.affixes.iter().map(|a| a.stats.iter().map(|x| norm(t.as_ref().and_then(|t| t.label(&far(&x.said))).unwrap_or(&x.said[0]))).collect()).collect();
        for (a, k) in self.affixes.iter_mut().zip(keys) { for (x, k) in a.stats.iter_mut().zip(k) { x.label = k; x.show = if x.said[l].is_empty() { x.said[0].clone() } else { x.said[l].clone() }; } }
    }
    /// the English name, the one the reader works with
    pub fn en(&self, id: &str) -> String {
        if let Some(i) = self.items.get(id) { return i.name.clone(); } if let Some(v) = self.souvs.get(id) { return v.name.clone(); }
        if let Some(a) = self.affix(id) { return a.name.clone(); }
        let h = id.trim_start_matches(HERO); self.t["NAMES"][h].as_str().unwrap_or(h).to_string()
    }
    pub fn heroes(&self) -> Vec<String> { let mut v: Vec<String> = self.t["NAMES"].as_object().map(|o| o.keys().map(|k| format!("{HERO}{k}")).collect()).unwrap_or_default(); v.sort_by_key(|h| self.name(h)); v }
    /// direct parts of an item (first way to build it)
    pub fn parts(&self, id: &str) -> &[String] { self.items.get(id).and_then(|i| i.variants.first()).map(|v| v.as_slice()).unwrap_or(&[]) }
    pub fn buildable(&self, id: &str) -> bool { !self.parts(id).is_empty() }
    /// is `part` somewhere inside `id`
    pub fn inside(&self, part: &str, id: &str) -> bool { self.items.get(id).map(|i| i.variants.iter().flatten().any(|p| p == part || self.inside(part, p))).unwrap_or(false) }
    pub fn boots(&self, id: &str) -> bool { id == "item_boots" || self.inside("item_boots", id) }
    /// a finished item worth building towards
    pub fn target(&self, id: &str) -> bool { self.items.get(id).map(|i| !i.variants.is_empty() && !i.variants[0].is_empty() && (i.cost >= crate::tune::BIG || self.boots(id))).unwrap_or(false) && !matches!(id, "item_moon_shard") }

    fn mv(&self, h: &Value) -> f64 { h[0].as_f64().unwrap_or(0.0) }
    /// win points of having this item at the end, for this hero, at equal wealth
    pub fn item_points(&self, hero: &str, id: &str, diff: i32) -> f64 { let m = &self.model; let b = if diff <= 4 { "0" } else if diff == 5 { "1" } else { "2" };
        self.mv(&m["g"]["item"][id]) + self.mv(&m["h"][hero]["item"][id]) + m["b"][b][id].as_f64().unwrap_or(0.0) }
    pub fn item_runs(&self, hero: &str, id: &str) -> f64 { self.model["h"][hero]["item"][id][1].as_f64().unwrap_or(0.0) }
    pub fn souv_points(&self, hero: &str, id: &str) -> f64 { let k = id.trim_start_matches(REL); self.mv(&self.model["g"]["souv"][k]) + self.mv(&self.model["h"][hero]["souv"][k]) }
    pub fn aug_points(&self, hero: &str, id: &str) -> f64 { let k = id.trim_start_matches(AFF); self.mv(&self.model["g"]["aug"][k]) + self.mv(&self.model["h"][hero]["aug"][k]) }
    /// chance that the shop of round `r` shows this item to this hero, with or without one of its parts in hand
    pub fn chance(&self, hero: &str, id: &str, r: i32, part: bool) -> f64 {
        let g = (r.clamp(1, 13) as usize + 2) / 3; let o = &self.offers["rate"][id]; let m = self.offers["hero"][hero][id].as_f64().unwrap_or(1.0); let v = |k: usize| o[k][g].as_f64().unwrap_or(0.0);
        if part { (v(1).max(v(0)) * m.min(1.15)).min(0.97) } else { (v(0) * m).min(0.9) }
    }
    fn ever(&self, hero: &str, id: &str, from: i32, part: bool) -> f64 { 1.0 - (from..=13).map(|r| 1.0 - self.chance(hero, id, r, part)).product::<f64>() }
    /// chance to get the item offered from round `r` on. The shop shows what your parts build into, so buying a part first opens the way.
    pub fn reach(&self, hero: &str, id: &str, r: i32, part: bool) -> f64 { let r = r.max(1); if part { self.ever(hero, id, r, true) } else { self.ever(hero, id, r, false).max(0.95 * self.ever(hero, id, r + 1, true)) } }
    /// how a hero does in runs of this difficulty against the average hero, and with each of these teammates (win points); None when the model has no team part
    pub fn team_points(&self, hero: &str, allies: &[String], diff: i32) -> Option<(f64, Vec<f64>)> {
        let t = &self.model["team"]; let h = t["h"].as_object()?; let n: f64 = h.values().map(|v| v[1].as_f64().unwrap_or(0.0)).sum(); if n <= 0.0 { return None; }
        let mean = h.values().map(|v| self.mv(v) * v[1].as_f64().unwrap_or(0.0)).sum::<f64>() / n; let b = if diff <= 4 { "0" } else if diff == 5 { "1" } else { "2" };
        let own = if h.contains_key(hero) { self.mv(&t["h"][hero]) - mean + t["b"][b][hero].as_f64().unwrap_or(0.0) } else { 0.0 };
        Some((own, allies.iter().map(|a| { let k = if a.as_str() < hero { format!("{a}|{hero}") } else { format!("{hero}|{a}") }; self.mv(&t["p"][k.as_str()]) }).collect()))
    }
    /// how usual the item is on this hero: 1 = as common as anything, near 0 = hardly anyone finishes it
    pub fn usual(&self, hero: &str, id: &str) -> f64 { let h = &self.model["h"][hero]["item"]; let top = h.as_object().map(|o| o.values().filter_map(|v| v[1].as_f64()).fold(0.0, f64::max)).unwrap_or(0.0); if top <= 0.0 { 1.0 } else { (h[id][1].as_f64().unwrap_or(0.0) / top / 0.12).min(1.0) } }
    /// last round with a shop's worth of data: 13 on the first three difficulties, 14 above
    pub fn last(&self, diff: i32) -> i32 { (0..15).rev().find(|r| self.eco["inv"][diff.clamp(1, 8).to_string()][*r as usize].is_array()).unwrap_or(14) }
    /// item value players hold after shopping for round `r`; q: 0 = low tenth, 1 = low quarter, 2 = middle, 3 = high quarter
    pub fn held(&self, diff: i32, r: i32, q: usize) -> f64 { self.eco["inv"][diff.clamp(1, 8).to_string()][r.clamp(0, self.last(diff)) as usize][q].as_f64().unwrap_or(0.0) }
    pub fn hero_eco(&self, hero: &str) -> f64 { self.eco["hero"][hero].as_f64().unwrap_or(1.0) }
    pub fn short<'a>(&self, hero: &'a str) -> &'a str { hero.trim_start_matches(HERO) }
    pub fn role(&self, hero: &str) -> &str { self.t["ROLE"][self.short(hero)].as_str().unwrap_or("") }
}
