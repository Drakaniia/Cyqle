//! Period tracker API (spec §7). Runs as a `workers-rs` Worker; everything except `entry` also
//! builds on the host so tests run against a real Postgres in CI.

pub mod auth;
pub mod backup;
pub mod bbt;
pub mod catalog;
pub mod crypto;
pub mod cycles;
pub mod data_rights;
pub mod db;
pub mod devices;
pub mod email;
pub mod error;
pub mod fertility_tests;
pub mod key_rotation;
pub mod life_stages;
pub mod logs;
pub mod me;
pub mod predictions;
pub mod pregnancy;
pub mod reminders;
pub mod sharing;
pub mod snapshot;
pub mod telemetry;
pub mod write;

#[cfg(target_arch = "wasm32")]
mod entry;
#[cfg(target_arch = "wasm32")]
mod routes;
