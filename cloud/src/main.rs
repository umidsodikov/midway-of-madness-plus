// Midway of Madness Plus - cloud replay reader.
// Runs on GitHub Actions (or anywhere with Linux and internet), so the replay data no longer depends on one PC.
//   mom-cloud run     finds public Midway of Madness runs on OpenDota, downloads the replays OpenDota has a link for
//                     from Valve's replay servers, and reads them with the advisor's own reader (rust-src/src/replay.rs)
//   mom-cloud merge   takes the results other people's copies of this repository (forks) collected, after checking them
//   mom-cloud publish writes the combined results and the stats the advisor uses
// Only public match data is used. Player names and Steam ids are never read or kept: each result line holds the match
// id, start time, length, result, difficulty, round, and per player the hero, souvenirs, augments and items.
#[path = "../../rust-src/src/replay.rs"]
mod replay;

use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const OD: &str = "https://api.opendota.com/api";
const UPSTREAM: &str = "umidsodikov/midway-of-madness-plus";
const UA: &str = "midway-of-madness-plus-cloud (github.com/umidsodikov/midway-of-madness-plus)";
/// The event's 31 heroes (Dota hero ids), as in the advisor's collector
const POOL: [i64; 31] = [2, 5, 9, 21, 23, 25, 35, 40, 50, 55, 70, 71, 72, 74, 90, 95, 98, 104, 105, 111, 113, 123, 126, 128, 129, 135, 136, 138, 145, 150, 155];
/// match ids per day, roughly (Dota made about 2.4 million matches a day in Dec 2026)
const IDS_PER_DAY: u64 = 2_400_000;

fn log(m: &str) { println!("{} {}", now(), m); let _ = std::io::stdout().flush(); }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn day_of(secs: u64) -> String {
    let z = (secs / 86400) as i64 + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; let d = doy - (153 * mp + 2) / 5 + 1; let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02}", y, m, d)
}
fn arg(name: &str) -> Option<String> { let a: Vec<String> = std::env::args().collect(); a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned()) }
fn read_lines(p: &Path) -> Vec<Value> { std::fs::read_to_string(p).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect() }
fn append(p: &Path, v: &Value) { if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{}", v); } }
fn jsonl_files(d: &Path) -> Vec<PathBuf> {
    let mut f: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "jsonl").unwrap_or(false)).collect()).unwrap_or_default();
    f.sort(); f
}

// ---------- OpenDota: one call at a time, a little over a second apart (its free limit is 60 a minute) ----------
struct Od { last: Instant, left: Option<i64>, calls: u64, key: Option<String> }
impl Od {
    fn new() -> Od { Od { last: Instant::now() - Duration::from_secs(5), left: None, calls: 0, key: std::env::var("OPENDOTA_KEY").ok().filter(|k| k.len() >= 16) } }
    fn url(&self, path: &str) -> String {
        match &self.key { Some(k) => format!("{}{}{}api_key={}", OD, path, if path.contains('?') { "&" } else { "?" }, k), None => format!("{}{}", OD, path) }
    }
    /// one call; on 429 (too many calls a minute) it waits a minute and tries again, up to 3 times
    fn get(&mut self, path: &str) -> Result<Value, String> {
        let mut tries = 0;
        loop {
            match self.get_once(path) {
                Err(e) if e.ends_with(" 429") && tries < 3 && self.left.map(|l| l > 0).unwrap_or(true) => { tries += 1; std::thread::sleep(Duration::from_secs(65)); }
                r => return r,
            }
        }
    }
    fn get_once(&mut self, path: &str) -> Result<Value, String> {
        let gap = if self.key.is_some() { 250 } else { 1100 };
        let wait = Duration::from_millis(gap).saturating_sub(self.last.elapsed()); std::thread::sleep(wait);
        self.last = Instant::now(); self.calls += 1;
        match ureq::get(&self.url(path)).set("User-Agent", UA).timeout(Duration::from_secs(60)).call() {
            Ok(r) => {
                if let Some(n) = r.header("X-Rate-Limit-Remaining-Day").and_then(|v| v.trim().parse::<i64>().ok()) { self.left = Some(n); }
                let t = r.into_string().map_err(|e| e.to_string())?; serde_json::from_str(&t).map_err(|e| e.to_string())
            }
            Err(ureq::Error::Status(c, r)) => {
                // only the day's count says the day is used up; a 429 without it is the per-minute limit
                if let Some(n) = r.header("X-Rate-Limit-Remaining-Day").and_then(|v| v.trim().parse::<i64>().ok()) { self.left = Some(n); }
                Err(format!("OpenDota said {}", c))
            }
            Err(e) => Err(format!("network: {}", e.kind())),
        }
    }
    fn sql(&mut self, q: &str) -> Result<Vec<Value>, String> {
        let enc: String = q.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{:02X}", b) }).collect();
        let v = self.get(&format!("/explorer?sql={}", enc))?;
        if let Some(e) = v["err"].as_str() { return Err(format!("explorer: {}", e)); }
        Ok(v["rows"].as_array().cloned().unwrap_or_default())
    }
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let r = ureq::get(url).set("User-Agent", UA).timeout(Duration::from_secs(300)).call().map_err(|e| format!("replay download: {}", e))?;
    let mut v = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(r.into_reader(), 300 << 20), &mut v).map_err(|e| e.to_string())?;
    Ok(v)
}

/// a public_matches row that is a real event run: custom game in the event lobby, 4 players all on Radiant, all event heroes
fn event_row(r: &Value) -> bool {
    let rad: Vec<i64> = r["radiant_team"].as_array().map(|a| a.iter().filter_map(|x| x.as_i64()).filter(|h| *h > 0).collect()).unwrap_or_default();
    let dire = r["dire_team"].as_array().map(|a| a.iter().filter(|x| x.as_i64().unwrap_or(0) > 0).count()).unwrap_or(0);
    rad.len() == 4 && dire == 0 && rad.iter().all(|h| POOL.contains(h))
}

// ---------- how each player did (same rules as the advisor's collector.rs perf) ----------
fn perf(c: &Value) -> Vec<f64> {
    let win = c["win"].as_bool().unwrap_or(false);
    let empty = Vec::new();
    let ps = c["p"].as_array().unwrap_or(&empty);
    let f = |p: &Value, k: &str| p[k].as_f64();
    let has_perf = ps.iter().all(|p| f(p, "lh").is_some() && f(p, "d").is_some());
    let n = ps.len() as f64;
    let ranks: Vec<f64> = if has_perf && ps.len() >= 2 {
        let m = |k: &str| ps.iter().map(|p| f(p, k).unwrap_or(0.0)).sum::<f64>() / n;
        let (mlh, md) = (m("lh").max(1.0), m("d"));
        let mhx = ps.iter().map(|p| f(p, "hh").unwrap_or(0.0) + f(p, "hd").unwrap_or(0.0)).sum::<f64>() / n;
        let sc: Vec<f64> = ps.iter().map(|p| f(p, "lh").unwrap_or(0.0) / mlh + (md + 1.0) / (f(p, "d").unwrap_or(0.0) + 1.0)
            + 0.5 * (f(p, "hh").unwrap_or(0.0) + f(p, "hd").unwrap_or(0.0)) / (mhx + 1.0)).collect();
        sc.iter().map(|x| { let below = sc.iter().filter(|y| *y < x).count() as f64; let same = sc.iter().filter(|y| *y == x).count() as f64 - 1.0; (below + same / 2.0) / (n - 1.0) }).collect()
    } else { vec![0.5; ps.len()] };
    ranks.iter().map(|r| if has_perf { if win { 0.6 + 0.4 * r } else { 0.3 * r } } else if win { 0.8 } else { 0.0 }).collect()
}

/// the run as the advisor's collector keeps it, from an OpenDota match (no names or ids of players)
fn run_of(m: &Value) -> Value {
    let ps: Vec<Value> = m["players"].as_array().map(|a| a.iter().filter(|p| p["player_slot"].as_i64().unwrap_or(255) < 128 && p["hero_id"].as_i64().unwrap_or(0) > 0)
        .map(|p| raw_stats(p)).collect()).unwrap_or_default();
    json!({"id": m["match_id"], "t": m["start_time"], "dur": m["duration"], "win": m["radiant_win"], "p": ps})
}

/// a player's own numbers from an OpenDota match (no name or account): kills, deaths, assists, last hits, hero damage,
/// healing, tower damage, and damage taken when OpenDota parsed the match
const RAW: [&str; 8] = ["k", "d", "as", "lh", "hd", "hh", "td", "dt"];
fn raw_stats(p: &Value) -> Value {
    let dt: Option<f64> = p["damage_taken"].as_object().map(|m| m.values().filter_map(|v| v.as_f64()).sum());
    let mut o = json!({"h": p["hero_id"], "k": p["kills"], "d": p["deaths"], "as": p["assists"], "lh": p["last_hits"], "hd": p["hero_damage"], "hh": p["hero_healing"], "td": p["tower_damage"]});
    if let Some(dt) = dt { o["dt"] = json!(dt.round() as i64); }
    if let Some(m) = o.as_object_mut() { m.retain(|_, v| !v.is_null()); }
    o
}
/// copies the raw numbers of each hero from a run onto a result line's players
fn put_raw(l: &mut Value, run: &Value) {
    let Some(ps) = l["p"].as_array_mut() else { return };
    for p in ps { let h = p["h"].as_i64();
        if let Some(q) = run["p"].as_array().and_then(|a| a.iter().find(|q| q["h"].as_i64() == h)) { for k in RAW { if !q[k].is_null() { p[k] = q[k].clone(); } } } }
}
fn has_raw(l: &Value) -> bool { l["p"].as_array().map(|a| a.iter().all(|p| !p["k"].is_null())).unwrap_or(true) }

/// one replay read, in the same line format as the advisor's data/replays/rp_*.jsonl
fn line(run: &Value, r: &replay::ReplayOut) -> Value {
    let ys = perf(run);
    let ps: Vec<Value> = r.players.iter().filter(|p| p.hero > 0).map(|p| {
        let y = run["p"].as_array().and_then(|a| a.iter().position(|q| q["h"].as_i64() == Some(p.hero))).and_then(|i| ys.get(i).copied()).unwrap_or(0.0);
        let mut augs = Map::new();
        for (n, _) in &p.augs { let k = n.trim_start_matches("item_dark_carnival_affix_"); let e = augs.entry(k.to_string()).or_insert(json!(0)); *e = json!(e.as_u64().unwrap_or(0) + 1); }
        let souvs: Vec<String> = p.souvs.iter().map(|s| s.trim_start_matches("item_dark_carnival_relic_").to_string()).collect();
        let items: Map<String, Value> = p.items.iter().map(|(i, a)| (i.clone(), json!(a.iter().map(|x| x.trim_start_matches("item_dark_carnival_affix_").to_string()).collect::<Vec<_>>()))).collect();
        // v39.5: damage to monsters (all rounds / boss rounds) and each round's length, for the next model update
        json!({"h": p.hero, "y": (y * 100.0).round() / 100.0, "s": souvs, "a": augs, "i": items, "md": p.md, "bd": p.bd})
    }).collect();
    let mut l = json!({"id": run["id"], "t": run["t"], "dur": run["dur"], "win": run["win"], "diff": r.diff, "round": r.round, "rt": r.rt, "p": ps});
    put_raw(&mut l, run); l
}

/// downloads and reads one replay; China-region hosts often time out, Valve serves the same file on replayNNN.valve.net
fn fetch_read(url: &str) -> Result<replay::ReplayOut, String> {
    let alt = url.replace(".dota2.com.cn/", ".valve.net/");
    let raw = download(url).or_else(|e| if alt != url { download(&alt) } else { Err(e) })?;
    replay::read(&raw)
}

// ---------- done list: match ids already tried, by anyone ----------
/// cloud/seed: replays read before the cloud reader existed (by the advisor on the project owner's PC), kept in the repository
fn seed_dir() -> PathBuf { PathBuf::from(arg("--seed").unwrap_or_else(|| "cloud/seed".into())) }
fn load_ids(p: &Path) -> HashSet<u64> { std::fs::read_to_string(p).unwrap_or_default().lines().filter_map(|l| l.trim().parse().ok()).collect() }
fn save_ids(p: &Path, ids: &HashSet<u64>, keep_above: u64) {
    let mut v: Vec<u64> = ids.iter().copied().filter(|i| *i > keep_above).collect(); v.sort();
    let s: String = v.iter().map(|i| format!("{}\n", i)).collect(); let _ = std::fs::write(p, s);
}
fn raw_get(repo: &str, path: &str) -> Option<String> {
    let r = ureq::get(&format!("https://raw.githubusercontent.com/{}/cloud-data/{}", repo, path)).set("User-Agent", UA).timeout(Duration::from_secs(60)).call().ok()?;
    let mut s = String::new(); std::io::Read::read_to_string(&mut std::io::Read::take(r.into_reader(), 200 << 20), &mut s).ok()?; Some(s)
}

struct Cand { id: u64, score: f64 }

fn rnd_seed() -> u64 { let mut s = now() ^ 0x9e3779b97f4a7c15 ^ (std::process::id() as u64) << 20; s ^= std::env::var("GITHUB_RUN_ID").ok().and_then(|x| x.parse().ok()).unwrap_or(0); s }
struct Rng(u64);
impl Rng { fn f(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % 1_000_000) as f64 / 1_000_000.0 } }

/// recent public event runs from OpenDota, in random slices of the last few days (replays stay on Valve's servers about a week)
fn candidates(od: &mut Od, state: &mut Value, done: &HashSet<u64>, rng: &mut Rng, slices: usize) -> Vec<Cand> {
    let hint = state["max_id"].as_u64().unwrap_or(9_148_000_000);
    let max = match od.sql(&format!("select max(match_id) m from public_matches where match_id > {}", hint.saturating_sub(IDS_PER_DAY / 4))) {
        Ok(r) => r.first().and_then(|x| x["m"].as_u64().or_else(|| x["m"].as_str().and_then(|s| s.parse().ok()))).unwrap_or(hint),
        Err(e) => { log(&format!("newest match lookup failed: {}", e)); hint }
    };
    state["max_id"] = json!(max);
    // from about 4 days back up to an hour ago (OpenDota needs a little time to take matches in)
    let (lo, hi) = (max.saturating_sub(4 * IDS_PER_DAY), max.saturating_sub(IDS_PER_DAY / 24));
    let mut out = Vec::new(); let mut seen = HashSet::new();
    for k in 0..slices {
        let a = lo + ((hi - lo - 60_000) as f64 * rng.f()) as u64;
        // most slices look for long wins (harder difficulties: from Harlequin on, the final boss has a second phase)
        let extra = if k % 3 == 2 { "duration >= 1500" } else { "radiant_win and duration >= 2300" };
        let q = format!("select match_id, start_time, duration, radiant_win, radiant_team, dire_team from public_matches where match_id between {} and {} and game_mode = 19 and lobby_type = 12 and {} limit 1500", a, a + 60_000, extra);
        match od.sql(&q) {
            Ok(rows) => {
                let n0 = out.len();
                for r in rows {
                    let Some(id) = r["match_id"].as_u64().or_else(|| r["match_id"].as_str().and_then(|s| s.parse().ok())) else { continue };
                    if done.contains(&id) || !seen.insert(id) || !event_row(&r) { continue; }
                    let dur = r["duration"].as_f64().unwrap_or(0.0); let win = r["radiant_win"].as_bool().unwrap_or(false);
                    let hard = if win { 1.0 + ((dur - 2300.0) / 700.0).clamp(0.0, 1.0) } else { 1.0 };
                    out.push(Cand { id, score: hard + if win { 0.5 } else { 0.0 } + 1.2 * rng.f() });
                }
                log(&format!("slice {}-{} ({}): {} new runs", a, a + 60_000, extra, out.len() - n0));
            }
            Err(e) => log(&format!("slice query failed: {}", e)),
        }
        if od.left.map(|l| l < 100).unwrap_or(false) { break; }
    }
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// `run --data DIR --minutes N [--repo owner/name]`
fn run() {
    let data = PathBuf::from(arg("--data").unwrap_or_else(|| "cloud-data".into()));
    let minutes: u64 = arg("--minutes").and_then(|s| s.parse().ok()).unwrap_or(60);
    let repo = arg("--repo").unwrap_or_else(|| UPSTREAM.into());
    let floor: i64 = arg("--keep").and_then(|s| s.parse().ok()).unwrap_or(50);
    let end = Instant::now() + Duration::from_secs(minutes * 60);
    let _ = std::fs::create_dir_all(data.join("replays"));
    let sp = data.join("state.json");
    let mut state: Value = std::fs::read_to_string(&sp).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let mut done = load_ids(&data.join("done.txt"));
    for f in jsonl_files(&data.join("replays")).into_iter().chain(jsonl_files(&seed_dir())) { for v in read_lines(&f) { if let Some(id) = v["id"].as_u64() { done.insert(id); } } }
    // a fork skips what the main project already tried
    if repo != UPSTREAM { if let Some(t) = raw_get(UPSTREAM, "done.txt") { let n = done.len(); done.extend(t.lines().filter_map(|l| l.trim().parse::<u64>().ok())); log(&format!("main project's done list: {} ids", done.len() - n)); } }
    let mut od = Od::new();
    let mut rng = Rng(rnd_seed());
    let day = day_of(now());
    let out_file = data.join("replays").join(format!("rp_{}.jsonl", day));

    // replay downloads and reads run beside the OpenDota lookups, a few at a time
    let (job_tx, job_rx) = mpsc::channel::<(String, Value)>();
    let job_rx = Arc::new(Mutex::new(job_rx));
    let (res_tx, res_rx) = mpsc::channel::<(u64, Result<Value, String>)>();
    let mut workers = Vec::new();
    for _ in 0..4 {
        let rx = job_rx.clone(); let tx = res_tx.clone();
        workers.push(std::thread::spawn(move || loop {
            let job = { let g = rx.lock().unwrap(); g.recv() };
            let Ok((url, run)) = job else { break };
            let id = run["id"].as_u64().unwrap_or(0);
            let r = fetch_read(&url).and_then(|o| if o.diff > 0 { Ok(line(&run, &o)) } else { Err("not an event run".into()) });
            let _ = tx.send((id, r));
        }));
    }
    drop(res_tx);
    let (mut looked, mut linked, mut read, mut failed) = (0u64, 0u64, 0u64, 0u64);
    let mut inflight = 0usize;
    let take = |res: (u64, Result<Value, String>), read: &mut u64, failed: &mut u64| {
        match res.1 { Ok(l) => { append(&out_file, &l); *read += 1; } Err(e) => { *failed += 1; log(&format!("match {}: {}", res.0, e)); } }
    };
    // re-reads first: replays older than about two weeks are gone from Valve's servers
    reread(&mut od, &data, arg("--reread").and_then(|s| s.parse().ok()).unwrap_or(120));
    backfill(&mut od, &data, arg("--backfill").and_then(|s| s.parse().ok()).unwrap_or(250));
    let mut queue: Vec<Cand> = Vec::new();
    let mut refills = 0;
    'outer: while Instant::now() < end {
        while let Ok(r) = res_rx.try_recv() { inflight -= 1; take(r, &mut read, &mut failed); }
        if od.left.map(|l| l < floor).unwrap_or(false) { log(&format!("OpenDota allowance left today: {}, stopping", od.left.unwrap_or(0))); break; }
        if queue.is_empty() {
            if refills >= 6 { log("no more candidates this run"); break; }
            refills += 1;
            queue = candidates(&mut od, &mut state, &done, &mut rng, 8); queue.reverse();
            if queue.is_empty() { continue; }
        }
        // don't let downloads pile up far behind the lookups
        while inflight >= 12 { match res_rx.recv_timeout(Duration::from_secs(5)) { Ok(r) => { inflight -= 1; take(r, &mut read, &mut failed); } Err(_) => if Instant::now() >= end { break 'outer; } } }
        let Some(c) = queue.pop() else { continue };
        if !done.insert(c.id) { continue; }
        looked += 1;
        match od.get(&format!("/matches/{}", c.id)) {
            Ok(m) => {
                if let Some(url) = m["replay_url"].as_str().filter(|u| u.starts_with("http://replay") || u.starts_with("https://replay")) {
                    linked += 1; inflight += 1;
                    let _ = job_tx.send((url.to_string(), run_of(&m)));
                }
            }
            Err(e) => { log(&format!("match {}: {}", c.id, e)); done.remove(&c.id); if e.contains("429") { std::thread::sleep(Duration::from_secs(60)); } }
        }
        if looked % 100 == 0 { log(&format!("looked up {}, with a replay link {}, read {}, failed {}, OpenDota calls {}, left today {:?}", looked, linked, read, failed, od.calls, od.left)); }
    }
    drop(job_tx);
    // finish the downloads already started (a few minutes at most)
    while inflight > 0 { match res_rx.recv_timeout(Duration::from_secs(400)) { Ok(r) => { inflight -= 1; take(r, &mut read, &mut failed); } Err(_) => break } }
    for w in workers { let _ = w.join(); }
    let keep_above = state["max_id"].as_u64().unwrap_or(0).saturating_sub(15 * IDS_PER_DAY);
    save_ids(&data.join("done.txt"), &done, keep_above);
    let runs = state["runs"].as_array().cloned().unwrap_or_default();
    let mut runs: Vec<Value> = runs.into_iter().rev().take(60).collect::<Vec<_>>().into_iter().rev().collect();
    runs.push(json!({"t": now(), "looked": looked, "linked": linked, "read": read, "failed": failed, "calls": od.calls, "left": od.left}));
    state["runs"] = json!(runs);
    let _ = std::fs::write(&sp, serde_json::to_string_pretty(&state).unwrap_or_default());
    write_recent(&data);
    log(&format!("done: looked up {}, with a replay link {}, read {}, failed {}, OpenDota calls {}", looked, linked, read, failed, od.calls));
}

/// raw player numbers for results read before they were kept: up to `n` OpenDota calls a run, newest matches first.
/// Kept in raw/stats.jsonl (one line per match: id and per hero the numbers) and added to the lines when publishing.
fn backfill(od: &mut Od, data: &Path, n: u64) {
    if n == 0 { return; }
    let rp = data.join("raw").join("stats.jsonl");
    let mut have: HashSet<u64> = read_lines(&rp).iter().filter_map(|v| v["id"].as_u64()).collect();
    let mut need: Vec<u64> = Vec::new();
    for d in ["replays", "merged"] { for f in jsonl_files(&data.join(d)) { for v in read_lines(&f) { if !has_raw(&v) { if let Some(id) = v["id"].as_u64() { need.push(id); } } } } }
    for f in jsonl_files(&seed_dir()) { for v in read_lines(&f) { if !has_raw(&v) { if let Some(id) = v["id"].as_u64() { need.push(id); } } } }
    need.sort(); need.dedup(); need.retain(|id| !have.contains(id)); need.reverse();
    let (mut got, mut calls) = (0, 0);
    for id in need.iter().copied() {
        if calls >= n || od.left.map(|l| l < 300).unwrap_or(false) { break; }
        calls += 1;
        match od.get(&format!("/matches/{}", id)) {
            Ok(m) => { let r = run_of(&m); if r["p"].as_array().map(|a| !a.is_empty()).unwrap_or(false) { append(&rp, &json!({"id": id, "p": r["p"]})); have.insert(id); got += 1; } }
            Err(e) => { log(&format!("backfill {}: {}", id, e)); if e.contains("429") { break; } }
        }
    }
    log(&format!("raw player numbers: {} matches added, {} still to do", got, need.len() as u64 - got));
}

/// monster damage, boss-round damage and round times for results read before the reader kept them: reads those replays
/// again, newest first (Valve keeps replays about two weeks), up to `n` a run. Kept in raw/md.jsonl, added when publishing.
fn has_md(l: &Value) -> bool { !l["rt"].is_null() }
fn reread(od: &mut Od, data: &Path, n: u64) {
    if n == 0 { return; }
    let rp = data.join("raw").join("md.jsonl");
    let mut have: HashSet<u64> = read_lines(&rp).iter().filter_map(|v| v["id"].as_u64()).collect();
    let cut = now().saturating_sub(13 * 86400);
    let mut need: Vec<u64> = Vec::new();
    let mut add = |v: &Value| { if !has_md(v) && v["t"].as_u64().unwrap_or(0) >= cut { if let Some(id) = v["id"].as_u64() { need.push(id); } } };
    for d in ["replays", "merged"] { for f in jsonl_files(&data.join(d)) { for v in read_lines(&f) { add(&v); } } }
    for f in jsonl_files(&seed_dir()) { for v in read_lines(&f) { add(&v); } }
    need.sort(); need.dedup(); need.retain(|id| !have.contains(id)); need.reverse();
    let (mut got, mut tries) = (0u64, 0u64);
    let started = Instant::now();
    for id in need.iter().copied() {
        if tries >= n || started.elapsed() > Duration::from_secs(25 * 60) || od.left.map(|l| l < 300).unwrap_or(false) { break; }
        tries += 1;
        let m = match od.get(&format!("/matches/{}", id)) { Ok(m) => m, Err(e) => { if e.contains("429") { break; } continue; } };
        let Some(url) = m["replay_url"].as_str().filter(|u| u.starts_with("http://replay") || u.starts_with("https://replay")) else {
            append(&rp, &json!({"id": id, "gone": true})); have.insert(id); continue };
        match fetch_read(url) {
            Ok(o) => {
                let ps: Vec<Value> = o.players.iter().filter(|p| p.hero > 0).map(|p| json!({"h": p.hero, "md": p.md, "bd": p.bd})).collect();
                append(&rp, &json!({"id": id, "rt": o.rt, "p": ps})); have.insert(id); got += 1;
            }
            Err(e) => { if e.contains("404") || e.contains("410") { append(&rp, &json!({"id": id, "gone": true})); have.insert(id); } else { log(&format!("re-read {}: {}", id, e)); } }
        }
    }
    log(&format!("monster damage re-read: {} replays added, {} tried, {} still to do", got, tries, need.len() as u64 - tries.min(need.len() as u64)));
}

/// recent.jsonl: this copy's own results from the last 10 days, for the main project to merge
fn write_recent(data: &Path) {
    let cut = now().saturating_sub(10 * 86400);
    let mut s = String::new();
    for f in jsonl_files(&data.join("replays")) { for v in read_lines(&f) { if v["t"].as_u64().unwrap_or(0) >= cut { s.push_str(&v.to_string()); s.push('\n'); } } }
    let _ = std::fs::write(data.join("recent.jsonl"), s);
}

// ---------- merge: results from forks, checked ----------
fn names(path: &Path, prefix: &str) -> HashSet<String> {
    let v: Value = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!([]));
    v.as_array().map(|a| a.iter().filter_map(|x| x["id"].as_str()).map(|s| s.trim_start_matches(prefix).to_string()).collect()).unwrap_or_default()
}
fn ok_name(s: &str) -> bool { !s.is_empty() && s.len() <= 160 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') }

/// shape and names of a contributed line; the result and length are replaced by OpenDota's own later
fn sane(l: &Value, souv: &HashSet<String>, aug: &HashSet<String>) -> Result<(), String> {
    let d = l["diff"].as_i64().unwrap_or(0); if !(1..=40).contains(&d) { return Err("difficulty".into()); }
    let r = l["round"].as_i64().unwrap_or(-1); if !(0..=30).contains(&r) { return Err("round".into()); }
    let ps = l["p"].as_array().ok_or("players")?;
    if ps.is_empty() || ps.len() > 4 { return Err("player count".into()); }
    let (mut known, mut all) = (0, 0);
    for p in ps {
        if !POOL.contains(&p["h"].as_i64().unwrap_or(0)) { return Err("hero".into()); }
        for k in ["md", "bd"] { if p[k].as_f64().map(|x| !(0.0..=5e7).contains(&x)).unwrap_or(false) { return Err("monster damage".into()); } }
        let y = p["y"].as_f64().unwrap_or(-1.0); if !(0.0..=1.0).contains(&y) { return Err("result".into()); }
        let s = p["s"].as_array().ok_or("souvenirs")?; if s.len() > 16 { return Err("too many souvenirs".into()); }
        for x in s { let x = x.as_str().ok_or("souvenir")?; if !ok_name(x) { return Err("souvenir name".into()); } all += 1; if souv.contains(x) { known += 1; } }
        let a = p["a"].as_object().ok_or("augments")?; if a.len() > 60 { return Err("too many augments".into()); }
        for (k, n) in a { if !ok_name(k) || n.as_u64().map(|n| n == 0 || n > 40).unwrap_or(true) { return Err("augment".into()); } all += 1; if aug.contains(k) { known += 1; } }
        let i = p["i"].as_object().ok_or("items")?; if i.len() > 20 { return Err("too many items".into()); }
        for (k, v) in i { if !ok_name(k) { return Err("item name".into()); } for x in v.as_array().ok_or("item augments")? { if !x.as_str().map(ok_name).unwrap_or(false) { return Err("item augment".into()); } } }
    }
    // the event data may lag a new patch a little, but most names must be known ones
    if all > 0 && (known as f64) < 0.75 * all as f64 { return Err(format!("unknown names ({} of {} known)", known, all)); }
    Ok(())
}

/// same replay read twice? (the difficulty, the heroes and each hero's souvenirs must match)
fn same_read(a: &Value, b: &Value) -> bool {
    if a["diff"] != b["diff"] { return false; }
    let key = |l: &Value| -> Vec<(i64, Vec<String>)> { let mut v: Vec<(i64, Vec<String>)> = l["p"].as_array().into_iter().flatten().map(|p| {
        let mut s: Vec<String> = p["s"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(); s.sort(); (p["h"].as_i64().unwrap_or(0), s) }).collect(); v.sort(); v };
    key(a) == key(b)
}

/// `merge --data DIR --forks forks.txt --event-data data`
fn merge() {
    let data = PathBuf::from(arg("--data").unwrap_or_else(|| "cloud-data".into()));
    let ev = PathBuf::from(arg("--event-data").unwrap_or_else(|| "data".into()));
    let forks: Vec<String> = std::fs::read_to_string(arg("--forks").unwrap_or_else(|| "forks.txt".into())).unwrap_or_default().lines().map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && l.split('/').count() == 2 && l.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))).collect();
    let souv = names(&ev.join("souvenirs.json"), "item_dark_carnival_relic_");
    let aug = names(&ev.join("affixes.json"), "item_dark_carnival_affix_");
    let blocked = load_lines_set(&data.join("blocked.txt"));
    let fp = data.join("forks.json");
    let mut fs: Map<String, Value> = std::fs::read_to_string(&fp).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut have: HashSet<u64> = HashSet::new();
    for d in ["replays", "merged"] { for f in jsonl_files(&data.join(d)) { for v in read_lines(&f) { if let Some(id) = v["id"].as_u64() { have.insert(id); } } } }
    for f in jsonl_files(&seed_dir()) { for v in read_lines(&f) { if let Some(id) = v["id"].as_u64() { have.insert(id); } } }
    let mut done = load_ids(&data.join("done.txt"));
    let mut od = Od::new(); let mut rng = Rng(rnd_seed());
    let day = day_of(now());
    for fork in forks {
        if blocked.contains(&fork) { continue; }
        let Some(t) = raw_get(&fork, "recent.jsonl") else { continue };
        let st = fs.entry(fork.clone()).or_insert(json!({"accepted": 0, "checked": 0, "failed": 0}));
        let mut lines: Vec<Value> = t.lines().take(20_000).filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["id"].as_u64().map(|id| !have.contains(&id)).unwrap_or(false)).collect();
        let total = lines.len();
        let mut why: HashMap<String, u32> = HashMap::new();
        lines.retain(|l| match sane(l, &souv, &aug) { Ok(()) => true, Err(e) => { *why.entry(e).or_default() += 1; false } });
        if lines.is_empty() { if total > 0 { log(&format!("{}: {} new lines, none usable {:?}", fork, total, why)); } continue; }
        // OpenDota's own record of each match: it must be a real event run with the same heroes; result and length come from it
        let mut real: HashMap<u64, Value> = HashMap::new();
        for chunk in lines.chunks(400) {
            let ids: Vec<String> = chunk.iter().filter_map(|l| l["id"].as_u64()).map(|i| i.to_string()).collect();
            match od.sql(&format!("select match_id, start_time, duration, radiant_win, radiant_team, dire_team, game_mode, lobby_type from public_matches where match_id in ({})", ids.join(","))) {
                Ok(rows) => for r in rows { if r["game_mode"].as_i64() == Some(19) && r["lobby_type"].as_i64() == Some(12) && event_row(&r) { if let Some(id) = r["match_id"].as_u64().or_else(|| r["match_id"].as_str().and_then(|s| s.parse().ok())) { real.insert(id, r); } } },
                Err(e) => { log(&format!("{}: match check failed ({}), trying next time", fork, e)); }
            }
        }
        lines.retain_mut(|l| {
            let Some(r) = l["id"].as_u64().and_then(|id| real.get(&id)) else { *why.entry("not a public event run".into()).or_default() += 1; return false };
            let mut a: Vec<i64> = r["radiant_team"].as_array().into_iter().flatten().filter_map(|x| x.as_i64()).collect(); a.sort();
            let mut b: Vec<i64> = l["p"].as_array().into_iter().flatten().filter_map(|p| p["h"].as_i64()).collect(); b.sort();
            if a != b { *why.entry("heroes differ".into()).or_default() += 1; return false; }
            let win = r["radiant_win"].as_bool().unwrap_or(false);
            l["t"] = r["start_time"].clone(); l["dur"] = r["duration"].clone(); l["win"] = json!(win);
            // a player's own result stays within what the advisor's rule allows for a win or a loss
            if let Some(ps) = l["p"].as_array_mut() { for p in ps { let y = p["y"].as_f64().unwrap_or(0.0); p["y"] = json!(if win { y.clamp(0.6, 1.0) } else { y.clamp(0.0, 0.3) }); } }
            true
        });
        if lines.is_empty() { log(&format!("{}: {} new lines, none usable {:?}", fork, total, why)); continue; }
        // spot check: read a few of its replays again here; one wrong read and the fork's results are no longer taken
        let checks = if st["checked"].as_u64().unwrap_or(0) < 5 { 3 } else { 1 };
        let mut bad = false; let mut checked = 0;
        let mut order: Vec<usize> = (0..lines.len()).collect();
        for i in (1..order.len()).rev() { let j = (rng.f() * (i + 1) as f64) as usize % (i + 1); order.swap(i, j); }
        for &i in order.iter().take(12) {
            if checked >= checks { break; }
            let id = lines[i]["id"].as_u64().unwrap_or(0);
            let Ok(m) = od.get(&format!("/matches/{}", id)) else { continue };
            let Some(url) = m["replay_url"].as_str().filter(|u| u.starts_with("http://replay") || u.starts_with("https://replay")) else { continue };
            match fetch_read(url) {
                Ok(o) => { checked += 1; let mine = line(&run_of(&m), &o); if !same_read(&mine, &lines[i]) { bad = true; log(&format!("{}: match {} reads differently here", fork, id)); break; } lines[i] = mine; }
                Err(e) => log(&format!("{}: spot check {} failed to download ({})", fork, id, e)),
            }
        }
        st["checked"] = json!(st["checked"].as_u64().unwrap_or(0) + checked);
        if bad {
            st["failed"] = json!(st["failed"].as_u64().unwrap_or(0) + 1);
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(data.join("blocked.txt")).unwrap(); let _ = writeln!(f, "{}", fork);
            continue;
        }
        // a new contributor's lines wait until at least one of their replays was read again and matched
        if st["checked"].as_u64().unwrap_or(0) == 0 { log(&format!("{}: {} lines wait for a spot check", fork, lines.len())); continue; }
        let owner = fork.split('/').next().unwrap_or("").to_string();
        let out = data.join("merged").join(format!("fork_{}.jsonl", day));
        for l in &mut lines { l["src"] = json!(format!("fork:{}", owner)); append(&out, l); if let Some(id) = l["id"].as_u64() { have.insert(id); done.insert(id); } }
        st["accepted"] = json!(st["accepted"].as_u64().unwrap_or(0) + lines.len() as u64);
        log(&format!("{}: took {} of {} new lines (dropped {:?})", fork, lines.len(), total, why));
    }
    let _ = std::fs::write(&fp, serde_json::to_string_pretty(&Value::Object(fs)).unwrap_or_default());
    let keep_above = done.iter().max().copied().unwrap_or(0).saturating_sub(15 * IDS_PER_DAY);
    save_ids(&data.join("done.txt"), &done, keep_above);
}
fn load_lines_set(p: &Path) -> HashSet<String> { std::fs::read_to_string(p).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect() }

// ---------- publish: every result in one file, and the advisor's replay stats ----------
fn diff_weight(d: i64) -> f64 { 0.5 + 0.4 * (d.clamp(1, 7) as f64) }
#[derive(Default)]
struct Agg { item: HashMap<(i64, String), [f64; 6]>, n: u64, diff: HashMap<i64, (u64, u64)>, heroes: HashMap<i64, (f64, f64, u64)>, souv: HashMap<(i64, String), (f64, f64, u64)>, aug: HashMap<(i64, String), (f64, f64, u64)> }
fn agg_add(a: &mut Agg, l: &Value) {
    let d = l["diff"].as_i64().unwrap_or(0); if d <= 0 { return; }
    let win = l["win"].as_bool().unwrap_or(false);
    a.n += 1; let e = a.diff.entry(d).or_default(); e.0 += 1; if win { e.1 += 1; }
    if l["dur"].as_u64().unwrap_or(0) < 1200 { return; }
    let w = diff_weight(d);
    for p in l["p"].as_array().into_iter().flatten() {
        let h = p["h"].as_i64().unwrap_or(0); let y = p["y"].as_f64().unwrap_or(0.0);
        let e = a.heroes.entry(h).or_default(); e.0 += w; e.1 += w * y; e.2 += 1;
        let mut seen = HashSet::new();
        for s in p["s"].as_array().into_iter().flatten().filter_map(|s| s.as_str()) {
            if !seen.insert(s) { continue; }
            let e = a.souv.entry((h, s.to_string())).or_default(); e.0 += w; e.1 += w * y; e.2 += 1;
        }
        if let Some(m) = p["i"].as_object() { for (k, v) in m {
            let bare = v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).all(|x| x.starts_with("eldritch"))).unwrap_or(true);
            let e = a.item.entry((h, k.clone())).or_default(); e[0] += w; e[1] += w * y; e[2] += 1.0;
            if bare { e[3] += w; e[4] += w * y; e[5] += 1.0; } } }
        if let Some(m) = p["a"].as_object() { for k in m.keys() { let e = a.aug.entry((h, k.clone())).or_default(); e.0 += w; e.1 += w * y; e.2 += 1; } }
    }
}
fn r1(x: f64) -> f64 { (x * 10.0).round() / 10.0 }
fn agg_json(a: &Agg, ids: &Value) -> Value {
    let mut heroes = Map::new();
    for (h, (wn, wy, g)) in &a.heroes {
        let Some(hn) = ids["heroes"][h.to_string()].as_str() else { continue };
        let pick = |m: &HashMap<(i64, String), (f64, f64, u64)>, pre: &str| -> Map<String, Value> {
            m.iter().filter(|((hh, _), v)| hh == h && v.2 >= 5).map(|((_, k), v)| (format!("{}{}", pre, k), json!([r1(v.0), r1(v.1), v.2]))).collect() };
        let items: Map<String, Value> = a.item.iter().filter(|((hh, _), v)| hh == h && v[2] >= 5.0).map(|((_, k), v)| (k.clone(), json!([r1(v[0]), r1(v[1]), v[2], r1(v[3]), r1(v[4]), v[5]]))).collect();
        heroes.insert(hn.into(), json!({"wn": r1(*wn), "wy": r1(*wy), "g": g, "souv": pick(&a.souv, "item_dark_carnival_relic_"), "aug": pick(&a.aug, "item_dark_carnival_affix_"), "items": items}));
    }
    let diff: Map<String, Value> = a.diff.iter().map(|(d, (g, w))| (d.to_string(), json!([g, w]))).collect();
    json!({"v": 1, "replays": a.n, "updated": day_of(now()), "diff": diff, "heroes": heroes})
}

/// `publish --data DIR --event-data data --out DIR/pub`
fn publish() {
    let data = PathBuf::from(arg("--data").unwrap_or_else(|| "cloud-data".into()));
    let ev = PathBuf::from(arg("--event-data").unwrap_or_else(|| "data".into()));
    let out = PathBuf::from(arg("--out").unwrap_or_else(|| data.join("pub").display().to_string()));
    let _ = std::fs::create_dir_all(&out);
    let ids: Value = std::fs::read_to_string(ev.join("dota_ids.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let blocked: HashSet<String> = load_lines_set(&data.join("blocked.txt")).into_iter().map(|f| format!("fork:{}", f.split('/').next().unwrap_or(""))).collect();
    let mdr: HashMap<u64, Value> = read_lines(&data.join("raw").join("md.jsonl")).into_iter().filter_map(|v| Some((v["id"].as_u64()?, v))).collect();
    let raw: HashMap<u64, Value> = read_lines(&data.join("raw").join("stats.jsonl")).into_iter().filter_map(|v| Some((v["id"].as_u64()?, v))).collect();
    let mut seen = HashSet::new(); let mut all = String::new(); let mut a = Agg::default();
    let mut by_day: std::collections::BTreeMap<String, (u64, u64)> = Default::default();
    for d in ["replays", "merged", "seed"] { for f in if d == "seed" { jsonl_files(&seed_dir()) } else { jsonl_files(&data.join(d)) } { for v in read_lines(&f) {
        let Some(id) = v["id"].as_u64() else { continue };
        if v["src"].as_str().map(|s| blocked.contains(s)).unwrap_or(false) || !seen.insert(id) { continue; }
        let mut v = v; if !has_raw(&v) { if let Some(r) = raw.get(&id) { put_raw(&mut v, r); } }
        if !has_md(&v) { if let Some(r) = mdr.get(&id).filter(|r| !r["rt"].is_null()) { v["rt"] = r["rt"].clone();
            if let Some(ps) = v["p"].as_array_mut() { for p in ps { if let Some(q) = r["p"].as_array().and_then(|a| a.iter().find(|q| q["h"] == p["h"])) { p["md"] = q["md"].clone(); p["bd"] = q["bd"].clone(); } } } } }
        agg_add(&mut a, &v); all.push_str(&v.to_string()); all.push('\n');
        let e = by_day.entry(day_of(v["t"].as_u64().unwrap_or(0))).or_default(); if d == "merged" { e.1 += 1 } else { e.0 += 1 }
    } } }
    let _ = std::fs::write(out.join("replays.jsonl"), &all);
    let _ = std::fs::write(out.join("replay_stats.json"), agg_json(&a, &ids).to_string());
    let forks: Value = std::fs::read_to_string(data.join("forks.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let helpers = forks.as_object().map(|m| m.values().filter(|v| v["accepted"].as_u64().unwrap_or(0) > 0).count()).unwrap_or(0);
    let days: Map<String, Value> = by_day.iter().rev().take(30).map(|(k, (m, f))| (k.clone(), json!({"main": m, "forks": f}))).collect();
    let _ = std::fs::write(out.join("status.json"), serde_json::to_string_pretty(&json!({"updated": now(), "replays": a.n, "helpers": helpers, "by_match_day": days})).unwrap_or_default());
    log(&format!("published {} replays ({} helpers)", a.n, helpers));
}

/// `read FILE...`: reads local replay files and prints what it finds (for checking the reader)
fn read_files() {
    for p in std::env::args().skip(2) {
        let t = Instant::now();
        match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|raw| replay::read(&raw)) {
            Ok(o) => log(&(format!("{}: difficulty {} round {} winner {} {} s, {} players, read in {:.1} s", p, o.diff, o.round, o.winner, o.dur, o.players.len(), t.elapsed().as_secs_f64()) + &format!(", monster damage {:?}, rounds {:?}", o.players.iter().map(|p| (p.hero, p.md, p.bd)).collect::<Vec<_>>(), o.rt))),
            Err(e) => log(&format!("{}: {}", p, e)),
        }
    }
}

/// `check FILE --event-data data`: runs the merge checks on a results file and prints what would be dropped
fn check_file() {
    let ev = PathBuf::from(arg("--event-data").unwrap_or_else(|| "data".into()));
    let souv = names(&ev.join("souvenirs.json"), "item_dark_carnival_relic_");
    let aug = names(&ev.join("affixes.json"), "item_dark_carnival_affix_");
    let mut why: HashMap<String, u32> = HashMap::new(); let mut ok = 0;
    for v in read_lines(Path::new(&std::env::args().nth(2).unwrap_or_default())) { match sane(&v, &souv, &aug) { Ok(()) => ok += 1, Err(e) => *why.entry(e).or_default() += 1 } }
    log(&format!("{} lines pass, dropped {:?}", ok, why));
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("run") => run(),
        Some("merge") => merge(),
        Some("publish") => publish(),
        Some("read") => read_files(),
        Some("check") => check_file(),
        _ => eprintln!("usage: mom-cloud run|merge|publish|read  (see the top of cloud/src/main.rs)"),
    }
}
