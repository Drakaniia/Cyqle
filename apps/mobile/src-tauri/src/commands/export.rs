//! On-device doctor PDF export (roadmap Epic 6.2, spec §3.9).
//! Works completely offline from the encrypted SQLCipher cache and opens the Android share sheet.

use crate::cache;
use crate::error::{Error, Result};
use crate::native;
use crate::session::Core;
use api_types::{LifeStage, Me, Temperature};
use cycle_engine::{BbtReading, Input, Mode, Period, Stage, detect_bbt_shift, insights};
use doctor_pdf::DoctorReport;
use tauri::{AppHandle, Manager, State};

/// Generates the clinician summary PDF in the app cache directory and opens the share sheet.
/// Returns the local file path.
#[tauri::command]
pub async fn export_doctor_pdf(app: AppHandle, core: State<'_, Core>) -> Result<String> {
    let mut state = core.lock().await;
    let cache = state.cache(&app)?;
    let cycles = cache.cycles()?;
    let logs = cache.day_logs()?;
    let bbt = cache.bbt_logs()?;
    let life_stages = cache.life_stages()?;
    let pregnancies = cache.pregnancies()?;
    let fallback_stage: Option<LifeStage> = cache
        .get(cache::LIFE_STAGE)?
        .and_then(|s| serde_json::from_str(&s).ok());
    let me: Option<Me> = cache
        .get(cache::ME)?
        .and_then(|json| serde_json::from_str(&json).ok());
    drop(state);

    let today = jiff::Zoned::now().date();
    let active_pregnancy = pregnancies.iter().find(|p| p.ended_on.is_none());
    let stages: Vec<Stage> = life_stages
        .iter()
        .map(|entry| {
            let mode = match entry.mode {
                LifeStage::Period => Mode::Period,
                LifeStage::Ttc => Mode::TryingToConceive,
                LifeStage::Perimenopause => Mode::Perimenopause,
                LifeStage::Pregnancy => {
                    let matched = pregnancies
                        .iter()
                        .find(|p| p.ended_on.is_none())
                        .or_else(|| pregnancies.first());
                    match matched {
                        Some(p) => Mode::Pregnancy {
                            lmp: p.lmp_date,
                            due_override: Some(p.due_date),
                        },
                        None => Mode::Period,
                    }
                }
            };
            Stage {
                since: entry.started_on,
                mode,
            }
        })
        .collect();

    let engine_input = Input {
        periods: cycles
            .iter()
            .map(|c| Period {
                start: c.start,
                end: c.end,
                excluded: c.excluded,
                keep_outlier: c.keep_outlier,
            })
            .collect(),
        bbt: bbt
            .iter()
            .map(|b| BbtReading {
                date: b.date,
                celsius: b.celsius,
                disturbed: b.disturbed,
            })
            .collect(),
        lh_positive: vec![],
        fertile_mucus: logs
            .iter()
            .filter(|l| l.data.mucus.is_some_and(api_types::Mucus::is_fertile))
            .map(|l| l.date)
            .collect(),
        stages,
        luteal_override: me.as_ref().and_then(|m| m.luteal_length).map(i64::from),
        typical_length: me
            .as_ref()
            .and_then(|m| m.typical_cycle_length)
            .map(i64::from),
    };

    let current_mode = if active_pregnancy.is_some() {
        LifeStage::Pregnancy
    } else {
        match engine_input.mode_on(today) {
            Mode::Period => fallback_stage.unwrap_or(LifeStage::Period),
            Mode::TryingToConceive => LifeStage::Ttc,
            Mode::Pregnancy { .. } => LifeStage::Pregnancy,
            Mode::Perimenopause => LifeStage::Perimenopause,
        }
    };

    let ins = insights(&engine_input);
    let bbt_shift = detect_bbt_shift(&engine_input.bbt);
    let temperature_unit = me.as_ref().map_or(Temperature::C, |m| m.units.temperature);

    let pdf_bytes = doctor_pdf::render(&DoctorReport {
        generated_on: today,
        mode: current_mode,
        temperature_unit,
        insights: &ins,
        cycles: &cycles,
        logs: &logs,
        bbt: &bbt,
        bbt_shift,
    })
    .map_err(Error::internal)?;

    let cache_dir = app.path().app_cache_dir().map_err(Error::internal)?;
    std::fs::create_dir_all(&cache_dir).map_err(Error::internal)?;
    let file_path = cache_dir.join(format!("cyqle-clinician-summary-{today}.pdf"));
    std::fs::write(&file_path, pdf_bytes).map_err(Error::internal)?;

    let path_str = file_path.to_string_lossy().into_owned();
    native::share_file(
        &app,
        &path_str,
        "application/pdf",
        "Share clinician summary",
    )?;
    Ok(path_str)
}
