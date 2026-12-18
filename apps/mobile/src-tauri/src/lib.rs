//! Rust core of the mobile app (spec §4.2). It owns HTTP, token storage and the encrypted cache;
//! the webview only calls the typed commands in [`commands`].

mod api;
mod cache;
mod commands;
mod error;
mod native;
mod session;
mod sync;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = session::Core::new()
        .map_err(|e| format!("{e:?}"))
        .and_then(|core| {
            tauri::Builder::default()
                .plugin(native::keystore())
                .plugin(native::google_sign_in())
                .plugin(native::privacy())
                .manage(core)
                .invoke_handler(tauri::generate_handler![
                    commands::launch_state,
                    commands::request_code,
                    commands::verify_code,
                    commands::sign_in_with_google,
                    commands::get_me,
                    commands::set_life_stage,
                    commands::sign_out,
                    commands::set_secure_screen,
                    commands::set_app_icon,
                    commands::tracking::sync,
                    commands::tracking::get_tracking,
                    commands::tracking::save_cycle_basics,
                    commands::tracking::start_period,
                    commands::tracking::end_period,
                    commands::tracking::delete_period,
                    commands::tracking::save_day_log,
                    commands::tracking::save_bbt,
                    commands::tracking::save_test,
                    commands::tracking::update_cycle_exclusion,
                    commands::tracking::save_fertility_settings,
                ])
                .run(tauri::generate_context!())
                .map_err(|e| e.to_string())
        });
    if let Err(e) = result {
        eprintln!("cyqle failed to start: {e}");
        std::process::exit(1);
    }
}
