//! What Dota itself reports (Game State Integration).
use crate::data::HERO;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Skill { pub name: String, pub level: i32, pub ult: bool }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Game { /// a game of the event is running
    pub event: bool, pub id: String, /// hero_selection, strategy_time, game_in_progress, post_game ...
    pub state: String, pub won: Option<bool>, pub paused: bool, pub clock: i32, pub hero: String, pub level: i32, pub gold: i32, pub alive: bool,
    /// everything carried or in the stash
    pub items: Vec<String>, pub skills: Vec<Skill>, pub attr: i32, pub scepter: bool, pub shard: bool, /// souvenir ids from the hero's buffs
    pub souvs: Vec<String>, pub me: String }

pub fn parse(v: &Value) -> Game {
    let st = v["map"]["game_state"].as_str().unwrap_or("").trim_start_matches("DOTA_GAMERULES_STATE_").to_lowercase(); let h = &v["hero"]; let p = &v["player"];
    let name = h["name"].as_str().filter(|n| n.starts_with(HERO) && n.len() > HERO.len()).unwrap_or("").to_string(); let i = |x: &Value| x.as_i64().unwrap_or(0) as i32;
    let win = v["map"]["win_team"].as_str().unwrap_or("none"); let team = p["team_name"].as_str().unwrap_or("radiant");
    let mut items = Vec::new();
    if let Some(o) = v["items"].as_object() { for (k, x) in o { if k.starts_with("slot") || k.starts_with("stash") { if let Some(n) = x["name"].as_str().filter(|n| n.starts_with("item_")) { items.push(n.to_string()); } } } }
    let mut skills = Vec::new();
    if let Some(o) = v["abilities"].as_object() { let mut k: Vec<_> = o.iter().filter(|(k, _)| k.starts_with("ability")).collect(); k.sort_by_key(|(k, _)| k[7..].parse::<i32>().unwrap_or(99));
        for (_, a) in k { let n = a["name"].as_str().unwrap_or(""); if n.is_empty() || n.contains("special_bonus") || a["ability_active"] == false && a["level"] == 0 { continue; } skills.push(Skill { name: n.into(), level: i(&a["level"]), ult: a["ultimate"] == true }); } }
    let mut souvs = Vec::new();
    let mut buffs = |b: &Value| { let mut add = |n: &str| if let Some(k) = n.find("dark_carnival_relic_") { souvs.push(format!("item_{}", &n[k..])); };
        match b { Value::Object(o) => o.keys().for_each(|k| add(k)), Value::Array(a) => a.iter().for_each(|x| add(x["name"].as_str().or(x.as_str()).unwrap_or(""))), _ => {} } };
    buffs(&h["permanent_buffs"]);
    Game { event: v["map"]["customgamename"].as_str().unwrap_or("").contains("dark_carnival"), id: v["map"]["matchid"].as_str().filter(|m| *m != "0").unwrap_or("").into(), won: if win == "none" || win.is_empty() { None } else { Some(win == team) },
        paused: v["map"]["paused"] == true, clock: i(&v["map"]["clock_time"]), hero: name, level: i(&h["level"]), gold: i(&p["gold"]), alive: h["alive"] != false, items, skills, attr: i(&h["attributes_level"]),
        scepter: h["aghanims_scepter"] == true, shard: h["aghanims_shard"] == true, souvs, me: p["name"].as_str().unwrap_or("").into(), state: st }
}
impl Game { pub fn live(&self) -> bool { self.event && !self.id.is_empty() && !self.hero.is_empty() && self.state == "game_in_progress" }
    pub fn picking(&self) -> bool { self.event && matches!(self.state.as_str(), "hero_selection" | "wait_for_players_to_load" | "strategy_time" | "custom_game_setup") } }
