//! Everything known before a game starts: items, augments, souvenirs (files refreshed from the wiki) and the learned tables shipped inside.
use crate::text::norm;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const REL: &str = "item_dark_carnival_relic_";
pub const AFF: &str = "item_dark_carnival_affix_";
pub const HERO: &str = "npc_dota_hero_";
pub const TIERS: [&str; 5] = ["", "common", "uncommon", "rare", "legendary"];

#[derive(Debug, Clone, Default)]
pub struct Item { pub id: String, pub name: String, pub key: String, pub cost: i32, pub antique: bool, pub recipe: i32, pub variants: Vec<Vec<String>>, pub sockets: i32,
    pub values: HashMap<String, f64>, pub active: bool, pub cooldown: f64, pub desc: String, pub heroes: HashSet<String> }
#[derive(Debug, Clone, Default)]
pub struct Stat { pub label: String, pub show: String, pub tiers: [f64; 5], pub pct: bool }
#[derive(Debug, Clone, Default)]
pub struct Affix { pub id: String, pub short: String, pub pool: String, pub name: String, pub key: String, pub target: String, pub hero: String, pub npc: String, pub stats: Vec<Stat>, pub desc: String }
#[derive(Debug, Clone, Default)]
pub struct Souv { pub id: String, pub name: String, pub key: String, pub cost: i32, pub core: Vec<String>, pub flex: Vec<String>, pub pool: bool, pub desc: String }

#[derive(Default)]
pub struct Data {
    pub items: HashMap<String, Item>, pub affixes: Vec<Affix>, pub aff_ix: HashMap<String, usize>, pub souvs: HashMap<String, Souv>,
    pub icons: Value, pub t: Value, pub model: Value, pub eco: Value, pub rewards: Value, pub skills: Value, pub offers: Value, pub event: Value,
    /// buildable items by normalised name, for titles; every item by name, for parts
    pub names: Vec<(String, String)>, pub antiques: Vec<String>,
}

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
        // a newer model, trained on GitHub and downloaded as a finished file; the built-in one stays when that file is missing, broken or older
        let m = js("win_model.json"); if m["v"] == d.model["v"] && m["kind"] == d.model["kind"] && m["runs"].as_f64() > d.model["runs"].as_f64() && (m["team"].is_object() || d.model["team"].is_null()) && ["item", "souv", "aug"].iter().all(|k| m["g"][*k].as_object().is_some_and(|o| o.len() * 10 >= d.model["g"][*k].as_object().map_or(0, |b| b.len() * 9))) && m["h"].as_object().map(|o| o.len()) >= d.model["h"].as_object().map(|o| o.len()) { d.model = m; }
        for i in js("items.json").as_array().into_iter().flatten() {
            let r = &i["recipe"]; let name = s(&i["name_en"]);
            let it = Item { id: s(&i["id"]), key: norm(&name), name, cost: n(&i["cost"]) as i32, antique: i["category"] == "antique", recipe: n(&r["recipe_cost"]) as i32,
                variants: r["variants"].as_array().map(|a| a.iter().map(list).collect()).unwrap_or_default(), sockets: n(&i["sockets"]) as i32,
                values: i["values"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), n(v))).collect()).unwrap_or_default(),
                active: s(&i["description_en"]).contains("Active:") || s(&i["description_en"]).contains("Use:"), cooldown: n(&i["cooldown"]), desc: s(&i["description_en"]), heroes: list(&i["heroes"]).into_iter().collect() };
            if it.id.is_empty() { continue; }
            if !it.key.is_empty() { d.names.push((it.key.clone(), it.id.clone())); }
            d.items.insert(it.id.clone(), it);
        }
        d.names.sort();
        for a in js("affixes.json").as_array().into_iter().flatten() {
            let id = s(&a["id"]); let name = s(&a["name_en"]); let tn = s(&a["target_name_en"]); let pool = s(&a["pool"]);
            let title = if pool == "Item" || pool == "Eldritch" || pool == "EventNPC" { name.clone() } else { tn };
            let stats = a["stats"].as_array().into_iter().flatten().map(|x| { let t = &x["tiers"]; Stat { label: norm(&s(&x["stat_label_en"])), show: s(&x["stat_label_en"]), pct: x["is_pct"] == true,
                tiers: std::array::from_fn(|k| if k == 0 { 0.0 } else { n(&t[TIERS[k]]) }) } }).collect();
            d.aff_ix.insert(id.clone(), d.affixes.len());
            d.affixes.push(Affix { short: id.trim_start_matches(AFF).to_string(), id, pool, key: norm(&title), name: title, target: s(&a["target_id"]), hero: s(&a["target_hero"]), npc: s(&a["npc_id"]), stats, desc: s(&a["description_en"]) });
        }
        for v in js("souvenirs.json").as_array().into_iter().flatten() {
            let name = s(&v["name_en"]); let id = s(&v["id"]);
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
