// Native pop-up overlay: shows the advisor's top picks as shop-style icon tiles.
// It appears only while the event shop is on screen (default), sits on top without taking focus,
// and is hidden from screen captures so the shop reader never sees it. It never touches Dota.
use crate::{jobs, log, ocr, root_dir, shared};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const ICON_BASE: &str = "https://midway-of-madness-wiki.pages.dev/";
const WM_TRAY: u32 = WM_APP + 1;
const C_BG: (u8, u8, u8) = (20, 17, 26);
const C_TILE: (u8, u8, u8) = (11, 9, 16);
const C_TEXT: (u8, u8, u8) = (236, 230, 245);
const C_DIM: (u8, u8, u8) = (165, 151, 184);
const C_GOOD: (u8, u8, u8) = (95, 211, 141);
const C_GOLD: (u8, u8, u8) = (242, 193, 78);
const C_PIN: (u8, u8, u8) = (155, 124, 240);
const C_MAYBE: (u8, u8, u8) = (224, 178, 90);
const C_BARBG: (u8, u8, u8) = (43, 37, 56);
const C_TILEBG: (u8, u8, u8) = (28, 24, 36);
const C_PINBG: (u8, u8, u8) = (38, 31, 62);

#[derive(Clone, Copy, PartialEq)]
enum Mode { Shop, Always, Off }

// v20: a row with t set ("buy", "pin", "maybe", "skip") is a priority tier: one line per item with price (p), strength bar (v 0-100, -1 none) and reason (w)
struct Item { n: String, i: String, b: String, d: bool, p: String, v: i32, w: String, k: String, o: String }
// v23: t "map" is the shop map: columns of sections (header h, c "pin"/"pinned"), each card an icon with badge b (kind k), price p, discount o
struct Sec { h: String, c: String, items: Vec<Item> }
struct Row { l: String, t: String, items: Vec<Item>, cols: Vec<Vec<Sec>> }

struct State {
    hwnd: HWND,
    mode: Mode,
    scale: f32,
    last_json: String,
    title: String,
    rows: Vec<Row>,
    visible: bool,
    preview_until: Option<Instant>,
    note: Option<(String, Instant)>,
}

thread_local! { static ST: RefCell<Option<State>> = const { RefCell::new(None) }; }

struct Icon { w: i32, h: i32, bgra: Vec<u8> }
static ICONS: OnceLock<Mutex<HashMap<String, Arc<Icon>>>> = OnceLock::new();
static ASKED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
static DIRTY: AtomicBool = AtomicBool::new(false);
pub static LAST_MSG: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static STEP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn st(n: u32) { STEP.store(n, Ordering::Relaxed); }

fn rgb(c: (u8, u8, u8)) -> COLORREF { COLORREF(c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16) }
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

fn icon(rel: &str) -> Option<Arc<Icon>> {
    if rel.is_empty() { return None; }
    if let Some(i) = ICONS.get_or_init(Default::default).lock().ok()?.get(rel) { return Some(i.clone()); }
    let first = ASKED.get_or_init(Default::default).lock().map(|mut s| s.insert(rel.to_string())).unwrap_or(false);
    if first {
        let rel = rel.to_string();
        std::thread::spawn(move || {
            let dir = root_dir().join("data").join("icons");
            let _ = std::fs::create_dir_all(&dir);
            // v39.4: the event site's hero pictures are .webp, which this program can't read (they stayed blank);
            // Valve's .png portraits, the same files the pick screen reader keeps, are used instead
            let hero = rel.strip_prefix("icons/heroes/npc_dota_hero_").and_then(|n| n.strip_suffix(".webp"));
            let file = match hero { Some(h) => dir.join(format!("heroes_{}.png", h)), None => dir.join(rel.trim_start_matches("icons/").replace(['/', '\\'], "_")) };
            let url = match hero { Some(h) => format!("https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/heroes/{}.png", h), None => format!("{}{}", ICON_BASE, rel) };
            let mut bytes = std::fs::read(&file).ok();
            if bytes.is_none() {
                if let Ok(r) = ureq::get(&url).timeout(Duration::from_secs(20)).call() {
                    let mut b = Vec::new();
                    if std::io::Read::read_to_end(&mut r.into_reader(), &mut b).is_ok() && !b.is_empty() { let _ = std::fs::write(&file, &b); bytes = Some(b); }
                }
            }
            if let Some(img) = bytes.and_then(|b| image::load_from_memory(&b).ok()) {
                let rgba = img.to_rgba8();
                let (w, h) = (rgba.width() as i32, rgba.height() as i32);
                let mut bgra = rgba.into_raw();
                for px in bgra.chunks_exact_mut(4) {
                    // blend over the tile colour (GDI has no per-pixel alpha in StretchDIBits)
                    let a = px[3] as u32;
                    let mix = |c: u8, bg: u8| ((c as u32 * a + bg as u32 * (255 - a)) / 255) as u8;
                    let (r, g, b) = (mix(px[0], C_TILE.0), mix(px[1], C_TILE.1), mix(px[2], C_TILE.2));
                    px[0] = b; px[1] = g; px[2] = r; px[3] = 255;
                }
                if let Ok(mut m) = ICONS.get_or_init(Default::default).lock() { m.insert(rel, Arc::new(Icon { w, h, bgra })); }
                DIRTY.store(true, Ordering::Relaxed);
            }
        });
    }
    None
}

fn read_file(name: &str) -> String { std::fs::read_to_string(crate::data_dir().join(name)).unwrap_or_default().trim().to_string() }
fn write_file(name: &str, v: &str) { let _ = std::fs::write(crate::data_dir().join(name), v); }

fn parse(json: &str) -> (String, Vec<Row>) {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or(serde_json::Value::Null);
    let s = |x: &serde_json::Value| x.as_str().map(|s| s.to_string()).unwrap_or_default();
    let title = if v.is_object() { s(&v["title"]) } else { json.chars().take(80).collect() };
    let mut rows = Vec::new();
    if let Some(rs) = v["rows"].as_array() {
        for r in rs {
            let items_of = |x: &serde_json::Value| -> Vec<Item> { x.as_array().map(|a| a.iter().map(|it| Item { n: s(&it["n"]), i: s(&it["i"]), b: s(&it["b"]), d: it["d"].as_bool().unwrap_or(false), p: s(&it["p"]), v: it["v"].as_i64().unwrap_or(-1) as i32, w: s(&it["w"]), k: s(&it["k"]), o: s(&it["o"]) }).collect()).unwrap_or_default() };
            let items = items_of(&r["items"]);
            let cols = r["cols"].as_array().map(|a| a.iter().map(|c| c["secs"].as_array().map(|ss| ss.iter().map(|se| Sec { h: s(&se["h"]), c: s(&se["c"]), items: items_of(&se["items"]) }).collect()).unwrap_or_default()).collect()).unwrap_or_default();
            rows.push(Row { l: s(&r["l"]), t: s(&r["t"]), items, cols });
        }
    }
    (title, rows)
}

// ---- layout ----
struct L { k: f32 }
impl L {
    fn p(&self, v: f32) -> i32 { (v * self.k).round() as i32 }
}
fn layout(st: &State) -> (L, i32, i32) {
    let dpi = unsafe { GetDpiForWindow(st.hwnd) }.max(96) as f32;
    let l = L { k: dpi / 96.0 * st.scale };
    let n = st.rows.iter().filter(|r| r.t.is_empty()).map(|r| r.items.len()).max().unwrap_or(0).max(3) as f32;
    let mut w = l.p(8.0 + 70.0 + n * 69.0 + 6.0);
    if st.rows.iter().any(|r| !r.t.is_empty()) { w = w.max(l.p(390.0)); }
    if let Some(m) = st.rows.iter().find(|r| r.t == "map") { w = w.max(l.p(16.0 + map_cols(m) as f32 * (MCW + MGAP) - MGAP)); }
    let body: f32 = if st.rows.is_empty() { 47.0 + 30.0 + 6.0 } else { st.rows.iter().map(|r| row_h(r)).sum() };
    let h = l.p(8.0 + 24.0 + body + 4.0);
    (l, w, h)
}

fn row_h(r: &Row) -> f32 {
    if r.t == "map" { return 18.0 + r.cols.iter().map(|c| col_h(c)).fold(0.0, f32::max) + 6.0; }
    if r.t.is_empty() { 47.0 + 30.0 + 6.0 } else { 18.0 + 30.0 * r.items.len() as f32 + 4.0 }
}
// shop map geometry (unscaled px): a column holds two cards side by side
const MTW: f32 = 52.0; const MIH: f32 = 38.0; const MNAME: f32 = 13.0; const MCG: f32 = 3.0;
const MCW: f32 = 6.0 + 2.0 * MTW + MCG; const MGAP: f32 = 5.0; const MHD: f32 = 15.0;
fn col_h_max(r: &Row) -> f32 { r.cols.iter().map(|c| col_h(c)).fold(0.0, f32::max) }
fn map_cols(r: &Row) -> usize { r.cols.len().max(1) }
fn sec_h(s: &Sec) -> f32 { MHD + ((s.items.len().max(1) + 1) / 2) as f32 * (MIH + MNAME + MCG) + 3.0 }
fn col_h(c: &[Sec]) -> f32 { if c.is_empty() { MHD } else { c.iter().map(sec_h).sum::<f32>() + 3.0 * (c.len() as f32 - 1.0) } }
fn kind_color(k: &str) -> (u8, u8, u8) { match k { "buy" => C_GOOD, "pin" => C_PIN, "maybe" => C_MAYBE, _ => C_DIM } }
fn frame(dc: HDC, r: RECT, t: i32, c: (u8, u8, u8)) {
    fill(dc, RECT { left: r.left, top: r.top, right: r.right, bottom: r.top + t }, c);
    fill(dc, RECT { left: r.left, top: r.bottom - t, right: r.right, bottom: r.bottom }, c);
    fill(dc, RECT { left: r.left, top: r.top, right: r.left + t, bottom: r.bottom }, c);
    fill(dc, RECT { left: r.right - t, top: r.top, right: r.right, bottom: r.bottom }, c);
}

fn tier_color(t: &str) -> (u8, u8, u8) { match t { "buy" => C_GOOD, "pin" => C_PIN, "maybe" => C_MAYBE, _ => C_DIM } }

fn draw_icon(dc: HDC, ic: &Icon, x: i32, y: i32, tw: i32, ih: i32, dim: bool) {
    let mut px = ic.bgra.clone();
    if dim { for p in px.chunks_exact_mut(4) { for c in &mut p[..3] { *c = (*c as u32 * 2 / 5) as u8; } } }
    let mut bi = BITMAPINFO::default();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = ic.w; bi.bmiHeader.biHeight = -ic.h; bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32; bi.bmiHeader.biCompression = BI_RGB.0;
    // keep the icon's shape inside the tile
    let k = (tw as f32 / ic.w as f32).min(ih as f32 / ic.h as f32);
    let (dw, dh) = ((ic.w as f32 * k) as i32, (ic.h as f32 * k) as i32);
    unsafe { StretchDIBits(dc, x + (tw - dw) / 2, y + (ih - dh) / 2, dw, dh, 0, 0, ic.w, ic.h, Some(px.as_ptr() as *const _), &bi, DIB_RGB_COLORS, SRCCOPY); }
}

fn font(px: i32, bold: bool) -> HFONT {
    unsafe { CreateFontW(-px, 0, 0, 0, if bold { 700 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET.0 as u32, OUT_DEFAULT_PRECIS.0 as u32, CLIP_DEFAULT_PRECIS.0 as u32, CLEARTYPE_QUALITY.0 as u32, 0, w!("Segoe UI")) }
}

// Text and fills use only GDI32 (no USER32 DrawTextW/FillRect): the crash was inside USER32.
fn measure(dc: HDC, v: &[u16]) -> i32 {
    if v.is_empty() { return 0; }
    let mut sz = SIZE::default();
    unsafe { let _ = GetTextExtentPoint32W(dc, v, &mut sz); }
    sz.cx
}

fn fit_ellipsis(dc: HDC, v: &[u16], maxw: i32) -> Vec<u16> {
    if measure(dc, v) <= maxw { return v.to_vec(); }
    let ell: Vec<u16> = "\u{2026}".encode_utf16().collect();
    let mut n = v.len();
    while n > 0 {
        let mut t = v[..n].to_vec(); t.extend_from_slice(&ell);
        if measure(dc, &t) <= maxw { return t; }
        n -= 1;
    }
    ell
}

fn text(dc: HDC, s: &str, r: RECT, f: HFONT, c: (u8, u8, u8), fmt: DRAW_TEXT_FORMAT) {
    if s.is_empty() || r.right <= r.left || r.bottom <= r.top { return; }
    unsafe {
        let old = SelectObject(dc, f);
        SetTextColor(dc, rgb(c));
        let mut tm = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut tm);
        let lh = tm.tmHeight.max(1);
        let maxw = r.right - r.left;
        let max_lines = if fmt.0 & DT_SINGLELINE.0 != 0 { 1 } else { ((r.bottom - r.top) / lh).max(1) as usize };
        // greedy word wrap
        let mut lines: Vec<Vec<u16>> = Vec::new();
        if fmt.0 & DT_WORDBREAK.0 != 0 && max_lines > 1 {
            let mut cur: Vec<u16> = Vec::new();
            for word in s.split_whitespace() {
                let w: Vec<u16> = word.encode_utf16().collect();
                let mut t = cur.clone(); if !t.is_empty() { t.push(32); } t.extend_from_slice(&w);
                if cur.is_empty() || measure(dc, &t) <= maxw { cur = t; } else { lines.push(std::mem::take(&mut cur)); cur = w; }
            }
            if !cur.is_empty() { lines.push(cur); }
        } else {
            lines.push(s.encode_utf16().collect());
        }
        if lines.len() > max_lines {
            let mut last = lines[max_lines - 1].clone();
            last.extend("\u{2026}".encode_utf16());
            lines.truncate(max_lines - 1);
            lines.push(last);
        }
        let lines: Vec<Vec<u16>> = lines.iter().map(|l| fit_ellipsis(dc, l, maxw)).collect();
        let total = lh * lines.len() as i32;
        let mut y = if fmt.0 & DT_VCENTER.0 != 0 { r.top + ((r.bottom - r.top) - total).max(0) / 2 } else { r.top };
        for l in &lines {
            let w = measure(dc, l);
            let x = if fmt.0 & DT_CENTER.0 != 0 { r.left + (maxw - w) / 2 } else if fmt.0 & DT_RIGHT.0 != 0 { r.right - w } else { r.left };
            let _ = ExtTextOutW(dc, x, y, ETO_CLIPPED, Some(&r), PCWSTR(l.as_ptr()), l.len() as u32, None);
            y += lh;
        }
        SelectObject(dc, old);
    }
}

fn fill(dc: HDC, r: RECT, c: (u8, u8, u8)) {
    unsafe {
        let oldc = SetBkColor(dc, rgb(c));
        let _ = ExtTextOutW(dc, 0, 0, ETO_OPAQUE, Some(&r), PCWSTR::null(), 0, None);
        SetBkColor(dc, oldc);
    }
}

fn paint(st: &State, dc: HDC) {
    let (l, w, h) = layout(st);
    unsafe {
        SetBkMode(dc, TRANSPARENT);
        SetStretchBltMode(dc, HALFTONE);
        let _ = SetBrushOrgEx(dc, 0, 0, None);
    }
    fill(dc, RECT { left: 0, top: 0, right: w, bottom: h }, C_BG);
    let f_title = font(l.p(13.0), true);
    let f_lab = font(l.p(11.0), true);
    let f_name = font(l.p(10.0), false);
    let f_badge = font(l.p(10.0), true);
    let title = match &st.note { Some((n, t)) if t.elapsed() < Duration::from_secs(3) => n.clone(), _ => st.title.clone() };
    text(dc, &title, RECT { left: l.p(8.0), top: l.p(6.0), right: w - l.p(8.0), bottom: l.p(30.0) }, f_title, C_GOLD, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER);
    if st.rows.is_empty() {
        text(dc, "Waiting for advice. Pick your hero in the Midway of Madness Plus window.", RECT { left: l.p(8.0), top: l.p(34.0), right: w - l.p(8.0), bottom: h - l.p(4.0) }, f_name, C_DIM, DT_LEFT | DT_WORDBREAK);
    }
    let f_tname = font(l.p(11.0), true);
    let f_why = font(l.p(10.0), false);
    let f_hd = font(l.p(9.0), true);
    let f_mname = font(l.p(9.0), false);
    let mut y = l.p(34.0);
    for row in &st.rows {
        if row.t == "map" {
            text(dc, &row.l.to_uppercase(), RECT { left: l.p(8.0), top: y, right: w - l.p(8.0), bottom: y + l.p(16.0) }, f_lab, C_GOOD, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER);
            let top = y + l.p(18.0);
            let colh = l.p(col_h_max(row));
            for (ci, col) in row.cols.iter().enumerate() {
                let cx = l.p(8.0 + ci as f32 * (MCW + MGAP));
                let mut sy = top;
                if col.is_empty() { fill(dc, RECT { left: cx, top, right: cx + l.p(MCW), bottom: top + colh }, C_TILEBG); }
                for (si, sec) in col.iter().enumerate() {
                    if si > 0 { sy += l.p(3.0); }
                    let sh = l.p(sec_h(sec));
                    let bot = if si + 1 == col.len() && col.len() == 1 { top + colh } else { sy + sh };
                    let r = RECT { left: cx, top: sy, right: cx + l.p(MCW), bottom: bot };
                    fill(dc, r, if sec.c == "pin" { C_PINBG } else { C_TILEBG });
                    if sec.c == "pin" { frame(dc, r, l.p(1.0).max(1), C_PIN); }
                    if sec.c == "pinned" { frame(dc, r, l.p(1.0).max(1), C_GOLD); }
                    let chip = match sec.c.as_str() { "pin" => "PIN", "pinned" => "PINNED", _ => "" };
                    let chw = if chip.is_empty() { 0 } else { l.p(8.0) + l.p(6.0) * chip.len() as i32 };
                    text(dc, &sec.h.to_uppercase(), RECT { left: cx + l.p(4.0), top: sy + l.p(1.0), right: cx + l.p(MCW) - chw - l.p(4.0), bottom: sy + l.p(MHD) }, f_hd, C_DIM, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER);
                    if chw > 0 {
                        let cr = RECT { left: cx + l.p(MCW) - chw - l.p(3.0), top: sy + l.p(2.0), right: cx + l.p(MCW) - l.p(3.0), bottom: sy + l.p(13.0) };
                        fill(dc, cr, if sec.c == "pin" { C_PIN } else { C_GOLD });
                        text(dc, chip, cr, f_hd, C_BG, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
                    }
                    for (ii, it) in sec.items.iter().enumerate() {
                        let tx = cx + l.p(3.0 + (ii % 2) as f32 * (MTW + MCG));
                        let ty = sy + l.p(MHD + (ii / 2) as f32 * (MIH + MNAME + MCG));
                        let (tw, ih) = (l.p(MTW), l.p(MIH));
                        fill(dc, RECT { left: tx, top: ty, right: tx + tw, bottom: ty + ih }, C_TILE);
                        if let Some(ic) = icon(&it.i) { draw_icon(dc, &ic, tx, ty, tw, ih, it.d); }
                        if it.k == "buy" && it.b == "BUY 1" { frame(dc, RECT { left: tx, top: ty, right: tx + tw, bottom: ty + ih }, l.p(1.0).max(1), C_GOLD); }
                        if !it.b.is_empty() {
                            let bw = (l.p(6.0) + l.p(5.5) * it.b.chars().count() as i32).min(tw);
                            let br = RECT { left: tx, top: ty, right: tx + bw, bottom: ty + l.p(12.0) };
                            fill(dc, br, if it.k == "skip" { C_BARBG } else { kind_color(&it.k) });
                            text(dc, &it.b, br, f_hd, if it.k == "skip" { C_DIM } else { C_BG }, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
                        }
                        if !it.p.is_empty() {
                            let pr = RECT { left: tx + tw - l.p(4.0) - l.p(5.5) * it.p.chars().count() as i32, top: ty + ih - l.p(11.0), right: tx + tw, bottom: ty + ih };
                            fill(dc, pr, C_TILE);
                            text(dc, &it.p, pr, f_hd, if it.d { C_DIM } else if !it.o.is_empty() { C_GOOD } else { C_GOLD }, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
                        }
                        if false && !it.o.is_empty() && !it.d {
                            let or = RECT { left: tx, top: ty + ih - l.p(11.0), right: tx + l.p(4.0) + l.p(5.5) * it.o.chars().count() as i32, bottom: ty + ih };
                            fill(dc, or, C_GOOD);
                            text(dc, &it.o, or, f_hd, C_BG, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
                        }
                        text(dc, &it.n, RECT { left: tx - l.p(1.0), top: ty + ih, right: tx + tw + l.p(1.0), bottom: ty + ih + l.p(MNAME) }, f_mname, if it.d { C_DIM } else { C_TEXT }, DT_CENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER);
                    }
                    sy += sh;
                }
            }
            y += l.p(row_h(row));
            continue;
        }
        if !row.t.is_empty() {
            let col = tier_color(&row.t);
            text(dc, &row.l.to_uppercase(), RECT { left: l.p(8.0), top: y, right: w - l.p(8.0), bottom: y + l.p(16.0) }, f_lab, col, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER);
            let mut yy = y + l.p(18.0);
            for it in &row.items {
                let tc = if it.d { C_DIM } else { C_TEXT };
                let mut tx = l.p(8.0);
                if !it.i.is_empty() {
                    fill(dc, RECT { left: tx, top: yy + l.p(2.0), right: tx + l.p(34.0), bottom: yy + l.p(27.0) }, C_TILE);
                    if let Some(ic) = icon(&it.i) { draw_icon(dc, &ic, tx, yy + l.p(2.0), l.p(34.0), l.p(25.0), it.d); }
                    tx += l.p(40.0);
                }
                let right = w - l.p(8.0);
                if it.i.is_empty() && it.p.is_empty() && it.v < 0 && it.w.is_empty() {
                    text(dc, &it.n, RECT { left: tx, top: yy, right, bottom: yy + l.p(28.0) }, f_why, tc, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_VCENTER);
                } else {
                    let pw = if it.p.is_empty() { 0 } else { l.p(46.0) };
                    text(dc, &it.n, RECT { left: tx, top: yy, right: right - pw - l.p(4.0), bottom: yy + l.p(15.0) }, f_tname, tc, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER);
                    if pw > 0 { text(dc, &it.p, RECT { left: right - pw, top: yy, right, bottom: yy + l.p(15.0) }, f_tname, if it.d { C_DIM } else { C_GOLD }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER); }
                    let mut wx = tx;
                    if it.v >= 0 {
                        let (bx, bw, by) = (tx, l.p(80.0), yy + l.p(19.0));
                        fill(dc, RECT { left: bx, top: by, right: bx + bw, bottom: by + l.p(4.0) }, C_BARBG);
                        let fw = bw * it.v.clamp(0, 100) / 100;
                        if fw > 0 { fill(dc, RECT { left: bx, top: by, right: bx + fw, bottom: by + l.p(4.0) }, col); }
                        wx = bx + bw + l.p(8.0);
                    }
                    text(dc, &it.w, RECT { left: wx, top: yy + l.p(14.0), right, bottom: yy + l.p(28.0) }, f_why, C_DIM, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER);
                }
                yy += l.p(30.0);
            }
            y += l.p(row_h(row));
            continue;
        }
        text(dc, &row.l, RECT { left: l.p(8.0), top: y, right: l.p(76.0), bottom: y + l.p(47.0) }, f_lab, C_DIM, DT_LEFT | DT_WORDBREAK | DT_VCENTER);
        let mut x = l.p(8.0 + 70.0);
        for it in &row.items {
            let (tw, ih) = (l.p(64.0), l.p(47.0));
            fill(dc, RECT { left: x, top: y, right: x + tw, bottom: y + ih }, C_TILE);
            if let Some(ic) = icon(&it.i) { draw_icon(dc, &ic, x, y, tw, ih, it.d); }
            if !it.b.is_empty() {
                let bw = l.p(8.0) + l.p(6.5) * it.b.chars().count() as i32;
                let r = RECT { left: x, top: y, right: x + bw, bottom: y + l.p(15.0) };
                fill(dc, r, if it.d { C_DIM } else if it.b.starts_with("PIN") || it.b.starts_with('+') { C_GOLD } else { C_GOOD });
                text(dc, &it.b, r, f_badge, C_BG, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            }
            text(dc, &it.n, RECT { left: x - l.p(2.0), top: y + ih + l.p(1.0), right: x + tw + l.p(2.0), bottom: y + ih + l.p(30.0) }, f_name, if it.d { C_DIM } else { C_TEXT }, DT_CENTER | DT_WORDBREAK | DT_END_ELLIPSIS);
            x += l.p(69.0);
        }
        y += l.p(47.0 + 30.0 + 6.0);
    }
    unsafe { for f in [f_title, f_lab, f_name, f_badge, f_tname, f_why, f_hd, f_mname] { let _ = DeleteObject(f); } }
}

fn on_monitor(p: POINT) -> bool {
    unsafe { !MonitorFromPoint(p, MONITOR_DEFAULTTONULL).is_invalid() }
}

fn start_pos() -> (i32, i32) {
    let s = read_file("overlay_pos.txt");
    let v: Vec<i32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if v.len() == 2 && on_monitor(POINT { x: v[0] + 20, y: v[1] + 20 }) { return (v[0], v[1]); }
    unsafe {
        let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        (mi.rcWork.right - 700, mi.rcWork.top + 120)
    }
}

fn save_pos(hwnd: HWND) {
    let mut r = RECT::default();
    unsafe { let _ = GetWindowRect(hwnd, &mut r); }
    write_file("overlay_pos.txt", &format!("{},{}", r.left, r.top));
}

fn refresh(force: bool) {
    let (json, shop, quit) = shared::with(|s| (s.overlay.clone(), s.shop_until.map(|t| Instant::now() < t).unwrap_or(false), s.quit));
    if quit { unsafe { PostQuitMessage(0); } return; }
    let req = SCALE_REQ.swap(0, Ordering::Relaxed);
    if req != 0 { apply_scale(f32::from_bits(req)); let name = SIZES.iter().find(|(v, _)| (*v - f32::from_bits(req)).abs() < 0.01).map(|(_, n)| *n).unwrap_or("Custom"); note(&format!("Overlay size: {}", name)); }
    ST.with(|c| {
        let Ok(mut g) = c.try_borrow_mut() else { return };
        let Some(st) = g.as_mut() else { return };
        let mut changed = force || DIRTY.swap(false, Ordering::Relaxed);
        if json != st.last_json {
            let (t, r) = parse(&json);
            st.title = t; st.rows = r; st.last_json = json; changed = true;
        }
        if st.note.as_ref().map(|(_, t)| t.elapsed() > Duration::from_secs(3)).unwrap_or(false) { st.note = None; changed = true; }
        let preview = st.preview_until.map(|t| Instant::now() < t).unwrap_or(false);
        // v18: the advisor can ask for a pop-up outside the shop ("pop":true, e.g. a skill point to spend)
        // v28: Settings can turn off the shop map in the overlay (the marks on the real shop replace it) or the skill pop-up
        let pop = (st.last_json.contains("\"pop\":true") && crate::config::on("skill_popup")) || st.last_json.contains("\"choice\":true") || (st.last_json.contains("\"heropick\":true") && crate::config::on("pick_popup"));   // v38: hero pick screen (v39.4: own switch)   // v29: NPC reward pick screens
        let map_on = crate::config::on("overlay_map");
        let want = preview || (!HIDDEN.load(Ordering::Relaxed) && ((FORCE_ALWAYS.load(Ordering::Relaxed) && st.mode != Mode::Off) || match st.mode { Mode::Always => true, Mode::Shop => (shop && map_on) || pop, Mode::Off => false }));
        unsafe {
            if changed || (want && !st.visible) {
                let (_, w, h) = layout(st);
                let _ = SetWindowPos(st.hwnd, HWND_TOPMOST, 0, 0, w, h, SWP_NOMOVE | SWP_NOACTIVATE);
                let _ = InvalidateRect(st.hwnd, None, false);
            }
            if want != st.visible {
                let _ = ShowWindow(st.hwnd, if want { SW_SHOWNOACTIVATE } else { SW_HIDE });
                st.visible = want;
            }
        }
    });
}

fn note(msg: &str) {
    ST.with(|c| if let Ok(mut g) = c.try_borrow_mut() { if let Some(st) = g.as_mut() { st.note = Some((msg.to_string(), Instant::now())); st.preview_until = Some(Instant::now() + Duration::from_secs(3)); } });
    refresh(true);
}

static FORCE_ALWAYS: AtomicBool = AtomicBool::new(false);
static HIDDEN: AtomicBool = AtomicBool::new(false);   // v28: Ctrl+Alt+O hides the overlay until pressed again
// v27: overlay size presets (Small / Medium / Large), set from the tray menu or the advisor page
static SCALE_REQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static SCALE_NOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f800000);
pub const SIZES: [(f32, &str); 3] = [(0.8, "Small"), (1.0, "Medium"), (1.3, "Large")];
pub fn set_scale(v: f32) { if v >= 0.5 && v <= 3.0 { SCALE_REQ.store(v.to_bits(), Ordering::Relaxed); } }
pub fn get_scale() -> f32 { f32::from_bits(SCALE_NOW.load(Ordering::Relaxed)) }
fn apply_scale(v: f32) {
    ST.with(|c| if let Ok(mut g) = c.try_borrow_mut() { if let Some(st) = g.as_mut() { st.scale = v; } });
    SCALE_NOW.store(v.to_bits(), Ordering::Relaxed);
    write_file("overlay_scale.txt", &format!("{:.2}", v));
}
pub static TEST_CRASH: AtomicBool = AtomicBool::new(false);
pub fn force_always() { FORCE_ALWAYS.store(true, Ordering::Relaxed); }

pub fn screenshot() {
    std::thread::spawn(|| {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
        let (x, y, w, h) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
        if let Some(mut s) = ocr::capture(x, y, w, h, 0) {
            for p in s.bgra.chunks_exact_mut(4) { p.swap(0, 2); }
            let dir = root_dir().join("screenshots");
            let _ = std::fs::create_dir_all(&dir);
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let f = dir.join(format!("shop_{}.png", t));
            match image::save_buffer(&f, &s.bgra, s.w as u32, s.h as u32, image::ExtendedColorType::Rgba8) {
                Ok(_) => log(&format!("saved screenshot {}", f.display())),
                Err(e) => log(&format!("screenshot failed: {}", e)),
            }
        }
    });
}

fn menu(hwnd: HWND) {
    let (mode, scale) = ST.with(|c| c.borrow().as_ref().map(|s| (s.mode, s.scale)).unwrap_or((Mode::Shop, 1.0)));
    let cmd = unsafe {
        let m = CreatePopupMenu().unwrap();
        let chk = |on: bool| if on { MF_STRING | MF_CHECKED } else { MF_STRING };
        let _ = AppendMenuW(m, MF_STRING, 1, w!("Open Midway of Madness Plus"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(m, chk(mode == Mode::Shop), 2, w!("Overlay: only while shopping"));
        let _ = AppendMenuW(m, chk(mode == Mode::Always), 3, w!("Overlay: always"));
        let _ = AppendMenuW(m, chk(mode == Mode::Off), 4, w!("Overlay: off"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(m, chk((scale - 0.8).abs() < 0.01), 11, w!("Overlay size: Small"));
        let _ = AppendMenuW(m, chk((scale - 1.0).abs() < 0.01), 12, w!("Overlay size: Medium"));
        let _ = AppendMenuW(m, chk((scale - 1.3).abs() < 0.01), 13, w!("Overlay size: Large"));
        let _ = AppendMenuW(m, MF_STRING, 5, w!("Overlay a bit bigger"));
        let _ = AppendMenuW(m, MF_STRING, 6, w!("Overlay a bit smaller"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(m, MF_STRING, 7, w!("Move overlay to next screen"));
        let _ = AppendMenuW(m, MF_STRING, 8, w!("Save shop screenshot (Ctrl+Alt+S)"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(m, MF_STRING, 9, w!("Quit Midway of Madness Plus"));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(hwnd);
        let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, 0, hwnd, None);
        let _ = DestroyMenu(m);
        r.0
    };
    let set_mode = |m: Mode, name: &str| {
        ST.with(|c| if let Some(st) = c.borrow_mut().as_mut() { st.mode = m; });
        write_file("overlay_mode.txt", name);
    };
    match cmd {
        1 => crate::ui::show(),
        2 => { set_mode(Mode::Shop, "shop"); note("Overlay shows only while the shop is open"); }
        3 => { set_mode(Mode::Always, "always"); note("Overlay always shown"); }
        4 => { set_mode(Mode::Off, "off"); }
        5 | 6 => {
            let s = ST.with(|c| c.borrow().as_ref().map(|st| st.scale).unwrap_or(1.0));
            apply_scale(if cmd == 5 { (s + 0.15).min(2.5) } else { (s - 0.15).max(0.6) });
            note("Overlay size changed");
        }
        11..=13 => { let (v, n) = SIZES[(cmd - 11) as usize]; apply_scale(v); note(&format!("Overlay size: {}", n)); }
        7 => {
            let mons = jobs::monitor_rects();
            if !mons.is_empty() {
                let mut r = RECT::default();
                unsafe { let _ = GetWindowRect(hwnd, &mut r); }
                let i = mons.iter().position(|m| r.left >= m.left && r.left < m.right && r.top >= m.top && r.top < m.bottom).unwrap_or(0);
                let n = mons[(i + 1) % mons.len()];
                let w = r.right - r.left;
                unsafe { let _ = SetWindowPos(hwnd, HWND_TOPMOST, n.right - w - 20, n.top + 120, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE); }
                save_pos(hwnd);
                note("Overlay moved");
            }
        }
        8 => { screenshot(); note("Screenshot saved"); }
        9 => shared::with(|s| s.quit = true),
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER if wp.0 == 99 => { st(99); std::ptr::write_volatile(std::ptr::null_mut::<u32>(), 1); LRESULT(0) }
            WM_TIMER => { st(10); refresh(false); st(11); LRESULT(0) }
            WM_PAINT => {
                st(20);
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut r = RECT::default();
                let _ = GetClientRect(hwnd, &mut r);
                let mem = CreateCompatibleDC(dc);
                let bmp = CreateCompatibleBitmap(dc, r.right.max(1), r.bottom.max(1));
                let old = SelectObject(mem, bmp);
                ST.with(|c| if let Ok(g) = c.try_borrow() { if let Some(st) = g.as_ref() { paint(st, mem); } });
                let _ = BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
                SelectObject(mem, old);
                let _ = DeleteObject(bmp);
                let _ = DeleteDC(mem);
                let _ = EndPaint(hwnd, &ps);
                st(21);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_NCHITTEST => LRESULT(HTCAPTION as isize), // drag from anywhere
            WM_EXITSIZEMOVE => { save_pos(hwnd); LRESULT(0) }
            WM_NCRBUTTONUP | WM_RBUTTONUP => { menu(hwnd); LRESULT(0) }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_HOTKEY => {
                match wp.0 {
                    2 => if crate::config::on("hotkeys") { let hid = !HIDDEN.load(Ordering::Relaxed); HIDDEN.store(hid, Ordering::Relaxed); if !hid { note("Overlay on (Ctrl+Alt+O)"); } else { refresh(true); } },
                    3 => if crate::config::on("hotkeys") { shared::with(|s| { s.rescan += 1; s.shop_until = None; }); note("Reading the shop again (Ctrl+Alt+R)"); },
                    _ => { screenshot(); note("Screenshot saved"); }
                }
                LRESULT(0)
            }
            WM_DPICHANGED => { refresh(true); LRESULT(0) }
            m if m == WM_TRAY => {
                let ev = (lp.0 & 0xFFFF) as u32;
                if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU { menu(hwnd); }
                if ev == WM_LBUTTONDBLCLK || ev == WM_LBUTTONUP { if ev == WM_LBUTTONDBLCLK { crate::ui::show(); } else { menu(hwnd); } }
                LRESULT(0)
            }
            WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
            _ => { st(30); let r = DefWindowProcW(hwnd, msg, wp, lp); st(31); r }
        }
    }
}

fn tray(hwnd: HWND, add: bool) {
    unsafe {
        let mut nid = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() };
        if add {
            nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY;
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            nid.hIcon = LoadIconW(hinst, PCWSTR(1 as *const u16)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
            let tip = wide("Midway of Madness Plus (right-click for options)");
            for (i, c) in tip.iter().take(127).enumerate() { nid.szTip[i] = *c; }
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        } else {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }
}

pub fn run() {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let cls = w!("MoMAdvisorOverlay");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst, lpszClassName: cls, hCursor: LoadCursorW(None, IDC_SIZEALL).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&wc);
        let (x, y) = start_pos();
        let hwnd = match CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE, cls, w!("Midway of Madness Plus overlay"), WS_POPUP, x, y, 400, 200, None, None, hinst, None) {
            Ok(h) => h,
            Err(e) => { log(&format!("overlay window failed: {}", e)); loop { std::thread::sleep(Duration::from_secs(1)); if shared::with(|s| s.quit) { return; } } }
        };
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 238, LWA_ALPHA);
        // hidden from screenshots and the shop reader
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        let mut mode = match read_file("overlay_mode.txt").as_str() { "always" => Mode::Always, "off" => Mode::Off, _ => Mode::Shop };
        if FORCE_ALWAYS.load(Ordering::Relaxed) { mode = Mode::Always; }
        let scale = read_file("overlay_scale.txt").parse::<f32>().ok().filter(|s| *s >= 0.5 && *s <= 3.0).unwrap_or(1.0);
        SCALE_NOW.store(scale.to_bits(), Ordering::Relaxed);
        ST.with(|c| *c.borrow_mut() = Some(State { hwnd, mode, scale, last_json: String::new(), title: String::new(), rows: Vec::new(), visible: false, preview_until: None, note: None }));
        tray(hwnd, true);
        if RegisterHotKey(hwnd, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'S' as u32).is_err() { log("Ctrl+Alt+S is used by another program"); }
        if RegisterHotKey(hwnd, 2, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'O' as u32).is_err() { log("Ctrl+Alt+O is used by another program"); }
        if RegisterHotKey(hwnd, 3, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'R' as u32).is_err() { log("Ctrl+Alt+R is used by another program"); }
        SetTimer(hwnd, 1, 250, None);
        if TEST_CRASH.load(Ordering::Relaxed) { SetTimer(hwnd, 99, 3000, None); }
        log("overlay ready");
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            LAST_MSG.store(((msg.message as u64) << 32) | (msg.hwnd.0 as u64 & 0xffff_ffff), Ordering::Relaxed);
            st(1);
            let _ = TranslateMessage(&msg);
            st(2);
            DispatchMessageW(&msg);
            st(3);
        }
        tray(hwnd, false);
        let _ = UnregisterHotKey(hwnd, 1);
    }
}

// v23 test hook: MOM_OVERLAY_DUMP=<json file>;<out.png> draws the overlay off screen to a PNG and exits (no window, no server)
pub fn dump(spec: &str) {
    let mut it = spec.splitn(2, ';');
    let (jf, out) = (it.next().unwrap_or(""), it.next().unwrap_or("overlay_dump.png"));
    let json = std::fs::read_to_string(jf).unwrap_or_default();
    let (title, rows) = parse(&json);
    let st = State { hwnd: HWND::default(), mode: Mode::Shop, scale: 1.0, last_json: json.clone(), title, rows, visible: true, preview_until: None, note: None };
    for r in &st.rows { for i in &r.items { let _ = icon(&i.i); } for c in &r.cols { for s in c { for i in &s.items { let _ = icon(&i.i); } } } }
    std::thread::sleep(Duration::from_secs(6));
    let (_, w, h) = layout(&st);
    unsafe {
        let sdc = GetDC(None);
        let dc = CreateCompatibleDC(sdc);
        let bmp = CreateCompatibleBitmap(sdc, w, h);
        let old = SelectObject(dc, HGDIOBJ(bmp.0));
        paint(&st, dc);
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w; bi.bmiHeader.biHeight = -h; bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32; bi.bmiHeader.biCompression = BI_RGB.0;
        let mut px = vec![0u8; (w * h * 4) as usize];
        SelectObject(dc, old);
        GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        for p in px.chunks_exact_mut(4) { p.swap(0, 2); p[3] = 255; }
        if let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, px) { let _ = img.save(out); }
        let _ = DeleteObject(HGDIOBJ(bmp.0)); let _ = DeleteDC(dc); ReleaseDC(None, sdc);
    }
}
