//! The program's own window: a WebView2 view of the local page.
use crate::{capture, data_dir, hub, log, server::port};
use std::sync::Mutex;
use tao::{dpi::{LogicalSize, PhysicalPosition, PhysicalSize}, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy}, window::WindowBuilder};
use windows::{core::w, Win32::UI::WindowsAndMessaging::*};
use wry::{WebContext, WebViewBuilder};
#[derive(Debug, Clone)] pub enum Ask { Show, Compact(bool) }
static P: Mutex<Option<EventLoopProxy<Ask>>> = Mutex::new(None);
fn ask(a: Ask) { if let Some(p) = P.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { let _ = p.send_event(a); } }
pub fn show() { ask(Ask::Show); }
pub fn compact(on: bool) { ask(Ask::Compact(on)); }
/// a second start only brings the window of the first one to the front
pub fn show_other() { unsafe { if let Ok(h) = FindWindowW(None, w!("Midway of Madness Plus 2")) { let _ = ShowWindow(h, SW_RESTORE); let _ = SetForegroundWindow(h); } } }
fn place() -> Option<(i32, i32, u32, u32)> { let t = std::fs::read_to_string(data_dir().join("window.json")).ok()?; let v: Vec<i64> = serde_json::from_str(&t).ok()?; let (x, y, w, h) = (*v.first()? as i32, *v.get(1)? as i32, *v.get(2)? as i32, *v.get(3)? as i32); let mid = (x + w / 2, y + 20); if w < 300 || h < 200 || !capture::screens().iter().any(|(r, _)| mid.0 > r.left && mid.0 < r.right && mid.1 >= r.top && mid.1 < r.bottom) { return None; } Some((x, y, w as u32, h as u32)) }
/// runs until the window is closed; must be called on the main thread
pub fn run(_updated: bool) {
    let el = EventLoopBuilder::<Ask>::with_user_event().build(); *P.lock().unwrap() = Some(el.create_proxy()); let small = hub::with(|e| e.p.on("compact")); let s = capture::screens(); let mut b = WindowBuilder::new().with_title("Midway of Madness Plus 2").with_min_inner_size(LogicalSize::new(360.0, 300.0));
    // the second screen when there is one: Dota is usually on the main one
    b = match place() { Some((x, y, w, h)) => b.with_position(PhysicalPosition::new(x, y)).with_inner_size(PhysicalSize::new(w, h)), None => match s.iter().find(|m| !m.1).or(s.first()) { Some((r, _)) => { let b = b.with_position(PhysicalPosition::new(r.left, r.top)); if small { b.with_inner_size(LogicalSize::new(400.0, 560.0)) } else { b.with_inner_size(PhysicalSize::new((r.right - r.left) as u32, (r.bottom - r.top) as u32)).with_maximized(true) } } None => b } };
    b = b.with_always_on_top(small); if let Some(i) = image::load_from_memory(include_bytes!("../res/icon.png")).ok().map(|i| i.to_rgba8()) { let (w, h) = i.dimensions(); b = b.with_window_icon(tao::window::Icon::from_rgba(i.into_raw(), w, h).ok()); }
    let win = match b.build(&el) { Ok(w) => w, Err(e) => { log(&format!("no window: {e}")); wait() } }; let mut cx = WebContext::new(Some(data_dir().join("webview")));
    let view = match WebViewBuilder::with_web_context(&mut cx).with_url(format!("http://127.0.0.1:{}/", port())).with_devtools(false).build(&win) { Ok(v) => v, Err(e) => { log(&format!("the window's view failed: {e}")); let t = windows::core::HSTRING::from(crate::hub::with(|e| e.d.tr("The window needs Microsoft Edge WebView2, which Windows 10 and 11 normally have. The marks on the shop keep working."))); unsafe { MessageBoxW(None, &t, w!("Midway of Madness Plus"), MB_OK | MB_ICONWARNING); } drop(win); wait() } };
    el.run(move |ev, _, cf| { let _ = &view; *cf = ControlFlow::Wait; match ev {
        Event::UserEvent(Ask::Show) => { win.set_minimized(false); win.set_visible(true); win.set_focus(); }
        Event::UserEvent(Ask::Compact(on)) => { win.set_always_on_top(on); if on { win.set_maximized(false); win.set_inner_size(LogicalSize::new(400.0, 560.0)); } else { win.set_maximized(true); } }
        Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => { if let (Ok(p), false) = (win.outer_position(), win.is_minimized() || win.is_maximized()) { let s = win.inner_size(); hub::save(&data_dir().join("window.json"), &format!("[{},{},{},{}]", p.x, p.y, s.width, s.height)); } else if win.is_maximized() { let _ = std::fs::remove_file(data_dir().join("window.json")); } win.set_visible(false); hub::quit(); }
        _ => {} } });
}
/// no window: marks and tray stay until Quit
fn wait() -> ! { loop { std::thread::sleep(std::time::Duration::from_secs(60)); } }
