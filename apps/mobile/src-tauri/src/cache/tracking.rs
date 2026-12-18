//! Synced health data in the cache (Epic 3.5, spec §9): cycles and day logs as the API's JSON,
//! plus the snapshot cursor. Every screen reads from here, so the app works offline.

use super::Cache;
use crate::error::{Error, Result};
use api_types::{Cycle, DayLog, Snapshot};
use rusqlite::params;

/// `kv` key of the last applied snapshot `rev`.
const SYNC_REV: &str = "sync_rev";

pub(super) const SCHEMA: &str = "
    create table if not exists cycles (id text primary key, start text not null, json text not null);
    create table if not exists day_logs (date text primary key, json text not null);
";

impl Cache {
    /// The `since` for the next snapshot; 0 before the first sync.
    pub fn sync_rev(&self) -> Result<i64> {
        Ok(self
            .get(SYNC_REV)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0))
    }

    /// Applies one snapshot page and its cursor atomically. A full read (`since` 0) replaces
    /// whatever was cached.
    pub fn apply(&self, since: i64, snap: &Snapshot) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        if since == 0 {
            tx.execute_batch("delete from cycles; delete from day_logs;")?;
        }
        for c in &snap.cycles {
            tx.execute(
                "insert or replace into cycles (id, start, json) values (?1, ?2, ?3)",
                params![c.id, c.start.to_string(), to_json(c)?],
            )?;
        }
        for id in &snap.deleted_cycles {
            tx.execute("delete from cycles where id = ?1", [id])?;
        }
        for log in &snap.logs {
            tx.execute(
                "insert or replace into day_logs (date, json) values (?1, ?2)",
                params![log.date.to_string(), to_json(log)?],
            )?;
        }
        for date in &snap.deleted_logs {
            tx.execute("delete from day_logs where date = ?1", [date.to_string()])?;
        }
        tx.execute(
            "insert or replace into kv (key, value) values (?1, ?2)",
            params![SYNC_REV, snap.rev.to_string()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// All cached periods, oldest first.
    pub fn cycles(&self) -> Result<Vec<Cycle>> {
        self.read_all("select json from cycles order by start")
    }

    /// All cached day logs, oldest first.
    pub fn day_logs(&self) -> Result<Vec<DayLog>> {
        self.read_all("select json from day_logs order by date")
    }

    fn read_all<T: serde::de::DeserializeOwned>(&self, sql: &str) -> Result<Vec<T>> {
        let mut stmt = self.0.prepare(sql)?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        rows.map(|json| serde_json::from_str(&json?).map_err(Error::internal))
            .collect()
    }
}

fn to_json<T: serde::Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(Error::internal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::DayData;
    use chrono::NaiveDate;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn cycle(id: &str, start: &str) -> Cycle {
        Cycle {
            id: id.into(),
            start: d(start),
            end: None,
            excluded: false,
            exclude_reason: None,
            keep_outlier: false,
            version: 1,
        }
    }

    fn log(date: &str) -> DayLog {
        DayLog {
            date: d(date),
            flow: None,
            data: DayData::default(),
            version: 1,
        }
    }

    #[test]
    fn applies_pages_tombstones_and_full_reads() {
        let dir = std::env::temp_dir().join(format!("cyqle-sync-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let _ = std::fs::remove_file(&path);
        let cache = Cache::open(&path, &[7; 32]).unwrap();
        assert_eq!(cache.sync_rev().unwrap(), 0);

        let page = Snapshot {
            cycles: vec![cycle("b", "2026-02-01"), cycle("a", "2026-01-01")],
            logs: vec![log("2026-01-02"), log("2026-01-03")],
            rev: 10,
            more: true,
            ..Snapshot::default()
        };
        cache.apply(0, &page).unwrap();
        assert_eq!(cache.sync_rev().unwrap(), 10);
        let ids: Vec<_> = cache.cycles().unwrap().into_iter().map(|c| c.id).collect();
        assert_eq!(ids, ["a", "b"]);

        let delta = Snapshot {
            deleted_cycles: vec!["a".into()],
            deleted_logs: vec![d("2026-01-02")],
            rev: 12,
            ..Snapshot::default()
        };
        cache.apply(10, &delta).unwrap();
        assert_eq!(cache.cycles().unwrap().len(), 1);
        assert_eq!(cache.day_logs().unwrap(), vec![log("2026-01-03")]);

        // A full read starts over.
        let full = Snapshot {
            cycles: vec![cycle("c", "2026-03-01")],
            rev: 20,
            ..Snapshot::default()
        };
        cache.apply(0, &full).unwrap();
        assert_eq!(cache.cycles().unwrap(), vec![cycle("c", "2026-03-01")]);
        assert!(cache.day_logs().unwrap().is_empty());
        drop(cache);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
