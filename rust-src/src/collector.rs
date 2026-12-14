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

// ===== v32: build stats from the runs, weighted by how each player did and how hard the run looked =====
// Steam's data has no difficulty, so a win counts more when it looks like a hard run: from Harlequin on the final boss
// has a second phase (longer wins) and harder runs cost more deaths. Each player's own result mixes the team result
// with their rank in the team (creep kills, deaths, healing, damage), so a carried player counts less.
// Only runs of 30 minutes or more count: a run that ended early never got to its build.
const STATS_V: u64 = 1;
#[derive(Default)]
pub struct RunStats { heroes: std::collections::HashMap<u64, (f64, f64, u64)>, items: std::collections::HashMap<(u64, u64), (f64, f64, u64)>, runs: u64, diffs: std::collections::HashMap<u64, i64>,
    // v38: hero picks, over every run (early losses too): each hero's own result, alone and next to each ally
    pick: std::collections::HashMap<u64, (f64, f64, u64)>, mates: std::collections::HashMap<(u64, u64), (f64, f64, u64)>, pick_runs: u64 }
/// v33: how hard a run looked (1 to 2.5; the real difficulty from its replay when one was read) and each player's own
/// result (0..1: team result mixed with their rank in the team)
pub fn perf(c: &Value) -> (f64, Vec<f64>) { perf_d(c, None) }
fn perf_d(c: &Value, diff: Option<i64>) -> (f64, Vec<f64>) {
    let dur = c["dur"].as_u64().unwrap_or(0);
    let win = c["win"].as_bool().unwrap_or(false);
    let empty = Vec::new();
    let ps = c["p"].as_array().unwrap_or(&empty);
    let f = |p: &Value, k: &str| p[k].as_f64();
    let has_perf = ps.iter().all(|p| f(p, "lh").is_some() && f(p, "d").is_some());
    let deaths: f64 = ps.iter().map(|p| f(p, "d").unwrap_or(0.0)).sum();
    let mut hard = 1.0;
    if let Some(d) = diff { hard = crate::replays::diff_weight(d); }
    else if win {
        hard += ((dur as f64 - 2300.0) / 700.0).clamp(0.0, 1.0);
        if has_perf { hard += 0.5 * ((deaths - 10.0) / 30.0).clamp(0.0, 1.0); }
    }
    // rank in the team on a mix of creep kills, deaths and (healing + damage), each against the team average
    let n = ps.len() as f64;
    let ranks: Vec<f64> = if has_perf && ps.len() >= 2 {
        let m = |k: &str| ps.iter().map(|p| f(p, k).unwrap_or(0.0)).sum::<f64>() / n;
        let (mlh, md) = (m("lh").max(1.0), m("d"));
        let mhx = ps.iter().map(|p| f(p, "hh").unwrap_or(0.0) + f(p, "hd").unwrap_or(0.0)).sum::<f64>() / n;
        let sc: Vec<f64> = ps.iter().map(|p| f(p, "lh").unwrap_or(0.0) / mlh + (md + 1.0) / (f(p, "d").unwrap_or(0.0) + 1.0)
            + 0.5 * (f(p, "hh").unwrap_or(0.0) + f(p, "hd").unwrap_or(0.0)) / (mhx + 1.0)).collect();
        sc.iter().map(|x| { let below = sc.iter().filter(|y| *y < x).count() as f64; let same = sc.iter().filter(|y| *y == x).count() as f64 - 1.0; (below + same / 2.0) / (n - 1.0) }).collect()
    } else { vec![0.5; ps.len()] };
    let ys = ranks.iter().map(|r| if has_perf { if win { 0.6 + 0.4 * r } else { 0.3 * r } } else if win { 0.8 } else { 0.0 }).collect();
    (hard, ys)
}
fn run_add(st: &mut RunStats, c: &Value) {
    let Some(ps) = c["p"].as_array() else { return };
    if ps.is_empty() { return; }
    let (hard, ys) = perf_d(c, c["id"].as_u64().and_then(|id| st.diffs.get(&id).copied()));
    {
        let hs: Vec<u64> = ps.iter().map(|p| p["h"].as_u64().unwrap_or(0)).collect();
        st.pick_runs += 1;
        for (i, (&h, y)) in hs.iter().zip(ys.iter()).enumerate() {
            let e = st.pick.entry(h).or_default(); e.0 += hard; e.1 += hard * y; e.2 += 1;
            for (j, &a) in hs.iter().enumerate() { if i != j && a != h { let e = st.mates.entry((h, a)).or_default(); e.0 += hard; e.1 += hard * y; e.2 += 1; } }
        }
    }
    if c["dur"].as_u64().unwrap_or(0) < 1800 { return; }
    st.runs += 1;
    for (p, y) in ps.iter().zip(ys) {
        let h = p["h"].as_u64().unwrap_or(0);
        let e = st.heroes.entry(h).or_default(); e.0 += hard; e.1 += hard * y; e.2 += 1;
        let mut seen = std::collections::HashSet::new();
        for it in p["i"].as_array().into_iter().flatten().chain(p["b"].as_array().into_iter().flatten()) {
            let Some(i) = it.as_u64() else { continue };
            if !seen.insert(i) { continue; }
            let e = st.items.entry((h, i)).or_default(); e.0 += hard; e.1 += hard * y; e.2 += 1;
        }
    }
}
fn stats_write(st: &RunStats) {
    let ids = std::fs::read_to_string(crate::data_dir().join("dota_ids.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(json!({}));
    let mut heroes = Map::new();
    for (h, (wn, wy, g)) in &st.heroes {
        let Some(hn) = ids["heroes"][h.to_string()].as_str() else { continue };
        let mut items = Map::new();
        for ((hh, i), (iwn, iwy, ig)) in &st.items {
            if hh != h || *ig < 30 { continue; }
            let Some(name) = ids["items"][i.to_string()].as_str() else { continue };
            items.insert(name.to_string(), json!([(iwn * 10.0).round() / 10.0, (iwy * 10.0).round() / 10.0, ig]));
        }
        let r1 = |x: f64| (x * 10.0).round() / 10.0;
        let mut mates = Map::new();
        for ((hh, a), (mwn, mwy, mg)) in &st.mates {
            if hh != h || *mg < 30 { continue; }
            let Some(an) = ids["heroes"][a.to_string()].as_str() else { continue };
            mates.insert(an.to_string(), json!([r1(*mwn), r1(*mwy), mg]));
        }
        let pk = st.pick.get(h).map(|(a, b, c)| json!([r1(*a), r1(*b), c])).unwrap_or(json!(null));
        heroes.insert(hn.to_string(), json!({"wn": r1(*wn), "wy": r1(*wy), "g": g, "items": items, "pick": pk, "mates": mates}));
    }
    let _ = std::fs::write(crate::data_dir().join("run_stats.json"), json!({"v": STATS_V, "runs": st.runs, "pick_runs": st.pick_runs, "updated": day_now(), "heroes": heroes}).to_string());
}
/// the stats over every run file kept so far (a few seconds); run once at start, then kept up to date as runs come in
fn stats_rebuild() -> RunStats {
    let mut st = RunStats { diffs: crate::replays::known_diffs(), ..Default::default() };
    let mut files: Vec<_> = std::fs::read_dir(dir()).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("runs_") && n.ends_with(".jsonl")).unwrap_or(false)).collect()).unwrap_or_default();
    files.sort();
    for f in files {
        let Ok(t) = std::fs::read_to_string(&f) else { continue };
        for l in t.lines() { if let Ok(c) = serde_json::from_str::<Value>(l) { run_add(&mut st, &c); } }
    }
    st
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

pub fn day() -> String { day_now() }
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
        json!({"h": p["hero_id"], "lvl": p["level"], "i": items, "b": bag, "s": skills, "gs": p["gold_spent"], "nw": p["net_worth"],
            // v32: how this player did, to tell a build that worked from one that was carried
            "d": p["deaths"], "lh": p["last_hits"], "hd": p["hero_damage"], "hh": p["hero_healing"]})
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
        let mut stats = stats_rebuild(); stats_write(&stats);
        log(&format!("run stats: {} runs of 30 minutes or more", stats.runs));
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
                run_add(&mut stats, &c);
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
                stats_write(&stats);
            }
            // about one call a second while catching up (Steam allows ~100k a day), a pause when there is nothing new
            std::thread::sleep(Duration::from_millis(if behind { 1100 } else { 20_000 }));
        }
    }).ok();
}

/// --run-stats: write data/run_stats.json from the run files and quit
pub fn stats_cli() { let st = stats_rebuild(); stats_write(&st); log(&format!("run stats written: {} runs", st.runs)); }
