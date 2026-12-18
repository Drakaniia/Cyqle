//! Data rights types: account JSON export and deletion (roadmap Epic 6.5, spec §3.12, §8.4).

use crate::{BbtLog, Cycle, DayLog, LifeStageEntry, Me, Pregnancy, Reminder, SharesList, TestLog};
use serde::{Deserialize, Serialize};

/// Full JSON export of a user's account and health data (`POST /v1/me/export`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AccountExportBundle {
    pub exported_at: i64,
    pub me: Me,
    pub cycles: Vec<Cycle>,
    pub day_logs: Vec<DayLog>,
    pub bbt_logs: Vec<BbtLog>,
    pub test_logs: Vec<TestLog>,
    pub life_stages: Vec<LifeStageEntry>,
    pub pregnancies: Vec<Pregnancy>,
    pub reminders: Vec<Reminder>,
    pub shares: SharesList,
}

/// How the export bundle is delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ExportStorage {
    /// Encrypted in R2 with a short TTL; download via `download_path`.
    R2,
    /// Inline JSON fallback when R2 is not bound in this environment.
    Inline,
}

/// `POST /v1/me/export`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ExportResponse {
    pub export_id: String,
    pub expires_at: i64,
    pub storage: ExportStorage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle: Option<AccountExportBundle>,
}

/// `DELETE /v1/me`: immediate soft-lock, hard-delete after 30 days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AccountDeleteResponse {
    pub deleted_at: i64,
    pub purge_after: i64,
}
