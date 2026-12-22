//! A window that plays the game in tests.
use crate::capture::Shot;
/// A stand-in for the game: shows screenshots full screen, so the whole program can be tried without Dota (run as a copy named dota2.exe).
/// usage: --show <times.txt> <screenshot> <ms> <screenshot> <ms> ...   ("-" = black)
pub fn show(a: &[String]) {
    use windows::{core::w, Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};
    unsafe extern "system" fn p(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } }
    unsafe {
        let mut li = LASTINPUTINFO { cbSize: 8, dwTime: 0 }; let _ = GetLastInputInfo(&mut li); let idle = windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(li.dwTime) / 1000;
        if idle < 120 && std::env::var("MOM_NOW").is_err() { let _ = std::fs::write(&a[0], format!("someone used the PC {idle} s ago, not started")); return; }
        let i = GetModuleHandleW(None).unwrap(); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(p), hInstance: i.into(), lpszClassName: w!("StandIn"), ..Default::default() }); let r = crate::capture::monitor_of(HWND::default()); let r = if r.right == 0 { crate::capture::screens().iter().find(|s| s.1).map(|s| s.0).unwrap() } else { r };
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let _ = r; let Ok(h) = CreateWindowExW(WS_EX_TOPMOST, w!("StandIn"), w!("Dota 2"), WS_POPUP | WS_VISIBLE, 0, 0, sw, sh, None, None, i, None) else { return };
        let _ = SetForegroundWindow(h);
        let pics: Vec<(Shot, u64)> = a[1..].chunks(2).filter_map(|c| { let s = if c[0] == "-" { Shot { w: 8, h: 8, bgra: vec![0; 256] } } else { let (_, hh) = image::image_dimensions(&c[0]).ok()?; Shot::open(&c[0], Some((0, hh * 16 / 9)), 0)? }; Some((s, c[1].parse().ok()?)) }).collect();
        let mut out = format!("idle {idle}\n"); let dc = GetDC(h);
        for (s, ms) in &pics { let mut bi = BITMAPINFO::default(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: s.w, biHeight: -s.h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }; SetStretchBltMode(dc, COLORONCOLOR); StretchDIBits(dc, 0, 0, sw, sh, 0, 0, s.w, s.h, Some(s.bgra.as_ptr() as *const _), &bi, DIB_RGB_COLORS, SRCCOPY); let _ = GdiFlush(); out += &format!("{} shown\n", crate::now());
            let t = std::time::Instant::now(); let mut m = MSG::default(); while (t.elapsed().as_millis() as u64) < *ms { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(5)); } }
        out += &format!("{} end, in front: {}\n", crate::now(), GetForegroundWindow() == h); let _ = std::fs::write(&a[0], out);
    }
}
