// Local web server on localhost:3000: receives Dota's game-state posts and serves the advisor page.
use crate::{log, root_dir, shared};
use std::time::Instant;
use tiny_http::{Header, Method, Response, Server};

const EMBEDDED_HTML: &str = include_str!("../../mom-html/index.html");

fn header(k: &str, v: &str) -> Header { Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap() }

pub fn start() -> bool {
    let mut any = false;
    // MOM_TEST_PORT: a test copy on another port, next to a running advisor
    let addrs: Vec<String> = match std::env::var("MOM_TEST_PORT") { Ok(p) => vec![format!("127.0.0.1:{}", p)], Err(_) => vec!["127.0.0.1:3000".into(), "[::1]:3000".into()] };
    for addr in addrs.iter().map(|a| a.as_str()) {
        match Server::http(addr) {
            Ok(srv) => { any = true; std::thread::spawn(move || serve(srv)); }
            Err(e) => log(&format!("could not listen on {}: {}", addr, e)),
        }
    }
    any
}

fn serve(srv: Server) {
    let mut last_log = Instant::now() - std::time::Duration::from_secs(60);
    for mut req in srv.incoming_requests() {
        let path = req.url().split('?').next().unwrap_or("/").to_string();
        let method = req.method().clone();
        let mut body = String::new();
        if method == Method::Post { let _ = req.as_reader().read_to_string(&mut body); }
        let resp = match (method, path.as_str()) {
            (Method::Post, "/overlay-state") => { shared::with(|s| s.overlay = body); text("ok") }
            (Method::Get, "/overlay-state") => {
                let t = shared::with(|s| s.overlay.clone());
                text(if t.is_empty() { "Open Midway of Madness Plus and pick your hero." } else { &t })
            }
            (Method::Post, "/settings") => { let _ = std::fs::write(root_dir().join("data").join("settings.json"), &body); text("ok") }
            (Method::Get, "/settings") => {
                let t = std::fs::read_to_string(root_dir().join("data").join("settings.json")).unwrap_or_else(|_| "{}".into());
                Response::from_string(t).with_header(header("Content-Type", "application/json; charset=utf-8")).with_header(header("Cache-Control", "no-store"))
            }
            (_, "/ping") => text("ok"),
            (_, "/my-matches") => json(crate::collect::json_diffs()),   // v28: your event matches (ids) for My stats
            (_, "/collected") => json(crate::collect::json()),   // v27: items and souvenirs Dota has shown on your hero
            (_, "/setup") => json(crate::jobs::setup_status()),  // v27: first-run checks
            (Method::Post, "/setup/install") => text(&crate::jobs::install_now()),
            (Method::Post, "/overlay-scale") => { if let Ok(v) = body.trim().parse::<f32>() { crate::overlay::set_scale(v); } text("ok") }
            (_, "/overlay-scale") => text(&format!("{:.2}", crate::overlay::get_scale())),
            (Method::Post, "/marks") => { shared::with(|s| { s.marks = body; s.marks_time = Some(Instant::now()); }); text("ok") }   // v28: card marks for the real shop
            (Method::Post, "/app-settings") => { crate::config::set(&body); json(crate::config::json()) }
            (_, "/app-settings") => json(crate::config::json()),
            (_, "/update") => json(crate::jobs::update_info()),
            (Method::Post, "/rescan") => { shared::with(|s| s.rescan += 1); text("ok") }
            // v28: open the project's release page in the normal browser (only that page; the window itself never leaves the app)
            (Method::Post, "/open-release") => {
                let u = body.trim();
                if u.starts_with("https://github.com/umidsodikov/midway-of-madness-plus/") && u.chars().all(|c| c.is_ascii_alphanumeric() || "/:._-".contains(c)) {
                    let _ = std::process::Command::new("explorer").arg(u).spawn(); text("ok")
                } else { text("no") }
            }
            (_, "/runs") => json(crate::collector::summary()),   // v27: Steam run collector status
            (_, "/replays") => json(crate::replays::summary()),   // v33: replay reader status
            (_, "/version") => text(crate::diag::BUILD),   // v24: the page header shows the real build
            (Method::Post, "/advice-log") => { append_to("advice_log.jsonl", &body, 30_000_000); text("ok") }
            (Method::Post, "/shop-ocr") => { shared::with(|s| { s.ocr = body; s.ocr_time = Some(Instant::now()); }); text("ok") }
            (Method::Post, _) => {
                if body.trim_start().starts_with('{') {
                    let first = shared::with(|s| { s.gsi = body.clone(); s.gsi_time = Some(Instant::now()); s.posts += 1; s.posts == 1 });
                    if first { log("receiving game data from Dota 2"); let _ = std::fs::write(crate::data_dir().join("gsi_seen"), b"1"); }
                    crate::collect::note(&body);
                    let has_event = body.contains("\"events\"") && body.contains("\"event_type\"");
                    if has_event || last_log.elapsed().as_secs() >= 10 {
                        last_log = Instant::now();
                        append_log(&body);
                    }
                }
                text("ok")
            }
            (_, "/state") => {
                let j = shared::with(|s| {
                    let age = s.gsi_time.map(|t| t.elapsed().as_millis() as i64).unwrap_or(-1);
                    let (oa, oj) = match s.ocr_time { Some(t) if s.ocr.trim_start().starts_with('{') => (t.elapsed().as_millis() as i64, s.ocr.clone()), _ => (-1, "null".into()) };
                    format!("{{\"rescan\":{},\"ageMs\":{},\"posts\":{},\"ocrAgeMs\":{},\"ocr\":{},\"shopOpen\":{},\"state\":{}}}", s.rescan, age, s.posts, oa, oj, s.shop_until.map(|t| Instant::now() < t).unwrap_or(false), s.gsi)
                });
                Response::from_string(j).with_header(header("Content-Type", "application/json; charset=utf-8")).with_header(header("Cache-Control", "no-store"))
            }
            (_, p) if p.starts_with("/data/") && p.ends_with(".json") => {
                let name = p.trim_start_matches("/data/").replace(['/', '\\'], "");
                match std::fs::read(root_dir().join("data").join(&name)) {
                    Ok(b) => Response::from_data(b).with_header(header("Content-Type", "application/json; charset=utf-8")),
                    Err(_) => Response::from_string("{}").with_status_code(404),
                }
            }
            (_, "/quit") => { shared::with(|s| s.quit = true); text("bye") }
            _ => {
                // the page next to the exe wins, so it can be updated without a new build
                let html = std::fs::read_to_string(crate::app_dir().join("index.html")).unwrap_or_else(|_| EMBEDDED_HTML.to_string());
                Response::from_string(html).with_header(header("Content-Type", "text/html; charset=utf-8")).with_header(header("Cache-Control", "no-store"))
            }
        };
        let _ = req.respond(resp);
    }
}

fn json(t: String) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(t).with_header(header("Content-Type", "application/json; charset=utf-8")).with_header(header("Cache-Control", "no-store"))
}

fn text(t: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(t.to_string()).with_header(header("Content-Type", "text/plain; charset=utf-8"))
}

fn append_log(body: &str) { append_to("gsi_log.jsonl", body, 20_000_000); }

// append one line; when the file passes the cap it is renamed to <name>_<unix time> and a new one starts (nothing is deleted)
fn append_to(name: &str, body: &str, cap: u64) {
    use std::io::Write;
    let p = crate::logs_dir().join(name);
    if std::fs::metadata(&p).map(|m| m.len() > cap).unwrap_or(false) {
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = std::fs::rename(&p, crate::logs_dir().join(name.replace(".jsonl", &format!("_{}.jsonl", ts))));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{}", body.replace(['\r', '\n'], " "));
    }
}
