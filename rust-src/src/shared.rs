use std::sync::{Mutex, OnceLock};
use std::time::Instant;

pub struct Shared {
    pub gsi: String,
    pub gsi_time: Option<Instant>,
    pub posts: u64,
    pub ocr: String,
    pub ocr_time: Option<Instant>,
    pub overlay: String,
    pub shop_until: Option<Instant>,
    pub quit: bool,
    pub marks: String,
    pub marks_time: Option<Instant>,
    pub ocr_mon: (i32, i32, i32, i32),
    pub rescan: u64,
}

static S: OnceLock<Mutex<Shared>> = OnceLock::new();

pub fn init() {
    let _ = S.set(Mutex::new(Shared { gsi: "{}".into(), gsi_time: None, posts: 0, ocr: "null".into(), ocr_time: None, overlay: String::new(), shop_until: None, quit: false, marks: String::new(), marks_time: None, ocr_mon: (0, 0, 1920, 1080), rescan: 0 }));
}

pub fn with<R>(f: impl FnOnce(&mut Shared) -> R) -> R {
    let m = S.get().expect("shared");
    let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut g)
}

#[allow(dead_code)]
pub fn shop_open() -> bool {
    with(|s| s.shop_until.map(|t| Instant::now() < t).unwrap_or(false))
}
