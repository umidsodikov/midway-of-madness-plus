//! Midway of Madness Plus. Reads what Dota sends through Valve's Game State Integration and what is visible on screen.
//! No game memory, no injection, no automated input.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod achread;
mod check;
mod draw;
mod hub;
mod iconmatch;
mod import;
mod jobs;
mod keys;
mod pics;
mod pins;
mod place;
mod screen;
mod server;
mod shot;
mod sign;
mod update;
// what differs between the systems: the same names, once for Windows and once in linux/
#[cfg_attr(target_os = "linux", path = "linux/capture.rs")] mod capture;
#[cfg_attr(target_os = "linux", path = "linux/letters.rs")] mod letters;
#[cfg_attr(target_os = "linux", path = "linux/ocr.rs")] mod ocr;
#[cfg_attr(target_os = "linux", path = "linux/overlay.rs")] mod overlay;
#[cfg_attr(target_os = "linux", path = "linux/standin.rs")] mod standin;
#[cfg_attr(target_os = "linux", path = "linux/sys.rs")] mod sys;
#[cfg_attr(target_os = "linux", path = "linux/window.rs")] mod window;
#[cfg(target_os = "linux")] #[path = "linux/nn.rs"] mod nn;

use std::path::PathBuf;
use sys::say;
/// the only place the number is set is Cargo.toml; what the numbers mean is in CHANGELOG.md
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const AGENT: &str = "midway-of-madness-plus";

pub fn root_dir() -> PathBuf { if let Ok(d) = std::env::var("MOM_ROOT") { return d.into(); } std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| ".".into()) }
fn sub(n: &str) -> PathBuf { let d = root_dir().join(n); let _ = std::fs::create_dir_all(&d); d }
pub fn data_dir() -> PathBuf { sub("data") }
pub fn logs_dir() -> PathBuf { sub("logs") }
pub fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
/// one line in the app's log with the time; files are cut at 3 MB and one old file is kept
pub fn log(m: &str) { add_line("app_log.txt", &format!("{:.3} {}", now() as f64 / 1000.0, m), 3_000_000, 1); }
pub fn add_line(name: &str, line: &str, cap: u64, keep: usize) {
    use std::io::Write; static L: std::sync::Mutex<()> = std::sync::Mutex::new(()); let _g = L.lock().unwrap_or_else(|e| e.into_inner()); let d = logs_dir(); let p = d.join(name);
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > cap) { for i in (1..keep).rev() { let _ = std::fs::rename(d.join(format!("{name}.{i}")), d.join(format!("{name}.{}", i + 1))); } let _ = std::fs::rename(&p, d.join(format!("{name}.1"))); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) { let _ = writeln!(f, "{}", line.replace(['\r', '\n'], " ")); }
}

fn main() {
    sys::prepare();
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(|s| s.as_str()) { Some("--check") => return check::run(&a[1..]), Some("--crop") => return check::crop(&a[1..]), Some("--marks") => return check::marks(&a[1..]), Some("--souvenirs") => return check::souvenirs(&a[1..]), Some("--achievements") => return check::achievements(&a[1..]), Some("--import") => { import::cli(&a[1], &a[2]); return } Some("--grab") => return check::grab(&a[1]), Some("--show") => return standin::show(&a[1..]), Some("--trial") => { overlay_trial(&a[1]); return } _ => {} }
    let updated = update::arrived(&a);
    if !sys::first() && std::env::var("MOM_PORT").is_err() { window::show_other(); return; }
    // what went wrong ends up in the log and, as a short note, in the window
    std::panic::set_hook(Box::new(|i| { let m = i.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| i.payload().downcast_ref::<String>().cloned()).unwrap_or_default(); log(&format!("ERROR in {}: {m} at {}", std::thread::current().name().unwrap_or("?"), i.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default())); }));
    log(&format!("{VERSION} starting")); hub::start(); jobs::look_language();
    if !server::start() { say(&hub::with(|e| e.d.say("Port {n} is used by another program, so Dota can't reach the app. Close the other program and start again.", &[("n", &server::port().to_string())]))); return; }
    update::tidy();
    if hub::with(|e| e.p.setup) { let s = jobs::setup(); if s["file"] != true { jobs::install(); } }
    iconmatch::warm(); iconmatch::warm_heroes(); overlay::start(); screen::start(); jobs::start();
    if a.iter().any(|x| x == "--no-window") { while !hub::QUIT.load(std::sync::atomic::Ordering::Relaxed) { std::thread::sleep(std::time::Duration::from_millis(200)); } std::thread::sleep(std::time::Duration::from_secs(3)); update::settle(); return; }
    window::run(updated); update::settle();
}
fn overlay_trial(out: &str) { hub::start(); overlay::start(); hub::QUIT.store(true, std::sync::atomic::Ordering::Relaxed); std::thread::sleep(std::time::Duration::from_millis(900)); let r = overlay::trial(); let _ = std::fs::write(out, r); overlay::end(); }
