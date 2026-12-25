//! Small things only Linux can answer or do.
use crate::update::{Part, plain, read};
use std::{ffi::OsString, io::{Read, Write}, os::unix::{fs::PermissionsExt, process::CommandExt}, path::{Path, PathBuf}, process::{Command, Stdio}};

/// names of the running programs: Dota, and this app before 2.0.0 (there was none for Linux)
pub const DOTA: &str = "dota2"; pub const OLD: &str = "";
fn var(k: &str) -> Option<String> { std::env::var(k).ok().filter(|v| !v.is_empty()) }
/// Since patch 7.39 Dota draws straight to Wayland, where no program may see or cover another one's window. With this option it goes through X11 again.
pub fn wayland() -> bool { var("WAYLAND_DISPLAY").is_some() || var("XDG_SESSION_TYPE").is_some_and(|t| t == "wayland") }
/// what the player adds to Dota's launch options
pub fn option() -> &'static str { if wayland() { "SDL_VIDEO_DRIVER=x11 %command% -gamestateintegration" } else { "-gamestateintegration" } }
/// why Dota's file could not be written
pub const NO_WRITE: &str = "The app was not allowed to write into the Dota folder.";
pub fn prepare() {}
/// false when the app is already running; the lock goes away with the program
pub fn first() -> bool {
    static L: std::sync::OnceLock<std::fs::File> = std::sync::OnceLock::new();
    let Ok(f) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(crate::data_dir().join("lock")) else { return true }; let free = !matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)); let _ = L.set(f); free
}
pub fn reader_thread() {}
/// a message even without a window: in the terminal, and as a notification when the desktop has them
pub fn say(t: &str) { eprintln!("{t}"); run(Command::new("notify-send").args(["-a", "Midway of Madness Plus", "Midway of Madness Plus", t])); }
/// starts a program and does not wait for it; false when there is none with this name
pub fn run(c: &mut Command) -> bool { match c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() { Ok(mut p) => { std::thread::spawn(move || p.wait()); true } Err(_) => false } }
/// a page or a folder, in the program the desktop has for it
pub fn open(t: &str) { if !run(Command::new("xdg-open").arg(t)) { say(t); } }
pub fn home() -> PathBuf { var("HOME").unwrap_or_else(|| "/".into()).into() }
/// folders Steam can be installed in: from the distribution or Valve, as a Flatpak, as a Snap
pub fn steam() -> Vec<PathBuf> { let h = home(); let data = var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| h.join(".local/share")); vec![h.join(".steam/steam"), h.join(".steam/root"), data.join("Steam"), h.join(".local/share/Steam"), h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"), h.join(".var/app/com.valvesoftware.Steam/data/Steam"), h.join("snap/steam/common/.local/share/Steam")] }
/// names of all running programs, as far as this user may see them
pub fn programs() -> Option<Vec<(u32, String)>> { Some(std::fs::read_dir("/proc").ok()?.flatten().filter_map(|e| { let id: u32 = e.file_name().to_str()?.parse().ok()?; Some((id, name_of(id)?)) }).collect()) }
pub fn name_of(id: u32) -> Option<String> { Some(std::fs::read_to_string(format!("/proc/{id}/comm")).ok()?.trim().to_lowercase()) }
/// asks the app that is already running to show its window
pub fn wake(port: u16) -> bool { let ask = || -> std::io::Result<bool> { let mut s = std::net::TcpStream::connect(("127.0.0.1", port))?; s.set_read_timeout(Some(std::time::Duration::from_secs(3)))?; let b = "{\"what\":\"window\"}"; write!(s, "POST /api/open HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len())?; let mut t = [0u8; 12]; s.read_exact(&mut t)?; Ok(&t[9..] == b"200") }; ask().unwrap_or(false) }

// ---- updates ----
/// how the name of the package for this system ends, and the program in it
pub const PACKAGE: &str = "_linux.tar.gz"; pub const PROGRAM: &str = "midway-of-madness-plus";
pub fn is_program(n: &str) -> bool { n == PROGRAM }
pub fn unpack(b: &[u8]) -> Result<Vec<Part>, String> { let mut t = tar::Archive::new(flate2::read::GzDecoder::new(b)); let mut v = Vec::new(); for f in t.entries().map_err(|e| e.to_string())? { let f = f.map_err(|e| e.to_string())?; if !f.header().entry_type().is_file() { continue; } let n = plain(&f.path().map_err(|e| e.to_string())?.to_string_lossy()).to_string(); if is_program(&n) || n.starts_with("README") || ["LINUX.txt", "THIRD-PARTY.md", "logo.png", "add-to-menu.sh"].contains(&n.as_str()) { v.push((n, read(f)?)); } } Ok(v) }
pub fn may_run(f: &Path) -> std::io::Result<()> { std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)) }
/// the new program takes the place of this one, so it stays in its terminal; only comes back when that failed
pub fn start(exe: &Path, args: &[OsString]) -> std::io::Result<()> { Err(Command::new(exe).args(args).exec()) }
/// nothing to wait for: the old program is gone when the new one runs
pub fn wait(_: u32) {}
