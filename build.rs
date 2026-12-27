fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "webview")]
    {
        tauri_plugin::Builder::new(&[
            "show_window",
            "emit",
            "open_webview",
            "open_native",
            "pointer",
            "key",
        ])
        .build();
    }
}
