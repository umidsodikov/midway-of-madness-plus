// v33: replay reader. Steam's match data has no difficulty, souvenirs or augments, but each run's replay does.
// For runs the Steam collector found, it asks OpenDota (public API, no key) to fetch the replay link from Valve,
// downloads the replay from Valve's replay servers into memory, reads the last moment of the run (see replay.rs)
// and keeps only: difficulty, round reached, and per player the hero, souvenirs and socketed augments.
// Player names and Steam ids in the replay are never read. Nothing is saved but those results:
//   data/replays/rp_YYYY-MM-DD.jsonl   one line per replay read
//   data/replays/done.txt              match ids already tried
//   data/replay_stats.json             per hero: souvenir and augment results, weighted by difficulty and by how
//                                      each player did; and win rate per difficulty
// Harder and well-played runs are picked first (long wins with many deaths), with some random runs mixed in so
// lower difficulties are seen too. At most 200 replays a day (1000 with your own OpenDota key; Settings can change it) (~27 MB each), and it pauses while Dota is in front.
use crate::log;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const OD: &str = "https://api.opendota.com/api";
/// v33: your own OpenDota API key in data/opendota_key.txt lifts the free daily allowance (paid per call). Read from
/// the file only, never logged, sent only to api.opendota.com.
fn od_key() -> Option<String> {
    let k = std::fs::read_to_string(crate::data_dir().join("opendota_key.txt")).ok()?.trim().to_string();
    if k.len() >= 16 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { Some(k) } else { None }
}
fn od_url(path: &str) -> String { match od_key() { Some(k) => format!("{}{}?api_key={}", OD, path, k), None => format!("{}{}", OD, path) } }
/// replays a day: the Settings number, else 200 without a key and 1000 with one
// v38.1: OpenDota counts a replay request as 10 calls.
// So without a key the reader never requests: it looks matches up (1 call each) and reads the ones whose replay link
// OpenDota already has (about 1 in 7). A reserve stays for My stats; see od_low()
const REQ_COST: u64 = 10;
const LOOK: u32 = 99;
fn day_cap() -> u64 { match crate::config::num("replay_daily") { 0 => if od_key().is_some() { 1000 } else { 500 }, n => if od_key().is_some() { n } else { n.min(1000) } } }
/// OpenDota calls the reader made today: (requests, checks)
static CALLS: Mutex<(u64, u64)> = Mutex::new((0, 0));
fn cost((a, b): (u64, u64)) -> u64 { a * REQ_COST + b }
fn calls() -> (u64, u64) { *CALLS.lock().unwrap_or_else(|e| e.into_inner()) }
fn call_add(req: bool) { let mut g = CALLS.lock().unwrap_or_else(|e| e.into_inner()); if req { g.0 += 1 } else { g.1 += 1 } }

#[derive(Default)]
struct Status { on: bool, today: u64, total: u64, pending: usize, err: String, cap: u64, key: bool, local: u64, local_dir: String, local_last: String }
static ST: Mutex<Option<Status>> = Mutex::new(None);
fn with<R>(f: impl FnOnce(&mut Status) -> R) -> R { let mut g = ST.lock().unwrap_or_else(|e| e.into_inner()); f(g.get_or_insert_with(Status::default)) }
pub fn summary() -> String { let n_calls = cost(calls()); let od_left = OD_LEFT.lock().unwrap_or_else(|e| e.into_inner()).map(|x| x.0); let (cn, ct) = cloud_info(); with(|s| json!({"on": s.on, "today": s.today, "total": s.total, "pending": s.pending, "err": s.err, "cap": s.cap, "key": s.key, "local": s.local, "localDir": s.local_dir, "localLast": s.local_last, "calls": n_calls, "odLeft": od_left, "cloud": cn, "cloudAt": ct}).to_string()) }
/// v39.1: replays in the cloud file and when it was downloaded (unix seconds), for the Settings and Data sources lines
static CLOUD_INFO: Mutex<Option<(u64, u64)>> = Mutex::new(None);
fn cloud_info() -> (u64, u64) {
    let mut g = CLOUD_INFO.lock().unwrap_or_else(|e| e.into_inner());
    *g.get_or_insert_with(|| { let p = dir().join("rp_cloud.jsonl");
        let at = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        let n = std::fs::read_to_string(&p).map(|t| t.lines().count() as u64).unwrap_or(0); (n, at) })
}

fn dir() -> std::path::PathBuf { let d = crate::data_dir().join("replays"); let _ = std::fs::create_dir_all(&d); d }

// OpenDota allows about 2,000 calls a day per address without a key, shared with My stats: leave a reserve
static OD_LEFT: Mutex<Option<(i64, Instant)>> = Mutex::new(None);
fn od_note(r: &ureq::Response) {
    if let Some(n) = r.header("X-Rate-Limit-Remaining-Day").and_then(|v| v.trim().parse::<i64>().ok()) { *OD_LEFT.lock().unwrap_or_else(|e| e.into_inner()) = Some((n, Instant::now())); }
}
/// true while OpenDota's daily allowance is nearly used up (checked again an hour after the last answer)
fn od_low() -> bool {
    od_key().is_none() && OD_LEFT.lock().unwrap_or_else(|e| e.into_inner()).map(|(n, t)| n < 500 && t.elapsed() < Duration::from_secs(3600)).unwrap_or(false)
}
fn get_json(url: &str) -> Result<Value, String> {
    call_add(false);
    match ureq::get(url).timeout(Duration::from_secs(40)).call() {
        Ok(r) => { od_note(&r); let t = r.into_string().map_err(|e| e.to_string())?; serde_json::from_str(&t).map_err(|e| e.to_string()) }
        Err(ureq::Error::Status(c, _)) => Err(format!("OpenDota said {}{}", c, if c == 400 || c == 401 || c == 403 { " (check data\\opendota_key.txt)" } else { "" })),
        Err(e) => Err(format!("network: {}", e.kind())),
    }
}
fn download(url: &str) -> Result<Vec<u8>, String> {
    let r = ureq::get(url).timeout(Duration::from_secs(300)).call().map_err(|e| format!("replay download: {}", e))?;
    let mut v = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(r.into_reader(), 150 << 20), &mut v).map_err(|e| e.to_string())?;
    Ok(v)
}

// ---- v39: the cloud reader ----
// A GitHub Actions job in the project's repository (cloud/src/main.rs) finds public event runs, reads their replays
// with this same reader and publishes the results every few hours, so nobody's PC has to download replays.
// The advisor fetches that file a few times a day into data/replays/rp_cloud.jsonl; your own results count first.
const CLOUD: &str = "https://raw.githubusercontent.com/umidsodikov/midway-of-madness-plus/cloud-data/pub/replays.jsonl.zst";
static CLOUD_NEW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn cloud_update() {
    let r = match ureq::get(CLOUD).set("User-Agent", "midway-of-madness-plus").timeout(Duration::from_secs(300)).call() {
        Ok(r) => r, Err(e) => { log(&format!("cloud replay data: {}", e)); return; }
    };
    let mut raw = Vec::new();
    if std::io::Read::read_to_end(&mut std::io::Read::take(r.into_reader(), 300 << 20), &mut raw).is_err() { return; }
    let mut text = Vec::new();
    let ok = ruzstd::decoding::StreamingDecoder::new(&raw[..]).map_err(|e| e.to_string()).and_then(|mut d| std::io::Read::read_to_end(&mut d, &mut text).map_err(|e| e.to_string()));
    if let Err(e) = ok { log(&format!("cloud replay data: could not unpack ({})", e)); return; }
    let text = String::from_utf8_lossy(&text);
    let mut keep = String::new(); let mut n = 0;
    for l in text.lines() { if serde_json::from_str::<Value>(l).ok().and_then(|v| v["id"].as_u64()).is_some() { keep.push_str(l); keep.push('\n'); n += 1; } }
    if n == 0 { return; }
    let tmp = dir().join("rp_cloud.tmp");
    if std::fs::write(&tmp, keep).is_ok() && std::fs::rename(&tmp, dir().join("rp_cloud.jsonl")).is_ok() {
        log(&format!("cloud replay data: {} replays", n));
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        *CLOUD_INFO.lock().unwrap_or_else(|e| e.into_inner()) = Some((n, at));
        CLOUD_NEW.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// difficulty weight: Clown 0.9 ... Puppet King 2.5, Insanity and up 2.9-3.3
pub fn diff_weight(d: i64) -> f64 { 0.5 + 0.4 * (d.clamp(1, 7) as f64) }

struct Cand { id: u64, score: f64, run: Value }

/// runs the collector kept in the last 3 days that were not tried yet, best first
fn candidates(done: &HashSet<u64>) -> Vec<Cand> {
    let mut files: Vec<_> = std::fs::read_dir(crate::data_dir().join("runs")).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("runs_") && n.ends_with(".jsonl")).unwrap_or(false)).collect()).unwrap_or_default();
    files.sort(); let files: Vec<_> = files.into_iter().rev().take(3).collect();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut seed = now ^ 0x9e3779b97f4a7c15;
    let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % 10_000) as f64 / 10_000.0 };
    let mut out = Vec::new();
    for f in files {
        let Ok(t) = std::fs::read_to_string(&f) else { continue };
        for l in t.lines() {
            let Ok(c) = serde_json::from_str::<Value>(l) else { continue };
            let (Some(id), Some(st)) = (c["id"].as_u64(), c["t"].as_u64()) else { continue };
            // replays stay on Valve's servers for about a week; skip runs older than 5 days and very short ones
            if done.contains(&id) || now.saturating_sub(st) > 5 * 86400 || c["dur"].as_u64().unwrap_or(0) < 1200 { continue; }
            let (hard, _) = crate::collector::perf(&c);
            let score = hard + if c["win"].as_bool().unwrap_or(false) { 0.5 } else { 0.0 } + 1.2 * rnd();
            out.push(Cand { id, score, run: c });
        }
    }
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(400);
    out
}

fn done_load() -> HashSet<u64> {
    std::fs::read_to_string(dir().join("done.txt")).unwrap_or_default().lines().filter_map(|l| l.trim().parse().ok()).collect()
}
fn done_add(id: u64) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir().join("done.txt")) { let _ = writeln!(f, "{}", id); }
}

/// one replay read, joined with its run line (for the result and how each player did)
fn line(run: &Value, r: &crate::replay::ReplayOut) -> Value {
    let (_, ys) = crate::collector::perf(run);
    let ps: Vec<Value> = r.players.iter().filter(|p| p.hero > 0).map(|p| {
        let pos = run["p"].as_array().and_then(|a| a.iter().position(|q| q["h"].as_i64() == Some(p.hero)));
        let y = pos.and_then(|i| ys.get(i).copied()).unwrap_or(0.0);
        let mut augs = Map::new();
        for (n, _) in &p.augs { let k = n.trim_start_matches("item_dark_carnival_affix_"); let e = augs.entry(k.to_string()).or_insert(json!(0)); *e = json!(e.as_u64().unwrap_or(0) + 1); }
        let souvs: Vec<String> = p.souvs.iter().map(|s| s.trim_start_matches("item_dark_carnival_relic_").to_string()).collect();
        // v34: each item with the augments socketed in it
        let items: Map<String, Value> = p.items.iter().map(|(i, a)| (i.clone(), json!(a.iter().map(|x| x.trim_start_matches("item_dark_carnival_affix_").to_string()).collect::<Vec<_>>()))).collect();
        let mut o = json!({"h": p.hero, "y": (y * 100.0).round() / 100.0, "s": souvs, "a": augs, "i": items, "md": p.md, "bd": p.bd});
        // v39.5: the player's own numbers (same keys as the cloud lines), so each role can be judged on what it does
        if let Some(q) = pos.and_then(|i| run["p"].get(i)) { for k in ["k", "d", "as", "lh", "hd", "hh", "td", "dt"] { if let Some(v) = q[k].as_f64() { o[k] = json!(v); } } }
        o
    }).collect();
    json!({"id": run["id"], "t": run["t"], "dur": run["dur"], "win": run["win"], "diff": r.diff, "round": r.round, "rt": r.rt, "p": ps})
}

#[derive(Default)]
struct Agg { fit: Vec<FRow>, rows: Vec<PRow>, sock: HashMap<(&'static str, String), [f64; 4]>, item: HashMap<(i64, String), [f64; 6]>, n: u64, diff: HashMap<i64, (u64, u64)>, heroes: HashMap<i64, (f64, f64, u64)>, souv: HashMap<(i64, String), (f64, f64, u64)>, aug: HashMap<(i64, String), (f64, f64, u64)> }

// ---- v38.3: souvenir + augment pairs ----
// A pair's own effect is what is left of a player's result after everything else in the run is taken out: the hero,
// difficulty, length, how many augments and souvenirs they had, each souvenir and each ability's augments by themselves.
// Pairs: a souvenir with its own augments ("self"), and with augments on an ability the souvenir changes (its
// description names it). The page shrinks these hard: with few runs a single pair can't be told from chance.
struct PRow { w: f64, y: f64, f: Vec<String>, pairs: Vec<String> }
struct PairMap { aug: HashMap<String, (bool, String)>, abil: HashMap<(String, String), Vec<String>>, hero: HashMap<i64, String>, sockets: HashSet<String> }
fn pair_map() -> Option<&'static PairMap> {
    static M: std::sync::OnceLock<Option<PairMap>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let rd = |n: &str| std::fs::read_to_string(crate::data_dir().join(n)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let (aff, sv, ids, items) = (rd("affixes.json")?, rd("souvenirs.json")?, rd("dota_ids.json")?, rd("items.json")?);
        let sockets = items.as_array()?.iter().filter(|i| i["sockets"].as_f64().unwrap_or(0.0) > 0.0).filter_map(|i| i["id"].as_str().map(String::from)).collect();
        let (mut aug, mut names) = (HashMap::new(), HashSet::new());
        for a in aff.as_array()? {
            let (id, pool, t) = (a["id"].as_str().unwrap_or(""), a["pool"].as_str().unwrap_or(""), a["target_id"].as_str().unwrap_or(""));
            let key = id.trim_start_matches("item_dark_carnival_affix_").to_string();
            if pool == "Souvenir" { aug.insert(key, (true, t.trim_start_matches("item_dark_carnival_relic_").to_string())); }
            else if matches!(pool, "Ability" | "Shard" | "Scepter") { aug.insert(key, (false, t.to_string()));
                if let (Some(h), Some(n)) = (a["target_hero"].as_str(), a["target_name_en"].as_str()) { names.insert((h.to_string(), n.to_string(), t.to_string())); } }
        }
        let mut abil: HashMap<(String, String), Vec<String>> = HashMap::new();
        for v in sv.as_array()? { let (id, d) = (v["id"].as_str().unwrap_or("").trim_start_matches("item_dark_carnival_relic_"), v["description_en"].as_str().unwrap_or(""));
            for (h, n, t) in &names { if names_it(d, n) { let e = abil.entry((id.to_string(), h.clone())).or_default(); if !e.contains(t) { e.push(t.clone()); } } } }
        let hero = ids["heroes"].as_object()?.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?.to_string()))).collect();
        Some(PairMap { aug, abil, hero, sockets })
    }).as_ref()
}
/// the description names this ability: whole words, starting with a capital ("leap into the treetops" isn't Mirana's Leap)
fn names_it(d: &str, n: &str) -> bool {
    let (dl, nl) = (d.to_ascii_lowercase(), n.to_ascii_lowercase()); let b = d.as_bytes(); let mut i = 0;
    while let Some(p) = dl[i..].find(&nl) { let (s, e) = (i + p, i + p + nl.len());
        if b[s].is_ascii_uppercase() && (s == 0 || !b[s - 1].is_ascii_alphabetic()) && (e >= b.len() || !b[e].is_ascii_alphabetic()) { return true; }
        i = s + 1; while !dl.is_char_boundary(i) { i += 1; } if i >= dl.len() { break; } }
    false
}
fn pair_rows(a: &mut Agg, l: &Value, d: i64, w: f64) {
    let Some(m) = pair_map() else { return };
    let ps: Vec<&Value> = l["p"].as_array().into_iter().flatten().collect();
    let ys: Vec<f64> = ps.iter().map(|p| p["y"].as_f64().unwrap_or(0.0)).collect();
    if ys.len() < 2 || ys.iter().all(|y| *y == ys[0]) { return; }   // no per-player result: says nothing about a pair
    for p in ps {
        let h = p["h"].as_i64().unwrap_or(0); let Some(hn) = m.hero.get(&h) else { continue };
        let (mut own, mut ab, mut n): (HashSet<&str>, HashMap<&str, u64>, u64) = (HashSet::new(), HashMap::new(), 0);
        for (k, c) in p["a"].as_object().into_iter().flatten() { let c = c.as_u64().unwrap_or(1); if !k.starts_with("eldritch") { n += c; }
            if let Some((sv, t)) = m.aug.get(k) { if *sv { own.insert(t); } else { *ab.entry(t).or_default() += c; } } }
        let sv: std::collections::BTreeSet<&str> = p["s"].as_array().into_iter().flatten().filter_map(|s| s.as_str()).collect();
        let mut f = vec![format!("h{}", h), format!("d{}", d.min(8)), format!("n{}", (n / 3).min(30)), format!("c{}", sv.len()), format!("t{}", (l["dur"].as_u64().unwrap_or(0) / 360).min(14))];
        let mut pairs = Vec::new();
        for s in &sv { f.push(format!("s{}", s)); if own.contains(s) { pairs.push(format!("{}|self", s)); }
            for t in m.abil.get(&(s.to_string(), hn.clone())).into_iter().flatten() { if ab.contains_key(t.as_str()) { pairs.push(format!("{}|{}", s, t)); } } }
        for (t, c) in &ab { f.push(format!("a{}", t)); if *c >= 3 { f.push(format!("b{}", t)); } }
        a.rows.push(PRow { w, y: 100.0 * p["y"].as_f64().unwrap_or(0.0), f, pairs });
    }
}
// ---- v38.4: which item an item augment goes into ----
// Of the players who had the augment and the item, how many socketed it there (hard and well-played runs count more).
const SOCK: [&str; 5] = ["item_stat_bonus", "item_active_bonus", "item_extra_charge", "support_all", "support_adjacent"];
fn sock_rows(a: &mut Agg, l: &Value, w: f64) {
    let Some(m) = pair_map() else { return };
    for p in l["p"].as_array().into_iter().flatten() {
        let Some(its) = p["i"].as_object() else { continue };
        let w = w * (0.5 + p["y"].as_f64().unwrap_or(0.0));
        let its: Vec<(&String, Vec<&str>)> = its.iter().filter(|(k, _)| m.sockets.contains(*k)).map(|(k, v)| (k, v.as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect())).collect();
        for x in SOCK { if !its.iter().any(|(_, v)| v.contains(&x)) { continue; }
            for (k, v) in &its { let e = a.sock.entry((x, k.to_string())).or_default(); e[0] += 1.0; e[2] += w; if v.contains(&x) { e[1] += 1.0; e[3] += w; } } }
    }
}
/// augment -> {"base": usual share, "items": {item: [players, put it there, weighted share]}}
fn sock_out(s: &HashMap<(&'static str, String), [f64; 4]>) -> Map<String, Value> {
    let r3 = |x: f64| (x * 1000.0).round() / 1000.0;
    SOCK.iter().filter_map(|x| {
        let l: Vec<_> = s.iter().filter(|((a, _), _)| a == x).collect();
        let (n, h) = l.iter().fold((0.0, 0.0), |t, (_, v)| (t.0 + v[2], t.1 + v[3])); if n <= 0.0 || h <= 0.0 { return None; }
        let items: Map<String, Value> = l.iter().filter(|(_, v)| v[0] >= 5.0).map(|((_, i), v)| (i.clone(), json!([v[0], v[1], r3(v[3] / v[2])]))).collect();
        Some((x.to_string(), json!({"base": r3(h / n), "items": items})))
    }).collect()
}
/// pair -> [runs, points left over]
fn pair_fit(rows: &[PRow]) -> Map<String, Value> {
    let mut ix: std::collections::BTreeMap<&str, Vec<usize>> = Default::default();
    for (i, r) in rows.iter().enumerate() { for f in &r.f { ix.entry(f).or_default().push(i); } }
    let wt: f64 = rows.iter().map(|r| r.w).sum(); if wt <= 0.0 { return Map::new(); }
    let mean = rows.iter().map(|r| r.w * r.y).sum::<f64>() / wt;
    let mut left: Vec<f64> = rows.iter().map(|r| r.y - mean).collect();
    let mut b: HashMap<&str, f64> = HashMap::new();
    for _ in 0..30 { for (f, l) in &ix {
        let k = 2.3 * match f.as_bytes()[0] { b'h' | b'd' => 5.0, b'n' | b'c' | b't' => 10.0, _ => 25.0 };   // few runs: close to zero
        let o = b.get(f).copied().unwrap_or(0.0); let (mut s, mut w) = (0.0, k);
        for &i in l { s += rows[i].w * (left[i] + o); w += rows[i].w; }
        let v = s / w; for &i in l { left[i] += o - v; } b.insert(f, v);
    } }
    let mut p: std::collections::BTreeMap<&str, (f64, f64, u64)> = Default::default();
    for (i, r) in rows.iter().enumerate() { for k in &r.pairs { let e = p.entry(k).or_default(); e.0 += r.w; e.1 += r.w * left[i]; e.2 += 1; } }
    p.into_iter().filter(|(_, v)| v.2 >= 3).map(|(k, v)| (k.to_string(), json!([v.2, r1(v.1 / v.0)]))).collect()
}
fn agg_add(a: &mut Agg, l: &Value) {
    let d = l["diff"].as_i64().unwrap_or(0); if d <= 0 { return; }
    let win = l["win"].as_bool().unwrap_or(false);
    a.n += 1; let e = a.diff.entry(d).or_default(); e.0 += 1; if win { e.1 += 1; }
    if l["dur"].as_u64().unwrap_or(0) < 1200 { return; }
    let w = diff_weight(d);
    pair_rows(a, l, d, w); sock_rows(a, l, w); fit_rows(a, l, d);
    for p in l["p"].as_array().into_iter().flatten() {
        let h = p["h"].as_i64().unwrap_or(0); let y = p["y"].as_f64().unwrap_or(0.0);
        let e = a.heroes.entry(h).or_default(); e.0 += w; e.1 += w * y; e.2 += 1;
        let mut seen = HashSet::new();
        for s in p["s"].as_array().into_iter().flatten().filter_map(|s| s.as_str()) {
            if !seen.insert(s) { continue; }
            let e = a.souv.entry((h, s.to_string())).or_default(); e.0 += w; e.1 += w * y; e.2 += 1;
        }
        // items, and the same items with no ability or item augment in them (eldritch ones don't count), to tell the
        // item's own strength from what was socketed into it
        if let Some(m) = p["i"].as_object() { for (k, v) in m {
            let bare = v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).all(|x| x.starts_with("eldritch"))).unwrap_or(true);
            let e = a.item.entry((h, k.clone())).or_default(); e[0] += w; e[1] += w * y; e[2] += 1.0;
            if bare { e[3] += w; e[4] += w * y; e[5] += 1.0; } } }
        if let Some(m) = p["a"].as_object() { for k in m.keys() { let e = a.aug.entry((h, k.clone())).or_default(); e.0 += w; e.1 += w * y; e.2 += 1; } }
    }
}
// ---- v39.3: one model for every choice, trained and checked on the replays ----
// Each player's result is their rank in their own team (last hits, deaths, damage + heal), harder runs count more.
// All choices are fitted together (a ridge regression), with the hero, difficulty, run length and how many items,
// augments and souvenirs they had taken out, so an item isn't credited for the souvenir that came with it. Every
// choice has an overall effect plus one for this hero; both are pulled hard to zero, so a choice seen in a few runs
// stays near zero.
// v39.5: rows also keep the player's own numbers and their share of the team's total, the teammates, plus the run's
// length and rounds, for the role-fair result below.
struct FRow { w: f64, rank: f64, h: i64, f: Vec<String>, band: u8, sk: (i64, i64), ldur: f64,
    // v39.6: log of the time spent on the boss rounds (4, 9, 14), when the replay has round times
    lboss: Option<f64>,
    // v39.5: per minute, log scale: last hits, healing, damage taken, damage (to monsters when the replay has it), and deaths per minute
    raw: Option<([f64; 4], f64)>, share: [f64; 4] }
fn fit_rows(a: &mut Agg, l: &Value, d: i64) {
    let ps: Vec<&Value> = l["p"].as_array().into_iter().flatten().collect();
    let ys: Vec<f64> = ps.iter().map(|p| p["y"].as_f64().unwrap_or(0.0)).collect();
    if !l["win"].as_bool().unwrap_or(false) || ys.len() < 2 || ys.iter().all(|y| *y == ys[0]) { return; }
    let dur = l["dur"].as_u64().unwrap_or(0); let mins = (dur as f64 / 60.0).max(1.0);
    let dmg = |p: &Value| p["md"].as_f64().filter(|x| *x > 0.0).or_else(|| p["hd"].as_f64()).unwrap_or(0.0);
    let stat = |p: &Value, k: usize| match k { 0 => p["lh"].as_f64().unwrap_or(0.0), 1 => p["hh"].as_f64().unwrap_or(0.0), 2 => p["dt"].as_f64().unwrap_or(0.0), _ => dmg(p) };
    let has = ps.iter().all(|p| p["lh"].as_f64().is_some() && p["d"].as_f64().is_some());
    let tot: Vec<f64> = (0..4).map(|k| ps.iter().map(|p| stat(p, k)).sum()).collect();
    let heroes: Vec<i64> = ps.iter().map(|p| p["h"].as_i64().unwrap_or(0)).collect();
    for p in &ps {
        let h = p["h"].as_i64().unwrap_or(0); if h <= 0 { continue; }
        let items: Vec<&String> = p["i"].as_object().map(|m| m.keys().collect()).unwrap_or_default();
        let sv: std::collections::BTreeSet<&str> = p["s"].as_array().into_iter().flatten().filter_map(|s| s.as_str()).collect();
        let au: Vec<(&String, u64)> = p["a"].as_object().map(|m| m.iter().map(|(k, c)| (k, c.as_u64().unwrap_or(1))).collect()).unwrap_or_default();
        let na: u64 = au.iter().filter(|(k, _)| !k.starts_with("eldritch")).map(|(_, c)| c).sum();
        let band: u8 = if d <= 4 { 0 } else if d == 5 { 1 } else { 2 };
        let mut f = vec![format!("ch{}", h), format!("cd{}", d.min(8)), format!("ca{}", (na / 4).min(8)), format!("cs{}", sv.len()),
            format!("ci{}", items.len().min(8)), format!("ct{}", (dur / 360).min(12)), format!("cb{}_{}", h, band)];
        // teammates: a support next to three carries does differently from one next to another support
        for m in heroes.iter().filter(|m| **m != h && **m > 0) { f.push(format!("m{}", m)); f.push(format!("q{}_{}", h, m)); }
        for i in &items { f.push(format!("gitem|{}", i)); f.push(format!("hitem|{}", i)); }
        for s in &sv { f.push(format!("gsouv|{}", s)); f.push(format!("hsouv|{}", s));
            if au.iter().any(|(k, _)| k.starts_with(&format!("relic_{}", s))) { f.push(format!("gpair|{}", s)); } }
        for (k, _) in &au { f.push(format!("gaug|{}", k)); f.push(format!("haug|{}", k)); }
        let raw = has.then(|| ([0, 1, 2, 3].map(|k| (stat(p, k) / mins).ln_1p()), p["d"].as_f64().unwrap_or(0.0) / mins));
        let share = [0, 1, 2, 3].map(|k| if tot[k] > 0.0 { stat(p, k) / tot[k] } else { 0.25 });
        // v39.6: time spent on the boss rounds (4, 9, 14), when the replay has round times
        let lboss = l["rt"].as_array().filter(|rt| rt.len() >= 4)
            .map(|rt| ([3usize, 8, 13].iter().filter_map(|&i| rt.get(i)?.as_f64()).sum::<f64>().max(1.0)).ln());
        a.fit.push(FRow { w: 0.5 + d.clamp(1, 10) as f64, rank: (ys_of(p) - 0.6) / 0.4, h, f, band,
            sk: (d.min(8), l["round"].as_i64().unwrap_or(0)), ldur: (dur.max(1) as f64).ln(), lboss, raw, share });
    }
}
fn ys_of(p: &Value) -> f64 { p["y"].as_f64().unwrap_or(0.6) }
fn mean_sd(v: &[f64]) -> (f64, f64) { let n = v.len().max(1) as f64; let m = v.iter().sum::<f64>() / n; (m, (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt() + 1e-6) }
/// v39.5: what each player is judged on, fair to every role. With the player's own numbers: each stat compared
/// only with other runs of the same hero at the same difficulty band, weighted by how much of the team's total that hero
/// usually makes (supports heal, tanks soak damage, carries farm and deal damage), deaths always counting against.
/// Without them (older lines): their rank in the team. Plus run speed: clearing faster than usual for the difficulty
/// and rounds reached, shared by the whole team.
fn fit_targets(rows: &[FRow]) -> Vec<f64> {
    let mut by: HashMap<(i64, u8), Vec<usize>> = HashMap::new(); let mut byh: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, r) in rows.iter().enumerate() { if r.raw.is_some() { by.entry((r.h, r.band)).or_default().push(i); byh.entry(r.h).or_default().push(i); } }
    let mut zs: HashMap<(i64, u8, bool), ([(f64, f64); 4], (f64, f64))> = HashMap::new();
    let wts: HashMap<i64, [f64; 4]> = byh.iter().map(|(h, ix)| (*h, [0, 1, 2, 3].map(|k| 4.0 * ix.iter().map(|&i| rows[i].share[k]).sum::<f64>() / ix.len() as f64))).collect();
    let mut sp: HashMap<(i64, i64), Vec<f64>> = HashMap::new(); let mut spd: HashMap<i64, Vec<f64>> = HashMap::new();
    for r in rows { sp.entry(r.sk).or_default().push(r.ldur); spd.entry(r.sk.0).or_default().push(r.ldur); }
    let spm: HashMap<(i64, i64), (f64, f64)> = sp.iter().filter(|(_, v)| v.len() >= 20).map(|(k, v)| (*k, mean_sd(v))).collect();
    let spdm: HashMap<i64, (f64, f64)> = spd.iter().filter(|(_, v)| v.len() >= 10).map(|(k, v)| (*k, mean_sd(v))).collect();
    // v39.6: boss-round time per difficulty
    let mut bs: HashMap<i64, Vec<f64>> = HashMap::new();
    for r in rows { if let Some(b) = r.lboss { bs.entry(r.sk.0).or_default().push(b); } }
    let bsm: HashMap<i64, (f64, f64)> = bs.iter().filter(|(_, v)| v.len() >= 10).map(|(k, v)| (*k, mean_sd(v))).collect();
    rows.iter().map(|r| {
        let speed = spm.get(&r.sk).or_else(|| spdm.get(&r.sk.0)).map(|(m, s)| -(r.ldur - m) / s).unwrap_or(0.0);
        let own = match r.raw {
            Some((st, dpm)) => {
                let wide = by.get(&(r.h, r.band)).map(|v| v.len() < 8).unwrap_or(true);
                let ix = if wide { byh.get(&r.h) } else { by.get(&(r.h, r.band)) };
                match ix.filter(|v| v.len() >= 5) {
                    None => (r.rank - 0.5) / 0.37,
                    Some(ix) => {
                        let e = zs.entry((r.h, r.band, wide)).or_insert_with(|| ([0, 1, 2, 3].map(|k| mean_sd(&ix.iter().map(|&i| rows[i].raw.unwrap().0[k]).collect::<Vec<_>>())),
                            mean_sd(&ix.iter().map(|&i| rows[i].raw.unwrap().1).collect::<Vec<_>>())));
                        let w = wts.get(&r.h).copied().unwrap_or([1.0; 4]); let ws: f64 = w.iter().sum::<f64>().max(1e-6);
                        let z: f64 = (0..4).map(|k| w[k] * (st[k] - e.0[k].0) / e.0[k].1).sum();
                        z / ws * 2.0 - 0.5 * (dpm - e.1.0) / e.1.1
                    }
                }
            }
            None => (r.rank - 0.5) / 0.37,
        };
        // v39.6: beating the stage bosses and the Puppet King faster than usual for the difficulty
        let boss = r.lboss.and_then(|b| bsm.get(&r.sk.0).map(|(m, s)| -(b - m) / s)).unwrap_or(0.0);
        own + 0.5 * speed + 0.5 * boss
    }).collect()
}
/// hero npc name -> {choice id: [points, runs]}; points are on the same scale as the old lifts (100 x result)
fn fit_out(rows: &[FRow], ids: &Value) -> Map<String, Value> {
    if rows.len() < 200 { return Map::new(); }
    let ys = fit_targets(rows); let ysd = mean_sd(&ys).1;
    let key = |r: &FRow, f: &str| if f.starts_with('h') && !f.starts_with("ch") { format!("{}|{}", r.h, f) } else { f.to_string() };
    let mut ix: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, r) in rows.iter().enumerate() { for f in &r.f { ix.entry(key(r, f)).or_default().push(i); } }
    let wm = rows.iter().map(|r| r.w).sum::<f64>() / rows.len() as f64;
    let w: Vec<f64> = rows.iter().map(|r| r.w / wm).collect();
    let mean = ys.iter().zip(&w).map(|(y, w)| w * y).sum::<f64>() / w.iter().sum::<f64>();
    let mut left: Vec<f64> = ys.iter().map(|y| y - mean).collect();
    let mut keys: Vec<&String> = ix.keys().collect(); keys.sort();
    let mut b: HashMap<&str, f64> = HashMap::new();
    for _ in 0..150 { for k in &keys {
        let l = &ix[*k]; let pen = if k.starts_with('c') { 3.0 } else if k.starts_with('m') || k.starts_with('q') { 20.0 } else { 160.0 };
        let o = b.get(k.as_str()).copied().unwrap_or(0.0); let (mut s, mut ws) = (0.0, pen);
        for &i in l { s += w[i] * (left[i] + o); ws += w[i]; }
        let v = s / ws; for &i in l { left[i] += o - v; } b.insert(k.as_str(), v);
    } }
    let mut out: HashMap<i64, Map<String, Value>> = HashMap::new();
    let mut n: HashMap<(i64, String), u64> = HashMap::new();
    for r in rows { for f in &r.f { if f.starts_with('h') && !f.starts_with("ch") { *n.entry((r.h, f.clone())).or_default() += 1; } } }
    for ((h, f), c) in n {
        let (kind, id) = f[1..].split_once('|').unwrap_or(("", ""));
        let v = b.get(format!("g{}|{}", kind, id).as_str()).copied().unwrap_or(0.0) + b.get(format!("{}|{}", h, f).as_str()).copied().unwrap_or(0.0);
        let full = match kind { "souv" => format!("item_dark_carnival_relic_{}", id), "aug" => format!("item_dark_carnival_affix_{}", id), _ => id.to_string() };
        out.entry(h).or_default().insert(full, json!([(v * 150.0 / ysd).round() / 10.0, c]));   // one target sd = 15 points
    }
    out.into_iter().filter_map(|(h, m)| Some((ids["heroes"][h.to_string()].as_str()?.to_string(), Value::Object(m)))).collect()
}
fn r1(x: f64) -> f64 { (x * 10.0).round() / 10.0 }
fn agg_write(a: &Agg) {
    let ids = std::fs::read_to_string(crate::data_dir().join("dota_ids.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(json!({}));
    let mut heroes = Map::new();
    for (h, (wn, wy, g)) in &a.heroes {
        let Some(hn) = ids["heroes"][h.to_string()].as_str() else { continue };
        let pick = |m: &HashMap<(i64, String), (f64, f64, u64)>, pre: &str| -> Map<String, Value> {
            m.iter().filter(|((hh, _), v)| hh == h && v.2 >= 5).map(|((_, k), v)| (format!("{}{}", pre, k), json!([r1(v.0), r1(v.1), v.2]))).collect() };
        // items: [weight, weighted result, runs, the same three for the item with no augments in it]
        let items: Map<String, Value> = a.item.iter().filter(|((hh, _), v)| hh == h && v[2] >= 5.0).map(|((_, k), v)| (k.clone(), json!([r1(v[0]), r1(v[1]), v[2], r1(v[3]), r1(v[4]), v[5]]))).collect();
        heroes.insert(hn.into(), json!({"wn": r1(*wn), "wy": r1(*wy), "g": g, "souv": pick(&a.souv, "item_dark_carnival_relic_"), "aug": pick(&a.aug, "item_dark_carnival_affix_"), "items": items}));
    }
    let diff: Map<String, Value> = a.diff.iter().map(|(d, (g, w))| (d.to_string(), json!([g, w]))).collect();
    let _ = std::fs::write(crate::data_dir().join("replay_stats.json"), json!({"v": 1, "replays": a.n, "updated": crate::collector::day(), "diff": diff, "heroes": heroes, "pair": pair_fit(&a.rows), "sock": sock_out(&a.sock), "fit": fit_out(&a.fit, &ids)}).to_string());
}
fn replay_files() -> Vec<std::path::PathBuf> {
    let mut f: Vec<_> = std::fs::read_dir(dir()).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("rp_") && n.ends_with(".jsonl")).unwrap_or(false)).collect()).unwrap_or_default();
    f.sort();
    // replays read before this release ship as data/replay_seed.jsonl, so advice works from day one
    let seed = crate::data_dir().join("replay_seed.jsonl"); if seed.exists() { f.insert(0, seed); }
    f
}
pub fn stats_cli() { let a = agg_rebuild(); agg_write(&a); log(&format!("replay stats written: {} replays", a.n)); }
fn agg_rebuild() -> Agg {
    let mut a = Agg::default(); let mut seen = HashSet::new();
    for f in replay_files() { for l in std::fs::read_to_string(&f).unwrap_or_default().lines() { if let Ok(v) = serde_json::from_str::<Value>(l) {
        if v["id"].as_u64().map(|id| seen.insert(id)).unwrap_or(true) { agg_add(&mut a, &v); } } } }
    a
}
/// match id -> difficulty for every replay read so far (the run stats use it in place of the guess)
pub fn known_diffs() -> HashMap<u64, i64> {
    let mut m = HashMap::new();
    for f in replay_files() { for l in std::fs::read_to_string(&f).unwrap_or_default().lines() {
        if let Ok(v) = serde_json::from_str::<Value>(l) { if let (Some(id), Some(d)) = (v["id"].as_u64(), v["diff"].as_i64()) { if d > 0 { m.insert(id, d); } } } } }
    m
}

/// reads one local replay file and prints what it found (for checking): --read-replay <file>
pub fn cli(path: &str) {
    match std::fs::read(path).map_err(|e| e.to_string()).and_then(|raw| crate::replay::read(&raw)) {
        Ok(o) => log(&format!("replay {}: difficulty {} round {} winner {} duration {} s players {:?}", path, o.diff, o.round, o.winner, o.dur, o.players.iter().map(|p| (p.hero, p.souvs.clone(), p.augs.len(), p.items.clone())).collect::<Vec<_>>())),
        Err(e) => log(&format!("replay {}: {}", path, e)),
    }
}

pub fn start() {
    local_start();
    std::thread::Builder::new().name("replays".into()).spawn(|| { std::thread::sleep(Duration::from_secs(90)); run(None); }).ok();
    log("replay reader: started");
}

/// v36: `--replay-batch N` reads up to N replays now without the window (for tests), then writes the stats and quits
pub fn batch(n: u64) { log(&format!("replay batch: up to {} replays", n)); run(Some(n)); let (t, e) = with(|s| (s.total, s.err.clone())); log(&format!("replay batch done: {} replays in total {}", t, e)); }

fn run(batch: Option<u64>) {
    {
        let mut agg = agg_rebuild(); agg_write(&agg);
        let mut done = done_load();
        for f in replay_files() { for l in std::fs::read_to_string(&f).unwrap_or_default().lines() { if let Some(id) = serde_json::from_str::<Value>(l).ok().and_then(|v| v["id"].as_u64()) { done.insert(id); } } }
        with(|s| s.total = agg.n);
        let sp = dir().join("state.json");
        let st: Value = std::fs::read_to_string(&sp).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
        let (mut day, mut today) = (st["day"].as_str().unwrap_or("").to_string(), st["n"].as_u64().unwrap_or(0));
        *CALLS.lock().unwrap_or_else(|e| e.into_inner()) = (st["req"].as_u64().unwrap_or(0), st["chk"].as_u64().unwrap_or(0));
        let mut queue: Vec<Cand> = Vec::new(); let mut queue_at: Option<Instant> = None;
        let mut pending: Vec<(Cand, Instant, u32)> = Vec::new();
        let mut stop = false; let base = today;
        loop {
            if batch.is_none() && crate::shared::with(|s| s.quit) { break; }
            // v39: new cloud results: count them in, and don't read those replays again here
            if CLOUD_NEW.swap(false, std::sync::atomic::Ordering::Relaxed) {
                agg = agg_rebuild(); agg_write(&agg); with(|s| s.total = agg.n);
                for l in std::fs::read_to_string(dir().join("rp_cloud.jsonl")).unwrap_or_default().lines() { if let Some(id) = serde_json::from_str::<Value>(l).ok().and_then(|v| v["id"].as_u64()) { done.insert(id); } }
            }
            let on = batch.is_some() || (crate::config::on("replay_reader") && crate::config::on("run_collector"));
            with(|s| s.on = on);
            if !on { std::thread::sleep(Duration::from_secs(30)); continue; }
            // don't take bandwidth while the game is in front
            if crate::ocr::dota_foreground().is_some() { std::thread::sleep(Duration::from_secs(20)); continue; }
            let d = crate::collector::day();
            if d != day {
                if today > 0 { let (a, b) = calls(); log(&format!("replay reader {}: {} replays, {} OpenDota calls ({} requests, {} checks)", day, today, cost((a, b)), a, b)); }
                day = d; today = 0; *CALLS.lock().unwrap_or_else(|e| e.into_inner()) = (0, 0);
            }
            let cap = if stop { 0 } else { batch.map(|n| base + n).unwrap_or_else(day_cap) }; let keyed = od_key().is_some();
            with(|s| { s.today = today; s.pending = pending.len(); s.cap = cap; s.key = keyed; });
            // a requested replay link is usually ready within a minute or two
            if let Some(i) = pending.iter().position(|p| p.1.elapsed() > Duration::from_secs(match p.2 { LOOK => 0, 0 => 120, _ => 180 })) {
                let (c, _, tries) = pending.remove(i);
                match get_json(&od_url(&format!("/matches/{}", c.id))) {
                    Ok(m) => {
                        if let Some(url) = m["replay_url"].as_str().filter(|u| u.starts_with("http://replay") || u.starts_with("https://replay")) {
                            // China-region replay hosts often time out from elsewhere; Valve serves the same file on replayNNN.valve.net
                            let alt = url.replace(".dota2.com.cn/", ".valve.net/");
                            let got = download(url).or_else(|e| if alt != url { download(&alt) } else { Err(e) });
                            match got.and_then(|raw| crate::replay::read(&raw)) {
                                Ok(r) => {
                                    let l = line(&c.run, &r);
                                    use std::io::Write;
                                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir().join(format!("rp_{}.jsonl", day))) { let _ = writeln!(f, "{}", l); }
                                    agg_add(&mut agg, &l); today += 1;
                                    if agg.n % 10 == 0 { agg_write(&agg); }
                                    with(|s| { s.total = agg.n; s.err.clear(); });
                                }
                                Err(e) => with(|s| s.err = e),
                            }
                            done.insert(c.id); done_add(c.id);
                        } else if tries == LOOK { done.insert(c.id); /* no link yet: not noted on disk, may have one another day */
                        } else if tries < 2 { pending.push((c, Instant::now(), tries + 1)); }
                        else { done.insert(c.id); done_add(c.id); }
                    }
                    Err(e) => { let slow = e.contains("429"); with(|s| s.err = e); if tries == LOOK { queue.push(c); } else { pending.push((c, Instant::now(), tries + 1)); } if slow { std::thread::sleep(Duration::from_secs(120)); } }
                }
                { let (a, b) = calls(); let _ = std::fs::write(&sp, json!({"day": day, "n": today, "req": a, "chk": b}).to_string()); }
                if today > 0 && today % 50 == 0 { let (a, b) = calls(); log(&format!("replay reader: {} replays today, {} OpenDota calls ({:.1} a replay)", today, cost((a, b)), cost((a, b)) as f64 / today as f64)); }
                std::thread::sleep(Duration::from_secs(3));
                continue;
            }
            if batch.is_some() && pending.is_empty() && today >= cap { break; }
            if today + pending.len() as u64 >= cap || pending.len() >= if keyed { 16 } else { 8 } { std::thread::sleep(Duration::from_secs(10)); continue; }
            if queue.is_empty() || queue_at.map(|t| t.elapsed() > Duration::from_secs(1800)).unwrap_or(true) {
                queue = candidates(&done); queue.reverse(); queue_at = Some(Instant::now());
                if queue.is_empty() { if batch.is_some() { stop = true; continue; } std::thread::sleep(Duration::from_secs(300)); continue; }
            }
            let Some(c) = queue.pop() else { continue };
            if done.contains(&c.id) || pending.iter().any(|p| p.0.id == c.id) { continue; }
            if od_low() && batch.is_some() { stop = true; log("replay batch: OpenDota allowance nearly used, finishing"); continue; }
            if od_low() { with(|s| s.err = "OpenDota's daily allowance is nearly used; waiting".into()); queue.push(c); std::thread::sleep(Duration::from_secs(600)); continue; }
            if !keyed { pending.push((c, Instant::now(), LOOK)); continue; }
            call_add(true);
            match ureq::post(&od_url(&format!("/request/{}", c.id))).timeout(Duration::from_secs(30)).call() {
                Ok(r) => { od_note(&r); pending.push((c, Instant::now(), 0)) }
                Err(e) => { let e = match e { ureq::Error::Status(c, _) => format!("OpenDota said {}{}", c, if (c == 400 || c == 401 || c == 403) && od_key().is_some() { " (check data\\opendota_key.txt)" } else { "" }), e => format!("network: {}", e.kind()) }; with(|s| s.err = format!("OpenDota request: {}", e)); queue.push(c); std::thread::sleep(Duration::from_secs(60)); }
            }
            std::thread::sleep(Duration::from_secs(4));
        }
        agg_write(&agg);
    }
}

// ---- v38: replays you download in Dota (Watch > Downloads, or the match's Download replay button) ----
// Dota keeps them in <Dota>\game\dota\replays\<match id>.dem. Every new one is read here once, right on this PC
// (no OpenDota, no download): event replays join the replay data like the downloaded ones, other games are only
// remembered as seen. The folder is found from Steam's library list, or set in Settings (replay_folder).
fn local_dir() -> Option<std::path::PathBuf> {
    let t = crate::config::text("replay_folder");
    if !t.is_empty() { let p = std::path::PathBuf::from(&t); return if p.is_dir() { Some(p) } else { None }; }
    crate::jobs::find_dota().map(|d| d.join("game").join("dota").join("replays")).filter(|p| p.is_dir())
}
fn local_seen() -> HashSet<u64> { std::fs::read_to_string(dir().join("local_seen.txt")).unwrap_or_default().lines().filter_map(|l| l.trim().parse().ok()).collect() }
fn local_seen_add(id: u64) { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir().join("local_seen.txt")) { let _ = writeln!(f, "{}", id); } }
/// the collector's line for this run, if it has one (for how each player did)
fn run_line(id: u64) -> Option<Value> {
    let key = format!("\"id\":{}", id);
    let mut files: Vec<_> = std::fs::read_dir(crate::data_dir().join("runs")).ok()?.filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("runs_") && n.ends_with(".jsonl")).unwrap_or(false)).collect();
    files.sort(); files.reverse();
    for f in files { if let Ok(t) = std::fs::read_to_string(&f) { if let Some(l) = t.lines().find(|l| l.contains(&key)) { return serde_json::from_str(l).ok(); } } }
    None
}
/// reads one local replay file; Ok(true) = an event run, added to the replay data
pub fn local_read(path: &std::path::Path, id: u64) -> Result<bool, String> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    let r = crate::replay::read(&raw)?;
    if r.diff <= 0 || r.players.iter().all(|p| p.hero <= 0) { return Ok(false); }
    let t = std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    // without a collector line the replay itself gives the result and the length; each player then counts as won or lost
    let run = run_line(id).unwrap_or_else(|| json!({"id": id, "t": t, "dur": r.dur, "win": r.winner == 2, "p": r.players.iter().map(|p| json!({"h": p.hero})).collect::<Vec<_>>()}));
    let mut l = line(&run, &r); l["src"] = json!("local");
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir().join(format!("rp_{}.jsonl", crate::collector::day()))) { let _ = writeln!(f, "{}", l); }
    done_add(id);
    Ok(true)
}
fn local_start() {
    std::thread::Builder::new().name("local replays".into()).spawn(|| {
        std::thread::sleep(Duration::from_secs(20));
        let mut seen = local_seen();
        let mut logged_dir = String::new();
        loop {
            if crate::shared::with(|s| s.quit) { break; }
            if crate::config::on("local_replays") && crate::ocr::dota_foreground().is_none() {
                if let Some(d) = local_dir() {
                    let ds = d.display().to_string(); if ds != logged_dir { log(&format!("local replays: watching {}", ds)); logged_dir = ds.clone(); }
                    with(|s| s.local_dir = ds.clone());
                    let mut known: HashSet<u64> = HashSet::new();
                    for f in replay_files() { for l in std::fs::read_to_string(&f).unwrap_or_default().lines() { if let Some(id) = serde_json::from_str::<Value>(l).ok().and_then(|v| v["id"].as_u64()) { known.insert(id); } } }
                    let files: Vec<_> = std::fs::read_dir(&d).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).collect()).unwrap_or_default();
                    let mut added = 0;
                    for p in files {
                        let Some(id) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".dem")).and_then(|n| n.parse::<u64>().ok()) else { continue };
                        if seen.contains(&id) { continue; }
                        // still being written by Dota: wait until it's a minute old
                        let fresh = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).map(|e| e < Duration::from_secs(60)).unwrap_or(true);
                        if fresh { continue; }
                        if known.contains(&id) { seen.insert(id); local_seen_add(id); continue; }
                        match local_read(&p, id) {
                            Ok(ev) => { log(&format!("local replay {}: {}", id, if ev { "event run, added to the replay data" } else { "not an event game" }));
                                        if ev { added += 1; with(|s| { s.local += 1; s.local_last = id.to_string(); }); } }
                            Err(e) => log(&format!("local replay {}: could not read it ({})", id, e)),
                        }
                        seen.insert(id); local_seen_add(id);
                        if crate::shared::with(|s| s.quit) || crate::ocr::dota_foreground().is_some() { break; }
                    }
                    if added > 0 { let a = agg_rebuild(); agg_write(&a); with(|s| s.total = a.n); }
                } else { with(|s| s.local_dir.clear()); }
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    }).ok();
}
