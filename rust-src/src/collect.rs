// v27: collection tracker. Every item that shows up in your hero's inventory during an event run, and every souvenir
// buff on your hero, is written to data/collected.json the moment Dota reports it. The page marks antiques and souvenirs
// collected from this file, so it works even when the advisor window is hidden, closed early or crashed.
use crate::log;
use serde_json::{Map, Value};
use std::sync::Mutex;
use std::time::Instant;

struct St { loaded: bool, data: Map<String, Value>, last: Option<Instant> }
static S: std::sync::LazyLock<Mutex<St>> = std::sync::LazyLock::new(|| Mutex::new(St { loaded: false, data: Map::new(), last: None }));

fn path() -> std::path::PathBuf { crate::data_dir().join("collected.json") }

fn load(st: &mut St) {
    if st.loaded { return; }
    st.loaded = true;
    if let Ok(t) = std::fs::read_to_string(path()) {
        if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(&t) { st.data = m; }
    }
    for k in ["items", "souvenirs", "matches"] { if !st.data.get(k).map(|v| v.is_object()).unwrap_or(false) { st.data.insert(k.into(), Value::Object(Map::new())); } }
}

/// called with every game-state post (checked at most once a second)
pub fn note(body: &str) {
    let mut st = S.lock().unwrap_or_else(|e| e.into_inner());
    if st.last.map(|t| t.elapsed().as_millis() < 1000).unwrap_or(false) { return; }
    st.last = Some(Instant::now());
    if crate::config::on("auto_collect") { record(&mut st, body, true); }
}

/// first start with this version: read the game logs kept so far, so runs played before it count too
pub fn backfill() {
    // v28: also rebuild the list of your event matches (for My stats) when the file has none yet
    let has_matches = std::fs::read_to_string(path()).map(|t| t.contains("\"matches\"")).unwrap_or(false);
    if path().exists() && has_matches { return; }
    std::thread::spawn(|| {
        let mut local = St { loaded: true, data: Map::new(), last: None };
        for k in ["items", "souvenirs", "matches"] { local.data.insert(k.into(), Value::Object(Map::new())); }
        let mut files: Vec<_> = std::fs::read_dir(crate::logs_dir()).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with("gsi_log")).unwrap_or(false)).collect()).unwrap_or_default();
        files.sort();
        for f in files {
            let Ok(t) = std::fs::read_to_string(&f) else { continue };
            for line in t.lines() { quick_match(&mut local, line); if line.contains("item_dc_") || line.contains("dark_carnival_relic_") || line.contains("item_wand_of_the_brine") || line.contains("item_watchers_gaze") || line.contains("item_treads_of_ermacor") || line.contains("item_slippers_of_the_abyss") || line.contains("item_necronomicon_4") { record(&mut local, line, false); } }
        }
        let mut st = S.lock().unwrap_or_else(|e| e.into_inner());
        load(&mut st);
        if let Some(a) = local.data.get("acct").cloned() { st.data.entry("acct").or_insert(a); }
        for k in ["items", "souvenirs", "matches"] {
            let src = local.data[k].as_object().cloned().unwrap_or_default();
            let tab = st.data.get_mut(k).and_then(|v| v.as_object_mut()).unwrap();
            for (id, e) in src { tab.entry(id).or_insert(e); }
        }
        save(&st);
        log("collection: read past game logs");
    });
}

fn save(st: &St) {
    let txt = Value::Object(st.data.clone()).to_string();
    let tmp = path().with_extension("tmp");
    if std::fs::write(&tmp, &txt).is_ok() { let _ = std::fs::rename(&tmp, path()); }
}

// cheap read of match id, hero, account and time from a raw log line (no full parse), for the match list
fn grab<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let i = line.find(key)? + key.len();
    let rest = line[i..].trim_start().trim_start_matches(':').trim_start().trim_start_matches('"');
    let end = rest.find(|c: char| c == '"' || c == ',' || c == '}' || c.is_whitespace())?;
    Some(&rest[..end])
}
fn quick_match(st: &mut St, line: &str) {
    if !line.contains("dark_carnival") { return; }
    let Some(m) = grab(line, "\"matchid\"") else { return };
    if m.is_empty() || m == "0" { return; }
    if let Some(a) = grab(line, "\"accountid\"") { if !a.is_empty() && !st.data.contains_key("acct") { st.data.insert("acct".into(), Value::from(a.to_string())); } }
    let tab = st.data.get_mut("matches").and_then(|v| v.as_object_mut()).unwrap();
    if tab.contains_key(m) { return; }
    let hero = line.find("npc_dota_hero_").map(|i| { let r = &line[i..]; &r[..r.find('"').unwrap_or(r.len())] }).unwrap_or("");
    let t = grab(line, "\"timestamp\"").and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    tab.insert(m.to_string(), serde_json::json!({"h": hero, "t": t}));
}

fn record(st: &mut St, body: &str, write: bool) {
    if !body.contains("dark_carnival") { return; }   // event runs only
    let Ok(j) = serde_json::from_str::<Value>(body) else { return };
    let map = &j["map"];
    if !map["customgamename"].as_str().map(|s| s.contains("dark_carnival")).unwrap_or(false) { return; }
    load(st);
    let n0 = st.data["matches"].as_object().map(|o| o.len()).unwrap_or(0);
    quick_match(st, body);
    let new_match = st.data["matches"].as_object().map(|o| o.len()).unwrap_or(0) > n0;
    let m = map["matchid"].as_str().unwrap_or("").to_string();
    let hero = j["hero"]["name"].as_str().unwrap_or("").to_string();
    let t = j["provider"]["timestamp"].as_u64().unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    let mut found: Vec<(&str, String)> = Vec::new();
    if let Some(items) = j["items"].as_object() {
        for (slot, v) in items {
            if !(slot.starts_with("slot") || slot.starts_with("stash")) { continue; }
            if let Some(n) = v["name"].as_str() { if n.starts_with("item_") && n != "empty" { found.push(("items", n.to_string())); } }
        }
    }
    if let Some(b) = j["hero"]["permanent_buffs"].as_object() {
        for k in b.keys() { if let Some(i) = k.find("dark_carnival_relic_") { found.push(("souvenirs", format!("item_{}", &k[i..]))); } }
    }
    let mut new = Vec::new();
    for (kind, id) in found {
        let tab = st.data.get_mut(kind).and_then(|v| v.as_object_mut()).unwrap();
        if !tab.contains_key(&id) {
            let mut e = Map::new();
            e.insert("t".into(), Value::from(t)); e.insert("m".into(), Value::from(m.clone())); e.insert("h".into(), Value::from(hero.clone()));
            tab.insert(id.clone(), Value::Object(e));
            new.push(id);
        }
    }
    if new_match && write && new.is_empty() { save(st); }
    if !new.is_empty() && write {
        save(st);
        log(&format!("collection: first time seen {}", new.join(", ")));
    }
}

pub fn json() -> String {
    let mut st = S.lock().unwrap_or_else(|e| e.into_inner());
    load(&mut st);
    Value::Object(st.data.clone()).to_string()
}

/// the same, with the difficulty ("d", 1 = Clown) of every match whose replay was read (v38.4, for the level 5+ achievement)
pub fn json_diffs() -> String {
    let d = crate::replays::known_diffs();
    let mut v: Value = serde_json::from_str(&json()).unwrap_or(Value::Null);
    if let Some(m) = v["matches"].as_object_mut() {
        for (id, e) in m.iter_mut() { if let (Some(x), Some(o)) = (id.parse::<u64>().ok().and_then(|i| d.get(&i)), e.as_object_mut()) { o.insert("d".into(), Value::from(*x)); } }
    }
    v.to_string()
}
/// v28: your Steam account id as Dota reported it (for My stats) and match ids found elsewhere (Steam match history)
pub fn acct() -> Option<String> { let mut st = S.lock().unwrap_or_else(|e| e.into_inner()); load(&mut st); st.data.get("acct").and_then(|v| v.as_str()).map(|s| s.to_string()) }
pub fn add_matches(ids: &[(String, u64)]) {
    let mut st = S.lock().unwrap_or_else(|e| e.into_inner()); load(&mut st);
    let tab = st.data.get_mut("matches").and_then(|v| v.as_object_mut()).unwrap();
    let mut n = 0;
    for (id, t) in ids { if !tab.contains_key(id) { tab.insert(id.clone(), serde_json::json!({"h": "", "t": t, "src": "steam"})); n += 1; } }
    if n > 0 { save(&st); }
}
