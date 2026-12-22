//! A window that plays the game in tests: shows screenshots full screen under Dota's window name.
//! usage: --show <times.txt> <screenshot> <ms> <screenshot> <ms> ...   ("-" = black)
use crate::{capture::{self, Shot}, sys};
use x11rb::{connection::{Connection, RequestConnection}, protocol::xproto::*, wrapper::ConnectionExt as _};
pub fn show(a: &[String]) { if let Err(e) = run(a) { let _ = std::fs::write(&a[0], format!("not started: {e}")); } }
fn run(a: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if a.is_empty() { return Ok(()); } let x = capture::x().ok_or("no X11")?; let (c, at) = (&x.c, &x.a); let r = capture::screens().first().ok_or("no screen")?.0; let s = c.setup().roots.iter().find(|s| s.root == x.root).ok_or("no screen")?; let depth = s.root_depth; let (w, h) = ((r.right - r.left) as u16, (r.bottom - r.top) as u16);
    let pics: Vec<(Shot, u64)> = a[1..].chunks(2).filter_map(|c| { let s = if c[0] == "-" { Shot { w: 16, h: 9, bgra: vec![0; 576] } } else { let (_, hh) = image::image_dimensions(&c[0]).ok()?; Shot::open(&c[0], Some((0, hh * w as u32 / h as u32)), w.max(h) as i32)? }; Some((s.sized(w as f64 / s.w as f64), c[1].parse().ok()?)) }).collect();
    let win = c.generate_id()?; c.create_window(s.root_depth, win, x.root, r.left as i16, r.top as i16, w, h, 0, WindowClass::INPUT_OUTPUT, s.root_visual, &CreateWindowAux::new().background_pixel(0))?.check()?;
    c.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, format!("{0}\0{0}\0", sys::DOTA).as_bytes())?; c.change_property8(PropMode::REPLACE, win, at._NET_WM_NAME, at.UTF8_STRING, b"Dota 2")?; c.change_property32(PropMode::REPLACE, win, at._NET_WM_STATE, AtomEnum::ATOM, &[at._NET_WM_STATE_FULLSCREEN])?;
    c.map_window(win)?; let gc = c.generate_id()?; c.create_gc(gc, win, &CreateGCAux::new())?; c.sync()?; let mut out = String::new(); let front = || capture::dota_front() == Some(win); let t = std::time::Instant::now(); while !front() && t.elapsed().as_millis() < 5000 { std::thread::sleep(std::time::Duration::from_millis(20)); } std::thread::sleep(std::time::Duration::from_millis(300));
    for (s, ms) in &pics { let row = s.w as usize * 4; let per = ((c.maximum_request_bytes().min(8 << 20) - 64) / row).max(1); let pm = c.generate_id()?; c.create_pixmap(depth, pm, win, w, h)?; for (i, p) in s.bgra.chunks(row * per).enumerate() { c.put_image(ImageFormat::Z_PIXMAP, pm, gc, s.w as u16, (p.len() / row) as u16, 0, (i * per) as i16, 0, depth, p)?; }
        c.change_window_attributes(win, &ChangeWindowAttributesAux::new().background_pixmap(pm))?; c.clear_area(false, win, 0, 0, 0, 0)?; c.sync()?; out += &format!("{} shown\n", crate::now()); std::thread::sleep(std::time::Duration::from_millis(*ms)); }
    out += &format!("{} end, in front: {}\n", crate::now(), front()); std::fs::write(&a[0], out)?; Ok(())
}
