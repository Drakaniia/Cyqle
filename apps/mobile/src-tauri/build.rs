const COMMANDS: &[&str] = &[
    "launch_state",
    "request_code",
    "verify_code",
    "sign_in_with_google",
    "get_me",
    "set_life_stage",
    "sign_out",
    "set_secure_screen",
    "set_app_icon",
    "sync",
    "get_tracking",
    "save_cycle_basics",
    "start_period",
    "end_period",
    "delete_period",
    "save_day_log",
    "save_bbt",
    "save_test",
    "update_cycle_exclusion",
    "save_fertility_settings",
];

fn main() {
    // Each command gets an `allow-<name>` permission; capabilities/default.json grants them.
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .unwrap_or_else(|e| panic!("tauri build failed: {e}"));
}
