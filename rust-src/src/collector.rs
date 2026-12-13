// v27: Steam run collector. With your own free Steam Web API key in data/steam_key.txt, the advisor walks Valve's public
// match feed (IDOTA2Match_570/GetMatchHistoryBySequenceNum, 100 matches per call) in the background and keeps the
// Midway of Madness runs (game_mode 19, lobby_type 12): heroes, final items, skill order, level, duration and result.
//   data/runs/runs_YYYY-MM-DD.jsonl  one line per run (capped per day so the disk doesn't fill up)
//   data/runs/agg.json               running totals over every run seen: per hero, per hero+item, per hero+first skills
//   data/runs/state.json             where in the feed it stopped, so a restart carries on
// The key is read from the file only, never logged or sent anywhere but api.steampowered.com.
use crate::log;
use serde_json::{json, Map, Value};
use std::sync::Mutex;
use std::time::Duration;

const API: &str = "https://api.steampowered.com/IDOTA2Match_570";
const DAY_CAP: u64 = 40_000;   // raw runs written per day; the totals in agg.json count every run

#[derive(Default)]
struct Status { on: bool, seq: u64, calls: u64, scanned: u64, runs: u64, today: u64, day: String, err: String, behind: bool }
static ST: Mutex<Option<Status>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Status) -> R) -> R { let mut g = ST.lock().unwrap_or_else(|e| e.into_inner()); f(g.get_or_insert_with(Status::default)) }
fn dir() -> std::path::PathBuf { let d = crate::data_dir().join("runs"); let _ = std::fs::create_dir_all(&d); d }
fn key() -> Option<String> {
    let k = std::fs::read_to_string(crate::data_dir().join("steam_key.txt")).ok()?.trim().to_string();
    if k.len() >= 20 && k.chars().all(|c| c.is_ascii_alphanumeric()) { Some(k) } else { None }
}

pub fn summary() -> String {
    let has_key = crate::data_dir().join("steam_key.txt").exists();
    with(|s| json!({"on": s.on, "key": has_key, "seq": s.seq, "calls": s.calls, "scanned": s.scanned, "runs": s.runs, "today": s.today, "err": s.err, "catching_up": s.behind}).to_string())
}

fn get(url: &str) -> Result<Value, String> {
    match ureq::get(url).timeout(Duration::from_secs(40)).call() {
        Ok(r) => { let t = r.into_string().map_err(|e| format!("bad answer: {}", e))?; serde_json::from_str::<Value>(&t).map_err(|e| format!("bad answer: {}", e)) }
        Err(ureq::Error::Status(c, _)) => Err(format!("Steam said {}", c)),
        Err(e) => Err(format!("network: {}", e.kind())),
    }
}

fn day_now() -> String {
    // UTC date without a date library
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let z = secs / 86400 + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; let d = doy - (153 * mp + 2) / 5 + 1; let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02}", y, m, d)
}

fn bump(m: &mut Map<String, Value>, k: &str, win: bool) {
    let e = m.entry(k.to_string()).or_insert_with(|| json!([0, 0]));
    if let Some(a) = e.as_array_mut() { a[0] = json!(a[0].as_u64().unwrap_or(0) + 1); if win { a[1] = json!(a[1].as_u64().unwrap_or(0) + 1); } }
}

/// one event run reduced to what the advisor can use
/// The event's 31 heroes (Dota hero ids)
const POOL: [u64; 31] = [2, 5, 9, 21, 23, 25, 35, 40, 50, 55, 70, 71, 72, 74, 90, 95, 98, 104, 105, 111, 113, 123, 126, 128, 129, 135, 136, 138, 145, 150, 155];

/// Only real Midway of Madness runs: custom game (mode 19) in the event lobby (12), exactly 4 players, all on Radiant,
/// every hero from the event's pool, at least 3 minutes long. Regular matches (ranked, unranked, turbo) have other
/// game modes and are dropped by the first check; another custom game would fail the 4-player / hero-pool checks.
fn is_event_run(m: &Value) -> bool {
    if m["game_mode"].as_u64() != Some(19) || m["lobby_type"].as_u64() != Some(12) { return false; }
    if m["duration"].as_u64().unwrap_or(0) < 180 { return false; }
    let Some(ps) = m["players"].as_array() else { return false };
    let ps: Vec<&Value> = ps.iter().filter(|p| p["hero_id"].as_u64().unwrap_or(0) > 0).collect();
    ps.len() == 4 && ps.iter().all(|p| p["player_slot"].as_u64().unwrap_or(255) < 128 && POOL.contains(&p["hero_id"].as_u64().unwrap_or(0)))
}

fn compact(m: &Value) -> Option<Value> {
    if !is_event_run(m) { return None; }
    let players: Vec<Value> = m["players"].as_array()?.iter().filter(|p| p["hero_id"].as_u64().unwrap_or(0) > 0).map(|p| {
        let items: Vec<u64> = (0..6).map(|i| p[format!("item_{}", i)].as_u64().unwrap_or(0)).filter(|x| *x > 0).collect();
        let bag: Vec<u64> = (0..3).map(|i| p[format!("backpack_{}", i)].as_u64().unwrap_or(0)).filter(|x| *x > 0).collect();
        let skills: Vec<u64> = p["ability_upgrades"].as_array().map(|a| a.iter().filter_map(|u| u["ability"].as_u64()).collect()).unwrap_or_default();
        json!({"h": p["hero_id"], "lvl": p["level"], "i": items, "b": bag, "s": skills, "gs": p["gold_spent"], "nw": p["net_worth"]})
    }).collect();
    if players.is_empty() { return None; }
    Some(json!({"id": m["match_id"], "seq": m["match_seq_num"], "t": m["start_time"], "dur": m["duration"], "win": m["radiant_win"], "p": players}))
}

pub fn start() {
    std::thread::Builder::new().name("collector".into()).spawn(|| {
        // wait for a key; checked every minute so it starts as soon as the file is saved
        let k = loop { if crate::config::on("run_collector") { if let Some(k) = key() { break k; } } std::thread::sleep(Duration::from_secs(60)); };
        with(|s| s.on = true);
        log("run collector: Steam key found, collecting event runs in the background");
        let sp = dir().join("state.json");
        let mut seq = std::fs::read_to_string(&sp).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["seq"].as_u64()).unwrap_or(0);
        let mut agg: Map<String, Value> = std::fs::read_to_string(dir().join("agg.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
        let mut since_save = 0u32;
        let mut mine_at: Option<std::time::Instant> = None;
        loop {
            if crate::shared::with(|s| s.quit) { break; }
            if !crate::config::on("run_collector") { with(|s| s.on = false); std::thread::sleep(Duration::from_secs(30)); continue; }
            with(|s| s.on = true);
            if seq == 0 {
                // start from the newest match
                match get(&format!("{}/GetMatchHistory/V1/?key={}&matches_requested=1", API, k)) {
                    Ok(v) => { seq = v["result"]["matches"][0]["match_seq_num"].as_u64().unwrap_or(0); if seq == 0 { with(|s| s.err = "Steam gave no start point (is the key right?)".into()); std::thread::sleep(Duration::from_secs(300)); continue; } }
                    Err(e) => { with(|s| s.err = e); std::thread::sleep(Duration::from_secs(120)); continue; }
                }
            }
            // v28: your own event matches from Steam's match history (for My stats), once an hour
            if mine_at.map(|t| t.elapsed() > Duration::from_secs(3600)).unwrap_or(true) {
                mine_at = Some(std::time::Instant::now());
                if let Some(a) = crate::collect::acct() {
                    if let Ok(v) = get(&format!("{}/GetMatchHistory/V1/?key={}&account_id={}&game_mode=19&matches_requested=100", API, k, a)) {
                        let ids: Vec<(String, u64)> = v["result"]["matches"].as_array().map(|m| m.iter().filter(|x| x["lobby_type"].as_u64().map(|l| l == 12).unwrap_or(true))
                            .filter_map(|x| Some((x["match_id"].as_u64()?.to_string(), x["start_time"].as_u64().unwrap_or(0)))).collect()).unwrap_or_default();
                        crate::collect::add_matches(&ids);
                    }
                }
            }
            let v = match get(&format!("{}/GetMatchHistoryBySequenceNum/V1/?key={}&start_at_match_seq_num={}&matches_requested=100", API, k, seq)) {
                Ok(v) => v,
                Err(e) => { let wait = if e.contains("429") || e.contains("503") { 60 } else if e.contains("403") || e.contains("401") { 900 } else { 20 }; with(|s| { s.err = e; s.calls += 1; }); std::thread::sleep(Duration::from_secs(wait)); continue; }
            };
            let ms = v["result"]["matches"].as_array().cloned().unwrap_or_default();
            let day = day_now();
            let mut lines = String::new();
            let mut new_runs = 0u64;
            for m in &ms {
                if let Some(s) = m["match_seq_num"].as_u64() { if s >= seq { seq = s + 1; } }
                let Some(c) = compact(m) else { continue };
                new_runs += 1;
                let win = c["win"].as_bool().unwrap_or(false);
                for p in c["p"].as_array().unwrap() {
                    let h = p["h"].to_string();
                    let a = agg.entry("hero").or_insert_with(|| json!({})).as_object_mut().unwrap(); bump(a, &h, win);
                    let ai = agg.entry("item").or_insert_with(|| json!({})).as_object_mut().unwrap();
                    for it in p["i"].as_array().unwrap().iter().chain(p["b"].as_array().unwrap().iter()) { bump(ai, &format!("{}:{}", h, it), win); }
                    let sk: Vec<String> = p["s"].as_array().unwrap().iter().take(10).map(|x| x.to_string()).collect();
                    if sk.len() >= 6 { let asx = agg.entry("skills").or_insert_with(|| json!({})).as_object_mut().unwrap(); bump(asx, &format!("{}:{}", h, sk.join(",")), win); }
                }
                let today_n = with(|s| { if s.day != day { s.day = day.clone(); s.today = 0; } s.today });
                if today_n < DAY_CAP { lines.push_str(&c.to_string()); lines.push('\n'); with(|s| s.today += 1); }
            }
            if !lines.is_empty() {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir().join(format!("runs_{}.jsonl", day))) { let _ = f.write_all(lines.as_bytes()); }
            }
            let behind = ms.len() >= 100;
            with(|s| { s.seq = seq; s.calls += 1; s.scanned += ms.len() as u64; s.runs += new_runs; s.behind = behind; s.err.clear(); });
            since_save += 1;
            if since_save >= 30 || !behind {
                since_save = 0;
                agg.insert("updated".into(), json!(day));
                let _ = std::fs::write(dir().join("agg.json"), Value::Object(agg.clone()).to_string());
                let _ = std::fs::write(&sp, json!({"seq": seq}).to_string());
            }
            // about one call a second while catching up (Steam allows ~100k a day), a pause when there is nothing new
            std::thread::sleep(Duration::from_millis(if behind { 1100 } else { 20_000 }));
        }
    }).ok();
}
