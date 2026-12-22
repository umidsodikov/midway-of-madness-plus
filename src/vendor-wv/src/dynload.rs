// Loads the WebView2 loader from a copy embedded in the program, so the app is one .exe.
use std::sync::OnceLock;
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut core::ffi::c_void;
    fn GetProcAddress(m: *mut core::ffi::c_void, name: *const u8) -> *mut core::ffi::c_void;
}
static DLL: &[u8] = include_bytes!("../x64/WebView2Loader.dll");
static H: OnceLock<usize> = OnceLock::new();
fn module() -> *mut core::ffi::c_void {
    *H.get_or_init(|| {
        let base = std::env::var("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join("MoMAdvisor");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("WebView2Loader.dll");
        if std::fs::read(&path).map(|b| b != DLL).unwrap_or(true) { let _ = std::fs::write(&path, DLL); }
        let w: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { LoadLibraryW(w.as_ptr()) as usize }
    }) as *mut core::ffi::c_void
}
pub fn proc(name: &[u8]) -> *mut core::ffi::c_void {
    let m = module();
    if m.is_null() { return core::ptr::null_mut(); }
    unsafe { GetProcAddress(m, name.as_ptr()) }
}
