//! On-device clinician PDF export (roadmap Epic 6.2, spec §3.9).
//!
//! Pure Rust with `printpdf` built-in fonts so it runs offline inside the Tauri mobile core
//! without bundling font assets or touching the network.

use api_types::{BbtLog, Cycle, DayLog, LifeStage, Temperature};
use chrono::NaiveDate;
use cycle_engine::{BbtShift, Insights};
use printpdf::{
    BuiltinFont, Color, Line, LinePoint, Mm, Op, PdfDocument, PdfFontHandle, PdfPage,
    PdfSaveOptions, Point, Pt, Rgb, TextItem,
};
use std::collections::BTreeMap;
use std::fmt;

/// All data needed to render a clinician summary PDF from the local cache.
pub struct DoctorReport<'a> {
    pub generated_on: NaiveDate,
    pub mode: LifeStage,
    pub temperature_unit: Temperature,
    pub insights: &'a Insights,
    pub cycles: &'a [Cycle],
    pub logs: &'a [DayLog],
    pub bbt: &'a [BbtLog],
    pub bbt_shift: Option<BbtShift>,
}

#[derive(Debug)]
pub struct PdfError(String);

impl fmt::Display for PdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PdfError {}

/// Renders the clinician summary as a single-page or multi-page A4 PDF.
pub fn render(report: &DoctorReport<'_>) -> Result<Vec<u8>, PdfError> {
    let mut c = Canvas::default();

    let left = 18.0_f32;
    let right = 192.0_f32;
    let mut y = 278.0_f32;

    // Header
    c.text("Cycle and Health Summary", 18.0, Mm(left), Mm(y), BOLD);
    y -= 6.5;
    c.text(
        format!(
            "Generated {}   |   Mode: {}",
            report.generated_on,
            mode_label(report.mode)
        ),
        9.5,
        Mm(left),
        Mm(y),
        REGULAR,
    );
    y -= 4.5;
    c.text(
        "For discussion with a healthcare clinician. Informational only; not a diagnosis or contraceptive.",
        8.5,
        Mm(left),
        Mm(y),
        REGULAR,
    );
    y -= 3.5;
    c.line((0.75, 0.75, 0.78), 0.6, &[(left, y), (right, y)]);
    y -= 8.0;

    // Section 1: Averages & Regularity
    c.text("Cycle Averages", 12.0, Mm(left), Mm(y), BOLD);
    y -= 6.0;
    let cycle_summary = match &report.insights.cycle_length {
        Some(s) => format!(
            "Average cycle length: {:.1} days (variability +/- {:.1} days, range {} to {} days, n = {})",
            s.mean, s.sd, s.min, s.max, s.count
        ),
        None => "Average cycle length: Not enough completed cycles yet.".to_string(),
    };
    c.text(cycle_summary, 9.5, Mm(left), Mm(y), REGULAR);
    y -= 5.0;

    let period_summary = match &report.insights.period_length {
        Some(s) => format!(
            "Average period length: {:.1} days (range {} to {} days, n = {})",
            s.mean, s.min, s.max, s.count
        ),
        None => "Average period length: Not enough completed periods yet.".to_string(),
    };
    c.text(period_summary, 9.5, Mm(left), Mm(y), REGULAR);
    y -= 5.0;

    let reg_summary = match report.insights.regularity {
        Some(r) => format!("Regularity score: {r}% of cycles within +/- 3 days of median"),
        None => "Regularity score: Requires at least 3 valid cycles.".to_string(),
    };
    c.text(reg_summary, 9.5, Mm(left), Mm(y), REGULAR);
    y -= 8.0;

    // Section 2: Cycle History (most recent 10)
    c.text("Recent Cycle History", 12.0, Mm(left), Mm(y), BOLD);
    y -= 5.5;
    c.text(
        "Start Date       End Date         Period    Status",
        9.0,
        Mm(left),
        Mm(y),
        BOLD,
    );
    y -= 4.5;

    let mut sorted_cycles: Vec<&Cycle> = report.cycles.iter().collect();
    sorted_cycles.sort_by_key(|a| std::cmp::Reverse(a.start));
    if sorted_cycles.is_empty() {
        c.text("No periods logged.", 9.0, Mm(left), Mm(y), REGULAR);
        y -= 5.0;
    } else {
        for cy in sorted_cycles.into_iter().take(10) {
            let end_str = cy
                .end
                .map_or_else(|| "Ongoing   ".to_string(), |d| d.to_string());
            let dur = cy
                .end
                .map(|e| format!("{} d", (e - cy.start).num_days() + 1))
                .unwrap_or_else(|| "-".to_string());
            let status = if cy.excluded {
                match cy.exclude_reason {
                    Some(r) => format!("Excluded ({})", r.as_str()),
                    None => "Excluded".to_string(),
                }
            } else {
                "Included".to_string()
            };
            let line = format!(
                "{}       {}       {:6}    {}",
                cy.start, end_str, dur, status
            );
            c.text(line, 9.0, Mm(left), Mm(y), REGULAR);
            y -= 4.4;
        }
    }
    y -= 4.5;

    // Section 3: Top Logged Symptoms
    c.text("Most Logged Symptoms", 12.0, Mm(left), Mm(y), BOLD);
    y -= 5.5;
    let symptoms = top_symptoms(report.logs, 10);
    if symptoms.is_empty() {
        c.text("No symptoms logged.", 9.0, Mm(left), Mm(y), REGULAR);
        y -= 5.0;
    } else {
        for pair in symptoms.chunks(2) {
            let left_col = format!("{}: {} days", humanize_key(&pair[0].0), pair[0].1);
            c.text(left_col, 9.0, Mm(left), Mm(y), REGULAR);
            if let Some((k, count)) = pair.get(1) {
                let right_col = format!("{}: {} days", humanize_key(k), count);
                c.text(right_col, 9.0, Mm(left + 88.0), Mm(y), REGULAR);
            }
            y -= 4.5;
        }
    }
    y -= 5.0;

    // Section 4: BBT Chart (vector plot)
    if !report.bbt.is_empty() && y > 68.0 {
        let unit_str = match report.temperature_unit {
            Temperature::C => "C",
            Temperature::F => "F",
        };
        c.text(
            format!("Basal Body Temperature (deg {unit_str})"),
            12.0,
            Mm(left),
            Mm(y),
            BOLD,
        );
        y -= 5.0;
        if let Some(shift) = report.bbt_shift {
            let cover = format_temp(shift.cover_line, report.temperature_unit);
            c.text(
                format!(
                    "Detected thermal shift: ovulation est. {}, cover line {}",
                    shift.ovulation, cover
                ),
                8.5,
                Mm(left),
                Mm(y),
                REGULAR,
            );
            y -= 4.5;
        }
        draw_bbt_chart(
            &mut c,
            report.bbt,
            report.bbt_shift,
            report.temperature_unit,
            left,
            y - 44.0,
            right - left,
            42.0,
        );
    }

    let page = PdfPage::new(Mm(210.0), Mm(297.0), c.ops);
    let mut warnings = Vec::new();
    let bytes = PdfDocument::new("Cycle Summary")
        .with_pages(vec![page])
        .save(&PdfSaveOptions::default(), &mut warnings);
    Ok(bytes)
}

const REGULAR: BuiltinFont = BuiltinFont::Helvetica;
const BOLD: BuiltinFont = BuiltinFont::HelveticaBold;

/// Collects page operations; coordinates are in mm from the bottom-left corner.
#[derive(Default)]
struct Canvas {
    ops: Vec<Op>,
}

impl Canvas {
    fn text(&mut self, text: impl Into<String>, size: f32, x: Mm, y: Mm, font: BuiltinFont) {
        self.ops.extend([
            Op::StartTextSection,
            Op::SetFont {
                font: PdfFontHandle::Builtin(font),
                size: Pt(size),
            },
            Op::SetTextCursor {
                pos: Point::new(x, y),
            },
            Op::ShowText {
                items: vec![TextItem::Text(text.into())],
            },
            Op::EndTextSection,
        ]);
    }

    fn line(&mut self, (r, g, b): (f32, f32, f32), thickness: f32, points: &[(f32, f32)]) {
        self.ops.extend([
            Op::SetOutlineColor {
                col: Color::Rgb(Rgb::new(r, g, b, None)),
            },
            Op::SetOutlineThickness { pt: Pt(thickness) },
            Op::DrawLine {
                line: Line {
                    points: points
                        .iter()
                        .map(|&(x, y)| LinePoint {
                            p: Point::new(Mm(x), Mm(y)),
                            bezier: false,
                        })
                        .collect(),
                    is_closed: false,
                },
            },
        ]);
    }
}

#[allow(clippy::too_many_arguments, reason = "chart geometry is passed flat")]
fn draw_bbt_chart(
    c: &mut Canvas,
    bbt: &[BbtLog],
    shift: Option<BbtShift>,
    unit: Temperature,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) {
    let mut recent: Vec<&BbtLog> = bbt.iter().collect();
    recent.sort_by_key(|r| r.date);
    if recent.len() > 45 {
        recent = recent.split_off(recent.len() - 45);
    }
    if recent.is_empty() {
        return;
    }

    let temps: Vec<f64> = recent.iter().map(|r| to_unit(r.celsius, unit)).collect();
    let mut min_t = temps.iter().copied().fold(f64::INFINITY, f64::min);
    let mut max_t = temps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if let Some(s) = shift {
        let cover = to_unit(s.cover_line, unit);
        min_t = min_t.min(cover);
        max_t = max_t.max(cover);
    }
    if (max_t - min_t).abs() < 0.4 {
        min_t -= 0.3;
        max_t += 0.3;
    } else {
        min_t -= 0.1;
        max_t += 0.1;
    }

    let plot_x = x + 14.0;
    let plot_w = (width - 16.0).max(20.0);

    // Axes
    c.line(
        (0.55, 0.55, 0.6),
        0.5,
        &[(plot_x, y + height), (plot_x, y), (plot_x + plot_w, y)],
    );

    // Y-axis labels
    c.text(
        format!("{max_t:.1}"),
        7.5,
        Mm(x),
        Mm(y + height - 2.0),
        REGULAR,
    );
    c.text(format!("{min_t:.1}"), 7.5, Mm(x), Mm(y), REGULAR);

    // Date span labels
    if let (Some(first), Some(last)) = (recent.first(), recent.last()) {
        c.text(
            first.date.to_string(),
            7.5,
            Mm(plot_x),
            Mm(y - 4.0),
            REGULAR,
        );
        if last.date != first.date {
            c.text(
                last.date.to_string(),
                7.5,
                Mm(plot_x + plot_w - 18.0),
                Mm(y - 4.0),
                REGULAR,
            );
        }
    }

    let map_y = |t: f64| -> f32 {
        let ratio = ((t - min_t) / (max_t - min_t)).clamp(0.0, 1.0) as f32;
        y + ratio * height
    };

    // Cover line
    if let Some(s) = shift {
        let cy = map_y(to_unit(s.cover_line, unit));
        c.line(
            (0.84, 0.25, 0.50),
            0.7,
            &[(plot_x, cy), (plot_x + plot_w, cy)],
        );
    }

    // Temperature series
    let n = recent.len();
    let points: Vec<(f32, f32)> = recent
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let px = if n == 1 {
                plot_x + plot_w / 2.0
            } else {
                plot_x + (i as f32 / (n - 1) as f32) * plot_w
            };
            let py = map_y(to_unit(r.celsius, unit));
            (px, py)
        })
        .collect();

    if points.len() >= 2 {
        c.line((0.15, 0.15, 0.20), 0.9, &points);
    }
}

fn top_symptoms(logs: &[DayLog], limit: usize) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for log in logs {
        for sym in &log.data.symptoms {
            *counts.entry(sym.clone()).or_insert(0) += 1;
        }
    }
    let mut list: Vec<(String, usize)> = counts.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.truncate(limit);
    list
}

fn humanize_key(key: &str) -> String {
    key.replace('_', " ")
}

fn mode_label(mode: LifeStage) -> &'static str {
    match mode {
        LifeStage::Period => "Period tracking",
        LifeStage::Ttc => "Trying to conceive",
        LifeStage::Pregnancy => "Pregnancy",
        LifeStage::Perimenopause => "Perimenopause",
    }
}

fn to_unit(celsius: f64, unit: Temperature) -> f64 {
    match unit {
        Temperature::C => celsius,
        Temperature::F => celsius * 9.0 / 5.0 + 32.0,
    }
}

fn format_temp(celsius: f64, unit: Temperature) -> String {
    match unit {
        Temperature::C => format!("{celsius:.2} C"),
        Temperature::F => format!("{:.2} F", to_unit(celsius, unit)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{DayData, ExcludeReason, Flow};
    use cycle_engine::{Input, Period, detect_bbt_shift, insights};

    #[test]
    fn renders_valid_pdf_offline_with_history_symptoms_and_bbt() {
        let cycles = vec![
            Cycle {
                id: "c1".into(),
                start: NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
                end: Some(NaiveDate::from_ymd_opt(2026, 9, 5).unwrap()),
                excluded: false,
                exclude_reason: None,
                keep_outlier: false,
                version: 1,
            },
            Cycle {
                id: "c2".into(),
                start: NaiveDate::from_ymd_opt(2026, 9, 29).unwrap(),
                end: Some(NaiveDate::from_ymd_opt(2026, 10, 3).unwrap()),
                excluded: true,
                exclude_reason: Some(ExcludeReason::Illness),
                keep_outlier: false,
                version: 1,
            },
        ];
        let logs = vec![DayLog {
            date: NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            flow: Some(Flow::Medium),
            data: DayData {
                symptoms: vec!["cramps".into(), "fatigue".into()],
                ..Default::default()
            },
            version: 1,
        }];
        let bbt: Vec<BbtLog> = (0..10)
            .map(|i| BbtLog {
                date: NaiveDate::from_ymd_opt(2026, 10, 1 + i).unwrap(),
                celsius: if i < 6 { 36.25 } else { 36.65 },
                time: Some("07:00".into()),
                disturbed: false,
                version: 1,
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
                .map(|b| cycle_engine::BbtReading {
                    date: b.date,
                    celsius: b.celsius,
                    disturbed: b.disturbed,
                })
                .collect(),
            lh_positive: vec![],
            stages: vec![],
            luteal_override: None,
            typical_length: Some(28),
        };
        let ins = insights(&engine_input);
        let shift = detect_bbt_shift(&engine_input.bbt);

        let bytes = render(&DoctorReport {
            generated_on: NaiveDate::from_ymd_opt(2026, 12, 18).unwrap(),
            mode: LifeStage::Period,
            temperature_unit: Temperature::C,
            insights: &ins,
            cycles: &cycles,
            logs: &logs,
            bbt: &bbt,
            bbt_shift: shift,
        })
        .unwrap();

        assert!(
            bytes.starts_with(b"%PDF-"),
            "output must be a valid PDF header"
        );
        assert!(bytes.len() > 1000, "PDF should contain rendered content");
    }
}
