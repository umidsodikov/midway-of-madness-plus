//! The local address Dota sends the game state to, and the window's page. Only this PC can reach it.
use crate::{hub, jobs, log, overlay, pics, window};
use serde_json::{Value, json};
use std::{io::{Cursor, Read}, sync::Arc};
use tiny_http::{Header, Method, Request, Response, Server};
pub const PORT: u16 = 3040;
const PAGE: &str = include_str!("../../ui/index.html"); const LOGO: &[u8] = include_bytes!("../res/app.ico"); const FONT: &[u8] = include_bytes!("../../ui/marcellus.ttf");
type R = Response<Cursor<Vec<u8>>>;
pub fn port() -> u16 { std::env::var("MOM_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT) }
fn send(b: impl Into<Vec<u8>>, kind: &str, keep: bool) -> R { Response::from_data(b.into()).with_header(Header::from_bytes("Content-Type", kind).unwrap()).with_header(Header::from_bytes("Cache-Control", if keep { "max-age=86400" } else { "no-store" }).unwrap()) }
fn js(v: Value) -> R { send(v.to_string(), "application/json", false) }

pub fn start() -> bool {
    let s = match Server::http(("127.0.0.1", port())) { Ok(s) => Arc::new(s), Err(e) => { log(&format!("port {} is busy: {e}", port())); return false } };
    for i in 0..8 { let s = s.clone(); std::thread::Builder::new().name(format!("web {i}")).spawn(move || while let Ok(mut r) = s.recv() { let a = answer(&mut r); let _ = r.respond(a); }).ok(); } true
}
fn answer(r: &mut Request) -> R {
    let head = |k: &'static str| r.headers().iter().find(|h| h.field.equiv(k)).map(|h| h.value.to_string()); let own = [format!("127.0.0.1:{}", port()), format!("localhost:{}", port())];
    let no = |c: u16| send("", "text/plain", false).with_status_code(c); if !head("Host").is_some_and(|h| own.contains(&h)) || head("Origin").is_some_and(|o| !own.iter().any(|h| o == format!("http://{h}"))) { return no(403); }
    let url = r.url().to_string(); let (path, q) = url.split_once('?').unwrap_or((&url, "")); let post = *r.method() == Method::Post;
    if post && path == "/api/picture" { let mut b = Vec::new(); if r.as_reader().take(60_000_000).read_to_end(&mut b).is_err() { return no(400); } return js(crate::check::picture(b)); }
    let mut body = String::new(); if post && r.as_reader().take(8_000_000).read_to_string(&mut body).is_err() { return no(400); } let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    match (post, path) {
        (true, "/gsi" | "/") => { if v.is_object() { hub::gsi(&v); } send("", "text/plain", false) }
        (true, "/api/act") => { let (w, k) = (v["what"].as_str().unwrap_or(""), v["key"].as_str().unwrap_or("")); let ok = hub::with(|e| e.act(w, k, &v["val"])); if w == "text" || k == "hotkeys" { overlay::keys_changed(); } if k == "compact" { window::compact(v["val"] == true); } js(json!({"ok": ok})) }
        (true, "/api/setup") => js(jobs::install()), (true, "/api/import") => js(crate::import::again()), (true, "/api/open") => { jobs::open(v["what"].as_str().unwrap_or("")); js(json!({"ok": true})) }
        (true, "/api/update") => js(json!({"ok": crate::update::install(true)})),
        (true, "/api/quit") => { hub::quit(); js(json!({"ok": true})) }
        (false, "/") => send(PAGE, "text/html; charset=utf-8", false), (false, "/favicon.ico") => send(LOGO, "image/x-icon", true), (false, "/marcellus.ttf") => send(FONT, "font/ttf", true),
        (false, "/api/view") => { let (n, t) = hub::view(q.strip_prefix("rev=").and_then(|x| x.parse().ok()).unwrap_or(0)); send(format!("{{\"rev\":{n},\"view\":{t}}}"), "application/json", false) }
        (false, "/api/book") => { let (mut b, lang) = hub::with(|e| (e.book(), e.d.lang.clone())); b["hotkeys"] = crate::keys::HOTKEYS.iter().map(|k| json!({"key": k.0, "def": k.1, "name": mom_core::tongue::tr(&lang, k.2)})).collect::<Vec<_>>().into(); js(b) }
        (false, "/api/words") => js(json!({"lang": hub::with(|e| e.d.lang.clone()), "words": mom_core::tongue::phrases()})),
        (false, "/api/setup") => js(jobs::setup()),
        (false, p) if p.starts_with("/icons/") => match pics::bytes(&p[1..]) { Some(b) => { let k = if b.starts_with(b"\x89PNG") { "image/png" } else if b.starts_with(b"RIFF") { "image/webp" } else if b.starts_with(b"<") { "image/svg+xml" } else { "image/jpeg" }; send(b, k, true) } None => no(404) },
        _ => no(404),
    }
}
