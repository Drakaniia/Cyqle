//! Period tracker API (spec §7). Runs as a `workers-rs` Worker; everything except `entry` also
//! builds on the host so tests run against a real Postgres in CI.

pub mod auth;
pub mod crypto;
pub mod db;
pub mod error;
pub mod me;
pub mod telemetry;

#[cfg(target_arch = "wasm32")]
mod entry;
