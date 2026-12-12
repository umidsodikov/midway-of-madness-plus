// The advisor's own app window (no browser): a native window (tao) with an embedded WebView2 view (wry)
// showing the advisor page served by this program on localhost:3000. Runs on its own thread.
use crate::{log, shared};
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::run_return::EventLoopExtRunReturn;
use tao::platform::windows::EventLoopBuilderExtWindows;
use tao::window::WindowBuilder;
use windows::core::w;
use windows::Win32::UI::WindowsAndMessaging::*;
use wry::{WebContext, WebViewBuilder};

/// Bring the window of an already running copy to the front. Returns false if there is none.
pub fn show_existing() -> bool {
    unsafe {
        match FindWindowW(None, w!("Midway of Madness Plus")) {
            Ok(h) if !h.0.is_null() => { let _ = ShowWindow(h, SW_RESTORE); let _ = SetForegroundWindow(h); true }
            _ => false,
        }
    }
}

pub fn show() { let _ = show_existing(); }

fn step(s: &str) { log(&format!("window: {}", s)); }

pub fn create(forced: bool) {
    // crash guard: if the built-in view crashed on the last start, open without it this time
    let guard = crate::root_dir().join("data").join("ui_crash_guard_v4");
    if guard.exists() && !forced {
        let _ = std::fs::remove_file(&guard);
        log("the advisor window crashed last time; starting with the overlay only (always shown)");
        crate::overlay::force_always();
        return;
    }
    let _ = std::fs::write(&guard, b"1");
    let g2 = guard.clone();
    std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(25)); if g2.exists() { let _ = std::fs::remove_file(&g2); log("advisor window stable"); } });
    std::thread::Builder::new().name("window".into()).stack_size(8 * 1024 * 1024).spawn(run).ok();
}

fn run() {
    step("start");
    let mut el = EventLoopBuilder::new().with_any_thread(true).build();
    let r = crate::jobs::ui_monitor_rect();
    let mut wb = WindowBuilder::new().with_title("Midway of Madness Plus").with_maximized(true);
    if let Some(r) = r {
        wb = wb.with_position(PhysicalPosition::new(r.left, r.top)).with_inner_size(PhysicalSize::new((r.right - r.left) as u32, (r.bottom - r.top) as u32));
    }
    let window = match wb.build(&el) { Ok(w) => w, Err(e) => { log(&format!("window failed: {}", e)); return; } };
    step("native window created");
    let data = std::env::var("LOCALAPPDATA").map(|l| std::path::PathBuf::from(l).join("MoMAdvisor").join("webview")).ok();
    let mut ctx = WebContext::new(data);
    let wv = WebViewBuilder::with_web_context(&mut ctx).with_url("http://localhost:3000/").with_devtools(false).build(&window);
    let _wv = match wv {
        Ok(v) => { step("view ready"); v }
        Err(e) => {
            log(&format!("built-in view failed: {} (WebView2 runtime missing?)", e));
            unsafe { MessageBoxW(None, w!("The advisor window needs Microsoft Edge WebView2 Runtime, which Windows 10/11 normally has. The overlay keeps working."), w!("Midway of Madness Plus"), MB_OK | MB_ICONWARNING); }
            crate::overlay::force_always();
            return;
        }
    };
    el.run_return(move |event, _, cf| {
        *cf = ControlFlow::Wait;
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
            shared::with(|s| s.quit = true);
            *cf = ControlFlow::Exit;
        }
    });
    log("advisor window closed");
}
