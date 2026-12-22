//! Small see-through windows over the game, one per tile, that clicks go through; plus the tray icon and the hotkeys.
use crate::{capture::Shot, draw::{self, Tile}, hub, log, now};
use std::{cell::RefCell, sync::{atomic::{AtomicBool, AtomicI64, AtomicIsize, Ordering::SeqCst}, Mutex}};
use mom_core::tongue::{tr, trf};
use windows::{core::{w, HSTRING, PCWSTR}, Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}}};

static WANT: Mutex<Vec<Tile>> = Mutex::new(Vec::new());
static SHOP: AtomicBool = AtomicBool::new(false); static FRONT: AtomicBool = AtomicBool::new(false); static CTL: AtomicIsize = AtomicIsize::new(0);
/// last time the shop was still seen / time it came up; for the log
static SEEN: AtomicI64 = AtomicI64::new(0); static CAME: AtomicI64 = AtomicI64::new(0);
const APPLY: u32 = WM_APP + 1; const TRAY: u32 = WM_APP + 2; const KEYS: u32 = WM_APP + 3; const END: u32 = WM_APP + 4;

fn post(m: u32) { let h = CTL.load(SeqCst); if h != 0 { unsafe { let _ = PostMessageW(HWND(h as *mut _), m, WPARAM(0), LPARAM(0)); } } }
pub fn set(t: Vec<Tile>) { let mut w = WANT.lock().unwrap_or_else(|e| e.into_inner()); if *w != t { *w = t; drop(w); post(APPLY); } }
/// the shop came up or went away; `seen` = when it was last known to be there
pub fn shop(on: bool, seen: i64) { if on { CAME.store(now(), SeqCst); } else { SEEN.store(seen, SeqCst); } SHOP.store(on, SeqCst); post(APPLY); }
pub fn front(on: bool) { if FRONT.swap(on, SeqCst) != on { post(APPLY); } }
pub fn keys_changed() { post(KEYS); }
pub fn end() { post(END); std::thread::sleep(std::time::Duration::from_millis(150)); }
fn again() { post(APPLY); }

#[derive(Default)]
struct Win { h: isize, tile: Option<Tile>, whole: bool }
thread_local! { static WINS: RefCell<Vec<Win>> = const { RefCell::new(Vec::new()) }; }
fn make() -> isize { unsafe { let i = GetModuleHandleW(None).unwrap_or_default(); match CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("MoMPlus40Tile"), w!(""), WS_POPUP, 0, 0, 1, 1, None, None, i, None) { Ok(h) => { if SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE).is_err() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| log("Windows does not allow hiding marks from screenshots; the reader works around it")); } h.0 as isize } Err(e) => { log(&format!("could not make an overlay window: {e}")); 0 } } } }
fn show(h: HWND, t: &Tile, s: &Shot) { unsafe {
    let dc = GetDC(None); let m = CreateCompatibleDC(dc); let mut bi = BITMAPINFO::default(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: s.w, biHeight: -s.h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }; let mut bits = std::ptr::null_mut();
    if let Ok(b) = CreateDIBSection(m, &bi, DIB_RGB_COLORS, &mut bits, None, 0) { std::ptr::copy_nonoverlapping(s.bgra.as_ptr(), bits as *mut u8, s.bgra.len()); let o = SelectObject(m, b); let f = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        if let Err(e) = UpdateLayeredWindow(h, dc, Some(&POINT { x: t.x, y: t.y }), Some(&SIZE { cx: s.w, cy: s.h }), m, Some(&POINT::default()), COLORREF(0), Some(&f), ULW_ALPHA) { log(&format!("could not draw an overlay: {e}")); }
        let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); SelectObject(m, o); let _ = DeleteObject(b); }
    let _ = DeleteDC(m); ReleaseDC(None, dc); } }
fn apply() {
    let (front, shop) = (FRONT.load(SeqCst), SHOP.load(SeqCst)); let want: Vec<Tile> = if front { WANT.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|t| shop || !t.shop).cloned().collect() } else { vec![] };
    WINS.with_borrow_mut(|ws| {
        let had = ws.iter().filter(|w| w.tile.as_ref().is_some_and(|t| t.shop)).count(); let mut free = Vec::new(); let mut todo: Vec<Tile> = want;
        for (i, w) in ws.iter_mut().enumerate() { if let Some(t) = &w.tile { if w.whole { if let Some(k) = todo.iter().position(|x| x == t) { todo.remove(k); continue; } } } free.push(i); }
        // what is no longer wanted goes first
        for i in &free { if ws[*i].tile.take().is_some() { unsafe { let _ = ShowWindow(HWND(ws[*i].h as *mut _), SW_HIDE); } } }
        let has_shop = todo.iter().any(|t| t.shop);
        for t in todo { let i = free.pop().unwrap_or_else(|| { ws.push(Win { h: make(), ..Default::default() }); ws.len() - 1 }); if ws[i].h == 0 { continue; } let s = draw::paint(&t, again); let whole = t.ops.iter().all(|o| !matches!(o, draw::Op::Pic { src, .. } if !src.is_empty() && crate::pics::pic(src, again).is_none())); show(HWND(ws[i].h as *mut _), &t, &s); ws[i].tile = Some(t); ws[i].whole = whole; }
        WINS_SHOWN.store(ws.iter().any(|w| w.tile.as_ref().is_some_and(|t| t.shop)), SeqCst);
        if had > 0 && !shop { log(&format!("marks gone {} ms after the shop was last on screen", now() - SEEN.load(SeqCst))); }
        if had == 0 && has_shop { log(&format!("first marks {} ms after the shop came up", now() - CAME.load(SeqCst))); }
    });
}

// ---- hotkeys ----
pub const HOTKEYS: [(&str, &str, &str); 3] = [("key_marks", "Ctrl+Alt+M", "Marks on or off"), ("key_overlay", "Ctrl+Alt+K", "Big overlay on or off"), ("key_scan", "Ctrl+Alt+J", "Read the shop again")];
/// "Ctrl+Alt+M" -> modifiers and key
pub fn parse_key(s: &str) -> Option<(u32, u32)> { let mut m = 0; let mut k = 0; for p in s.split('+').map(|p| p.trim().to_uppercase()) { match p.as_str() { "CTRL" => m |= MOD_CONTROL.0, "ALT" => m |= MOD_ALT.0, "SHIFT" => m |= MOD_SHIFT.0, p if p.len() == 1 && p.as_bytes()[0].is_ascii_alphanumeric() => k = p.as_bytes()[0] as u32, p if p.starts_with('F') => { let n: u32 = p[1..].parse().ok()?; if !(1..=12).contains(&n) { return None; } k = 0x6F + n } _ => return None } } if k == 0 || (m == 0 && k < 0x70) { None } else { Some((m, k)) } }
fn keys(h: HWND) { let (on, t, l) = hub::with(|e| (e.p.on("hotkeys"), e.p.text.clone(), e.d.lang.clone())); let mut bad = Vec::new(); for (i, (k, d, n)) in HOTKEYS.iter().enumerate() { unsafe { let _ = UnregisterHotKey(h, i as i32 + 1); } if !on { continue; } let s = t.get(*k).map(|s| s.as_str()).filter(|s| !s.is_empty()).unwrap_or(d); match parse_key(s) { Some((m, v)) => unsafe { if RegisterHotKey(h, i as i32 + 1, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, v).is_err() { bad.push(trf(&l, "{key} ({name}) is used by another program", &[("key", s), ("name", &tr(&l, n))])); } }, None => bad.push(trf(&l, "{key} is not a key the app can use", &[("key", s)])) } } hub::app("keys", bad.into()); }
fn flip(k: &str) { hub::with(|e| { let v = !e.p.on(k); e.act("set", k, &v.into()) }); }
fn tray(h: HWND, add: bool) { unsafe { let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() }; if add { n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP; n.uCallbackMessage = TRAY; n.hIcon = LoadIconW(GetModuleHandleW(None).unwrap_or_default(), PCWSTR(1 as *const u16)).unwrap_or_default(); for (i, c) in format!("Midway of Madness Plus {}", crate::VERSION).encode_utf16().enumerate() { n.szTip[i] = c; } let _ = Shell_NotifyIconW(NIM_ADD, &n); } else { let _ = Shell_NotifyIconW(NIM_DELETE, &n); } } }
unsafe extern "system" fn ctl(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe { match m {
    APPLY => apply(), KEYS => keys(h), END => { tray(h, false); PostQuitMessage(0) }
    WM_HOTKEY => match wp.0 { 1 => flip("marks"), 2 => flip("overlay"), 3 => { hub::with(|e| e.act("rescan", "", &true.into())); } _ => {} },
    TRAY => match lp.0 as u32 { WM_LBUTTONUP | WM_LBUTTONDBLCLK => crate::window::show(), WM_RBUTTONUP => { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); if let Ok(menu) = CreatePopupMenu() { let (a, b, l) = hub::with(|e| (e.p.on("marks"), e.p.on("overlay"), e.d.lang.clone())); let t = |s: &str| HSTRING::from(tr(&l, s)); let c = |x: bool| if x { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(menu, MF_STRING, 1, &t("Open")); let _ = AppendMenuW(menu, MF_STRING | c(a), 2, &t("Marks on the shop")); let _ = AppendMenuW(menu, MF_STRING | c(b), 3, &t("Big overlay")); let _ = AppendMenuW(menu, MF_STRING, 9, &t("Quit")); let _ = SetForegroundWindow(h);
        match TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, 0, h, None).0 { 1 => crate::window::show(), 2 => flip("marks"), 3 => flip("overlay"), 9 => hub::quit(), _ => {} } let _ = DestroyMenu(menu); } } _ => {} },
    _ => return DefWindowProcW(h, m, wp, lp) } LRESULT(0) } }
unsafe extern "system" fn plain(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe { if m == WM_NCHITTEST { return LRESULT(-1); } DefWindowProcW(h, m, wp, lp) } }
pub fn start() { std::thread::Builder::new().name("overlay".into()).spawn(|| unsafe {
    let i = GetModuleHandleW(None).unwrap_or_default(); for (n, f) in [(w!("MoMPlus40Ctl"), ctl as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (w!("MoMPlus40Tile"), plain)] { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(f), hInstance: i.into(), lpszClassName: n, ..Default::default() }); }
    let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("MoMPlus40Ctl"), w!("MoMPlus40Ctl"), WS_POPUP, 0, 0, 0, 0, None, None, i, None) else { log("could not make the control window"); return }; CTL.store(h.0 as isize, SeqCst); tray(h, true); keys(h);
    let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
}).ok(); }
/// draws tiles on the real screen for a moment and reports how fast they come and go, and whether a screen copy sees them
pub fn trial() -> String {
    let t = Tile { x: 40, y: 40, w: 220, h: 60, shop: true, ops: vec![draw::Op::Box { x: 0.0, y: 0.0, w: 220.0, h: 60.0, r: 6.0, fill: 0xFFFF00FF, line: 0, lw: 0.0 }] }; let r = RECT { left: 100, top: 60, right: 110, bottom: 70 }; let ms = |n| std::thread::sleep(std::time::Duration::from_millis(n));
    let shown = || WINS_SHOWN.load(SeqCst); front(true); shop(true, 0); let a = std::time::Instant::now(); set(vec![t]); while !shown() && a.elapsed().as_millis() < 2000 { ms(1); } let up = a.elapsed(); ms(200); let seen = crate::capture::grab(r, 0).map(|s| s.px(5, 5)); let b = std::time::Instant::now(); shop(false, now()); while shown() && b.elapsed().as_millis() < 2000 { ms(1); } format!("up {up:?}, gone {:?}, a screen copy sees it as {seen:?}", b.elapsed())
}
static WINS_SHOWN: AtomicBool = AtomicBool::new(false);
