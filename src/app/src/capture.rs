//! Pictures of the screen, and which window is in front. Nothing here touches Dota itself.
use std::sync::Mutex;
use windows::Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::WindowsAndMessaging::*};

pub use crate::shot::Shot;
pub use windows::Win32::Foundation::RECT;

/// copy a part of the screen, scaled down so that its long side is at most `max` (0 = as it is)
pub fn grab(r: RECT, max: i32) -> Option<Shot> {
    let (sw, sh) = (r.right - r.left, r.bottom - r.top); if sw <= 0 || sh <= 0 { return None; }
    let k = if max > 0 { (max as f64 / sw.max(sh) as f64).min(1.0) } else { 1.0 }; let (w, h) = ((sw as f64 * k).round() as i32, (sh as f64 * k).round() as i32);
    unsafe {
        let screen = GetDC(None); if screen.is_invalid() { return None; } let mem = CreateCompatibleDC(screen);
        let mut bi = BITMAPINFO::default(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
        let mut bits = std::ptr::null_mut(); let mut out = None;
        if let Ok(bmp) = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, None, 0) { if !bits.is_null() {
            let old = SelectObject(mem, bmp);
            let ok = if k < 0.999 { SetStretchBltMode(mem, HALFTONE); let _ = SetBrushOrgEx(mem, 0, 0, None); StretchBlt(mem, 0, 0, w, h, screen, r.left, r.top, sw, sh, SRCCOPY).as_bool() } else { BitBlt(mem, 0, 0, w, h, screen, r.left, r.top, SRCCOPY).is_ok() };
            let _ = GdiFlush(); let mut v = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec(); for p in v.chunks_exact_mut(4) { p[3] = 255; }
            SelectObject(mem, old); if ok { out = Some(Shot { w, h, bgra: v }); } } let _ = DeleteObject(bmp); }
        let _ = DeleteDC(mem); ReleaseDC(None, screen); out
    }
}

fn exe_of(pid: u32) -> Option<String> { unsafe { let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?; let mut b = [0u16; 520]; let mut n = b.len() as u32; let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(b.as_mut_ptr()), &mut n); let _ = CloseHandle(h); r.ok()?; Some(String::from_utf16_lossy(&b[..n as usize]).to_lowercase()) } }
/// Dota's window when it is the one in front
pub fn dota_front() -> Option<HWND> {
    static LAST: Mutex<(isize, u32, bool)> = Mutex::new((0, 0, false));
    unsafe { let h = GetForegroundWindow(); if h.0.is_null() { return None; } let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid)); if pid == 0 { return None; }
        let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner()); if (l.0, l.1) != (h.0 as isize, pid) { *l = (h.0 as isize, pid, exe_of(pid).is_some_and(|n| n.ends_with("\\dota2.exe"))); } if l.2 { Some(h) } else { None } }
}
/// is a program with this file name running? None when Windows does not say
pub fn running(name: &str) -> Option<bool> {
    use windows::Win32::System::ProcessStatus::K32EnumProcesses;
    unsafe { let mut p = vec![0u32; 8192]; let mut got = 0; if !K32EnumProcesses(p.as_mut_ptr(), (p.len() * 4) as u32, &mut got).as_bool() { return None; }
        Some(p[..got as usize / 4].iter().any(|p| *p != 0 && exe_of(*p).is_some_and(|n| n.rsplit('\\').next() == Some(name)))) }
}
pub fn monitor_of(h: HWND) -> RECT { unsafe { let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi); mi.rcMonitor } }
/// where Dota draws: its window without borders (the whole screen in the usual borderless mode)
pub fn dota_area(h: HWND) -> RECT { unsafe { let mut r = RECT::default(); let mut p = POINT::default(); if GetClientRect(h, &mut r).is_ok() && ClientToScreen(h, &mut p).as_bool() && r.right > 640 && r.bottom > 400 { RECT { left: p.x, top: p.y, right: p.x + r.right, bottom: p.y + r.bottom } } else { monitor_of(h) } } }
/// Dota is in front, or it is still in full view because the window in front is on another screen
pub fn dota_shown() -> Option<HWND> {
    static LAST: Mutex<isize> = Mutex::new(0); let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = dota_front() { *l = h.0 as isize; return Some(h); } if *l == 0 { return None; } let h = HWND(*l as *mut _);
    unsafe { if !IsWindow(h).as_bool() { *l = 0; return None; } let f = GetForegroundWindow(); if f.0.is_null() || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST) { None } else { Some(h) } }
}
/// work areas of all screens, the main one marked
pub fn screens() -> Vec<(RECT, bool)> {
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, d: LPARAM) -> BOOL { unsafe { let v = &mut *(d.0 as *mut Vec<(RECT, bool)>); let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; if GetMonitorInfoW(h, &mut mi).as_bool() { v.push((mi.rcWork, mi.dwFlags & 1 != 0)); } } TRUE }
    let mut v: Vec<(RECT, bool)> = Vec::new(); unsafe { let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize)); } v
}
