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
        loop {
            if let Some(d) = &dota { copy_console_tail(d); }
            std::thread::sleep(Duration::from_secs(30));
        }
    });
}

fn fresh(p: &Path, hours: u64) -> bool {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .map(|age| age < Duration::from_secs(hours * 3600)).unwrap_or(false)
}

pub fn update_data() {
    let dir = crate::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    for f in FILES {
        let dest = dir.join(f);
        if fresh(&dest, 3) { continue; }
        match ureq::get(&format!("{}{}", BASE, f)).timeout(Duration::from_secs(60)).call() {
            Ok(r) => {
                let mut buf = Vec::new();
                if std::io::Read::read_to_end(&mut r.into_reader(), &mut buf).is_ok() && buf.len() > 2 {
                    let tmp = dir.join(format!("{}.tmp", f));
                    if std::fs::write(&tmp, &buf).is_ok() { let _ = std::fs::rename(&tmp, &dest); log(&format!("updated {}", f)); }
                }
            }
            Err(e) => log(&format!("could not update {}: {} (using saved copy)", f, e)),
        }
    }
}

fn find_dota() -> Option<PathBuf> {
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

