fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // the program icon is a Windows matter
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let out = std::env::var("OUT_DIR").unwrap();
    let obj = format!("{}/app_res.o", out);
    let lib = format!("{}/libapp_res.a", out);
    let dir = env!("CARGO_MANIFEST_DIR");
    let _ = std::fs::remove_file(&lib);
    let ok = std::process::Command::new("x86_64-w64-mingw32-windres")
        .args(["res/app.rc", "-O", "coff", "-o", &obj]).current_dir(dir)
        .status().map(|s| s.success()).unwrap_or(false)
        && std::process::Command::new("ar").args(["crs", &lib, &obj])
        .status().map(|s| s.success()).unwrap_or(false);
    if ok {
        // whole-archive so the linker keeps the resource section even though no symbol refers to it
        println!("cargo:rustc-link-search=native={}", out);
        println!("cargo:rustc-link-lib=static:+whole-archive=app_res");
    } else {
        println!("cargo:warning=icon resource not built (windres/ar missing)");
    }
    println!("cargo:rerun-if-changed=res/app.rc");
    println!("cargo:rerun-if-changed=res/app.ico");
}
