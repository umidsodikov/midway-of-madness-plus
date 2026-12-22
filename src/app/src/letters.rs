//! Letters drawn by Windows: how wide a text is, and which pixels it covers.
use windows::{core::PCWSTR, Win32::{Foundation::*, Graphics::Gdi::*}};

/// Chinese signs are not in Segoe UI; asking for their font keeps Windows from picking a Japanese one
fn font(px: f32, bold: bool, zh: bool) -> HFONT { let n: Vec<u16> = if zh { "Microsoft YaHei UI\0" } else { "Segoe UI\0" }.encode_utf16().collect(); unsafe { CreateFontW(-(px.round() as i32).max(1), 0, 0, 0, if bold { 700 } else { 500 }, 0, 0, 0, DEFAULT_CHARSET.0 as u32, OUT_TT_PRECIS.0 as u32, CLIP_DEFAULT_PRECIS.0 as u32, ANTIALIASED_QUALITY.0 as u32, 0, PCWSTR(n.as_ptr())) } }
pub struct Face(HDC, HFONT, HGDIOBJ);
impl Drop for Face { fn drop(&mut self) { unsafe { SelectObject(self.0, self.2); let _ = DeleteObject(self.1); let _ = DeleteDC(self.0); } } }
impl Face {
    pub fn new(px: f32, bold: bool, zh: bool) -> Face { unsafe { let d = CreateCompatibleDC(None); let f = font(px, bold, zh); let o = SelectObject(d, f); Face(d, f, o) } }
    pub fn w(&self, s: &str) -> f32 { let v: Vec<u16> = s.encode_utf16().collect(); let mut z = SIZE::default(); unsafe { let _ = GetTextExtentPoint32W(self.0, &v, &mut z); } z.cx as f32 }
    /// height of a line
    pub fn line(&self) -> i32 { let mut tm = TEXTMETRICW::default(); unsafe { let _ = GetTextMetricsW(self.0, &mut tm); } tm.tmHeight }
    /// how much of every pixel of a w x h picture is covered (0 to 255) by these texts: (left, top, text)
    pub fn cover(&self, w: i32, h: i32, t: &[(i32, i32, &str)]) -> Vec<u8> {
        let mut out = vec![0u8; (w * h) as usize];
        unsafe {
            let mut bi = BITMAPINFO::default(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }; let mut bits = std::ptr::null_mut();
            let Ok(b) = CreateDIBSection(self.0, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else { return out }; let o = SelectObject(self.0, b); SetTextColor(self.0, COLORREF(0xFFFFFF)); SetBkColor(self.0, COLORREF(0)); SetBkMode(self.0, TRANSPARENT);
            for (x, y, s) in t { let v: Vec<u16> = s.encode_utf16().collect(); let _ = TextOutW(self.0, *x, *y, &v); } let _ = GdiFlush();
            let m = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize); for (o, p) in out.iter_mut().zip(m.chunks_exact(4)) { *o = p[1]; }
            SelectObject(self.0, o); let _ = DeleteObject(b);
        }
        out
    }
}
