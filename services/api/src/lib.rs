//! Period tracker API (spec §7). Runs as a `workers-rs` Worker; `crypto` and `db` also build on
//! the host so tests run against a real Postgres in CI.

pub mod crypto;
pub mod db;

#[cfg(target_arch = "wasm32")]
mod entry;
