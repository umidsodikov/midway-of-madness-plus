//! The program's window on Linux: the local page in a browser window of its own, or in a tab of the usual browser. The app itself needs no window library,
//! so one program runs on every distribution. The app goes on when the window is closed; it ends with Dota, from the tray or with Quit in the settings.
use crate::{hub, log, server::port, sys};
use std::{process::Command, sync::atomic::Ordering::Relaxed};

fn address() -> String { format!("http://127.0.0.1:{}/", port()) }
/// browsers that can show a page without tabs and address bar
const APPS: [&str; 12] = ["google-chrome-stable", "google-chrome", "chromium", "chromium-browser", "brave-browser", "brave", "vivaldi-stable", "vivaldi", "microsoft-edge-stable", "microsoft-edge", "com.google.Chrome", "org.chromium.Chromium"];
fn find(n: &str) -> Option<std::path::PathBuf> { let p = std::env::var_os("PATH").unwrap_or_default(); let mut d: Vec<_> = std::env::split_paths(&p).collect(); d.extend(["/var/lib/flatpak/exports/bin".into(), sys::home().join(".local/share/flatpak/exports/bin")]); d.into_iter().map(|d| d.join(n)).find(|f| f.is_file()) }
pub fn show() {
    if std::env::var_os("MOM_NO_BROWSER").is_some() { return; }
    for n in APPS { if let Some(f) = find(n) { if sys::run(Command::new(f).arg(format!("--app={}", address()))) { log(&format!("window opened with {n}")); return; } } }
    log("window opened in the usual browser"); sys::open(&address());
}
/// the page itself becomes compact; its size belongs to the browser
pub fn compact(_: bool) {}
/// a second start only opens the window of the first one
pub fn show_other() { if !sys::wake(port()) { sys::open(&address()); } }
/// after an update the page of the old version is still open and loads itself again
pub fn run(updated: bool) { println!("Midway of Madness Plus {}: {}\nQuit from the tray icon, in the settings, or with Ctrl+C here.", crate::VERSION, address()); if !updated { show(); } while !hub::QUIT.load(Relaxed) { std::thread::sleep(std::time::Duration::from_millis(300)); } std::thread::sleep(std::time::Duration::from_secs(3)); }
