# Vendored webview2-com-sys 0.33.0

This folder is a local copy of the [`webview2-com-sys`](https://github.com/wravery/webview2-rs) crate (MIT license),
used through `[patch.crates-io]` in `../Cargo.toml` so the build works with the Windows GNU toolchain.

The `arm64/`, `x64/` and `x86/` folders contain Microsoft's `WebView2Loader` binaries from the
[Microsoft Edge WebView2 SDK](https://www.nuget.org/packages/Microsoft.Web.WebView2), which are
redistributed under Microsoft's WebView2 SDK license, not under this project's license.
