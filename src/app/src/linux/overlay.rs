//! Small see-through windows over the game, one per tile, that clicks go through; plus the tray icon and the hotkeys. All through X11.
use crate::{capture::{self, Shot}, draw::{self, Tile}, hub, keys::HOTKEYS, log, now};
use mom_core::tongue::{tr, trf};
use std::sync::{atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering::SeqCst}, Mutex, OnceLock};
use x11rb::{connection::{Connection, RequestConnection}, protocol::{shape::{self, ConnectionExt as _}, xfixes::{ConnectionExt as _, SelectionEventMask}, xproto::*, Event}, rust_connection::RustConnection, wrapper::ConnectionExt as _, COPY_FROM_PARENT};

static WANT: Mutex<Vec<Tile>> = Mutex::new(Vec::new());
static SHOP: AtomicBool = AtomicBool::new(false); static FRONT: AtomicBool = AtomicBool::new(false); static CTL: AtomicU32 = AtomicU32::new(0); static WINS_SHOWN: AtomicBool = AtomicBool::new(false);
/// last time the shop was still seen / time it came up; for the log
static SEEN: AtomicI64 = AtomicI64::new(0); static CAME: AtomicI64 = AtomicI64::new(0);
const APPLY: u32 = 1; const KEYS: u32 = 3; const END: u32 = 4;

/// wakes the overlay's own thread
fn post(m: u32) { let h = CTL.load(SeqCst); if h == 0 { return; } if let Some(x) = capture::x() { let _ = x.c.send_event(false, h, EventMask::NO_EVENT, ClientMessageEvent::new(32, h, x.a.MOM_PLUS, [m, 0, 0, 0, 0])); let _ = x.c.flush(); } }
pub fn set(t: Vec<Tile>) { let mut w = WANT.lock().unwrap_or_else(|e| e.into_inner()); if *w != t { *w = t; drop(w); post(APPLY); } }
/// the shop came up or went away; `seen` = when it was last known to be there
pub fn shop(on: bool, seen: i64) { if on { CAME.store(now(), SeqCst); } else { SEEN.store(seen, SeqCst); } SHOP.store(on, SeqCst); post(APPLY); }
pub fn front(on: bool) { if FRONT.swap(on, SeqCst) != on { post(APPLY); } }
pub fn keys_changed() { post(KEYS); }
pub fn end() { post(END); std::thread::sleep(std::time::Duration::from_millis(150)); }
fn again() { post(APPLY); }

struct Win { h: Window, tile: Option<Tile>, whole: bool }
struct Over { c: RustConnection, root: Window, vis: Visualid, map: Colormap, gc: Gcontext, wins: Vec<Win>, solid: bool }
type R<T> = Result<T, Box<dyn std::error::Error>>;
impl Over {
    fn new() -> R<Over> {
        let (c, n) = RustConnection::connect(None)?; let s = &c.setup().roots[n]; let root = s.root; let a = &capture::x().ok_or("no X11")?.a;
        let vis = s.allowed_depths.iter().filter(|d| d.depth == 32).flat_map(|d| &d.visuals).find(|v| v.class == VisualClass::TRUE_COLOR && v.red_mask == 0xFF0000).ok_or("no see-through windows on this screen")?.visual_id;
        // some desktops stop their compositor for a game and start it again after it
        if c.xfixes_query_version(5, 0)?.reply().is_ok() { c.xfixes_select_selection_input(root, a._NET_WM_CM_S0, SelectionEventMask::SET_SELECTION_OWNER | SelectionEventMask::SELECTION_WINDOW_DESTROY | SelectionEventMask::SELECTION_CLIENT_CLOSE)?; }
        let map = c.generate_id()?; c.create_colormap(ColormapAlloc::NONE, map, root, vis)?.check()?; let p = c.generate_id()?; c.create_pixmap(32, p, root, 1, 1)?.check()?; let gc = c.generate_id()?; c.create_gc(gc, p, &CreateGCAux::new().graphics_exposures(0))?.check()?; c.free_pixmap(p)?;
        Ok(Over { c, root, vis, map, gc, wins: vec![], solid: false })
    }
    /// Without a compositor nothing is see-through: the windows are cut out along the marks instead.
    fn look(&mut self) -> R<()> {
        let a = &capture::x().ok_or("no X11")?.a; let solid = self.c.get_selection_owner(a._NET_WM_CM_S0)?.reply()?.owner == 0; if solid == self.solid { return Ok(()); }
        log(if solid { "no compositor is running: marks are drawn without soft edges" } else { "a compositor is running again" }); self.solid = solid;
        // a compositor that has just started can miss windows that come up while it looks around
        if !solid && !self.wins.is_empty() { std::thread::sleep(std::time::Duration::from_millis(600)); }
        for w in &mut self.wins { w.whole = false; if !solid { self.c.shape_mask(shape::SO::SET, shape::SK::BOUNDING, w.h, 0, 0, x11rb::NONE)?; } } Ok(())
    }
    fn make(&self) -> R<Window> {
        let h = self.c.generate_id()?; let a = &capture::x().ok_or("no X11")?.a;
        self.c.create_window(32, h, self.root, 0, 0, 1, 1, 0, WindowClass::INPUT_OUTPUT, self.vis, &CreateWindowAux::new().override_redirect(1).colormap(self.map).border_pixel(0).background_pixel(0))?.check()?;
        self.c.change_property32(PropMode::REPLACE, h, a._NET_WM_WINDOW_TYPE, AtomEnum::ATOM, &[a._NET_WM_WINDOW_TYPE_NOTIFICATION])?; self.c.change_property32(PropMode::REPLACE, h, a._NET_WM_STATE, AtomEnum::ATOM, &[a._NET_WM_STATE_ABOVE])?; self.c.change_property32(PropMode::REPLACE, h, a._COMPTON_SHADOW, AtomEnum::CARDINAL, &[0])?;
        self.c.change_property8(PropMode::REPLACE, h, a._NET_WM_NAME, a.UTF8_STRING, b"Midway of Madness Plus marks")?; self.c.change_property8(PropMode::REPLACE, h, AtomEnum::WM_CLASS, AtomEnum::STRING, b"mom_plus_marks\0mom_plus_marks\0")?;
        // clicks go through: the window takes no part of the mouse
        self.c.shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED, h, 0, 0, &[])?.check()?; Ok(h)
    }
    fn show(&self, h: Window, t: &Tile, s: &Shot) -> R<()> {
        let (w, hh) = (s.w.clamp(1, 32000) as u16, s.h.clamp(1, 32000) as u16); let p = self.c.generate_id()?; self.c.create_pixmap(32, p, self.root, w, hh)?;
        let row = s.w as usize * 4; let per = ((self.c.maximum_request_bytes().min(8 << 20) - 64) / row).max(1); for (i, part) in s.bgra.chunks(row * per).enumerate() { self.c.put_image(ImageFormat::Z_PIXMAP, p, self.gc, w, (part.len() / row) as u16, 0, (i * per) as i16, 0, 32, part)?; }
        self.c.configure_window(h, &ConfigureWindowAux::new().x(t.x).y(t.y).width(w as u32).height(hh as u32).stack_mode(StackMode::ABOVE))?;
        if self.solid { self.c.shape_rectangles(shape::SO::SET, shape::SK::BOUNDING, ClipOrdering::UNSORTED, h, 0, 0, &filled(s))?; }
        // as the window's background the picture stays without anyone painting it again
        self.c.change_window_attributes(h, &ChangeWindowAttributesAux::new().background_pixmap(p))?; self.c.clear_area(false, h, 0, 0, 0, 0)?; self.c.map_window(h)?; self.c.free_pixmap(p)?; Ok(())
    }
    fn apply(&mut self) -> R<()> {
        self.look()?;
        let (front, shop) = (FRONT.load(SeqCst), SHOP.load(SeqCst)); let mut todo: Vec<Tile> = if front { WANT.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|t| shop || !t.shop).cloned().collect() } else { vec![] };
        let had = self.wins.iter().filter(|w| w.tile.as_ref().is_some_and(|t| t.shop)).count(); let mut free = Vec::new();
        for (i, w) in self.wins.iter().enumerate() { if let (Some(t), true) = (&w.tile, w.whole) { if let Some(k) = todo.iter().position(|x| x == t) { todo.remove(k); continue; } } free.push(i); }
        // what is no longer wanted goes first
        for i in &free { if self.wins[*i].tile.take().is_some() { self.c.unmap_window(self.wins[*i].h)?; } } self.c.flush()?;
        let has_shop = todo.iter().any(|t| t.shop);
        for t in todo { let i = match free.pop() { Some(i) => i, None => { let h = self.make()?; self.wins.push(Win { h, tile: None, whole: false }); self.wins.len() - 1 } }; let s = draw::paint(&t, again); if s.w < 1 || s.h < 1 { continue; }
            let whole = t.ops.iter().all(|o| !matches!(o, draw::Op::Pic { src, .. } if !src.is_empty() && crate::pics::pic(src, again).is_none())); self.show(self.wins[i].h, &t, &s)?; self.wins[i].tile = Some(t); self.wins[i].whole = whole; }
        self.c.flush()?; WINS_SHOWN.store(self.wins.iter().any(|w| w.tile.as_ref().is_some_and(|t| t.shop)), SeqCst);
        if had > 0 && !shop { log(&format!("marks gone {} ms after the shop was last on screen", now() - SEEN.load(SeqCst))); } if had == 0 && has_shop { log(&format!("first marks {} ms after the shop came up", now() - CAME.load(SeqCst))); } Ok(())
    }
}
/// the parts of a picture that are more than half covered, as strips
fn filled(s: &Shot) -> Vec<Rectangle> { let mut v = Vec::new(); for y in 0..s.h { let mut from = None; for x in 0..=s.w { let on = x < s.w && s.bgra[((y * s.w + x) * 4 + 3) as usize] > 127; match (on, from) { (true, None) => from = Some(x), (false, Some(a)) => { v.push(Rectangle { x: a as i16, y: y as i16, width: (x - a) as u16, height: 1 }); from = None; } _ => {} } } } v }

// ---- hotkeys ----
/// "Ctrl+Alt+M" -> modifiers and the X11 name of the key
pub fn parse_key(s: &str) -> Option<(u16, u32)> { let mut m = 0; let mut k = 0; for p in s.split('+').map(|p| p.trim().to_uppercase()) { match p.as_str() { "CTRL" => m |= u16::from(ModMask::CONTROL), "ALT" => m |= u16::from(ModMask::M1), "SHIFT" => m |= u16::from(ModMask::SHIFT), p if p.len() == 1 && p.as_bytes()[0].is_ascii_alphanumeric() => k = p.as_bytes()[0].to_ascii_lowercase() as u32, p if p.starts_with('F') => { let n: u32 = p[1..].parse().ok()?; if !(1..=12).contains(&n) { return None; } k = 0xFFBD + n } _ => return None } } if k == 0 || (m == 0 && k < 0xFF00) { None } else { Some((m, k)) } }
impl Over {
    /// the key's number on this keyboard; the first layout that has the letter counts, so a Russian layout in front does no harm
    fn code(&self, sym: u32) -> Option<Keycode> { let s = self.c.setup(); let m = self.c.get_keyboard_mapping(s.min_keycode, s.max_keycode - s.min_keycode + 1).ok()?.reply().ok()?; let n = m.keysyms_per_keycode as usize; m.keysyms.chunks(n).position(|k| k.contains(&sym)).map(|i| s.min_keycode + i as u8) }
    fn keys(&self) -> Vec<(u16, Keycode, usize)> {
        let (on, t, l) = hub::with(|e| (e.p.on("hotkeys"), e.p.text.clone(), e.d.lang.clone())); let _ = self.c.ungrab_key(0, self.root, ModMask::ANY); let (mut bad, mut out) = (Vec::new(), Vec::new());
        for (i, (k, d, n)) in HOTKEYS.iter().enumerate() { if !on { continue; } let s = t.get(*k).map(|s| s.as_str()).filter(|s| !s.is_empty()).unwrap_or(d);
            let Some((m, c)) = parse_key(s).and_then(|(m, k)| Some((m, self.code(k)?))) else { bad.push(trf(&l, "{key} is not a key the app can use", &[("key", s)])); continue };
            // Caps Lock and Num Lock count as pressed keys too
            let ok = [0, u16::from(ModMask::LOCK), u16::from(ModMask::M2), u16::from(ModMask::LOCK | ModMask::M2)].iter().all(|x| self.c.grab_key(true, self.root, (m | x).into(), c, GrabMode::ASYNC, GrabMode::ASYNC).is_ok_and(|r| r.check().is_ok()));
            if ok { out.push((m, c, i)); } else { bad.push(trf(&l, "{key} ({name}) is used by another program", &[("key", s), ("name", &tr(&l, n))])); } }
        hub::app("keys", bad.into()); let _ = self.c.flush(); out
    }
}
fn flip(k: &str) { hub::with(|e| { let v = !e.p.on(k); e.act("set", k, &v.into()) }); }

// ---- tray ----
struct Tray;
impl ksni::Tray for Tray {
    fn id(&self) -> String { "midway-of-madness-plus".into() }
    fn title(&self) -> String { format!("Midway of Madness Plus {}", crate::VERSION) }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> { image::load_from_memory(include_bytes!("../../res/icon.png")).map(|i| { let i = i.thumbnail(64, 64).to_rgba8(); ksni::Icon { width: i.width() as i32, height: i.height() as i32, data: i.pixels().flat_map(|p| [p[3], p[0], p[1], p[2]]).collect() } }).into_iter().collect() }
    fn activate(&mut self, _: i32, _: i32) { crate::window::show(); }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*; let (a, b, l) = hub::with(|e| (e.p.on("marks"), e.p.on("overlay"), e.d.lang.clone()));
        vec![StandardItem { label: tr(&l, "Open"), activate: Box::new(|_| crate::window::show()), ..Default::default() }.into(), CheckmarkItem { label: tr(&l, "Marks on the shop"), checked: a, activate: Box::new(|_| flip("marks")), ..Default::default() }.into(), CheckmarkItem { label: tr(&l, "Big overlay"), checked: b, activate: Box::new(|_| flip("overlay")), ..Default::default() }.into(), StandardItem { label: tr(&l, "Quit"), activate: Box::new(|_| hub::quit()), ..Default::default() }.into()]
    }
}
/// not every desktop has a tray (GNOME needs an extension); the window can do the same
fn tray() -> Option<ksni::blocking::Handle<Tray>> { use ksni::blocking::TrayMethods; match Tray.spawn() { Ok(h) => Some(h), Err(e) => { log(&format!("no tray icon on this desktop: {e}")); None } } }

pub fn start() {
    static T: OnceLock<()> = OnceLock::new(); if T.set(()).is_err() { return; }
    std::thread::Builder::new().name("overlay".into()).spawn(|| { let mut wait = 1; while let Err(e) = work() { log(&format!("the marks stopped: {e}")); CTL.store(0, SeqCst); if capture::x().is_none() { return; } std::thread::sleep(std::time::Duration::from_secs(wait)); wait = (wait * 2).min(60); } }).ok();
    if std::env::var_os("MOM_NO_TRAY").is_none() { std::thread::Builder::new().name("tray".into()).spawn(|| { let t = tray(); while let Some(t) = &t { std::thread::sleep(std::time::Duration::from_secs(1)); static L: Mutex<Option<(bool, bool, String)>> = Mutex::new(None); let n = hub::with(|e| (e.p.on("marks"), e.p.on("overlay"), e.d.lang.clone())); let mut l = L.lock().unwrap_or_else(|e| e.into_inner()); if l.as_ref() != Some(&n) { *l = Some(n); t.update(|_| {}); } } }).ok(); }
}
fn work() -> R<()> {
    let mut o = Over::new()?; let ctl = o.c.generate_id()?; o.c.create_window(0, ctl, o.root, -1, -1, 1, 1, 0, WindowClass::INPUT_ONLY, COPY_FROM_PARENT, &CreateWindowAux::new())?.check()?; CTL.store(ctl, SeqCst); let mut keys = o.keys(); o.apply()?;
    loop { match o.c.wait_for_event()? {
        Event::ClientMessage(m) => match m.data.as_data32()[0] { APPLY => o.apply()?, KEYS => keys = o.keys(), END => return Ok(()), _ => {} },
        Event::KeyPress(k) => { let m = u16::from(k.state) & u16::from(ModMask::CONTROL | ModMask::M1 | ModMask::SHIFT); match keys.iter().find(|x| x.0 == m && x.1 == k.detail).map(|x| x.2) { Some(0) => flip("marks"), Some(1) => flip("overlay"), Some(2) => { hub::with(|e| e.act("rescan", "", &true.into())); } _ => {} } }
        Event::XfixesSelectionNotify(_) => o.apply()?,
        Event::MappingNotify(_) => keys = o.keys(),
        Event::Error(e) => log(&format!("X11: {e:?}")), _ => {} } }
}
/// draws tiles on the real screen for a moment and reports how fast they come and go
pub fn trial() -> String {
    let t = Tile { x: 40, y: 40, w: 220, h: 60, shop: true, ops: vec![draw::Op::Box { x: 0.0, y: 0.0, w: 220.0, h: 60.0, r: 6.0, fill: 0xFFFF00FF, line: 0, lw: 0.0 }] }; let ms = |n| std::thread::sleep(std::time::Duration::from_millis(n)); let shown = || WINS_SHOWN.load(SeqCst);
    front(true); shop(true, 0); let a = std::time::Instant::now(); set(vec![t]); while !shown() && a.elapsed().as_millis() < 2000 { ms(1); } let up = a.elapsed(); ms(200); let b = std::time::Instant::now(); shop(false, now()); while shown() && b.elapsed().as_millis() < 2000 { ms(1); } format!("up {up:?}, gone {:?}", b.elapsed())
}
#[cfg(test)]
mod t { use super::*;
    #[test] fn keys() { assert_eq!(parse_key("Ctrl+Alt+M"), Some((12, 0x6D))); assert_eq!(parse_key("F5"), Some((0, 0xFFC2))); assert_eq!(parse_key("M"), None); assert_eq!(parse_key("Ctrl+Hyper+M"), None); }
    #[test] fn strips_cover_what_is_drawn() { let mut b = vec![0u8; 4 * 3 * 4]; for i in [5, 6] { b[i * 4 + 3] = 255; } let r = filled(&Shot { w: 4, h: 3, bgra: b }); assert_eq!(r.iter().map(|r| (r.x, r.y, r.width, r.height)).collect::<Vec<_>>(), [(1, 1, 2, 1)]); }
}
