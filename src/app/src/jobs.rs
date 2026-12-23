//! Work in the background: newest event data, update notice, match details, first setup, closing with Dota.
use crate::{AGENT, VERSION, capture, data_dir, hub::{self, QUIT}, log, now, server::PORT, sys};
use mom_core::data::HERO;
use serde_json::{Value, json};
use std::{path::{Path, PathBuf}, sync::atomic::Ordering::Relaxed, time::Duration};
const WIKI: &str = "https://midway-of-madness-wiki.pages.dev/data/"; const REPO: &str = "umidsodikov/midway-of-madness-plus";
/// (file, smallest number of entries that makes sense)
const FILES: [(&str, usize); 7] = [("win_model.json", 8), ("items.json", 150), ("souvenirs.json", 50), ("affixes.json", 150), ("winrates.json", 3), ("item_winrates.json", 3), ("icons_manifest.json", 3)];
pub fn built_in(f: &str) -> Option<String> { Some(match f { "items.json" => include_str!("../../../data/items.json"), "souvenirs.json" => include_str!("../../../data/souvenirs.json"), "affixes.json" => include_str!("../../../data/affixes.json"), "winrates.json" => include_str!("../../../data/winrates.json"), "item_winrates.json" => include_str!("../../../data/item_winrates.json"), "icons_manifest.json" => include_str!("../../../data/icons_manifest.json"), _ => return None }.into()) }
fn get(url: &str) -> Result<String, String> { ureq::get(url).set("User-Agent", AGENT).timeout(Duration::from_secs(40)).call().map_err(|e| match e { ureq::Error::Status(c, _) => format!("answer {c}"), _ => "no connection".into() })?.into_string().map_err(|e| e.to_string()) }
fn nap(s: u64) { for _ in 0..s * 4 { if QUIT.load(Relaxed) { return; } std::thread::sleep(Duration::from_millis(250)); } }

pub fn start() {
    let go = |n: &str, f: fn()| { std::thread::Builder::new().name(n.into()).spawn(f).ok(); };
    go("data", || while !QUIT.load(Relaxed) { if hub::with(|e| e.p.on("daily_data")) { refresh(); } nap(3 * 3600); });
    go("updates", || while !QUIT.load(Relaxed) { if hub::with(|e| e.p.on("update_check")) { update(); } nap(6 * 3600); });
    go("matches", || { nap(8); while !QUIT.load(Relaxed) { if hub::with(|e| e.p.on("my_stats")) { matches(); } nap(300); } });
    go("programs", programs);
}
/// new event data is only taken when it is complete and readable, and only used between runs
fn refresh() {
    let mut new = 0;
    for (f, least) in FILES { let p = data_dir().join(f); if std::fs::metadata(&p).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() < 3 * 3600)) { continue; }
        // the model is trained by .github/workflows/train-model.yml; the app only downloads the result and never trains or uploads anything
        let r = if f == "win_model.json" { get(&format!("https://github.com/{REPO}/releases/download/replay-archive/{f}")) } else { get(&format!("{WIKI}{f}")).or_else(|_| get(&format!("https://raw.githubusercontent.com/{REPO}/main/data/{f}"))) };
        match r { Ok(t) => { let n = serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok().and_then(|v| v.as_array().map(|a| a.len()).or(v.as_object().map(|o| o.len()))).unwrap_or(0); if n >= least { hub::save(&p, &t); new += 1; } else { log(&format!("{f}: the new copy looks incomplete ({n} entries), keeping the old one")); } } Err(e) => log(&format!("{f} not updated: {e}")) } }
    if new == 0 { return; } let d = hub::data(); while hub::with(|e| e.g.live() || e.shop.is_some()) { nap(20); if QUIT.load(Relaxed) { return; } } hub::with(|e| e.renew(d)); log(&format!("event data refreshed ({new} files)"));
}
/// versions in order. The old numbering ran from v1 to v39.7, then came 2.0.0: three numbers are always newer than one or two.
fn num(v: &str) -> (bool, u32, u32, u32) { let p: Vec<u32> = v.trim_start_matches(['v', 'V']).split('.').map(|n| n.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).collect(); let g = |i: usize| p.get(i).copied().unwrap_or(0); (p.len() >= 3, g(0), g(1), g(2)) }
fn update() { match get(&format!("https://api.github.com/repos/{REPO}/releases/latest")) { Ok(t) => { let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null); let tag = v["tag_name"].as_str().unwrap_or(""); hub::app("update", if num(tag) > num(VERSION) { tag.into() } else { Value::Null }); } Err(e) => log(&format!("could not look for updates: {e}")) } }
/// length, level and result of past runs from OpenDota's public match pages; only the match number is sent
fn matches() {
    let todo: Vec<String> = hub::with(|e| e.p.past.iter().rev().filter(|p| p.mins == 0 && now() - p.t > 600_000).map(|p| p.id.clone()).take(20).collect());
    for id in todo { if QUIT.load(Relaxed) || !id.bytes().all(|b| b.is_ascii_digit()) { continue; } nap(3); let v: Value = match get(&format!("https://api.opendota.com/api/matches/{id}")) { Ok(t) => serde_json::from_str(&t).unwrap_or(Value::Null), Err(e) => { log(&format!("match details not loaded: {e}")); return } }; if v["game_mode"] != 19 { continue; }
        hub::with(|e| { let ids = e.d.t["DOTA_ID"].clone(); let Some(p) = e.p.past.iter_mut().find(|p| p.id == id) else { return }; let h = p.hero.trim_start_matches(HERO).to_string(); p.mins = (v["duration"].as_i64().unwrap_or(0) / 60).max(1) as i32; if let Some(x) = v["players"].as_array().into_iter().flatten().find(|x| ids[x["hero_id"].to_string()] == h) { p.won = (x["player_slot"].as_i64().unwrap_or(0) < 128) == (v["radiant_win"] == true); if p.level == 0 { p.level = x["level"].as_i64().unwrap_or(0) as i32; } } e.dirty = true; }); }
}
fn programs() {
    let (mut had, mut gone) = (false, 0);
    while !QUIT.load(Relaxed) { let dota = capture::running(sys::DOTA); hub::app("old", (capture::running(sys::OLD) == Some(true)).into()); hub::app("dota_on", (dota == Some(true)).into());
        #[cfg(target_os = "linux")] hub::app("hidden", if dota == Some(true) && now() - hub::LAST_GSI.load(Relaxed) < 30_000 && capture::hidden() { sys::option().into() } else { Value::Null });
        // two looks in a row, so a hiccup of the system never closes the app in a game
        match dota { Some(true) => { if !had { look_language(); } had = true; gone = 0; } Some(false) => { gone += 1; if gone == 2 && now() - hub::LAST_GSI.load(Relaxed) > 8_000 { hub::with(|e| e.game(now(), Default::default())); } } None => {} } if had && gone >= 3 && now() - hub::LAST_GSI.load(Relaxed) > 20_000 && hub::with(|e| e.p.on("auto_exit")) { log("Dota was closed"); hub::quit(); return; } nap(5); }
}

// ---- first setup ----
/// the Steam folder: the one that has Dota, or the first there is
fn steam() -> Option<PathBuf> { let v: Vec<PathBuf> = sys::steam().into_iter().filter(|p| p.is_dir()).collect(); v.iter().find(|s| dota_in(s).is_some()).or(v.first()).cloned() }
fn dota() -> Option<PathBuf> { dota_in(&steam()?) }
fn dota_in(s: &Path) -> Option<PathBuf> { let mut l = vec![s.to_path_buf()]; if let Ok(t) = std::fs::read_to_string(s.join("steamapps/libraryfolders.vdf")) { for x in t.lines().map(|x| x.trim()).filter(|x| x.starts_with("\"path\"")) { if let Some(p) = x.split('"').nth(3) { l.push(p.replace("\\\\", "\\").into()); } } } l.into_iter().map(|l| l.join("steamapps").join("common").join("dota 2 beta")).find(|p| p.join("game").join("dota").is_dir()) }
/// the text between the braces after `"key"`
pub fn block<'a>(t: &'a str, key: &str) -> Option<&'a str> { let pat = format!("\"{key}\""); let mut at = 0; while let Some(i) = t[at..].find(&pat) { let s = at + i + pat.len(); let r = t[s..].trim_start(); if r.starts_with('{') { let o = t.len() - r.len(); let mut d = 0; for (k, c) in t[o..].char_indices() { if c == '{' { d += 1; } else if c == '}' { d -= 1; if d == 0 { return Some(&t[o..o + k + 1]); } } } return None; } at = s; } None }
pub fn option_in(t: &str) -> Option<bool> { let d = block(block(t, "apps")?, "570")?; Some(d.lines().any(|l| { let l = l.trim().to_lowercase(); l.starts_with("\"launchoptions\"") && sys::option().split(' ').all(|w| l.contains(&w.to_lowercase())) })) }
fn launch() -> Option<bool> { let mut r = None; for e in std::fs::read_dir(steam()?.join("userdata")).ok()?.flatten() { if let Some(b) = std::fs::read_to_string(e.path().join("config/localconfig.vdf")).ok().and_then(|t| option_in(&t)) { r = Some(r.unwrap_or(false) || b); } } r }
/// the language Dota shows its texts in, from the small file it reads when it starts
pub fn dota_language() -> Option<String> { language_in(&std::fs::read_to_string(dota()?.join("game/dota/cfg/boot.vcfg")).ok()?) }
fn language_in(t: &str) -> Option<String> { let l = t.lines().find(|l| l.trim().to_lowercase().starts_with("\"uilanguage\""))?.split('"').nth(3)?.to_lowercase(); mom_core::tongue::GAME.iter().find(|g| g.1 == l).map(|g| g.0.into()) }
pub fn look_language() { let l = dota_language().unwrap_or_default(); if hub::with(|e| e.dota != l) { log(&format!("Dota's language: {}", if l.is_empty() { "not one the app can read" } else { &l })); hub::with(|e| { e.dota = l; e.speak(); }); } }
fn cfg(d: &Path) -> PathBuf { d.join("game/dota/cfg/gamestate_integration/gamestate_integration_mom_plus40.cfg") }
fn cfg_text() -> String { let parts = ["provider", "map", "player", "hero", "abilities", "items", "draft", "wearables", "events"].map(|p| format!("\t\t\"{p}\"\t\"1\"\n")).concat(); format!("\"Midway of Madness Plus 40\"\n{{\n\t\"uri\"\t\"http://127.0.0.1:{PORT}/gsi\"\n\t\"timeout\"\t\"5.0\"\n\t\"buffer\"\t\"0.1\"\n\t\"throttle\"\t\"0.3\"\n\t\"heartbeat\"\t\"10.0\"\n\t\"data\"\n\t{{\n{parts}\t}}\n}}\n") }
/// what is in place: Dota found, its file written, launch option set (null = can't tell), Dota sending
pub fn setup() -> Value { let d = dota(); json!({"dota": d.is_some(), "file": d.as_ref().is_some_and(|d| std::fs::read_to_string(cfg(d)).is_ok_and(|t| t == cfg_text())), "option": launch(), "live": now() - hub::LAST_GSI.load(Relaxed) < 30_000, "text": sys::option()}) }
fn word(s: &str) -> String { hub::with(|e| e.d.tr(s)) }
pub fn install() -> Value { let Some(d) = dota() else { return json!({"ok": false, "why": word("Dota 2 was not found on this PC.")}) }; let f = cfg(&d); let r = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, cfg_text())); match r { Ok(_) => { log("Dota's game state file written"); json!({"ok": true}) } Err(e) => { log(&format!("Dota's file could not be written: {e}")); json!({"ok": false, "why": word(sys::NO_WRITE)}) } } }
/// links and folders the window may open, by name only
pub fn open(what: &str) { let t = match what { "update" => format!("https://github.com/{REPO}/releases/latest"), "site" => "https://midwaymadness.org/".into(), "language" => "ms-settings:regionlanguage".into(), "logs" => crate::logs_dir().display().to_string(), "webview" => "https://developer.microsoft.com/microsoft-edge/webview2/".into(), "window" => { crate::window::show(); return } _ => return }; sys::open(&t); }
#[cfg(test)]
mod t { use super::*;
    #[test] fn finds_the_launch_option() { let f = |o: &str| format!("\"a\"\n{{\n\"apps\"\n{{\n\"440\"\n{{\n\"LaunchOptions\" \"-x\"\n}}\n\"570\"\n{{\n\"LaunchOptions\"\t\"{o}\"\n}}\n}}\n}}"); assert_eq!(option_in(&f(&format!("-novid {}", sys::option()))), Some(true)); assert_eq!(option_in(&f("-novid")), Some(false)); assert_eq!(option_in("x"), None); }
    #[test] fn finds_the_language() { assert_eq!(language_in("\"boot\"\n{\n\t\"UILanguage\"\t\t\"schinese\"\n\t\"AudioLanguage\"\t\t\"english\"\n}"), Some("zh".into())); assert_eq!(language_in("\"UILanguage\" \"brazilian\""), Some("pt".into())); assert_eq!(language_in("\"UILanguage\" \"klingon\""), None); assert_eq!(language_in(""), None); }
    #[test] fn versions() { let order = ["", "replay-archive", "v38", "v38.4", "v39.6", "v39.7", "2.0.0", "v2.1.0", "2.1.1", "2.2.0", "2.10.0", "3.0.0"]; for w in order.windows(2) { assert!(num(w[0]) <= num(w[1]), "{w:?}"); } assert!(num("v39.7") < num(VERSION)); assert_eq!(num("v2.1.0"), num("2.1.0")); assert!(num("2.9.0") < num("2.10.0")); assert_eq!(VERSION.split('.').count(), 3); }
}
