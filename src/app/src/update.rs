//! Looks for a new version and puts it in place of the running one: download from the release page, compare with the checksum GitHub gives,
//! swap the program file, start again. Nothing is installed without a click unless "Install updates by itself" is on. In `data` only `updated.txt` is written.
use crate::{AGENT, VERSION, capture, data_dir, hub::{self, QUIT}, jobs::{REPO, get, nap}, log, now, sys};
use serde_json::Value;
use std::{ffi::OsString, fs, io::Read, path::{Path, PathBuf}, sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}}, time::Duration};

/// given to the new program with the number of the old one, which has to be gone first
pub const AGAIN: &str = "--after-update";
/// larger than any release, so a wrong answer can't fill the memory
const MOST: u64 = 300_000_000;
#[derive(Debug, Clone, PartialEq)] struct New { tag: String, file: Option<File> }
#[derive(Debug, Clone, PartialEq)] struct File { url: String, size: u64, sha: String }
static NEW: Mutex<Option<New>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
/// the app is to close with Dota and not to start again after the update that is running
static CLOSE: AtomicBool = AtomicBool::new(false);
/// held while the program file is swapped and the new one started, so the app never ends halfway
static SWAP: Mutex<()> = Mutex::new(());
/// the program to start when this one ends
static NEXT: Mutex<Option<PathBuf>> = Mutex::new(None);
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// versions in order. The old numbering ran from v1 to v39.7, then came 2.0.0: three numbers are always newer than one or two.
fn num(v: &str) -> (bool, u32, u32, u32) { let p: Vec<u32> = v.trim_start_matches(['v', 'V']).split('.').map(|n| n.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).collect(); let g = |i: usize| p.get(i).copied().unwrap_or(0); (p.len() >= 3, g(0), g(1), g(2)) }

// ---- looking ----
pub fn watch() {
    let (mut due, mut tried, mut had) = (0, String::new(), false);
    while !QUIT.load(Relaxed) {
        let (look_on, auto, exit, free) = hub::with(|e| (e.p.on("update_check"), e.p.on("auto_update"), e.p.on("auto_exit"), !e.g.live() && e.shop.is_none())); let dota = capture::running(sys::DOTA); had |= dota == Some(true);
        if (look_on || auto) && now() >= due { look(); tried.clear(); due = now() + 6 * 3_600_000; }
        // never by itself while Dota is open. When the app closes with Dota anyway, the new version waits for the next start.
        let new = lock(&NEW).clone(); if auto && free && let Some(n) = new && n.file.is_some() && n.tag != tried && fs::read_to_string(done()).ok().as_deref() != Some(&n.tag) && dota == Some(false) { tried = n.tag; install(!(had && exit)); }
        nap(5);
    }
}
/// the version put in place last. Should a release carry the wrong number inside, it is not installed again and again.
fn done() -> PathBuf { data_dir().join("updated.txt") }
fn look() {
    let v: Value = match get(&format!("https://api.github.com/repos/{REPO}/releases/latest")) { Ok(t) => serde_json::from_str(&t).unwrap_or(Value::Null), Err(e) => { log(&format!("could not look for updates: {e}")); return } };
    let n = newer(&v, sys::PACKAGE); hub::app("update_can", n.as_ref().is_some_and(|n| n.file.is_some()).into()); hub::app("update", n.as_ref().map(|n| n.tag.clone()).into()); *lock(&NEW) = n;
}
/// the release when it is newer than this program, with the file for this system when it is there and has a checksum
fn newer(v: &Value, package: &str) -> Option<New> {
    let tag = v["tag_name"].as_str().filter(|t| num(t) > num(VERSION))?; let from = format!("https://github.com/{REPO}/releases/download/");
    let file = v["assets"].as_array().into_iter().flatten().find(|a| a["name"] == format!("MidwayOfMadnessPlus_{tag}{package}")).filter(|_| cfg!(target_arch = "x86_64")).and_then(|a| Some(File { url: a["browser_download_url"].as_str().filter(|u| u.starts_with(&from))?.into(), size: a["size"].as_u64().filter(|s| *s < MOST)?, sha: a["digest"].as_str()?.strip_prefix("sha256:").filter(|s| s.len() == 64)?.to_lowercase() }));
    Some(New { tag: tag.into(), file })
}

// ---- installing ----
/// false when there is nothing to install or it is already being done
pub fn install(restart: bool) -> bool {
    let Some(New { tag, file: Some(f) }) = lock(&NEW).clone() else { return false }; if BUSY.swap(true, Relaxed) { return false; } CLOSE.store(!restart, Relaxed);
    std::thread::Builder::new().name("install".into()).spawn(move || match put(&tag, &f) {
        Ok(exe) => { if QUIT.load(Relaxed) { return; } if !CLOSE.load(Relaxed) { *lock(&NEXT) = Some(exe); hub::app("update_step", "restart".into()); } hub::quit(); }
        Err(e) => { log(&format!("{tag} not installed: {e}")); hub::app("update_step", "failed".into()); BUSY.store(false, Relaxed); }
    }).is_ok()
}
/// true while an update is running; the app then closes when that is done
pub fn hold() -> bool { let b = BUSY.load(Relaxed); if b { CLOSE.store(true, Relaxed); } b }
/// waits for a swap or a start that is going on
pub fn settle() { drop(lock(&SWAP)); }
fn put(tag: &str, f: &File) -> Result<PathBuf, String> {
    log(&format!("downloading {tag}")); hub::app("update_step", 0.into()); let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let files = sys::unpack(&download(f, &|n| hub::app("update_step", n.into()))?)?; let _g = lock(&SWAP); if QUIT.load(Relaxed) { return Err("the app was closed".into()); }
    swap(files, &exe)?; hub::save(&done(), tag); log(&format!("{tag} is in place")); Ok(exe)
}
fn download(f: &File, step: &dyn Fn(u64)) -> Result<Vec<u8>, String> {
    let a = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(30)).build();
    let mut r = a.get(&f.url).set("User-Agent", AGENT).call().map_err(|e| match e { ureq::Error::Status(c, _) => format!("answer {c}"), _ => "no connection".into() })?.into_reader().take(f.size + 1);
    let mut all = Vec::with_capacity(f.size as usize); let mut b = vec![0; 1 << 16];
    loop { if QUIT.load(Relaxed) { return Err("the app was closed".into()); } let n = r.read(&mut b).map_err(|e| format!("the download stopped: {e}"))?; if n == 0 { break; } all.extend_from_slice(&b[..n]); step((all.len() as u64 * 100 / f.size.max(1)).min(100)); }
    let sha: String = ring::digest::digest(&ring::digest::SHA256, &all).as_ref().iter().map(|b| format!("{b:02x}")).collect(); if all.len() as u64 != f.size || sha != f.sha { return Err("the download is damaged".into()); } Ok(all)
}
/// one file of a package: its name without folders, and what is in it
pub type Part = (String, Vec<u8>);
/// The name without folders; the zip is packed with "\" in it. Names are only compared and joined to the program's own folder, so none can lead out of it.
pub fn plain(n: &str) -> &str { n.rsplit(['/', '\\']).next().unwrap_or(n) }
pub fn read(r: impl Read) -> Result<Vec<u8>, String> { let mut b = Vec::new(); r.take(MOST).read_to_end(&mut b).map_err(|e| e.to_string())?; Ok(b) }
fn beside(exe: &Path, end: &str) -> PathBuf { let mut n: OsString = exe.into(); n.push(end); n.into() }
/// A running program can be renamed but not overwritten: the old one steps aside and is removed at the next start. Its name stays, so shortcuts keep working.
fn swap(files: Vec<Part>, exe: &Path) -> Result<(), String> {
    let (program, rest): (Vec<Part>, Vec<Part>) = files.into_iter().partition(|f| sys::is_program(&f.0)); let [(_, program)] = &program[..] else { return Err(format!("{} programs in the package", program.len())) };
    let (new, old) = (beside(exe, ".new"), beside(exe, ".old")); let why = |e: std::io::Error| e.to_string();
    fs::write(&new, program).and_then(|_| sys::may_run(&new)).and_then(|_| fs::OpenOptions::new().write(true).open(&new)?.sync_all()).map_err(why)?;
    if old.exists() { fs::remove_file(&old).map_err(why)?; } fs::rename(exe, &old).map_err(why)?; if let Err(e) = fs::rename(&new, exe) { let _ = fs::rename(&old, exe); return Err(e.to_string()); }
    // the guides are only renewed where they are, so a program that was moved somewhere alone stays alone
    for (n, b) in rest { let p = exe.with_file_name(&n); if p.is_file() && let Err(e) = fs::write(&p, b) { log(&format!("{n} not renewed: {e}")); } } Ok(())
}
/// the last thing the old program does: start the new one. When that is not possible the old one comes back.
pub fn leave() {
    let _g = lock(&SWAP); let Some(exe) = lock(&NEXT).take() else { return }; let args = again(std::env::args_os().skip(1)); let Err(e) = sys::start(&exe, &args) else { return };
    log(&format!("the new version does not start ({e}), going back")); if fs::rename(&exe, beside(&exe, ".new")).and_then(|_| fs::rename(beside(&exe, ".old"), &exe)).is_ok() { let _ = sys::start(&exe, &args); }
}
/// what the player started the program with, and the mark for the new one
fn again(a: impl Iterator<Item = OsString>) -> Vec<OsString> { let mut a: Vec<OsString> = a.collect(); if let Some(i) = a.iter().position(|x| x == AGAIN) { a.truncate(i); } a.push(AGAIN.into()); a.push(std::process::id().to_string().into()); a }
/// true when this start comes from an update; then the old program has ended
pub fn arrived(a: &[String]) -> bool { let Some(i) = a.iter().position(|x| x == AGAIN) else { return false }; if let Some(p) = a.get(i + 1).and_then(|p| p.parse().ok()) { sys::wait(p); } true }
/// takes away what an update left behind
pub fn tidy() { if let Ok(exe) = std::env::current_exe() { for end in [".old", ".new"] { let _ = fs::remove_file(beside(&exe, end)); } } }

#[cfg(test)]
mod t { use super::*; use serde_json::json;
    #[test] fn versions() { let order = ["", "replay-archive", "v38", "v38.4", "v39.6", "v39.7", "2.0.0", "v2.1.0", "2.1.1", "2.2.0", "2.10.0", "3.0.0"]; for w in order.windows(2) { assert!(num(w[0]) <= num(w[1]), "{w:?}"); } assert!(num("v39.7") < num(VERSION)); assert_eq!(num("v2.1.0"), num("2.1.0")); assert!(num("2.9.0") < num("2.10.0")); assert_eq!(VERSION.split('.').count(), 3); }
    fn release(tag: &str, name: &str, url: &str, digest: Value) -> Value { json!({"tag_name": tag, "assets": [{"name": "other.txt"}, {"name": format!("MidwayOfMadnessPlus_{tag}{name}"), "browser_download_url": url, "size": 5, "digest": digest}]}) }
    #[test] fn takes_only_a_newer_release_with_a_checksum() {
        let (url, sha) = (format!("https://github.com/{REPO}/releases/download/v99.0.0/a.zip"), "AB".repeat(32)); let good: Value = format!("sha256:{sha}").into(); let file = |v: Value| newer(&v, ".zip").expect("newer").file;
        assert_eq!(newer(&release("v99.0.0", ".zip", &url, good.clone()), ".zip"), Some(New { tag: "v99.0.0".into(), file: Some(File { url: url.clone(), size: 5, sha: sha.to_lowercase() }) }));
        for old in [VERSION, "v1.0.0", "v39.7", ""] { assert_eq!(newer(&release(old, ".zip", &url, good.clone()), ".zip"), None); } assert_eq!(newer(&Value::Null, ".zip"), None);
        // then only the download page is offered
        assert_eq!(file(release("v99.0.0", ".zip", &url, Value::Null)), None); assert_eq!(file(release("v99.0.0", ".zip", "https://example.com/a.zip", good.clone())), None); assert_eq!(file(release("v99.0.0", "_linux.tar.gz", &url, good)), None);
    }
    #[test] fn a_damaged_download_is_refused() {
        let s = tiny_http::Server::http("127.0.0.1:0").unwrap(); let url = format!("http://{}/", s.server_addr()); std::thread::spawn(move || for r in s.incoming_requests() { let _ = r.respond(tiny_http::Response::from_string("hello")); });
        let f = |size, sha: &str| download(&File { url: url.clone(), size, sha: sha.into() }, &|_| {}); let sha = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert_eq!(f(5, sha).unwrap(), b"hello"); assert!(f(5, &"0".repeat(64)).is_err()); assert!(f(4, sha).is_err()); assert!(f(6, sha).is_err());
    }
    #[test] fn swaps_the_program_and_keeps_the_rest() {
        let d = std::env::temp_dir().join(format!("mom_swap_{}", std::process::id())); fs::create_dir_all(d.join("data")).unwrap(); let exe = d.join("my own name.exe"); let p = |n: &str, b: &str| (n.to_string(), b.as_bytes().to_vec()); let is = |n: &str| fs::read_to_string(d.join(n)).ok();
        fs::write(&exe, "one").unwrap(); fs::write(d.join("README.txt"), "one").unwrap(); fs::write(d.join("data/profile.json"), "mine").unwrap();
        assert!(swap(vec![p("README.txt", "two")], &exe).is_err()); assert_eq!((is("my own name.exe").as_deref(), is("README.txt").as_deref()), (Some("one"), Some("one")));
        for t in ["two", "three"] { swap(vec![p("README.txt", t), p("README.ru.txt", t), p(sys::PROGRAM, t)], &exe).unwrap(); assert_eq!((is("my own name.exe").as_deref(), is("README.txt").as_deref()), (Some(t), Some(t))); }
        assert_eq!((is("my own name.exe.old").as_deref(), is("my own name.exe.new"), is("README.ru.txt"), is("data/profile.json").as_deref()), (Some("two"), None, None, Some("mine"))); fs::remove_dir_all(d).unwrap();
    }
    #[test] fn names_and_arguments() {
        assert_eq!((plain("v2\\README.txt"), plain("a/b/c"), plain("../../x"), plain("x")), ("README.txt", "c", "x", "x")); assert!(sys::unpack(b"not a package").is_err());
        let id = std::process::id().to_string(); let f = |a: &[&str]| again(a.iter().map(|x| x.into())).into_iter().map(|x| x.into_string().unwrap()).collect::<Vec<_>>(); assert_eq!(f(&[]), [AGAIN, &id]); assert_eq!(f(&["--no-window", AGAIN, "5"]), ["--no-window", AGAIN, &id]);
    }
}
