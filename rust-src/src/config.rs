// v28: feature switches (Settings tab in the advisor window), kept in data/app_settings.json.
// Anything missing from the file uses the default below.
use serde_json::{Map, Value};
use std::sync::Mutex;

pub const DEFAULTS: [(&str, bool); 25] = [
    ("pick_suggest", true),
    ("pick_popup", true),     // v39.4: small pop-up with the 3 best heroes on the pick screen
    ("ach_read", true),       // read your progress from Dota's achievement tooltips
    ("ach_pick", true),       // pick screen: heroes still needed for the level 5+ achievement go up
    // v38: hero suggestion on the pick screen (reads the heroes your allies chose)
    ("local_replays", false), // read replays you download in Dota; off unless app_settings.json turns it on
    ("freeze_plan", true),    // v36: the shop plan stays as it is until a re-roll or the next shop
    ("marks", true),          // stars and labels drawn on Dota's real shop and pick screens
    ("overlay_map", true),    // the small shop map in the overlay window
    ("skill_popup", true),    // overlay pop-up when a skill point is free
    ("icon_match", true),     // item-picture matching when the text read misses a name
    ("auto_collect", true),   // mark antiques and souvenirs collected from your games
    ("run_collector", true),  // Steam run collector (needs data/steam_key.txt)
    ("auto_exit", true),      // close the advisor when Dota closes
    ("update_check", true),   // look for a newer release on start
    ("daily_data", true),     // refresh item and hero data every day
    ("team_bars", true),      // team-strength bars in Hero & team
    ("why_tips", true),       // hover a suggestion for its reason
    ("item_augs", true),      // which item augments suit which item
    ("pair_tips", true),      // souvenirs and augments that go together
    ("replay_model", true),   // rank items, souvenirs and augments with the replay model
    ("gold_note", true),      // what to keep gold for at the next shop
    ("hero_tips", true),      // hero tips card when a run starts
    ("hotkeys", true),        // Ctrl+Alt+O overlay on/off, Ctrl+Alt+R rescan the shop
    ("compact", false),
    ("replay_reader", false), // read replays of collected runs; off unless app_settings.json turns it on
];

/// v33: number settings: replays read per day (0 = 200 without an OpenDota key, 1000 with one)
pub const NUMBERS: [&str; 1] = ["replay_daily"];
/// v38: text settings: the folder Dota keeps downloaded replays in (empty = found from Steam)
pub const TEXTS: [&str; 1] = ["replay_folder"];
pub fn text(name: &str) -> String {
    let mut g = S.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(load).get(name).and_then(|v| v.as_str()).unwrap_or("").to_string()
}
pub fn num(name: &str) -> u64 {
    let mut g = S.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(load).get(name).and_then(|v| v.as_u64()).unwrap_or(0)
}

static S: Mutex<Option<Map<String, Value>>> = Mutex::new(None);

fn path() -> std::path::PathBuf { crate::data_dir().join("app_settings.json") }

fn load() -> Map<String, Value> {
    let mut m = std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    for (k, d) in DEFAULTS { if !m.get(k).map(|v| v.is_boolean()).unwrap_or(false) { m.insert(k.into(), Value::Bool(d)); } }
    m
}

pub fn on(name: &str) -> bool {
    let mut g = S.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(load).get(name).and_then(|v| v.as_bool()).unwrap_or(true)
}

pub fn json() -> String {
    let mut g = S.lock().unwrap_or_else(|e| e.into_inner());
    Value::Object(g.get_or_insert_with(load).clone()).to_string()
}

/// the page sends the whole set (or part of it); only known switches are kept
pub fn set(body: &str) {
    let Ok(Value::Object(inp)) = serde_json::from_str::<Value>(body) else { return };
    let mut g = S.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(load);
    for (k, _) in DEFAULTS { if let Some(Value::Bool(b)) = inp.get(k) { m.insert(k.into(), Value::Bool(*b)); } }
    // v33: number settings (0 = the default)
    for k in NUMBERS { if let Some(n) = inp.get(k).and_then(|v| v.as_u64()) { m.insert(k.into(), Value::from(n.min(5000))); } }
    for k in TEXTS { if let Some(t) = inp.get(k).and_then(|v| v.as_str()) { m.insert(k.into(), Value::from(t.trim().chars().take(400).collect::<String>())); } }
    let _ = std::fs::write(path(), Value::Object(m.clone()).to_string());
}
