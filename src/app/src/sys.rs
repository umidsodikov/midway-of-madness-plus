//! Small things only Windows can answer or do.
use crate::update::{Part, plain, read};
use std::{ffi::OsString, io::Cursor, os::windows::ffi::OsStrExt, path::{Path, PathBuf}};
use windows::{core::{w, HSTRING, PWSTR}, Win32::{Foundation::*, System::{Threading::*, WinRT::*}, UI::{HiDpi::*, Shell::ShellExecuteW, WindowsAndMessaging::*}}};

/// file names of the running programs: Dota, and this app before 2.0.0
pub const DOTA: &str = "dota2.exe"; pub const OLD: &str = "midway of madness plus.exe";
/// what the player adds to Dota's launch options
pub fn option() -> &'static str { "-gamestateintegration" }
/// why Dota's file could not be written
pub const NO_WRITE: &str = "Windows did not allow writing into the Dota folder.";
pub fn prepare() { unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); } }
/// false when the app is already running
pub fn first() -> bool { unsafe { let _m = CreateMutexW(None, true, w!("MoMPlus40")); GetLastError() != ERROR_ALREADY_EXISTS } }
/// before the first text is read in a thread
pub fn reader_thread() { unsafe { let _ = RoInitialize(RO_INIT_MULTITHREADED); } }
pub fn say(t: &str) { unsafe { MessageBoxW(None, &HSTRING::from(t), w!("Midway of Madness Plus"), MB_OK | MB_ICONWARNING); } }
/// a page, a folder or a settings page, in the program Windows has for it
pub fn open(t: &str) { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(t), None, None, SW_SHOWNORMAL); } }
/// folders Steam can be installed in, the likeliest first
pub fn steam() -> Vec<PathBuf> { use winreg::{enums::*, RegKey}; [(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath"), (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"), (HKEY_LOCAL_MACHINE, "SOFTWARE\\Valve\\Steam", "InstallPath")].iter().filter_map(|(h, k, v)| RegKey::predef(*h).open_subkey(k).ok()?.get_value::<String, _>(v).ok()).map(PathBuf::from).collect() }

// ---- updates ----
/// how the name of the package for this system ends, and the program in it
pub const PACKAGE: &str = ".zip"; #[cfg(test)] pub const PROGRAM: &str = "Midway of Madness Plus v2.exe";
pub fn is_program(n: &str) -> bool { n.to_lowercase().ends_with(".exe") }
pub fn unpack(b: &[u8]) -> Result<Vec<Part>, String> { let mut z = zip::ZipArchive::new(Cursor::new(b)).map_err(|e| e.to_string())?; let mut v = Vec::new(); for i in 0..z.len() { let f = z.by_index(i).map_err(|e| e.to_string())?; let n = plain(f.name()).to_string(); if is_program(&n) || n.starts_with("README") { v.push((n, read(f)?)); } } Ok(v) }
pub fn may_run(_: &Path) -> std::io::Result<()> { Ok(()) }
/// Without handing down open handles, which std's Command always does: Dota's connections to the old program would stay open in the new one.
pub fn start(exe: &Path, args: &[OsString]) -> std::io::Result<()> {
    let mut line = OsString::from("\""); line.push(exe); line.push("\""); for a in args { line.push(" \""); line.push(a); line.push("\""); } let mut line: Vec<u16> = line.encode_wide().chain([0]).collect();
    unsafe { let (s, mut p) = (STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }, PROCESS_INFORMATION::default()); CreateProcessW(&HSTRING::from(exe.as_os_str()), PWSTR(line.as_mut_ptr()), None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &s, &mut p)?; let _ = CloseHandle(p.hProcess); let _ = CloseHandle(p.hThread); } Ok(())
}
/// until a program has ended, at most 15 s
pub fn wait(id: u32) { unsafe { if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, id) { WaitForSingleObject(h, 15_000); let _ = CloseHandle(h); } } }
