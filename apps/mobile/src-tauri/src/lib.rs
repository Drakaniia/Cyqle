//! Rust core of the mobile app (spec §4.2). It will own HTTP, token storage and the encrypted
//! cache; the webview only calls typed commands.

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if let Err(e) = tauri::Builder::default().run(tauri::generate_context!()) {
        eprintln!("cyqle failed to start: {e}");
        std::process::exit(1);
    }
}
