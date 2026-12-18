use chrono::NaiveDate;
use cycle_engine::{Input, Prediction, predict};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Fixture {
    today: NaiveDate,
    input: Input,
    expected: Prediction,
}

#[derive(Serialize)]
struct EngineCheck {
    prediction: Prediction,
    /// The on-device result equals the golden file (spec §6.7 cross-check).
    matches_golden: bool,
}

/// Proves the shared engine crate runs on device (Epic 1.2): the `regular` golden fixture.
#[tauri::command]
fn predict_fixture() -> Result<EngineCheck, String> {
    let fixture: Fixture = serde_json::from_str(include_str!(
        "../../../../crates/cycle-engine/fixtures/regular.json"
    ))
    .map_err(|e| e.to_string())?;
    let prediction = predict(&fixture.input, fixture.today);
    let matches_golden = prediction == fixture.expected;
    Ok(EngineCheck {
        prediction,
        matches_golden,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_biometric::init())
        .invoke_handler(tauri::generate_handler![predict_fixture])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn fixture_matches_golden() {
        assert!(super::predict_fixture().unwrap().matches_golden);
    }
}
