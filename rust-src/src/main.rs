// Midway of Madness advisor - single Windows executable.
// Reads only what Dota 2 sends through Valve's Game State Integration and what is visible on screen
// (like a screenshot tool). No game memory reading, no injection, no automated input.
#![windows_subsystem = "windows"]

mod shared;
mod server;
mod jobs;
mod ocr;
mod overlay;
mod ui;
mod diag;
mod collect;
mod collector;
mod replay;
mod replays;
mod config;
mod marks;
mod iconmatch;
mod achread;

use std::path::PathBuf;

pub fn root_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

// v18 folder layout: the program and README in the main folder, everything else in subfolders
pub fn sub_dir(name: &str) -> PathBuf { let d = root_dir().join(name); let _ = std::fs::create_dir_all(&d); d }
pub fn app_dir() -> PathBuf { sub_dir("app") }     // the advisor page and the Dota config file
pub fn logs_dir() -> PathBuf { sub_dir("logs") }   // logs and game-data samples
pub fn data_dir() -> PathBuf { sub_dir("data") }   // downloaded data, settings, overlay position
// files of the old flat layout move into their subfolder on start
fn migrate_layout() {
    let r = root_dir();
    let mv = |name: &str, to: PathBuf| { let src = r.join(name); if src.is_file() { let dst = to.join(name); if !dst.exists() { let _ = std::fs::rename(&src, &dst); } } };
    for n in ["index.html", "gamestate_integration_mom_advisor.cfg"] { mv(n, app_dir()); }
    for n in ["overlay_pos.txt", "overlay_scale.txt", "overlay_mode.txt"] { mv(n, data_dir()); }
    if let Ok(rd) = std::fs::read_dir(&r) { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string();
        if n.ends_with(".jsonl") || n == "advisor_log.txt" || n == "dota_console_tail.log" || n == "crash.dmp" || n == "shopreader_log.txt" || n == "ocr_selftest.json" { mv(&n, logs_dir()); } } }
    let old = r.join("shots"); let new = r.join("screenshots"); if old.is_dir() && !new.exists() { let _ = std::fs::rename(&old, &new); }
}

pub fn log(msg: &str) {
    use std::io::Write;
    static L: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = L.lock().unwrap_or_else(|e| e.into_inner());
    let p = logs_dir().join("advisor_log.txt");
    let big = std::fs::metadata(&p).map(|m| m.len() > 2_000_000).unwrap_or(false);
    let f = if big { std::fs::File::create(&p) } else { std::fs::OpenOptions::new().create(true).append(true).open(&p) };
    if let Ok(mut f) = f {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{} {}", t, msg);
    }
}

fn main() {
    if let Ok(spec) = std::env::var("MOM_OVERLAY_DUMP") { overlay::dump(&spec); return; }
    if let Ok(spec) = std::env::var("MOM_MARKS_DUMP") { marks::dump(&spec); return; }
    if let Ok(spec) = std::env::var("MOM_ICON_TEST") { ocr::icon_test(&spec); return; }
    unsafe {
        use windows::Win32::UI::HiDpi::*;
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    if std::env::args().any(|a| a == "--run-stats") { replays::stats_cli(); collector::stats_cli(); return; }
    { let a: Vec<String> = std::env::args().collect(); if let Some(i) = a.iter().position(|x| x == "--replay-batch") { replays::batch(a.get(i + 1).and_then(|n| n.parse().ok()).unwrap_or(200)); replays::stats_cli(); return; } }
    // v38: --local-replay <file.dem>: what the local replay reader does with one file (adds an event run to the replay data)
    { let a: Vec<String> = std::env::args().collect(); if let Some(i) = a.iter().position(|x| x == "--local-replay") { for p in &a[i + 1..] { let pb = std::path::PathBuf::from(p); let id = pb.file_stem().and_then(|n| n.to_str()).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0); log(&format!("local replay {}: {:?}", id, replays::local_read(&pb, id))); } replays::stats_cli(); return; } }
    { let a: Vec<String> = std::env::args().collect(); if let Some(i) = a.iter().position(|x| x == "--read-replay") { for p in &a[i + 1..] { replays::cli(p); } return; } }   // v32: rebuild data/run_stats.json and quit
    // one copy at a time: a second start just opens the advisor window
    let first = unsafe {
        use windows::core::w;
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        let _m = CreateMutexW(None, true, w!("MoMAdvisorExe"));
        GetLastError() != ERROR_ALREADY_EXISTS
    };
    if !first && std::env::var("MOM_TEST_PORT").is_err() { ui::show_existing(); return; }
    migrate_layout();
    let _ = std::fs::rename(logs_dir().join("advisor_log.txt"), logs_dir().join("advisor_log_prev.txt"));   // v38.2: keep the last session's log
    let _ = std::fs::write(logs_dir().join("advisor_log.txt"), b"");
    std::panic::set_hook(Box::new(|info| {
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let th = std::thread::current().name().unwrap_or("?").to_string();
        log(&format!("CRASH (panic) in thread {}: {} at {}", th, msg, at));
    }));
    diag::install();
    log("advisor starting");
    diag::startup();
    shared::init();
    if !server::start() {
        unsafe {
            use windows::core::w;
            use windows::Win32::UI::WindowsAndMessaging::*;
            MessageBoxW(None, w!("Port 3000 is busy. Quit the other copy of the advisor (tray icon > Quit) and start Midway of Madness Plus again."), w!("Midway of Madness Plus"), MB_OK | MB_ICONWARNING);
        }
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let has = |a: &str| args.iter().any(|x| x == a);
    if !args.is_empty() && args.len() > 1 { log(&format!("options: {}", args[1..].join(" "))); }
    if has("--test-crash") { overlay::TEST_CRASH.store(true, std::sync::atomic::Ordering::Relaxed); }
    jobs::start_background();
    collector::start();
    replays::start();
    collect::backfill();
    if !has("--no-ocr") { iconmatch::warm(); iconmatch::warm_heroes(); ocr::start_reader(); ocr::start_sign_watch(); marks::start(); }
    if !has("--overlay-only") { ui::create(has("--window-only")); }
    if has("--window-only") {
        // no overlay: just wait until the advisor window or /quit asks to stop
        while !shared::with(|s| s.quit) { std::thread::sleep(std::time::Duration::from_millis(300)); }
    } else {
        overlay::run(); // message loop on the main thread until Quit
    }
    log("advisor stopped");
}
