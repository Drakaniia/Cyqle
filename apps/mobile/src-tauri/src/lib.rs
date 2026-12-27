//! Rust core of the mobile app (spec §4.2). It owns HTTP, token storage and the encrypted cache;
//! the webview only calls the typed commands in [`commands`].

mod api;
mod cache;
mod commands;
mod crash;
mod error;
mod native;
mod session;
mod sync;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = session::Core::new()
        .map_err(|e| format!("{e:?}"))
        .and_then(|core| {
            tauri::Builder::default()
                .setup(|app| {
                    if let Ok(cache_dir) = app.path().app_cache_dir() {
                        crash::install_panic_hook(cache_dir);
                    }
                    Ok(())
                })
                .plugin(native::keystore())
                .plugin(native::google_sign_in())
                .plugin(native::privacy())
                .plugin(native::notifications())
                .manage(core)
                .invoke_handler(tauri::generate_handler![
                    commands::launch_state,
                    commands::enter_guest_mode,
                    commands::request_code,
                    commands::verify_code,
                    commands::sign_in_with_password,
                    commands::sign_up_with_password,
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
                    commands::settings::save_settings,
                    commands::google_photo::google_photo_available,
                    commands::google_photo::google_photo,
                    commands::tracking::switch_life_stage,
                    commands::tracking::start_pregnancy,
                    commands::tracking::update_pregnancy,
                    commands::reminders::get_reminders,
                    commands::reminders::save_reminders,
                    commands::reminders::request_notification_permission,
                    commands::reminders::reschedule_local_notifications,
                    commands::sharing::list_shares,
                    commands::sharing::create_share_invite,
                    commands::sharing::redeem_share_invite,
                    commands::sharing::update_share_scopes,
                    commands::sharing::revoke_share,
                    commands::sharing::get_partner_summary,
                    commands::sharing::set_partner_control,
                    commands::sharing::share_action,
                    commands::sharing::take_partner_invite,
                    commands::sharing::partner_reminder,
                    commands::export::export_doctor_pdf,
                    commands::backup::export_backup,
                    commands::backup::pick_backup,
                    commands::backup::import_backup,
                    commands::privacy::get_lock_status,
                    commands::privacy::configure_app_lock,
                    commands::privacy::unlock_with_pin,
                    commands::privacy::unlock_with_biometric,
                    commands::privacy::lock_app,
                    commands::privacy::get_discreet_status,
                    commands::privacy::export_crash_log,
                    commands::privacy::clear_crash_log,
                    commands::data_rights::list_sessions,
                    commands::data_rights::revoke_session,
                    commands::data_rights::export_account_json,
                    commands::data_rights::delete_account,
                    commands::updater::check_for_update,
                    commands::updater::download_and_install_update,
                ])
                .run(tauri::generate_context!())
                .map_err(|e| e.to_string())
        });
    if let Err(e) = result {
        eprintln!("cyqle failed to start: {e}");
        std::process::exit(1);
    }
}
