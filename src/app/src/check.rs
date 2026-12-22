//! Reads saved screenshots the way the live app reads the screen. usage: mom_plus --check <out.json> <width of the text picture> <screenshot>...
//! Dota is taken to be the left 16:9 part.
use crate::{achread, capture::{RECT, Shot}, iconmatch, ocr, pins, sign, sys};
use mom_core::read::*;
/// MOM_GAME: the language of the Dota in the pictures (en, ru, es, latam, zh), MOM_LANG: the app's
fn langs() -> (String, String) { let v = |k: &str| std::env::var(k).unwrap_or_else(|_| "en".into()); (v("MOM_LANG"), v("MOM_GAME")) }
fn tried() -> Option<ocr::Reader> { let (l, g) = langs(); let mut d = crate::hub::data(); d.speak(&l, &g); ocr::reader(&g, d.tongue.clone()).ok() }
pub fn run(a: &[String]) {
    sys::reader_thread();
    let Some(e) = tried() else { return }; let max: i32 = a[1].parse().unwrap_or(2000); iconmatch::warm_blocking(); iconmatch::warm_heroes_blocking(); achread::warm_blocking(); let mut out = Vec::new();
    for p in &a[2..] { let Ok((w, h)) = image::image_dimensions(p) else { continue }; let dw = (h * 16 / 9).min(w); let Some(s) = Shot::open(p, Some((0, dw)), max) else { continue };
        let t = std::time::Instant::now(); let Ok(lines) = ocr::lines(&e, &s) else { continue }; let ms = t.elapsed().as_millis() as u64; let t = std::time::Instant::now(); let pins = pins::pins(&s, &lines); let icons = iconmatch::scan(&s, &lines); let inv = iconmatch::inventory(&s); let allies = iconmatch::pick_slots(&s); let ach = achread::scan(&s, &lines, &e); let more = t.elapsed().as_millis() as u64;
        let r = sign::rect(RECT { left: 0, top: 0, right: dw as i32, bottom: h as i32 }); let big = image::open(p).unwrap().to_rgba8(); let (sw, sh) = (r.right - r.left, r.bottom - r.top); let mut b = vec![255u8; (sw * sh * 4) as usize]; for y in 0..sh { for x in 0..sw { let q = big.get_pixel((r.left + x) as u32, (r.top + y) as u32); let o = ((y * sw + x) * 4) as usize; b[o] = q[2]; b[o + 1] = q[1]; b[o + 2] = q[0]; } }
        let d = sign::sign(&sign::sig(&Shot { w: sw, h: sh, bgra: b })); let sc = Screen { ar: dw as f64 / h as f64, lines, pins, icons };
        out.push(serde_json::json!({"file": std::path::Path::new(p).file_name().map(|f| f.to_string_lossy().to_string()), "ms": ms, "more": more, "sign": d, "inv": inv, "allies": allies, "mates": iconmatch::mates_raw(&s), "lives": iconmatch::lives(&s), "row": iconmatch::row_raw(&s), "ach": ach, "screen": sc})); }
    let _ = std::fs::write(&a[0], serde_json::to_string(&out).unwrap_or_default());
}
/// cut a part out of a picture: --crop <in> <x> <y> <w> <h> <scale> <out>
pub fn crop(a: &[String]) { let n = |i: usize| a[i].parse::<f64>().unwrap_or(0.0); let Ok(i) = image::open(&a[0]) else { return }; let c = i.crop_imm(n(1) as u32, n(2) as u32, n(3) as u32, n(4) as u32); let _ = c.resize_exact((n(3) * n(5)) as u32, (n(4) * n(5)) as u32, image::imageops::FilterType::Triangle).save(&a[6]); }
/// What the app would draw on a saved shop screenshot. usage: --marks <screenshot> <out.png> <game state json>
/// game state: {"hero", "level", "gold", "items", "round", "diff", "big"}
pub fn marks(a: &[String]) {
    use mom_core::{engine::*, game::*}; sys::reader_thread();
    let g: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[2]).unwrap()).unwrap(); let Some(e) = tried() else { return }; iconmatch::warm_blocking(); iconmatch::warm_heroes_blocking();
    let mut img = image::open(&a[0]).unwrap().to_rgba8(); let h = img.height(); let w = (h * 16 / 9).min(img.width()); let shot = Shot::open(&a[0], Some((0, w)), e.width()).unwrap(); let lines = ocr::lines(&e, &shot).unwrap(); let pins = pins::pins(&shot, &lines); let icons = iconmatch::scan(&shot, &lines); let sc = Screen { ar: w as f64 / h as f64, lines, pins, icons };
    let mut p = Profile { diff: g["diff"].as_i64().unwrap_or(1) as i32, ..Default::default() }; p.set.insert("skip_marks".into(), g["skip"] == true); let (l, gl) = langs(); p.text.insert("lang".into(), l); p.text.insert("game_lang".into(), gl); let mut en = Engine::new(crate::hub::data(), p, Run::default(), None); let s = |k: &str| g[k].as_str().unwrap_or("").to_string(); let pick = s("hero").is_empty(); let sk = |v: &serde_json::Value| v.as_array().into_iter().flatten().map(|x| Skill { name: x[0].as_str().unwrap_or("").into(), level: x[1].as_i64().unwrap_or(0) as i32, ult: x[2] == true }).collect::<Vec<_>>();
    let game = Game { event: true, id: "1".into(), state: if pick { "hero_selection" } else { "game_in_progress" }.into(), hero: s("hero"), level: g["level"].as_i64().unwrap_or(1) as i32, gold: g["gold"].as_i64().unwrap_or(0) as i32, alive: true, items: g["items"].as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect(), skills: sk(&g["skills"]), ..Default::default() };
    en.game(1000, game); en.run.round = g["round"].as_i64().unwrap_or(1) as i32; let open = read_open(&sc); let x = Extra { allies: iconmatch::pick_slots(&shot), can: iconmatch::can_pick(&shot, &sc.lines), team: iconmatch::mates(&shot), ..Default::default() }; for i in 0..4 { en.screen(2000 + i * 300, &sc, &x, Some(open)); }
    let v = en.view(3000); let t = crate::draw::layout(&v, &en.marks(), RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 }, g["big"] == true); crate::draw::over(&mut img, &t); let _ = std::fs::write(format!("{}.json", a[1]), serde_json::json!({"log": en.log, "marks": en.marks(), "view": v}).to_string()); let c = image::imageops::crop_imm(&img, 0, 0, w, h).to_image(); let _ = image::DynamicImage::ImageRgba8(c).resize(a.get(3).and_then(|x| x.parse().ok()).unwrap_or(1720), 3840, image::imageops::FilterType::Triangle).save(&a[1]);
}
/// a picture of the main screen as it is now: --grab <out.png>
pub fn grab(out: &str) { let Some(r) = crate::capture::screens().iter().find(|s| s.1).map(|s| s.0) else { return }; if let Some(s) = crate::capture::grab(r, 1920) { let mut b = s.bgra; b.chunks_exact_mut(4).for_each(|p| { p.swap(0, 2); p[3] = 255; }); let _ = image::save_buffer(out, &b, s.w as u32, s.h as u32, image::ColorType::Rgba8); } }
