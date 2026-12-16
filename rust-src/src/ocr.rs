// Shop reader: reads the names the event shop shows on screen with Windows' built-in text recognition
// (the same engine as the Snipping Tool's "copy text"). Looks at the screen only while Dota 2 is the
// active window. No game memory, no input, nothing sent to Dota.
use crate::{log, shared};
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

// v30: the shop's "SHOP" sign (left edge of the shop panel) is checked 10 times a second on a small strip of the
// screen, so the overlay and stars follow the shop opening and closing at once instead of waiting for a full read.
// 0 = not known yet, 1 = sign up, 2 = sign gone. TRUSTED once the sign and the text reader agreed on an open shop
// (a different screen size or layout never gets trusted, and then the text reader alone decides, as before).
pub static SIGN: AtomicU8 = AtomicU8::new(0);
pub static TRUSTED: AtomicBool = AtomicBool::new(false);
static KICK: AtomicBool = AtomicBool::new(false);
// v36: when the SHOP sign itself is not recognised (other screen size or UI scale), the sign watch still keeps a picture of the
// same strip from the last read that found the shop. A big change there (the shop panel went away) wakes the text reader at
// once, and a read that then finds no shop closes the overlay and the stars straight away instead of waiting for two reads.
static GRAB: AtomicBool = AtomicBool::new(false);
static CHANGED: AtomicBool = AtomicBool::new(false);
const CHANGE_MIN: f32 = 18.0;
const SIGN_REF: [f32; 192] = [-20.6,-28.0,-25.8,-29.2,-27.7,-24.4,-23.5,-28.7,-22.9,-21.8,46.7,112.4,81.2,-24.6,-23.4,-28.7,-21.8,-20.8,67.0,67.8,-17.2,-21.9,-23.5,-30.6,-21.1,-20.6,-16.9,61.6,68.5,-26.4,-22.8,-31.2,-19.0,-18.3,26.0,27.8,59.2,-26.1,-23.6,-31.6,-18.8,-17.8,-13.9,-5.0,-21.6,-22.7,-23.9,-29.0,-17.7,11.6,55.8,-27.0,43.6,13.0,-25.7,-29.4,-15.1,11.5,86.7,-23.5,86.5,20.5,-23.9,-29.2,-17.5,9.9,96.2,64.3,96.3,3.3,-25.6,-31.6,-17.5,2.3,54.3,-27.3,54.8,-1.7,-24.9,-30.3,-17.9,7.6,52.0,-21.9,44.9,12.9,-23.9,-31.1,-18.7,-18.5,-20.5,-20.2,-26.6,-23.6,-23.5,-31.0,-21.9,-10.0,74.0,87.5,80.1,2.3,-23.7,-28.6,-22.0,64.3,38.6,-19.2,37.3,97.7,-25.2,-28.6,-20.6,71.8,5.5,-21.7,-28.1,99.8,-27.5,-30.2,-21.1,28.6,55.1,-3.9,21.8,32.7,-25.3,-29.2,-17.6,-22.1,7.3,16.9,4.9,-24.6,-23.3,-28.5,-18.9,-21.7,14.5,19.1,-27.3,-22.3,-24.2,-28.8,-17.9,-20.2,89.7,72.1,116.9,-16.5,-25.9,-29.1,-19.1,-19.8,76.9,2.4,92.8,-1.9,-24.2,-31.3,-20.2,-18.2,60.9,46.4,9.0,-24.4,-24.4,-29.8,-19.4,-17.9,42.3,11.3,-22.2,-22.6,-25.8,-30.2,-20.2,-10.2,-1.1,-9.7,-23.5,-10.6,-15.6,-27.9,-20.7,-33.3,-13.7,-18.8,3.5,-38.8,-30.5,-28.1];

/// grey 8 x 24 grid of the sign strip, overall brightness taken out (same as the reference made from a 4K screenshot)
fn sign_sig(get: impl Fn(f64, f64) -> f32) -> [f32; 192] {
    let mut v = [0f32; 192];
    for j in 0..24 { for i in 0..8 {
        let mut s = 0f32;
        for dy in 0..4 { for dx in 0..4 { s += get((i as f64 + (dx as f64 + 0.5) / 4.0) / 8.0, (j as f64 + (dy as f64 + 0.5) / 4.0) / 24.0); } }
        v[j * 8 + i] = s / 16.0;
    } }
    let m = v.iter().sum::<f32>() / 192.0;
    for x in v.iter_mut() { *x -= m; }
    v
}
/// the sign strip of a screen x0..x0+w (Dota's monitor or the left 16:9 part of a screenshot), relative to its height
pub fn sign_rect(left: i32, top: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
    let hh = h as f64; let cx = left as f64 + w as f64 / 2.0;
    let (x0, x1, y0, y1) = (cx - 0.657 * hh, cx - 0.583 * hh, top as f64 + 0.176 * hh, top as f64 + 0.407 * hh);
    (x0.round() as i32, y0.round() as i32, (x1 - x0).round() as i32, (y1 - y0).round() as i32)
}
pub fn sign_dist(shot: &Shot) -> f32 {
    let s = sign_sig(|u, v| { let (x, y) = (((u * shot.w as f64) as i32).min(shot.w - 1), ((v * shot.h as f64) as i32).min(shot.h - 1)); let o = ((y * shot.w + x) * 4) as usize;
        (shot.bgra[o] as f32 + shot.bgra[o + 1] as f32 + shot.bgra[o + 2] as f32) / 3.0 });
    s.iter().zip(SIGN_REF.iter()).map(|(a, b)| (a - b).abs()).sum::<f32>() / 192.0
}
const SIGN_MAX: f32 = 12.0;   // shop screenshots: 0-1, every other screen seen: 30 and more

pub fn start_sign_watch() {
    std::thread::spawn(|| {
        let mut gone = 0u32;
        let mut open_sig: Option<[f32; 192]> = None; let mut moved = 0u32; let mut told = 0u32;
        loop {
            let Some(hwnd) = dota_foreground() else { std::thread::sleep(Duration::from_millis(400)); continue };
            let r = monitor_of(hwnd);
            let (x, y, w, h) = sign_rect(r.left, r.top, r.right - r.left, r.bottom - r.top);
            if let Some(shot) = capture(x, y, w, h, 0) {
                let sd = sign_dist(&shot);
                let up = sd < SIGN_MAX;
                let cur = strip_sig(&shot);
                if GRAB.swap(false, Ordering::Relaxed) {
                    open_sig = Some(cur); moved = 0;
                    if told < 3 && !TRUSTED.load(Ordering::Relaxed) { told += 1; log(&format!("shop sign strip at {},{} {}x{}: distance {:.1} (under {} = sign found)", x, y, w, h, sd, SIGN_MAX)); }
                }
                if let Some(o) = open_sig.filter(|_| !TRUSTED.load(Ordering::Relaxed)) {
                    if sig_dist(&cur, &o) > CHANGE_MIN { moved += 1; if moved >= 2 { open_sig = None; CHANGED.store(true, Ordering::Relaxed); KICK.store(true, Ordering::Relaxed); } } else { moved = 0; }
                }
                let was = SIGN.load(Ordering::Relaxed);
                if up {
                    gone = 0;
                    if was != 1 { SIGN.store(1, Ordering::Relaxed); KICK.store(true, Ordering::Relaxed); }
                    if TRUSTED.load(Ordering::Relaxed) { shared::with(|s| { s.shop_until = Some(Instant::now() + Duration::from_millis(1500)); s.ocr_mon = (r.left, r.top, r.right, r.bottom); }); }
                } else {
                    gone += 1;
                    if gone >= 2 && was != 2 {
                        SIGN.store(2, Ordering::Relaxed);
                        if TRUSTED.load(Ordering::Relaxed) { shared::with(|s| { s.shop_until = None; s.marks.clear(); }); }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
}
fn strip_sig(shot: &Shot) -> [f32; 192] {
    sign_sig(|u, v| { let (x, y) = (((u * shot.w as f64) as i32).min(shot.w - 1), ((v * shot.h as f64) as i32).min(shot.h - 1)); let o = ((y * shot.w + x) * 4) as usize;
        (shot.bgra[o] as f32 + shot.bgra[o + 1] as f32 + shot.bgra[o + 2] as f32) / 3.0 })
}
fn sig_dist(a: &[f32; 192], b: &[f32; 192]) -> f32 { a.iter().zip(b.iter()).map(|(p, q)| (p - q).abs()).sum::<f32>() / 192.0 }
use windows::core::HSTRING;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Shot { pub w: i32, pub h: i32, pub bgra: Vec<u8> }

/// Copy a screen rectangle into BGRA pixels, scaled down so the long side is at most `max` px (0 = no scaling).
pub fn capture(x: i32, y: i32, sw: i32, sh: i32, max: i32) -> Option<Shot> {
    unsafe {
        let k = if max > 0 { (max as f64 / sw.max(sh) as f64).min(1.0) } else { 1.0 };
        let (w, h) = (((sw as f64) * k).round() as i32, ((sh as f64) * k).round() as i32);
        let screen = GetDC(None);
        if screen.is_invalid() { return None; }
        let mem = CreateCompatibleDC(screen);
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h; // top-down
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB.0;
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let out = match CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bmp) if !bits.is_null() => {
                let old = SelectObject(mem, bmp);
                let ok = if k < 0.999 {
                    SetStretchBltMode(mem, HALFTONE);
                    let _ = SetBrushOrgEx(mem, 0, 0, None);
                    StretchBlt(mem, 0, 0, w, h, screen, x, y, sw, sh, SRCCOPY).as_bool()
                } else {
                    BitBlt(mem, 0, 0, w, h, screen, x, y, SRCCOPY).is_ok()
                };
                let mut v = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
                for px in v.chunks_exact_mut(4) { px[3] = 255; }
                SelectObject(mem, old);
                let _ = DeleteObject(bmp);
                if ok { Some(Shot { w, h, bgra: v }) } else { None }
            }
            _ => None,
        };
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        out
    }
}

/// True when the foreground window belongs to dota2.exe; returns that window.
pub fn dota_foreground() -> Option<HWND> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() { return None; }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 { return None; }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        let name = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
        if name.ends_with("\\dota2.exe") { Some(hwnd) } else { None }
    }
}

/// v28: is dota2.exe running at all (for closing together with Dota)
pub fn dota_running() -> bool {
    use windows::Win32::System::ProcessStatus::K32EnumProcesses;
    unsafe {
        let mut pids = vec![0u32; 4096];
        let mut got = 0u32;
        if !K32EnumProcesses(pids.as_mut_ptr(), (pids.len() * 4) as u32, &mut got).as_bool() { return true; }   // unknown: never close by mistake
        for &pid in &pids[..(got as usize / 4)] {
            if pid == 0 { continue; }
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { continue };
            let mut buf = [0u16; 520]; let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(h);
            if ok && String::from_utf16_lossy(&buf[..len as usize]).to_lowercase().ends_with("\\dota2.exe") { return true; }
        }
        false
    }
}

pub fn monitor_of(hwnd: HWND) -> RECT {
    unsafe {
        let m = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        mi.rcMonitor
    }
}

fn make_engine() -> windows::core::Result<OcrEngine> {
    if let Ok(en) = Language::CreateLanguage(&HSTRING::from("en-US")) {
        if OcrEngine::IsLanguageSupported(&en).unwrap_or(false) {
            if let Ok(e) = OcrEngine::TryCreateFromLanguage(&en) { return Ok(e); }
        }
    }
    OcrEngine::TryCreateFromUserProfileLanguages()
}

fn esc(s: &str) -> String { serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()) }

pub struct Line { pub s: String, pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

fn recognize(engine: &OcrEngine, shot: &Shot) -> windows::core::Result<(String, Vec<String>, Vec<Line>)> {
    let buf = CryptographicBuffer::CreateFromByteArray(&shot.bgra)?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&buf, BitmapPixelFormat::Bgra8, shot.w, shot.h)?;
    let res = engine.RecognizeAsync(&bmp)?.get()?;
    let (w, h) = (shot.w as f32, shot.h as f32);
    let mut parts = Vec::new();
    let mut texts = Vec::new();
    let mut boxes = Vec::new();
    for ln in res.Lines()? {
        let text = ln.Text()?.to_string_lossy();
        let (mut x1, mut y1, mut x2, mut y2) = (f32::MAX, f32::MAX, 0f32, 0f32);
        for wd in ln.Words()? {
            let r = wd.BoundingRect()?;
            x1 = x1.min(r.X); y1 = y1.min(r.Y); x2 = x2.max(r.X + r.Width); y2 = y2.max(r.Y + r.Height);
        }
        if x1 == f32::MAX { continue; }
        let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
        parts.push(format!("{{\"s\":{},\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}", esc(&text), r4(x1 / w), r4(y1 / h), r4((x2 - x1) / w), r4((y2 - y1) / h)));
        boxes.push(Line { s: text.clone(), x: (x1 / w) as f64, y: (y1 / h) as f64, w: ((x2 - x1) / w) as f64, h: ((y2 - y1) / h) as f64 });
        texts.push(text);
    }
    Ok((parts.join(","), texts, boxes))
}

/// Does this screen look like the event shop (or the free-souvenir picker)?
pub fn looks_like_shop(texts: &[String]) -> bool {
    let mut hits = 0;
    for t in texts {
        let n: String = t.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if n.contains("reroll") || n.contains("limitedtimeoffer") || (n.contains("choose") && (n.contains("souvenir") || n.contains("reward"))) { return true; }
        // Crumpy's pick screen when its header is hidden behind the stage-complete panel: the souvenir-augment card still shows
        if n.contains("augmentforoneof") || ["common", "uncommon", "rare", "legendary"].iter().any(|t| n.starts_with(&format!("{}souvenir", t)) && n.contains("augment")) { return true; }
        if n.starts_with("total") && n[5..].chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) { hits += 1; }
        if n == "augments" { hits += 1; }
    }
    hits >= 2
}

pub fn start_reader() {
    std::thread::spawn(|| {
        unsafe { let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED); }
        let engine = match make_engine() {
            Ok(e) => { log(&format!("shop reader ready, language {}", e.RecognizerLanguage().and_then(|l| l.LanguageTag()).map(|t| t.to_string_lossy()).unwrap_or_default())); e }
            Err(e) => { log(&format!("Windows text recognition unavailable ({}). Add English in Settings > Time & language > Language.", e)); return; }
        };
        let mut n: u64 = 0;
        let mut miss = 0u32;
        let mut last_gs = String::new(); let mut last_pick_log: Option<Instant> = None;   // v38: pick-phase log   // v29: reads in a row without the shop; two of them close it at once
        loop {
            let mut sleep = 2000;
            if let Some(hwnd) = dota_foreground() {
                let r = monitor_of(hwnd);
                let t0 = Instant::now();
                if let Some(shot) = capture(r.left, r.top, r.right - r.left, r.bottom - r.top, 2000) {
                    match recognize(&engine, &shot) {
                        Ok((json, texts, boxes)) => {
                            n += 1;
                            let ms = t0.elapsed().as_millis();
                            if n <= 3 || n % 200 == 0 { log(&format!("shop read #{} in {} ms, {} lines", n, ms, texts.len())); }
                            let text_shop = looks_like_shop(&texts);
                            let sign = SIGN.load(Ordering::Relaxed);
                            if text_shop && sign == 1 && !TRUSTED.swap(true, Ordering::Relaxed) { log("shop sign check working: the overlay follows the shop at once"); }
                            // v30: once the sign check works, it decides (a half-drawn shop still counts, a closed one at once stops counting)
                            let shop = if TRUSTED.load(Ordering::Relaxed) { sign == 1 } else { text_shop };
                            let fast = CHANGED.swap(false, Ordering::Relaxed);
                            if shop { GRAB.store(true, Ordering::Relaxed); }
                            let sv = souv_icons(&shot, &boxes).map(|v| format!(",\"souvIcons\":{}", v)).unwrap_or_default();
                            let pn = if shop { pin_scan(&shot, &boxes).map(|v| format!(",\"pins\":{}", v)).unwrap_or_default() } else { String::new() };
                            if shop { log_shop(&json, &pn); }
                            let ic = if shop { crate::iconmatch::scan(&shot, &boxes).map(|v| format!(",\"icons\":{}", v)).unwrap_or_default() } else { String::new() };
                            let ar = (r.right - r.left) as f64 / ((r.bottom - r.top).max(1)) as f64;
                            // v30: the selected unit's items (a teammate you clicked), outside the shop only
                            let inv = if !shop { crate::iconmatch::inventory(&shot).map(|v| format!(",\"inv\":{}", v)).unwrap_or_default() } else { String::new() };
                            // v38: heroes already chosen on the pick screen (only while Dota says heroes are being picked)
                            let picking = !shop && shared::with(|s| s.gsi.contains("HERO_SELECTION") || s.gsi.contains("WAIT_FOR_PLAYERS") || s.gsi.contains("STRATEGY_TIME"));
                            // v38: log what Dota says the game state is when it changes, and the pick-screen matches every 10 s while picking
                            { let gs = shared::with(|s| s.gsi.split("\"game_state\"").nth(1).and_then(|t| t.split('"').nth(1)).unwrap_or("(none)").to_string());
                              if gs != last_gs { log(&format!("game state seen by the reader: {} (pick reader {})", gs, if picking { "on" } else { "off" })); last_gs = gs; } }
                            if picking && last_pick_log.map(|t: Instant| t.elapsed() > Duration::from_secs(10)).unwrap_or(true) { last_pick_log = Some(Instant::now()); log(&format!("pick screen: {}", crate::iconmatch::pick_debug(&shot))); }
                            let al = if picking { crate::iconmatch::pick_slots(&shot).map(|v| format!(",\"allies\":{}", v)).unwrap_or_default() } else { String::new() };
                            // v39.2: the event's achievement tooltips
                            let ach = if !shop && crate::config::on("ach_read") { crate::achread::seen(&shot, &boxes).map(|v| format!(",\"ach\":{}", v)).unwrap_or_default() } else { String::new() };
                            let body = format!("{{\"n\":{},\"ms\":{},\"shop\":{},\"ar\":{:.4},\"lines\":[{}]{}{}{}{}{}{}}}", n, ms, shop, ar, json, sv, pn, ic, inv, al, ach);
                            shared::with(|s| {
                                s.ocr = body; s.ocr_time = Some(Instant::now()); s.ocr_mon = (r.left, r.top, r.right, r.bottom);
                                if shop { miss = 0; s.shop_until = Some(Instant::now() + Duration::from_millis(2500)); } else { miss += if fast { 2 } else { 1 }; if miss >= 2 && s.shop_until.is_some() { s.shop_until = None; s.marks.clear(); } }
                            });
                        }
                        Err(e) => if n < 3 { log(&format!("text recognition failed: {}", e)); },
                    }
                }
                sleep = 350;   // v29: about 2 reads a second, so the overlay follows the shop opening and closing
            }
            // v30: wake early when the shop sign comes up, so the first read of a new shop starts at once
            let until = Instant::now() + Duration::from_millis(sleep);
            while Instant::now() < until && !KICK.swap(false, Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(20)); }
        }
    });
}

// keep a sample of what the shop showed (every 5 s while it is open) so new items can be added later
fn log_shop(lines: &str, pins: &str) {
    use std::io::Write;
    use std::sync::Mutex;
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if l.map(|t| t.elapsed() < Duration::from_secs(5)).unwrap_or(false) { return; }
    *l = Some(Instant::now());
    let p = crate::logs_dir().join("shop_ocr_log.jsonl");
    if std::fs::metadata(&p).map(|m| m.len() > 20_000_000).unwrap_or(false) { return; }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{{\"t\":{},\"lines\":[{}]{}}}", t, lines, pins);
    }
}

// ---- souvenir row: the round icons under the "SOUVENIRS" label (bottom right, next to gold) ----
// Same method as the script version (SouvScan): find the icons, then a 6x6 colour fingerprint of each (108 numbers),
// which the page matches against the souvenir pictures it has learned.
fn souv_icons(shot: &Shot, lines: &[Line]) -> Option<String> {
    let lab = lines.iter().find(|l| l.s.chars().filter(|c| c.is_ascii_alphabetic()).collect::<String>().to_uppercase().starts_with("SOUVENIRS"))?;
    Some(souv_scan(shot, lab.x, lab.y, lab.w, lab.h))
}

fn lum(s: &Shot, x: i32, y: i32) -> f64 {
    if x < 0 || y < 0 || x >= s.w || y >= s.h { return 0.0; }
    let o = ((y * s.w + x) * 4) as usize;
    (s.bgra[o] as f64 + s.bgra[o + 1] as f64 + s.bgra[o + 2] as f64) / 3.0
}

fn ring(s: &Shot, cx: f64, cy: f64, r0: f64, r1: f64) -> (f64, f64) {
    let (mut sum, mut s2, mut c) = (0.0, 0.0, 0.0);
    for ri in 0..3 {
        let r = r0 + (r1 - r0) * ri as f64 / 2.0;
        for t in 0..32 {
            let a = t as f64 * std::f64::consts::PI * 2.0 / 32.0;
            let v = lum(s, (cx + r * a.cos()).round() as i32, (cy + r * a.sin()).round() as i32);
            sum += v; s2 += v * v; c += 1.0;
        }
    }
    let mean = sum / c;
    (mean, (s2 / c - mean * mean).max(0.0).sqrt())
}

fn score(s: &Shot, cx: f64, cy: f64, k: f64) -> f64 {
    let (am, asd) = ring(s, cx, cy, 5.0 * k, 30.0 * k);
    let (em, esd) = ring(s, cx, cy, 45.0 * k, 48.0 * k);
    asd * 0.5 + am - em * 1.5 - esd * 0.5
}

fn feature(s: &Shot, cx: f64, cy: f64, k: f64) -> String {
    let rr = 27.0 * k; let cell = 2.0 * rr / 6.0;
    let mut out: Vec<String> = Vec::with_capacity(108);
    for gy in 0..6 { for gx in 0..6 {
        let (ya, yb) = ((cy - rr + gy as f64 * cell) as i32, (cy - rr + (gy + 1) as f64 * cell) as i32);
        let (xa, xb) = ((cx - rr + gx as f64 * cell) as i32, (cx - rr + (gx + 1) as f64 * cell) as i32);
        let (mut r, mut g, mut b, mut c) = (0.0, 0.0, 0.0, 0.0);
        for y in ya..yb { for x in xa..xb {
            if x < 0 || y < 0 || x >= s.w || y >= s.h { continue; }
            let o = ((y * s.w + x) * 4) as usize;
            b += s.bgra[o] as f64; g += s.bgra[o + 1] as f64; r += s.bgra[o + 2] as f64; c += 1.0;
        } }
        if c == 0.0 { c = 1.0; }
        out.push(format!("{},{},{}", (r / c) as i64, (g / c) as i64, (b / c) as i64));
    } }
    out.join(",")
}

// ---- shop pin buttons (v19) ----
// Each build-target column has a round pin button under its title; the Augments column has one right of its label.
// A pinned button is filled bright violet, an unpinned one is dark with a tan pin (checked on 4K screenshots:
// ~390 violet pixels pinned vs under 25 unpinned at the reader's 2000 px scale). Anchored on OCR lines, so it follows the layout.
fn violet_count(s: &Shot, x0: f64, x1: f64, y0: f64, y1: f64) -> i64 {
    let (w, h) = (s.w as f64, s.h as f64);
    let (xa, xb) = (((x0 * w) as i32).max(0), ((x1 * w) as i32).min(s.w - 1));
    let (ya, yb) = (((y0 * h) as i32).max(0), ((y1 * h) as i32).min(s.h - 1));
    let mut n = 0;
    for y in ya..=yb { for x in xa..=xb {
        let o = ((y * s.w + x) * 4) as usize;
        let (b, g, r) = (s.bgra[o] as i32, s.bgra[o + 1] as i32, s.bgra[o + 2] as i32);
        if b >= 140 && b - r >= 45 && b - g >= 60 { n += 1; }
    } }
    n
}

fn pin_scan(s: &Shot, lines: &[Line]) -> Option<String> {
    let norm = |t: &str| t.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
    let (w, h) = (s.w as f64, s.h as f64);
    let thr = (150.0 * (h / 1125.0).powi(2)).max(20.0) as i64;
    let mut parts = Vec::new();
    for l in lines {
        let n = norm(&l.s);
        if n.starts_with("total") && n[5..].chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
            let (cx, cy) = (l.x + l.w / 2.0, l.y + l.h / 2.0 - 0.0958);
            if cy < 0.02 { continue; }
            let v = violet_count(s, cx - 0.025, cx + 0.025, cy - 0.02, cy + 0.02);
            parts.push(format!("{{\"x\":{:.4},\"v\":{},\"on\":{}}}", cx, v, v >= thr));
        } else if n == "augments" && l.y < 0.2 {
            let (x0, cy) = (l.x + l.w, l.y + l.h / 2.0);
            let v = violet_count(s, x0, x0 + 0.035 * h / w, cy - 0.02, cy + 0.02);
            parts.push(format!("{{\"aug\":true,\"x\":{:.4},\"v\":{},\"on\":{}}}", x0, v, v >= thr));
        }
    }
    if parts.is_empty() { None } else { Some(format!("[{}]", parts.join(","))) }
}

pub fn souv_scan(s: &Shot, lx: f64, ly: f64, lw: f64, lh: f64) -> String {
    let (w, h) = (s.w as f64, s.h as f64);
    let k = h / 2160.0;
    let cy = (ly + lh / 2.0) * h + 95.0 * k;
    let mut x0 = (lx * w - 0.06 * w) as i32;
    let mut x1 = ((lx + lw) * w + 0.06 * w) as i32;
    x0 = x0.max((50.0 * k) as i32); x1 = x1.min(s.w - (50.0 * k) as i32);
    if cy + 50.0 * k >= h || x1 <= x0 { return "[]".into(); }
    let n = (x1 - x0) as usize;
    let sc: Vec<f64> = (0..n).map(|i| score(s, (x0 + i as i32) as f64, cy, k)).collect();
    let mut peaks: Vec<usize> = Vec::new();
    let mut used = vec![false; n];
    loop {
        let (mut bi, mut bs) = (usize::MAX, 60.0);
        for i in 0..n {
            if !used[i] && sc[i] > bs && peaks.iter().all(|&p| (p as f64 - i as f64).abs() >= 62.0 * k) { bs = sc[i]; bi = i; }
        }
        if bi == usize::MAX || peaks.len() >= 10 { break; }
        peaks.push(bi); used[bi] = true;
    }
    // the row is centred under the label: centre = label's left edge + 108 px (4K), icons 87 px apart
    let (c0, step) = (lx * w + 108.0 * k, 87.0 * k);
    // dark souvenir art scores low above: look for more icons one step left/right of the found ones
    // (dark ring just outside the frame, bright frame, some art inside); checked on 4K screenshots
    let mut pos: Vec<(i32, i64)> = peaks.iter().map(|&p| (x0 + p as i32, sc[p] as i64)).collect();
    let icon_at = |cx: f64| -> Option<f64> {
        let (am, _) = ring(s, cx, cy, 5.0 * k, 30.0 * k);
        let (em, esd) = ring(s, cx, cy, 45.0 * k, 48.0 * k);
        let (rm, _) = ring(s, cx, cy, 36.0 * k, 41.0 * k);
        if em < 35.0 && esd < 35.0 && rm > 45.0 && am > 45.0 { Some(rm - em) } else { None }
    };
    let try_add = |q: i32, pos: &mut Vec<(i32, i64)>| -> bool {
        if q < x0 || q >= x1 || pos.iter().any(|&(p, _)| ((q - p) as f64).abs() < 0.7 * step) { return false; }
        let mut best: Option<(i32, f64)> = None;
        for dx in -3..=3 { if let Some(v) = icon_at((q + dx) as f64) { if best.map(|b| v > b.1).unwrap_or(true) { best = Some((q + dx, v)); } } }
        if let Some((x, _)) = best { pos.push((x, 60)); true } else { false }
    };
    if pos.is_empty() { for m in -6..=6 { let q = (c0 + m as f64 * step / 2.0).round() as i32; try_add(q, &mut pos); } }
    let mut grew = true;
    while grew && pos.len() < 10 {
        grew = false;
        let mut cur = pos.clone(); cur.sort();
        for (p, _) in cur { for d in [-step, step] { if try_add((p as f64 + d).round() as i32, &mut pos) { grew = true; } } }
    }
    pos.sort();
    let nn = pos.len();
    let mut parts = Vec::new();
    for (j, &(px, sv)) in pos.iter().enumerate() {
        let mut cx = c0 + (j as f64 - (nn as f64 - 1.0) / 2.0) * step;
        if (cx - px as f64).abs() > 0.45 * step { cx = px as f64; }
        parts.push(format!("{{\"x\":{:.4},\"s\":{},\"v\":[{}]}}", cx / w, sv, feature(s, cx, cy, k)));
    }
    format!("[{}]", parts.join(","))
}

/// test hook: MOM_ICON_TEST="<screenshot.png>;<out.json>" reads a saved screenshot (Dota on the left 3840 px) the same way as live
pub fn icon_test(spec: &str) {
    let p: Vec<&str> = spec.split(';').collect();
    if p.len() < 2 { return; }
    let Ok(img) = image::open(p[0]) else { return };
    let img = img.to_rgba8();
    let (sw, sh) = (img.width().min(3840) as f64, img.height() as f64);
    let k = (2000.0 / sw.max(sh)).min(1.0);
    let (w, h) = ((sw * k).round() as i32, (sh * k).round() as i32);
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    for y in 0..h { for x in 0..w {
        // box average over the source pixels this one covers
        let (x0, x1) = ((x as f64 / k) as u32, (((x + 1) as f64 / k) as u32).max((x as f64 / k) as u32 + 1));
        let (y0, y1) = ((y as f64 / k) as u32, (((y + 1) as f64 / k) as u32).max((y as f64 / k) as u32 + 1));
        let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
        for yy in y0..y1.min(img.height()) { for xx in x0..x1.min(sw as u32) { let q = img.get_pixel(xx, yy); r += q[0] as u32; g += q[1] as u32; b += q[2] as u32; n += 1; } }
        let o = ((y * w + x) * 4) as usize; let n = n.max(1);
        bgra[o] = (b / n) as u8; bgra[o + 1] = (g / n) as u8; bgra[o + 2] = (r / n) as u8; bgra[o + 3] = 255;
    } }
    let shot = Shot { w, h, bgra };
    unsafe { let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED); }
    let Ok(engine) = make_engine() else { return };
    let Ok((json, _texts, boxes)) = recognize(&engine, &shot) else { return };
    crate::iconmatch::warm_blocking();
    let ic = crate::iconmatch::scan(&shot, &boxes).unwrap_or_else(|| "[]".into());
    let inv = crate::iconmatch::inventory(&shot).unwrap_or_else(|| "null".into());
    crate::iconmatch::warm_heroes_blocking();
    let al = crate::iconmatch::pick_slots(&shot).unwrap_or_else(|| "null".into());
    let (sx, sy, swd, shg) = sign_rect(0, 0, sw as i32, sh as i32);
    let mut sb = vec![0u8; (swd * shg * 4) as usize];
    for y in 0..shg { for x in 0..swd { let q = img.get_pixel((sx + x) as u32, (sy + y) as u32); let o = ((y * swd + x) * 4) as usize; sb[o] = q[2]; sb[o + 1] = q[1]; sb[o + 2] = q[0]; sb[o + 3] = 255; } }
    let sd = sign_dist(&Shot { w: swd, h: shg, bgra: sb });
    let dbg = crate::iconmatch::pick_debug(&shot);
    crate::achread::warm_blocking(); let ach = crate::achread::scan(&shot, &boxes).map(|v| format!("[{}]", v.into_iter().map(|e| format!("{{{}}}", e.1)).collect::<Vec<_>>().join(","))).unwrap_or_else(|| "null".into());
    let _ = std::fs::write(p[1], format!("{{\"ach\":{},\"dbg\":\"{}\",\"sign\":{:.1},\"inv\":{},\"allies\":{},\"lines\":[{}],\"icons\":{}}}", ach, dbg, sd, inv, al, json, ic));
}
