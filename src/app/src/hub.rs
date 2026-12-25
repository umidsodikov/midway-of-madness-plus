//! The one place that holds the run, the shop and the settings. Everything else sends events here and gets the view from here.
use crate::{add_line, capture, data_dir, draw, log, now, overlay};
use mom_core::{data::Data, engine::*, game::Game, shop::Shop};
use serde_json::{Value, json};
use std::{path::Path, sync::{atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering::Relaxed}, Arc, Condvar, Mutex, MutexGuard, OnceLock}, time::Duration};

static E: OnceLock<Mutex<Engine>> = OnceLock::new();
static BELL: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
type Out = (Mutex<(u64, Arc<String>)>, Condvar);
static OUT: OnceLock<Out> = OnceLock::new();
pub static QUIT: AtomicBool = AtomicBool::new(false);
pub static LAST_GSI: AtomicI64 = AtomicI64::new(0);
/// 0 nothing, 1 heroes are being picked, 2 a run is on, 3 an event game is loaded (before or after the run)
pub static PHASE: AtomicU8 = AtomicU8::new(0);
/// facts about the program itself, for the window
pub static APP: Mutex<Option<serde_json::Map<String, Value>>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
pub fn app(key: &str, v: Value) { let mut g = lock(&APP); let m = g.get_or_insert_with(Default::default); if m.get(key) != Some(&v) { m.insert(key.into(), v); drop(g); ring(); } }
pub fn ring() { *lock(&BELL.0) = true; BELL.1.notify_all(); }
pub fn with<R>(f: impl FnOnce(&mut Engine) -> R) -> R {
    let mut e = lock(E.get().expect("engine")); let r = f(&mut e); let l = std::mem::take(&mut e.log); let g = &e.g; PHASE.store(if g.live() { 2 } else if g.picking() { 1 } else if g.event { 3 } else { 0 }, Relaxed); drop(e); for x in l { log(&x); } ring(); r
}
/// write to a new file first, so a crash never leaves half a file
pub fn save(p: &Path, t: &str) { let n = p.with_extension("new"); match std::fs::write(&n, t).and_then(|_| std::fs::rename(&n, p)) { Ok(_) => {} Err(e) => log(&format!("could not save {}: {e}", p.display())) } }
fn load<T: serde::de::DeserializeOwned + Default>(n: &str) -> T { let p = data_dir().join(n); let Ok(t) = std::fs::read_to_string(&p) else { return T::default() }; match serde_json::from_str(&t) { Ok(v) => v, Err(e) => { log(&format!("{n} could not be read ({e}); kept as {n}.bad")); let _ = std::fs::rename(&p, data_dir().join(format!("{n}.bad"))); let b = data_dir().join(format!("{n}.bak")); std::fs::read_to_string(b).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() } } }

pub fn data() -> Data {
    // the files that came with the program fill in for anything that is missing or broken
    let d = data_dir(); Data::load(&|f| std::fs::read_to_string(d.join(f)).ok().filter(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).is_ok()).or_else(|| crate::jobs::built_in(f)))
}
pub fn start() {
    let mut p: Profile = load("profile.json"); let (run, shop): (Run, Option<Shop>) = load("run.json"); if p.from.is_empty() { crate::import::first(&mut p); }
    p.ach = mom_core::ach::tidy(p.ach.values().map(|a| (a.title.clone(), a.n, a.m, a.at, a.done.clone(), a.todo.clone())).collect::<Vec<_>>());
    let _ = std::fs::copy(data_dir().join("profile.json"), data_dir().join("profile.json.bak")); let _ = E.set(Mutex::new(Engine::new(data(), p, run, shop))); let _ = OUT.set((Mutex::new((1, Arc::new("{}".into()))), Condvar::new()));
    std::thread::Builder::new().name("publish".into()).spawn(publish).ok();
}
fn store() { let (p, r) = { let mut e = lock(E.get().unwrap()); if !e.dirty { return; } e.dirty = false; (serde_json::to_string(&e.p), serde_json::to_string(&(&e.run, &e.shop))) }; if let Ok(t) = p { save(&data_dir().join("profile.json"), &t); } if let Ok(t) = r { save(&data_dir().join("run.json"), &t); } }
fn publish() {
    let mut last = String::new(); let mut saved = 0;
    loop {
        { let g = lock(&BELL.0); let (mut g, _) = BELL.1.wait_timeout_while(g, Duration::from_millis(500), |b| !*b).unwrap_or_else(|e| e.into_inner()); *g = false; }
        let t = now(); let (mut v, marks) = { let e = lock(E.get().unwrap()); (e.view(t), e.marks()) };
        overlay::set(match capture::dota_shown() { Some(h) => draw::layout(&v, &marks, crate::place::Place::of(capture::dota_area(h)), v["set"]["overlay"] == true), None => vec![] });
        // the window counts seconds itself
        if let Some(l) = v["timer"].as_i64() { v["timer_end"] = ((t + l * 1000) / 1000).into(); } v.as_object_mut().unwrap().remove("timer");
        let mut a = lock(&APP).clone().unwrap_or_default(); a.insert("version".into(), crate::VERSION.into()); a.insert("dota".into(), (t - LAST_GSI.load(Relaxed) < 30_000).into()); v["app"] = Value::Object(a);
        let s = v.to_string(); if s != last { let o = OUT.get().unwrap(); let mut g = lock(&o.0); g.0 += 1; g.1 = Arc::new(s.clone()); o.1.notify_all(); last = s; }
        if t - saved > 1000 || QUIT.load(Relaxed) { store(); saved = t; } if QUIT.load(Relaxed) { return; }
    }
}
/// the view, waiting up to 20 s for one newer than `rev`
pub fn view(rev: u64) -> (u64, Arc<String>) { let o = OUT.get().unwrap(); let g = lock(&o.0); let (g, _) = o.1.wait_timeout_while(g, Duration::from_secs(20), |x| x.0 == rev && !QUIT.load(Relaxed)).unwrap_or_else(|e| e.into_inner()); (g.0, g.1.clone()) }
pub fn quit() { if !QUIT.swap(true, Relaxed) { log("closing"); ring(); std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(900)); store(); overlay::end(); crate::update::leave(); std::process::exit(0); }); } }

pub fn gsi(v: &Value) {
    let t = now(); LAST_GSI.store(t, Relaxed); let g: Game = mom_core::game::parse(v);
    if g.event { static L: Mutex<String> = Mutex::new(String::new()); let line = json!({"k": "game", "m": g.id, "s": g.state, "won": g.won, "gold": g.gold, "lv": g.level, "hero": g.hero, "alive": g.alive, "items": g.items, "skills": g.skills.iter().map(|s| (s.name.clone(), s.level)).collect::<Vec<_>>(), "clock": g.clock / 10}).to_string(); let mut l = lock(&L); if *l != line { *l = line.clone(); record(t, &line); } }
    with(|e| e.game(t, g));
}
/// the raw events of a run, enough to play it through the engine again later
pub fn record(t: i64, line: &str) { add_line("events.jsonl", &format!("{{\"t\":{t},{}", &line[1..]), 25_000_000, 4); }
