//! Two loops: a fast one that only answers "is the shop still there", and a slower one that reads all text.
use crate::{achread, capture::{self, RECT, Shot}, hub::{self, PHASE, QUIT}, iconmatch, log, now, ocr, overlay, pins, place::{self, Part, Place}, sign::{Sig, Watch}, sys};
use mom_core::{engine::{read_open, Extra}, read::Screen};
use std::{sync::{atomic::Ordering::Relaxed, Condvar, Mutex}, time::Duration};

static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
static GO: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
fn wake() { *GO.0.lock().unwrap_or_else(|e| e.into_inner()) = true; GO.1.notify_all(); }
fn watch<R>(f: impl FnOnce(&mut Watch) -> R) -> R { f(WATCH.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default)) }
fn strip(a: RECT, open: bool) -> Option<Sig> { place::strip(a, open, &capture::grab) }

pub fn start() { std::thread::Builder::new().name("watch".into()).spawn(fast).ok(); std::thread::Builder::new().name("reader".into()).spawn(slow).ok(); }
fn turned(on: bool, seen: i64) { overlay::shop(on, seen); let t = now(); hub::record(t, &format!("{{\"k\":\"{}\"}}", if on { "open" } else { "close" })); if on { wake(); } else { hub::with(|e| e.close(t)); } }
fn fast() {
    let mut seen = 0; let nap = |n| std::thread::sleep(Duration::from_millis(n));
    while !QUIT.load(Relaxed) {
        let Some(h) = capture::dota_shown() else { overlay::front(false); nap(60); continue }; overlay::front(true);
        if PHASE.load(Relaxed) != 2 { if watch(|w| std::mem::take(&mut w.open)) { turned(false, seen); } nap(150); continue; }
        let t = now(); let up = watch(|w| w.open); if let Some(s) = strip(capture::dota_area(h), up) { let r = watch(|w| { let r = w.strip(&s); if w.open && r.is_none() { seen = t; } r }); if let Some(on) = r { if on { seen = t; } turned(on, seen); } }
        nap(25);
    }
}
/// a tiny grey copy, to see whether anything on screen changed at all
fn small(s: &Shot) -> Vec<u8> { let mut v = Vec::with_capacity(64 * 36); for y in 0..36 { for x in 0..64 { let (r, g, b) = s.px((x * 2 + 1) * s.w / 128, (y * 2 + 1) * s.h / 72); v.push(((r + g + b) / 3.0) as u8); } } v }
fn slow() {
    sys::reader_thread();
    let mut rd: Option<(String, usize, i64, Option<ocr::Reader>)> = None;
    let (mut last, mut told, mut looks, mut fails) = (Vec::new(), String::new(), 0, 0); let (mut again, mut had) = (false, Vec::new());
    while !QUIT.load(Relaxed) {
        let ph = PHASE.load(Relaxed); let open = watch(|w| w.open); looks = if open { looks + 1 } else { 0 };
        { let g = GO.0.lock().unwrap_or_else(|e| e.into_inner()); let ms = match ph { 2 if open => if looks <= 6 { 30 } else { 350 }, 2 => 600, 1 => 700, _ => 1500 }; let (mut g, _) = GO.1.wait_timeout_while(g, Duration::from_millis(ms), |b| !*b).unwrap_or_else(|e| e.into_inner()); *g = false; }
        // Dota's language can change between two starts, and the missing reader of Windows can be installed while the app runs
        let (game, tongue) = hub::with(|e| (e.d.game.clone(), e.d.tongue.clone())); let id = tongue.as_ref().map_or(0, |t| std::sync::Arc::as_ptr(t) as usize);
        if rd.as_ref().is_none_or(|r| r.0 != game || r.1 != id || (r.3.is_none() && now() - r.2 > 20_000)) { let r = ocr::reader(&game, tongue); if let (Err(e), true) = (&r, rd.as_ref().is_none_or(|r| r.0 != game)) { log(&format!("text recognition for \"{game}\" is missing: {e}")); } else if r.is_ok() { log(&format!("reading Dota in \"{game}\"")); } hub::app("ocr", if r.is_ok() { true.into() } else { game.clone().into() }); rd = Some((game, id, now(), r.ok())); }
        let Some(en) = rd.as_ref().and_then(|r| r.3.as_ref()) else { continue }; let Some(h) = capture::dota_shown() else { continue }; let on = |k: &str| hub::with(|e| e.p.on(k)); if ph == 0 && !on("ach_read") { continue; }
        let a = capture::dota_area(h); let t = now(); let open = watch(|w| w.open); let st = if ph == 2 { strip(a, open) } else { None }; let p = Place::of(a);
        let Some(shot) = p.shot(match ph { 2 if open => Part::Shop, 2 => Part::Run, 1 => Part::Pick, _ => Part::Menu }, en.width(), &capture::grab) else { continue };
        if ph != 2 && ph != 1 { let s = small(&shot); let same = last.len() == s.len() && last.iter().zip(&s).filter(|(a, b)| (**a as i32 - **b as i32).abs() > 10).count() < 12; last = s; if !achread::missed() && same && !std::mem::take(&mut again) { continue; } }
        let row = if ph == 2 { capture::grab(p.souvenirs(), 0) } else { None };
        let lines = match ocr::lines(en, &shot) { Ok(l) => { fails = 0; l } Err(e) => { fails += 1; if fails == 3 { log(&format!("reading the screen fails: {e}")); } continue } };
        let lines = { let mut l = lines; if ph == 2 && (cfg!(not(windows)) || !open) { l.extend(ocr::name(en, &shot)); #[cfg(not(windows))] l.extend(ocr::stage(en, &shot)); } l };
        let mut sc = Screen { ar: shot.w as f64 / shot.h as f64, lines, ..Default::default() }; let text = read_open(&sc); let mut x = Extra::default();
        let open = if let (2, Some(st)) = (ph, &st) { if let Some(on) = watch(|w| w.text(text, st)) { turned(on, t); on } else { open } } else { false };
        if open { sc.pins = pins::pins(&shot, &sc.lines); if on("icon_match") { sc.icons = iconmatch::scan(&shot, &sc.lines); } }
        if ph == 1 { x.allies = iconmatch::pick_slots(&shot); x.can = match p.row_of_heroes(&capture::grab) { Some((s, h)) => iconmatch::can_pick(&s, Some(h), &sc.lines), None if p.full <= (a.right - a.left) as f64 * 1.012 => iconmatch::can_pick(&shot, None, &sc.lines), None => vec![] }; }
        if ph == 2 { x.souvs = row.map(|s| achread::row(&s)).unwrap_or_default(); x.team = iconmatch::mates(&shot); x.lives = iconmatch::lives(&shot); if on("mate_read") { x.inv = iconmatch::inventory(&shot); } }
        if on("ach_read") && !open { x.ach = if ph == 0 { achread::live(&shot, &sc.lines, en) } else { achread::scan(&shot, &sc.lines, en) };
            // a list counts when two looks agree, so a new one gets its second look even when nothing moves on the screen
            let lists: Vec<_> = x.ach.iter().filter(|a| !a.3.is_empty() || !a.4.is_empty()).map(|a| (a.0.clone(), a.1, a.2)).collect(); again = !lists.is_empty() && lists != had; had = lists; }
        if ph != 0 { let body = serde_json::json!({"k": "look", "shop": open, "screen": &sc, "x": &x}).to_string(); if body != told { hub::record(t, &body); told = body; } }
        let took = now() - t; hub::with(|e| e.screen(t, &sc, &x, Some(open))); if open && looks <= 1 { log(&format!("first shop look: {} ms to read, {} ms in all", took, now() - t)); }
    }
}
