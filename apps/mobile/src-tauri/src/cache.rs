//! The encrypted local cache (spec §8.3, §9): SQLCipher, keyed from the Android Keystore.
//! Small settings live in `kv`; the synced health data is in [`tracking`].

mod profile;
mod tracking;

use crate::error::Result;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

pub struct Cache(Connection);

/// Keys of the `kv` table.
pub const REFRESH_TOKEN: &str = "refresh_token";
pub const LIFE_STAGE: &str = "life_stage";
/// The account settings (`Me`) as JSON, from the last sync.
pub const ME: &str = "me";
/// The symptom catalog as JSON, refreshed by version (Epic 3.3).
pub const CATALOG: &str = "catalog";
/// UTC epoch seconds of the most recent successful sync (Epic 7.1).
pub const LAST_SYNCED_AT: &str = "last_synced_at";
/// `"1"` when the user chose to skip sign-in and track locally on this device.
pub const GUEST_MODE: &str = "guest_mode";
/// Google profile picture URL from the last Google sign-in, fetched only on request.
pub const GOOGLE_PICTURE: &str = "google_picture";
pub const DISCREET_NOTIF_KEY: &str = "discreet_notifications";

impl Cache {
    #[cfg(test)]
    pub(crate) fn connection(&self) -> &Connection {
        &self.0
    }

    /// Opens or creates the cache at `path`. A wrong key fails here, not on a later read.
    pub fn open(path: &Path, key: &[u8; 32]) -> Result<Self> {
        let conn = Connection::open(path)?;
        // Raw key form: SQLCipher skips its passphrase KDF.
        conn.pragma_update(None, "key", format!("x'{}'", hex(key)))?;
        conn.execute_batch(
            "create table if not exists kv (key text primary key, value text not null);",
        )?;
        conn.execute_batch(tracking::SCHEMA)?;
        Ok(Self(conn))
    }

    pub fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row("select value from kv where key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        self.0.execute(
            "insert into kv (key, value) values (?1, ?2) \
             on conflict (key) do update set value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn save_guest_reminders(
        &self,
        items: Vec<api_types::ReminderPutItem>,
        discreet: bool,
    ) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        tx.execute("delete from reminders", [])?;
        for item in items {
            let rule = api_types::Reminder {
                id: format!("guest-{}", item.kind.as_str()),
                kind: item.kind,
                schedule: item.schedule,
                enabled: item.enabled,
                discreet_text: item.discreet_text,
                label: item.label,
                version: 1,
            };
            let json = serde_json::to_string(&rule).map_err(crate::error::Error::internal)?;
            tx.execute(
                "insert into reminders (id, kind, json) values (?1, ?2, ?3)",
                params![rule.id, rule.kind.as_str(), json],
            )?;
        }
        self.set(DISCREET_NOTIF_KEY, &discreet.to_string())?;
        tx.commit()?;
        Ok(())
    }

    pub fn remove(&self, key: &str) -> Result<()> {
        self.0.execute("delete from kv where key = ?1", [key])?;
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_rejects_the_wrong_key() {
        let dir = std::env::temp_dir().join(format!("cyqle-cache-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let _ = std::fs::remove_file(&path);

        let cache = Cache::open(&path, &[7; 32]).unwrap();
        cache.set(REFRESH_TOKEN, "a").unwrap();
        cache.set(REFRESH_TOKEN, "b").unwrap();
        assert_eq!(cache.get(REFRESH_TOKEN).unwrap().as_deref(), Some("b"));
        cache.remove(REFRESH_TOKEN).unwrap();
        assert_eq!(cache.get(REFRESH_TOKEN).unwrap(), None);
        drop(cache);

        assert!(Cache::open(&path, &[8; 32]).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
