// v28: marks drawn on Dota's real shop. A see-through, click-through window over the Dota monitor draws a coloured frame and a
// small "★ BUY 1" / "PIN" / "MAYBE" label on each shop card, right where the card is on screen. The advisor page decides the
// verdicts (same as the shop map) and posts the card positions it read; this window only draws them. Hidden from screenshots
// and from the shop reader, never takes clicks or focus, shown only while the shop is open in Dota.
use crate::{log, shared};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const KEY: (u8, u8, u8) = (1, 0, 1);   // colour-key: this colour is fully transparent
struct Mark { x: f64, y: f64, w: f64, h: f64, k: String, t: String, b: String }
struct St { hwnd: HWND, json: String, marks: Vec<Mark>, mon: RECT, visible: bool }
thread_local! { static ST: RefCell<Option<St>> = const { RefCell::new(None) }; }

fn rgb(c: (u8, u8, u8)) -> COLORREF { COLORREF(c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16) }
fn color(t: &str) -> (u8, u8, u8) { match t { "buy" => (95, 211, 141), "pin" => (155, 124, 240), _ => (224, 178, 90) } }

fn parse(j: &str) -> Vec<Mark> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(j) else { return Vec::new() };
    v["m"].as_array().map(|a| a.iter().filter_map(|m| Some(Mark {
        x: m["x"].as_f64()?, y: m["y"].as_f64()?, w: m["w"].as_f64().unwrap_or(0.05), h: m["h"].as_f64().unwrap_or(0.015),
        k: m["k"].as_str().unwrap_or("i").into(), t: m["t"].as_str().unwrap_or("maybe").into(), b: m["b"].as_str().unwrap_or("").into(),
    })).collect()).unwrap_or_default()
}

fn fill(dc: HDC, r: RECT, c: (u8, u8, u8)) {
    unsafe { let o = SetBkColor(dc, rgb(c)); let _ = ExtTextOutW(dc, 0, 0, ETO_OPAQUE, Some(&r), PCWSTR::null(), 0, None); SetBkColor(dc, o); }
}
fn frame(dc: HDC, r: RECT, t: i32, c: (u8, u8, u8)) {
    fill(dc, RECT { left: r.left, top: r.top, right: r.right, bottom: r.top + t }, c);
    fill(dc, RECT { left: r.left, top: r.bottom - t, right: r.right, bottom: r.bottom }, c);
    fill(dc, RECT { left: r.left, top: r.top, right: r.left + t, bottom: r.bottom }, c);
    fill(dc, RECT { left: r.right - t, top: r.top, right: r.right, bottom: r.bottom }, c);
}
fn star(dc: HDC, cx: i32, cy: i32, r: i32, c: (u8, u8, u8)) {
    let pts: Vec<POINT> = (0..10).map(|i| { let a = std::f64::consts::PI * (i as f64) / 5.0 - std::f64::consts::FRAC_PI_2; let rr = if i % 2 == 0 { r as f64 } else { r as f64 * 0.45 };
        POINT { x: cx + (a.cos() * rr).round() as i32, y: cy + (a.sin() * rr).round() as i32 } }).collect();
    unsafe {
        let b = CreateSolidBrush(rgb(c)); let p = CreatePen(PS_SOLID, 1, rgb((20, 14, 30)));
        let ob = SelectObject(dc, b); let op = SelectObject(dc, p);
        let _ = Polygon(dc, &pts);
        SelectObject(dc, ob); SelectObject(dc, op); let _ = DeleteObject(b); let _ = DeleteObject(p);
    }
}

fn paint(st: &St, dc: HDC) {
    let (mw, mh) = ((st.mon.right - st.mon.left) as f64, (st.mon.bottom - st.mon.top) as f64);
    fill(dc, RECT { left: 0, top: 0, right: mw as i32, bottom: mh as i32 }, KEY);
    let k = mh / 2160.0;   // shop sizes measured on a 4K screen; the shop scales with screen height
    let p = |v: f64| (v * k).round() as i32;
    let fnt = unsafe { CreateFontW(-p(30.0).max(12), 0, 0, 0, 800, 0, 0, 0, DEFAULT_CHARSET.0 as u32, OUT_DEFAULT_PRECIS.0 as u32, CLIP_DEFAULT_PRECIS.0 as u32, NONANTIALIASED_QUALITY.0 as u32, 0, w!("Segoe UI")) };
    let of = unsafe { SelectObject(dc, fnt) };
    unsafe { SetBkMode(dc, TRANSPARENT); }
    for m in &st.marks {
        let (nx, ny, nw, nh) = (m.x * mw, m.y * mh, m.w * mw, m.h * mh);
        // card outline around the name the reader found (item cards: picture left of the name; augment cards: name top left)
        let r = match m.k.as_str() {
            "a" => RECT { left: (nx - 17.0 * k) as i32, top: (ny - 12.0 * k) as i32, right: (nx + 473.0 * k) as i32, bottom: (ny + 170.0 * k) as i32 },
            "f" => RECT { left: (nx - 30.0 * k) as i32, top: (ny - 20.0 * k) as i32, right: (nx + nw + 30.0 * k) as i32, bottom: (ny + nh + 20.0 * k) as i32 },
            _ => RECT { left: (nx - 158.0 * k) as i32, top: (ny - 27.0 * k) as i32, right: (nx + 360.0 * k) as i32, bottom: (ny + 92.0 * k) as i32 },
        };
        let c = color(&m.t);
        frame(dc, r, p(if m.t == "maybe" { 3.0 } else { 6.0 }).max(2), c);
        // label above the top-left corner: a star for buys, then the verdict
        let label: Vec<u16> = m.b.encode_utf16().collect();
        let mut sz = SIZE::default();
        unsafe { let _ = GetTextExtentPoint32W(dc, &label, &mut sz); }
        let lh = p(40.0).max(16);
        let st_w = if m.t == "buy" { lh } else { 0 };
        let lr = RECT { left: r.left, top: r.top - lh, right: r.left + st_w + sz.cx + p(18.0), bottom: r.top };
        fill(dc, lr, c);
        if m.t == "buy" { star(dc, lr.left + lh / 2 + p(4.0), lr.top + lh / 2, lh / 2 - p(4.0), (255, 236, 140)); }
        unsafe { SetTextColor(dc, rgb((16, 10, 26))); let _ = TextOutW(dc, lr.left + st_w + p(9.0), lr.top + (lh - sz.cy) / 2, &label); }
    }
    unsafe { SelectObject(dc, of); let _ = DeleteObject(fnt); }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                ST.with(|c| if let Ok(g) = c.try_borrow() { if let Some(st) = g.as_ref() { paint(st, dc); } });
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_TIMER => { tick(); LRESULT(0) }
            WM_NCHITTEST => LRESULT(-1), // HTTRANSPARENT: clicks go to Dota
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

fn tick() {
    let (json, fresh, shop, mon, quit) = shared::with(|s| (s.marks.clone(), s.marks_time.map(|t| t.elapsed() < Duration::from_millis(2000)).unwrap_or(false),
        s.shop_until.map(|t| Instant::now() < t).unwrap_or(false), s.ocr_mon, s.quit));
    if quit { unsafe { PostQuitMessage(0); } return; }
    // v29: the page sends marks only while a shop or a pick screen is up (and an empty list when it goes), so no shop check here
    // v36: shop stars also go the moment the exe's shop flag drops (the page may still be sending the last list)
    let want = fresh && (shop || json.contains("\"k\":\"f\"")) && crate::config::on("marks") && crate::ocr::dota_foreground().is_some()
        // v30: shop stars go the moment the shop sign does (a PICK on a reward screen is not a shop mark)
        && !(crate::ocr::TRUSTED.load(std::sync::atomic::Ordering::Relaxed) && crate::ocr::SIGN.load(std::sync::atomic::Ordering::Relaxed) == 2 && !json.contains("\"k\":\"f\""));
    ST.with(|c| {
        let Ok(mut g) = c.try_borrow_mut() else { return };
        let Some(st) = g.as_mut() else { return };
        let mut changed = false;
        if json != st.json { st.marks = parse(&json); st.json = json; changed = true; }
        let want = want && !st.marks.is_empty();
        let mon = RECT { left: mon.0, top: mon.1, right: mon.2, bottom: mon.3 };
        unsafe {
            if want && (mon != st.mon || !st.visible) {
                st.mon = mon;
                let _ = SetWindowPos(st.hwnd, HWND_TOPMOST, mon.left, mon.top, mon.right - mon.left, mon.bottom - mon.top, SWP_NOACTIVATE);
                changed = true;
            }
            if changed && want { let _ = InvalidateRect(st.hwnd, None, false); }
            if want != st.visible { let _ = ShowWindow(st.hwnd, if want { SW_SHOWNOACTIVATE } else { SW_HIDE }); st.visible = want; }
        }
    });
}

pub fn start() {
    std::thread::Builder::new().name("marks".into()).spawn(|| unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let cls = w!("MoMAdvisorMarks");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst, lpszClassName: cls, ..Default::default() };
        RegisterClassW(&wc);
        let hwnd = match CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, cls, w!("Midway of Madness Plus marks"), WS_POPUP, 0, 0, 100, 100, None, None, hinst, None) {
            Ok(h) => h, Err(e) => { log(&format!("marks window failed: {}", e)); return; }
        };
        let _ = SetLayeredWindowAttributes(hwnd, rgb(KEY), 0, LWA_COLORKEY);
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);   // the shop reader must not read our labels
        ST.with(|c| *c.borrow_mut() = Some(St { hwnd, json: String::new(), marks: Vec::new(), mon: RECT::default(), visible: false }));
        SetTimer(hwnd, 1, 200, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
    }).ok();
}

/// test hook: draw marks from a JSON file onto a screenshot (MOM_MARKS_DUMP="<marks.json>;<shot.png>;<out.png>")
pub fn dump(spec: &str) {
    let p: Vec<&str> = spec.split(';').collect();
    if p.len() < 3 { return; }
    let Ok(img) = image::open(p[1]) else { return };
    let mut img = img.to_rgba8();
    let (w, h) = (img.width().min(3840) as i32, img.height() as i32);
    let st = St { hwnd: HWND::default(), json: String::new(), marks: parse(&std::fs::read_to_string(p[0]).unwrap_or_default()), mon: RECT { left: 0, top: 0, right: w, bottom: h }, visible: true };
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32; bi.bmiHeader.biWidth = w; bi.bmiHeader.biHeight = -h; bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32; bi.bmiHeader.biCompression = BI_RGB.0;
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else { return };
        let old = SelectObject(dc, bmp);
        paint(&st, dc);
        let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
        for y in 0..h { for x in 0..w { let i = ((y * w + x) * 4) as usize; let (b, g, r) = (px[i], px[i + 1], px[i + 2]);
            if (r, g, b) != KEY { img.put_pixel(x as u32, y as u32, image::Rgba([r, g, b, 255])); } } }
        SelectObject(dc, old); let _ = DeleteObject(bmp); let _ = DeleteDC(dc);
    }
    let out = image::imageops::crop_imm(&img, 0, 0, w as u32, h as u32).to_image();
    let _ = out.save(p[2]);
}
