// Background jobs: download match data, keep Dota's GSI config installed, copy Dota's console log tail,
// and open the advisor page as its own app window on the second monitor.
use crate::{log, root_dir};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const BASE: &str = "https://midway-of-madness-wiki.pages.dev/data/";
const FILES: [&str; 6] = ["items.json", "souvenirs.json", "affixes.json", "item_winrates.json", "winrates.json", "icons_manifest.json"];
pub const CFG: &str = include_str!("../../mom-html/gamestate_integration_mom_advisor.cfg");

pub fn start_background() {
    std::thread::spawn(|| loop {
        update_data();
        std::thread::sleep(Duration::from_secs(3 * 3600));
    });
    std::thread::spawn(|| {
        let dota = find_dota();
        match &dota { Some(d) => log(&format!("Dota 2 found at {}", d.display())), None => log("Dota 2 folder not found (GSI config not installed)") }
        if let Some(d) = &dota { install_cfg(d); }
        let (mut seen, mut gone) = (false, 0);
        loop {
            if let Some(d) = &dota { copy_console_tail(d); }
            // v28: close together with Dota (only after Dota was seen running in this session)
            if crate::ocr::dota_running() { seen = true; gone = 0; } else if seen { gone += 1; }
            if seen && gone >= 2 && crate::config::on("auto_exit") { log("Dota closed: closing the advisor too (Settings > Close with Dota)"); shared_quit(); }
            std::thread::sleep(Duration::from_secs(15));
        }
    });
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(8)); if crate::config::on("update_check") { check_update(); } });
}

fn shared_quit() { crate::shared::with(|s| s.quit = true); }

// ---- v28: is there a newer release on GitHub? (one small request on start; Settings can turn it off) ----
static UPDATE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
const REPO: &str = "umidsodikov/midway-of-madness-plus";
// v38.1: minor versions count too (v38.1 is newer than v38)
fn ver_num(v: &str) -> u32 { let mut p = v.trim_start_matches(['v', 'V']).split(|c: char| !c.is_ascii_digit()).map(|n| n.parse::<u32>().unwrap_or(0)); p.next().unwrap_or(0) * 100 + p.next().unwrap_or(0).min(99) }
fn check_update() {
    match ureq::get(&format!("https://api.github.com/repos/{}/releases/latest", REPO)).set("User-Agent", "midway-of-madness-plus").timeout(Duration::from_secs(20)).call() {
        Ok(r) => if let Ok(v) = r.into_string().map(|t| serde_json::from_str::<serde_json::Value>(&t).unwrap_or_default()) {
            let tag = v["tag_name"].as_str().unwrap_or("").to_string();
            if !tag.is_empty() { if let Ok(mut g) = UPDATE.lock() { *g = tag.clone(); } if ver_num(&tag) > ver_num(crate::diag::BUILD) { log(&format!("a newer version is out: {}", tag)); } }
        },
        Err(e) => log(&format!("update check failed: {}", e)),
    }
}
pub fn update_info() -> String {
    let latest = UPDATE.lock().map(|g| g.clone()).unwrap_or_default();
    serde_json::json!({"current": crate::diag::BUILD, "latest": latest, "newer": !latest.is_empty() && ver_num(&latest) > ver_num(crate::diag::BUILD),
        "url": format!("https://github.com/{}/releases/latest", REPO)}).to_string()
}

fn fresh(p: &Path, hours: u64) -> bool {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .map(|age| age < Duration::from_secs(hours * 3600)).unwrap_or(false)
}

pub fn update_data() {
    let dir = crate::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    // v28: "daily data" on = refresh every few hours; off = only fetch files that are missing
    let daily = crate::config::on("daily_data");
    let mut failed = Vec::new();
    for f in FILES {
        let dest = dir.join(f);
        if fresh(&dest, 3) || (!daily && dest.exists()) { continue; }
        match ureq::get(&format!("{}{}", BASE, f)).timeout(Duration::from_secs(60)).call() {
            Ok(r) => {
                let mut buf = Vec::new();
                if std::io::Read::read_to_end(&mut r.into_reader(), &mut buf).is_ok() && buf.len() > 2 {
                    let tmp = dir.join(format!("{}.tmp", f));
                    if std::fs::write(&tmp, &buf).is_ok() { let _ = std::fs::rename(&tmp, &dest); log(&format!("updated {}", f)); }
                }
            }
            Err(e) => { log(&format!("could not update {}: {} (using saved copy)", f, e)); failed.push(f); }
        }
    }
    // the project's daily check (GitHub Action): when it last checked the data, and a checked copy if the wiki was down
    if daily { if let Some(b) = fetch(&format!("{}data/checked.json", RAW)) { let _ = std::fs::write(dir.join("checked.json"), &b); } }
    for f in failed { if !dir.join(f).exists() { if let Some(b) = fetch(&format!("{}data/{}", RAW, f)) { let _ = std::fs::write(dir.join(f), &b); log(&format!("{} taken from the checked copy on GitHub", f)); } } }
    // v39: replays the project's cloud reader read (GitHub Actions, see cloud/ in the repository), joined with your own
    if daily && !fresh(&dir.join("replays").join("rp_cloud.jsonl"), 3) { crate::replays::cloud_update(); }
}

const RAW: &str = "https://raw.githubusercontent.com/umidsodikov/midway-of-madness-plus/main/";
fn fetch(url: &str) -> Option<Vec<u8>> {
    let r = ureq::get(url).timeout(Duration::from_secs(60)).call().ok()?;
    let mut b = Vec::new(); std::io::Read::read_to_end(&mut r.into_reader(), &mut b).ok()?;
    if b.len() > 2 { Some(b) } else { None }
}

pub fn find_dota() -> Option<PathBuf> {
    use winreg::enums::*;
    use winreg::RegKey;
    let mut steam: Option<String> = None;
    for (hive, key, val) in [(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath"), (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"), (HKEY_LOCAL_MACHINE, "SOFTWARE\\Valve\\Steam", "InstallPath")] {
        if let Ok(k) = RegKey::predef(hive).open_subkey(key) {
            if let Ok(v) = k.get_value::<String, _>(val) { steam = Some(v); break; }
        }
    }
    let steam = steam?;
    let mut libs = vec![steam.clone()];
    if let Ok(vdf) = std::fs::read_to_string(Path::new(&steam).join("steamapps").join("libraryfolders.vdf")) {
        for line in vdf.lines() {
            let t = line.trim();
            if t.starts_with("\"path\"") {
                let parts: Vec<&str> = t.split('"').collect();
                if parts.len() >= 4 { libs.push(parts[3].replace("\\\\", "\\")); }
            }
        }
    }
    libs.into_iter().map(|l| Path::new(&l).join("steamapps").join("common").join("dota 2 beta")).find(|p| p.exists())
}

fn install_cfg(dota: &Path) {
    let dst = dota.join("game").join("dota").join("cfg").join("gamestate_integration").join("gamestate_integration_mom_advisor.cfg");
    let src = std::fs::read_to_string(crate::app_dir().join("gamestate_integration_mom_advisor.cfg")).unwrap_or_else(|_| CFG.to_string());
    if std::fs::read_to_string(&dst).map(|c| c == src).unwrap_or(false) { return; }
    if let Some(p) = dst.parent() { let _ = std::fs::create_dir_all(p); }
    match std::fs::write(&dst, src) { Ok(_) => log("installed/updated the Dota game-data config (restart Dota once)"), Err(e) => log(&format!("could not write GSI config: {}", e)) }
}

fn copy_console_tail(dota: &Path) {
    use std::io::{Read, Seek, SeekFrom};
    let p = dota.join("game").join("dota").join("console.log");
    let Ok(mut f) = std::fs::File::open(&p) else { return };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let n = len.min(3 * 1024 * 1024);
    if f.seek(SeekFrom::Start(len - n)).is_err() { return; }
    let mut buf = Vec::with_capacity(n as usize);
    if f.take(n).read_to_end(&mut buf).is_ok() { let _ = std::fs::write(crate::logs_dir().join("dota_console_tail.log"), buf); }
}

// ---- open the advisor page in its own window ----

fn monitors() -> Vec<(windows::Win32::Foundation::RECT, bool)> {
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        unsafe {
            let v = &mut *(data.0 as *mut Vec<(RECT, bool)>);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(h, &mut mi).as_bool() { v.push((mi.rcWork, mi.dwFlags & 1 != 0)); }
        }
        TRUE
    }
    let mut v: Vec<(RECT, bool)> = Vec::new();
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v
}

pub fn monitor_rects() -> Vec<windows::Win32::Foundation::RECT> { monitors().into_iter().map(|(r, _)| r).collect() }

pub fn ui_monitor_rect() -> Option<windows::Win32::Foundation::RECT> {
    let m = monitors();
    m.iter().find(|(_, primary)| !*primary).or(m.first()).map(|(r, _)| *r)
}


// ---- v27: first-run setup check (shown in the page for new users) ----
fn steam_path() -> Option<String> {
    use winreg::enums::*;
    use winreg::RegKey;
    for (hive, key, val) in [(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath"), (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"), (HKEY_LOCAL_MACHINE, "SOFTWARE\\Valve\\Steam", "InstallPath")] {
        if let Ok(k) = RegKey::predef(hive).open_subkey(key) { if let Ok(v) = k.get_value::<String, _>(val) { return Some(v); } }
    }
    None
}

/// the text of the block that follows `"key"` (from its opening brace to the matching one)
fn vdf_block<'a>(t: &'a str, key: &str, from: usize) -> Option<(usize, &'a str)> {
    let pat = format!("\"{}\"", key);
    let mut at = from;
    while let Some(i) = t[at..].find(&pat) {
        let s = at + i + pat.len();
        let rest = t[s..].trim_start();
        if rest.starts_with('{') {
            let open = t.len() - rest.len();
            let mut depth = 0i32;
            for (k, c) in t[open..].char_indices() {
                if c == '{' { depth += 1; } else if c == '}' { depth -= 1; if depth == 0 { return Some((open, &t[open..open + k + 1])); } }
            }
            return None;
        }
        at = s;
    }
    None
}

/// Dota's launch options in Steam: Some(true) when -gamestateintegration is set for any Steam account on this PC
fn launch_option_set() -> Option<bool> {
    let steam = steam_path()?;
    let ud = Path::new(&steam).join("userdata");
    let mut seen = false;
    for e in std::fs::read_dir(&ud).ok()?.flatten() {
        let Ok(t) = std::fs::read_to_string(e.path().join("config").join("localconfig.vdf")) else { continue };
        let Some((a, apps)) = vdf_block(&t, "apps", 0) else { continue };
        let _ = a;
        let Some((_, dota)) = vdf_block(apps, "570", 0) else { continue };
        seen = true;
        for line in dota.lines() {
            let l = line.trim();
            if l.starts_with("\"LaunchOptions\"") && l.to_lowercase().contains("-gamestateintegration") { return Some(true); }
        }
    }
    if seen { Some(false) } else { None }
}

fn cfg_path(dota: &Path) -> PathBuf { dota.join("game").join("dota").join("cfg").join("gamestate_integration").join("gamestate_integration_mom_advisor.cfg") }

pub fn setup_status() -> String {
    let dota = find_dota();
    let cfg = dota.as_ref().map(|d| cfg_path(d).exists()).unwrap_or(false);
    let launch = match launch_option_set() { Some(true) => "true", Some(false) => "false", None => "null" };
    let gsi = crate::data_dir().join("gsi_seen").exists() || crate::logs_dir().join("gsi_log.jsonl").exists() || crate::shared::with(|s| s.posts > 0);
    let running = crate::shared::with(|s| s.gsi_time.map(|t| t.elapsed().as_secs() < 30).unwrap_or(false));
    let d = dota.map(|d| d.display().to_string()).unwrap_or_default();
    format!("{{\"dota\":{},\"cfg\":{},\"launch\":{},\"gsi\":{},\"live\":{}}}", serde_json::Value::from(d), cfg, launch, gsi, running)
}

pub fn install_now() -> String {
    match find_dota() {
        Some(d) => { install_cfg(&d); if cfg_path(&d).exists() { "ok".into() } else { "could not write the file (see logs\\advisor_log.txt)".into() } }
        None => "Dota 2 folder not found".into(),
    }
}
