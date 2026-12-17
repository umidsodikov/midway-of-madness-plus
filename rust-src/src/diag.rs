// Crash diagnostics: on a crash, log where it happened (module, nearest exported function, our own
// call sites found on the stack) and write a small crash.dmp next to the exe. Reads only this process.
use crate::{log, root_dir};
use std::sync::atomic::Ordering;
use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::System::LibraryLoader::*;

pub const BUILD: &str = "v39.4";

unsafe fn rd32(p: usize) -> u32 { unsafe { std::ptr::read_unaligned(p as *const u32) } }
unsafe fn rd16(p: usize) -> u16 { unsafe { std::ptr::read_unaligned(p as *const u16) } }

/// (base, size) of a loaded module
fn module_range(base: usize) -> (usize, usize) {
    if base == 0 { return (0, 0); }
    unsafe {
        let nt = base + rd32(base + 0x3c) as usize;
        let opt = nt + 24;
        (base, rd32(opt + 56) as usize)
    }
}

/// Name of the exported function at or below `rva` in the module at `base`, with the distance.
pub fn nearest_export(base: usize, rva: usize) -> String {
    if base == 0 { return String::new(); }
    unsafe {
        let nt = base + rd32(base + 0x3c) as usize;
        let opt = nt + 24;
        if rd16(opt) != 0x20b { return String::new(); }
        let erva = rd32(opt + 112) as usize;
        if erva == 0 { return String::new(); }
        let ed = base + erva;
        let nnames = rd32(ed + 24) as usize;
        let funcs = base + rd32(ed + 28) as usize;
        let names = base + rd32(ed + 32) as usize;
        let ords = base + rd32(ed + 36) as usize;
        let (mut best, mut best_rva) = (String::new(), 0usize);
        for i in 0..nnames.min(10000) {
            let ord = rd16(ords + i * 2) as usize;
            let f = rd32(funcs + ord * 4) as usize;
            if f <= rva && f > best_rva {
                best_rva = f;
                let np = base + rd32(names + i * 4) as usize;
                let mut n = Vec::new();
                for k in 0..80 { let c = *((np + k) as *const u8); if c == 0 { break; } n.push(c); }
                best = String::from_utf8_lossy(&n).to_string();
            }
        }
        if best.is_empty() { String::new() } else { format!("{}+{:#x}", best, rva - best_rva) }
    }
}

fn module_of(addr: usize) -> (usize, String) {
    unsafe {
        let mut m = HMODULE::default();
        if GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(addr as *const u16), &mut m).is_ok() {
            let mut name = [0u16; 260];
            let n = GetModuleFileNameW(m, &mut name) as usize;
            let full = String::from_utf16_lossy(&name[..n]);
            let short = full.rsplit('\\').next().unwrap_or("").to_string();
            return (m.0 as usize, short);
        }
    }
    (0, String::new())
}

fn windows_build() -> String {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let k = winreg::RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    match k {
        Ok(k) => {
            let b: String = k.get_value("CurrentBuild").unwrap_or_default();
            let u: u32 = k.get_value("UBR").unwrap_or(0);
            let d: String = k.get_value("DisplayVersion").unwrap_or_default();
            format!("Windows build {}.{} ({})", b, u, d)
        }
        Err(_) => "Windows build ?".into(),
    }
}

pub fn startup() {
    let u32b = unsafe { GetModuleHandleW(w!("user32.dll")).map(|m| m.0 as usize).unwrap_or(0) };
    log(&format!("build {} on {}; user32 +0x41d2e = {}", BUILD, windows_build(), nearest_export(u32b, 0x41d2e)));
}

unsafe extern "system" fn filter(e: *const EXCEPTION_POINTERS) -> i32 {
    unsafe {
        static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if ONCE.swap(true, Ordering::SeqCst) { return 0; }
        report(e, true);
    }
    0
}

unsafe fn report(e: *const EXCEPTION_POINTERS, full: bool) {
    unsafe {
        let r = &*(*e).ExceptionRecord;
        let c = &*(*e).ContextRecord;
        let addr = r.ExceptionAddress as usize;
        let (mbase, mname) = module_of(addr);
        let th = std::thread::current().name().unwrap_or("?").to_string();
        let lm = crate::overlay::LAST_MSG.load(Ordering::Relaxed);
        let mut out = format!("{} code {:#x} in {} +{:#x} [{}] thread {} access {:#x} step {} last msg {:#x}\n",
            if full { "CRASH (exception)" } else { "first-chance exception" }, r.ExceptionCode.0 as u32, mname, addr.wrapping_sub(mbase), nearest_export(mbase, addr.wrapping_sub(mbase)), th,
            r.ExceptionInformation[1], crate::overlay::STEP.load(Ordering::Relaxed), lm >> 32);
        out += &format!("  rip {:#x} rsp {:#x} rax {:#x} rcx {:#x} rdx {:#x} r8 {:#x} r9 {:#x} rbx {:#x} rsi {:#x} rdi {:#x}\n", c.Rip, c.Rsp, c.Rax, c.Rcx, c.Rdx, c.R8, c.R9, c.Rbx, c.Rsi, c.Rdi);
        if mbase != 0 {
            let code: Vec<String> = (0..32).map(|i| format!("{:02x}", *((addr - 16 + i) as *const u8))).collect();
            out += &format!("  code {}\n", code.join(" "));
        }
        // call sites on the stack, as module+offset
        let me = GetModuleHandleW(None).map(|m| m.0 as usize).unwrap_or(0);
        let mut ranges: Vec<(usize, usize, &str)> = Vec::new();
        let (b, sz) = module_range(me); ranges.push((b, sz, "exe"));
        for (n, lbl) in [(w!("user32.dll"), "user32"), (w!("win32u.dll"), "win32u"), (w!("gdi32.dll"), "gdi32"), (w!("gdi32full.dll"), "gdi32full"), (w!("ntdll.dll"), "ntdll"), (w!("kernelbase.dll"), "kernelbase"), (w!("shell32.dll"), "shell32"), (w!("combase.dll"), "combase"), (w!("uxtheme.dll"), "uxtheme")] {
            if let Ok(m) = GetModuleHandleW(n) { let (b, sz) = module_range(m.0 as usize); ranges.push((b, sz, lbl)); }
        }
        let (mut lo, mut hi) = (0usize, 0usize);
        windows::Win32::System::Threading::GetCurrentThreadStackLimits(&mut lo, &mut hi);
        let start = (c.Rsp as usize) & !7;
        let end = hi.min(start + 24 * 1024);
        let mut hits = Vec::new();
        if start >= lo && start < hi {
            let mut p = start;
            while p + 8 <= end && hits.len() < 48 {
                let v = *(p as *const usize);
                for (b, sz, lbl) in &ranges {
                    if *b != 0 && v > *b && v < *b + *sz {
                        let off = v - *b;
                        let ex = if *lbl == "exe" { String::new() } else { format!("[{}]", nearest_export(*b, off)) };
                        hits.push(format!("{}+{:#x}{}", lbl, off, ex));
                        break;
                    }
                }
                p += 8;
            }
        }
        out += &format!("  stack {}", hits.join(" "));
        log(&out);
        if !full { return; }
        // small dump with the crashing thread's stack and the code around it
        if let Ok(lib) = LoadLibraryW(w!("dbghelp.dll")) {
            if let Some(f) = GetProcAddress(lib, s!("MiniDumpWriteDump")) {
                type F = unsafe extern "system" fn(HANDLE, u32, HANDLE, i32, *const MINIDUMP_EXCEPTION_INFORMATION, *const core::ffi::c_void, *const core::ffi::c_void) -> BOOL;
                let f: F = std::mem::transmute(f);
                if let Ok(file) = std::fs::File::create(crate::logs_dir().join("crash.dmp")) {
                    use std::os::windows::io::AsRawHandle;
                    let info = MINIDUMP_EXCEPTION_INFORMATION { ThreadId: windows::Win32::System::Threading::GetCurrentThreadId(), ExceptionPointers: e as *mut _, ClientPointers: FALSE };
                    let kind = 0x40 | 0x2000 | 0x1000; // indirectly referenced memory, code segments, thread info
                    let ok = f(windows::Win32::System::Threading::GetCurrentProcess(), windows::Win32::System::Threading::GetCurrentProcessId(), HANDLE(file.as_raw_handle()), kind, &info, std::ptr::null(), std::ptr::null()).as_bool();
                    log(if ok { "crash.dmp written" } else { "crash.dmp failed" });
                }
            }
        }
    }
}

pub fn install() {
    unsafe { SetUnhandledExceptionFilter(Some(filter)); }
    // also catch crashes that a callback layer would swallow: log the first access violation we see
    unsafe extern "system" fn veh(e: *mut EXCEPTION_POINTERS) -> i32 {
        unsafe {
            let code = (*(*e).ExceptionRecord).ExceptionCode.0 as u32;
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            if (code == 0xc0000005 || code == 0xc0000409) && N.fetch_add(1, Ordering::SeqCst) < 3 { report(e, false); }
        }
        0 // EXCEPTION_CONTINUE_SEARCH
    }
    unsafe { AddVectoredExceptionHandler(0, Some(veh)); }
}
