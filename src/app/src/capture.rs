//! Pictures of the screen, and which window is in front. Nothing here touches Dota itself.
use std::sync::Mutex;
use windows::Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::WindowsAndMessaging::*};

pub struct Shot { pub w: i32, pub h: i32, pub bgra: Vec<u8> }
impl Shot {
    /// a part of the picture; the sides are fractions of it
    pub fn part(&self, p: (f64, f64, f64, f64)) -> Shot {
        let (x, y) = ((p.0 * self.w as f64) as i32, (p.1 * self.h as f64) as i32); let (w, h) = (((p.2 - p.0) * self.w as f64) as i32, ((p.3 - p.1) * self.h as f64) as i32);
        Shot { w, h, bgra: (y..y + h).flat_map(|y| { let o = ((y * self.w + x) * 4) as usize; self.bgra[o..o + w as usize * 4].iter().copied() }).collect() }
    }
    /// the same picture in another size, with soft edges
    pub fn sized(&self, k: f64) -> Shot {
        let (w, h) = ((self.w as f64 * k).round() as i32, (self.h as f64 * k).round() as i32); let mut out = vec![255u8; (w * h * 4) as usize];
        let at = |v: i32, n: i32| { let p = ((v as f64 + 0.5) / k - 0.5).clamp(0.0, (n - 1) as f64); let i = p as i32; (i as usize, (i + 1).min(n - 1) as usize, ((p - i as f64) * 256.0) as u32) }; let xs: Vec<_> = (0..w).map(|x| at(x, self.w)).collect(); let row = self.w as usize * 4;
        for (y, line) in out.chunks_exact_mut(w as usize * 4).enumerate() { let (y0, y1, fy) = at(y as i32, self.h); let (a, b) = (&self.bgra[y0 * row..(y0 + 1) * row], &self.bgra[y1 * row..(y1 + 1) * row]);
            for (p, (x0, x1, fx)) in line.chunks_exact_mut(4).zip(&xs) { for c in 0..3 { let g = |r: &[u8]| r[x0 * 4 + c] as u32 * (256 - fx) + r[x1 * 4 + c] as u32 * fx; p[c] = ((g(a) * (256 - fy) + g(b) * fy) >> 16) as u8; } } }
        Shot { w, h, bgra: out }
    }
    #[inline] pub fn px(&self, x: i32, y: i32) -> (f32, f32, f32) { let o = ((y.clamp(0, self.h - 1) * self.w + x.clamp(0, self.w - 1)) * 4) as usize; (self.bgra[o + 2] as f32, self.bgra[o + 1] as f32, self.bgra[o] as f32) }
    /// a saved screenshot, scaled the way `grab` scales the screen; `cut` = Dota's part (x, width)
    pub fn open(path: &str, cut: Option<(u32, u32)>, max: i32) -> Option<Shot> {
        let img = image::open(path).ok()?.to_rgba8(); let (cx, sw) = cut.map(|(x, w)| (x, w.min(img.width().saturating_sub(x)))).unwrap_or((0, img.width())); let sh = img.height();
        let k = if max > 0 { (max as f64 / sw.max(sh) as f64).min(1.0) } else { 1.0 }; let (w, h) = ((sw as f64 * k).round() as i32, (sh as f64 * k).round() as i32); let mut bgra = vec![255u8; (w * h * 4) as usize];
        for y in 0..h { for x in 0..w { let (x0, x1, y0, y1) = ((x as f64 / k) as u32, ((x + 1) as f64 / k).ceil() as u32, (y as f64 / k) as u32, ((y + 1) as f64 / k).ceil() as u32); let mut s = [0u32; 3]; let mut n = 0;
            for yy in y0..y1.min(sh) { for xx in x0..x1.min(sw) { let p = img.get_pixel(cx + xx, yy); for c in 0..3 { s[c] += p[c] as u32; } n += 1; } } let o = ((y * w + x) * 4) as usize; for c in 0..3 { bgra[o + 2 - c] = (s[c] / n.max(1)) as u8; } } }
        Some(Shot { w, h, bgra })
    }
}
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
