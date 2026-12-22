//! Small things only Windows can answer or do.
use std::path::PathBuf;
use windows::{core::{w, HSTRING}, Win32::{Foundation::*, System::{Threading::CreateMutexW, WinRT::*}, UI::{HiDpi::*, Shell::ShellExecuteW, WindowsAndMessaging::*}}};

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
