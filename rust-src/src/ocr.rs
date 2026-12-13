// Shop reader: reads the names the event shop shows on screen with Windows' built-in text recognition
// (the same engine as the Snipping Tool's "copy text"). Looks at the screen only while Dota 2 is the
// active window. No game memory, no input, nothing sent to Dota.
use crate::{log, shared};
use std::time::{Duration, Instant};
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
        let mut miss = 0u32;   // v29: reads in a row without the shop; two of them close it at once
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
                            let shop = looks_like_shop(&texts);
                            let sv = souv_icons(&shot, &boxes).map(|v| format!(",\"souvIcons\":{}", v)).unwrap_or_default();
                            let pn = if shop { pin_scan(&shot, &boxes).map(|v| format!(",\"pins\":{}", v)).unwrap_or_default() } else { String::new() };
                            if shop { log_shop(&json, &pn); }
                            let ic = if shop { crate::iconmatch::scan(&shot, &boxes).map(|v| format!(",\"icons\":{}", v)).unwrap_or_default() } else { String::new() };
                            let ar = (r.right - r.left) as f64 / ((r.bottom - r.top).max(1)) as f64;
                            let body = format!("{{\"n\":{},\"ms\":{},\"shop\":{},\"ar\":{:.4},\"lines\":[{}]{}{}{}}}", n, ms, shop, ar, json, sv, pn, ic);
                            shared::with(|s| {
                                s.ocr = body; s.ocr_time = Some(Instant::now()); s.ocr_mon = (r.left, r.top, r.right, r.bottom);
                                if shop { miss = 0; s.shop_until = Some(Instant::now() + Duration::from_millis(2500)); } else { miss += 1; if miss >= 2 { s.shop_until = None; } }
                            });
                        }
                        Err(e) => if n < 3 { log(&format!("text recognition failed: {}", e)); },
                    }
                }
                sleep = 350;   // v29: about 2 reads a second, so the overlay follows the shop opening and closing
            }
            std::thread::sleep(Duration::from_millis(sleep));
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
    let _ = std::fs::write(p[1], format!("{{\"lines\":[{}],\"icons\":{}}}", json, ic));
}
