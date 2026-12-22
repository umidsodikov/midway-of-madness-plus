//! Pictures of the screen, and which window is in front, through X11 (on a Wayland desktop through XWayland, where Dota runs with the launch option).
//! Only Dota's window is copied, without what lies on top of it. Nothing here touches Dota itself.
use crate::{log, sys};
use std::{os::fd::OwnedFd, sync::{Mutex, OnceLock}};
use x11rb::{connection::{Connection, RequestConnection}, protocol::{composite::{self, ConnectionExt as _}, randr::ConnectionExt as _, shm::{self, ConnectionExt as _}, xproto::*}, rust_connection::RustConnection};
pub use crate::shot::Shot;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RECT { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }
impl RECT { fn has(&self, x: i32, y: i32) -> bool { x >= self.left && x < self.right && y >= self.top && y < self.bottom } }
pub type Win = Window;

x11rb::atom_manager! { pub Atoms: AtomsCookie { _NET_ACTIVE_WINDOW, _NET_CLIENT_LIST, _NET_WM_PID, _NET_WM_WINDOW_TYPE, _NET_WM_WINDOW_TYPE_NOTIFICATION, _NET_WM_STATE, _NET_WM_STATE_ABOVE, _NET_WM_STATE_FULLSCREEN, _NET_WM_STATE_HIDDEN, _NET_WM_CM_S0, _NET_WM_BYPASS_COMPOSITOR, _COMPTON_SHADOW, _NET_WM_NAME, UTF8_STRING, MOM_PLUS, } }
pub struct X { pub c: RustConnection, pub root: Window, pub a: Atoms, shm: Mutex<Option<Shared>>, has_shm: bool, redirect: bool }
/// one connection for all threads; None without an X server
pub fn x() -> Option<&'static X> {
    static C: OnceLock<Option<X>> = OnceLock::new();
    C.get_or_init(|| match open() { Ok(x) => Some(x), Err(e) => { log(&format!("no connection to X11: {e}")); None } }).as_ref()
}
fn open() -> Result<X, Box<dyn std::error::Error>> {
    let (c, n) = RustConnection::connect(None)?; let root = c.setup().roots[n].root; let a = Atoms::new(&c)?.reply()?; c.prefetch_maximum_request_bytes();
    let has_shm = c.extension_information(shm::X11_EXTENSION_NAME)?.is_some() && c.shm_query_version()?.reply().is_ok_and(|v| (v.major_version, v.minor_version) >= (1, 2));
    let redirect = c.extension_information(composite::X11_EXTENSION_NAME)?.is_some() && c.composite_query_version(0, 4)?.reply().is_ok(); if !redirect { log("this X server has no Composite: marks can get into the pictures"); }
    Ok(X { c, root, a, shm: Mutex::new(None), has_shm, redirect })
}
/// errors of requests nobody waits for (a window that just went away) must not pile up
fn drain(x: &X) { while let Ok(Some(_)) = x.c.poll_for_event() {} }

/// memory both this program and the X server can see, so a picture is not sent through the connection
struct Shared { seg: shm::Seg, map: *mut u8, len: usize }
unsafe impl Send for Shared {}
impl Shared {
    fn new(x: &X, len: usize) -> Option<Shared> { let seg = x.c.generate_id().ok()?; let r = x.c.shm_create_segment(seg, len as u32, false).ok()?.reply().ok()?; let fd: OwnedFd = r.shm_fd;
        let map = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, std::os::fd::AsRawFd::as_raw_fd(&fd), 0) }; if map == libc::MAP_FAILED { let _ = x.c.shm_detach(seg); return None; } Some(Shared { seg, map: map as *mut u8, len }) }
    fn end(self, x: &X) { let _ = x.c.shm_detach(self.seg); unsafe { libc::munmap(self.map as *mut _, self.len); } }
}
/// a part of a window as it is (blue, green, red, alpha)
fn copy(x: &X, d: Drawable, px: i32, py: i32, w: i32, h: i32) -> Option<Shot> {
    let len = (w * h * 4) as usize; let mut bgra = None;
    if x.has_shm { let mut g = x.shm.lock().unwrap_or_else(|e| e.into_inner()); if g.as_ref().is_none_or(|s| s.len < len) { if let Some(s) = g.take() { s.end(x); } *g = Shared::new(x, len.max(1 << 20)); }
        if let Some(s) = g.as_ref() { let r = x.c.shm_get_image(d, px as i16, py as i16, w as u16, h as u16, !0, ImageFormat::Z_PIXMAP.into(), s.seg, 0).ok()?.reply().ok()?; if matches!(r.depth, 24 | 32) { bgra = Some(unsafe { std::slice::from_raw_parts(s.map, len) }.to_vec()); } else { return None; } } }
    let mut bgra = match bgra { Some(b) => b, None => { let r = x.c.get_image(ImageFormat::Z_PIXMAP, d, px as i16, py as i16, w as u16, h as u16, !0).ok()?.reply().ok()?; if !matches!(r.depth, 24 | 32) || r.data.len() != len { return None; } r.data } };
    for p in bgra.chunks_exact_mut(4) { p[3] = 255; } Some(Shot { w, h, bgra })
}
/// average of whole blocks of pixels, then soft steps for the rest: about what Windows does when it copies smaller
fn smaller(s: Shot, k: f64) -> Shot {
    let (w, h) = ((s.w as f64 * k).round() as i32, (s.h as f64 * k).round() as i32);
    let at = |n: i32, m: i32| -> Vec<(usize, Vec<u32>)> { (0..n).map(|i| { let (a, b) = (i as f64 * m as f64 / n as f64, (i + 1) as f64 * m as f64 / n as f64); let (p, q) = (a as usize, (b.ceil() as usize).min(m as usize)); let mut v: Vec<u32> = (p..q).map(|j| (((b.min(j as f64 + 1.0) - a.max(j as f64)) / (b - a)) * 256.0).round() as u32).collect(); let t: u32 = v.iter().sum(); v[0] = (v[0] + 256).saturating_sub(t); (p, v) }).collect() };
    let (xs, ys) = (at(w, s.w), at(h, s.h)); let row = s.w as usize * 4; let mut out = vec![255u8; (w * h * 4) as usize]; let n = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4)); let step = (h as usize).div_ceil(n);
    std::thread::scope(|t| for (part, ys) in out.chunks_mut(step * w as usize * 4).zip(ys.chunks(step)) { let (s, xs) = (&s, &xs); t.spawn(move || for (line, (y, wy)) in part.chunks_exact_mut(w as usize * 4).zip(ys) { for (o, (x, wx)) in line.chunks_exact_mut(4).zip(xs) { let mut c = [0u32; 3]; for (j, fy) in wy.iter().enumerate() { let r = &s.bgra[(y + j) * row + x * 4..]; for (p, fx) in r.chunks_exact(4).zip(wx) { for i in 0..3 { c[i] += p[i] as u32 * fx * fy; } } } for i in 0..3 { o[i] = (c[i] >> 16).min(255) as u8; } } }); });
    Shot { w, h, bgra: out }
}
/// copy a part of the screen, scaled down so that its long side is at most `max` (0 = as it is). What belongs to Dota's window comes from that window alone.
pub fn grab(r: RECT, max: i32) -> Option<Shot> {
    let x = x()?; let (w, h) = (r.right - r.left, r.bottom - r.top); if w <= 0 || h <= 0 { return None; } let l = *SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let s = match l.filter(|l| l.1.has(r.left, r.top) && l.1.has(r.right - 1, r.bottom - 1)) { Some((d, a)) => copy(x, d, r.left - a.left, r.top - a.top, w, h), None => { let g = x.c.get_geometry(x.root).ok()?.reply().ok()?; if r.left < 0 || r.top < 0 || r.right > g.width as i32 || r.bottom > g.height as i32 { return None; } copy(x, x.root, r.left, r.top, w, h) } }?; drain(x);
    let k = if max > 0 { max as f64 / w.max(h) as f64 } else { 1.0 }; Some(if k < 0.999 { smaller(s, k) } else { s })
}

fn one(x: &X, w: Window, p: Atom, t: AtomEnum) -> Option<u32> { x.c.get_property(false, w, p, t, 0, 1).ok()?.reply().ok()?.value32()?.next() }
/// Dota's own program, or Dota for Windows run by Proton
fn is_dota(x: &X, w: Window) -> bool {
    let class = x.c.get_property(false, w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64).ok().and_then(|r| r.reply().ok()).map(|r| String::from_utf8_lossy(&r.value).to_lowercase()).unwrap_or_default();
    class.split('\0').any(|c| c == sys::DOTA || c == "steam_app_570") || one(x, w, x.a._NET_WM_PID, AtomEnum::CARDINAL).and_then(sys::name_of).is_some_and(|n| n == sys::DOTA || n == "dota2.exe")
}
fn active(x: &X) -> Option<Window> { one(x, x.root, x.a._NET_ACTIVE_WINDOW, AtomEnum::WINDOW).filter(|w| *w != 0) }
/// Dota's window when it is the one in front
pub fn dota_front() -> Option<Win> {
    static LAST: Mutex<(Window, bool)> = Mutex::new((0, false)); let x = x()?; let w = active(x)?; let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if l.0 != w || !l.1 { let d = is_dota(x, w); if d { if x.redirect { let _ = x.c.composite_redirect_window(w, composite::Redirect::AUTOMATIC); } log("Dota's window found"); } *l = (w, d); } drain(x); if l.1 { Some(w) } else { None }
}
/// is a program with this name running? None when the system does not say
pub fn running(name: &str) -> Option<bool> { if name.is_empty() { return Some(false); } let v = sys::programs()?; Some(v.iter().any(|p| p.1 == name || p.1 == format!("{name}.exe"))) }
/// Dota runs, but there is no window of it X11 knows: it draws straight to Wayland
pub fn hidden() -> bool { let Some(x) = x() else { return true }; let Some(v) = x.c.get_property(false, x.root, x.a._NET_CLIENT_LIST, AtomEnum::WINDOW, 0, 4096).ok().and_then(|r| r.reply().ok()).and_then(|r| r.value32().map(|v| v.collect::<Vec<_>>())) else { return false }; !v.into_iter().any(|w| is_dota(x, w)) }
fn place(x: &X, w: Window) -> Option<RECT> { let g = x.c.get_geometry(w).ok()?.reply().ok()?; let p = x.c.translate_coordinates(w, x.root, 0, 0).ok()?.reply().ok()?; let (l, t) = (p.dst_x as i32, p.dst_y as i32); Some(RECT { left: l, top: t, right: l + g.width as i32, bottom: t + g.height as i32 }) }
/// Dota's window as last seen
static SHOWN: Mutex<Option<(Window, RECT)>> = Mutex::new(None);
/// where Dota draws: its window without borders (the whole screen in the usual borderless mode)
pub fn dota_area(h: Win) -> RECT { let r = x().and_then(|x| place(x, h)).unwrap_or_default(); *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some((h, r)); r }
/// Dota is in front, or it is still in full view because the window in front is on another screen
pub fn dota_shown() -> Option<Win> {
    static LAST: Mutex<Window> = Mutex::new(0); let x = x()?; let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = dota_front() { *l = h; return Some(h); } if *l == 0 { return None; }
    let Some(at) = x.c.get_window_attributes(*l).ok().and_then(|r| r.reply().ok()) else { *l = 0; *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None; return None }; if at.map_state != MapState::VIEWABLE { return None; }
    // a Wayland window in front has no place X11 could tell, so Dota counts as covered then
    let (d, f) = (place(x, *l)?, place(x, active(x)?)?); let on = |r: &RECT| { let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2); screens().iter().position(|s| s.0.has(cx, cy)) }; let (a, b) = (on(&d), on(&f)); if a.is_some() && b.is_some() && a != b { Some(*l) } else { None }
}
/// all screens, the main one marked
pub fn screens() -> Vec<(RECT, bool)> {
    let Some(x) = x() else { return vec![] }; let v: Vec<(RECT, bool)> = x.c.randr_get_monitors(x.root, true).ok().and_then(|r| r.reply().ok()).map(|r| r.monitors.iter().map(|m| (RECT { left: m.x as i32, top: m.y as i32, right: m.x as i32 + m.width as i32, bottom: m.y as i32 + m.height as i32 }, m.primary)).collect()).unwrap_or_default();
    if !v.is_empty() { return v; } place(x, x.root).map(|r| vec![(r, true)]).unwrap_or_default()
}
#[cfg(test)]
mod t { use super::*;
    #[test] fn smaller_keeps_the_brightness() { let s = Shot { w: 100, h: 60, bgra: (0..6000).flat_map(|i| { let v = if i % 2 == 0 { 0 } else { 200 }; [v, v, v, 255] }).collect() }; let t = smaller(s, 0.5); assert_eq!((t.w, t.h), (50, 30)); assert!(t.bgra.chunks_exact(4).all(|p| p[0].abs_diff(100) < 3 && p[3] == 255)); }
}
