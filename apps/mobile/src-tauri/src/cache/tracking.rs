//! Synced health data in the cache (Epic 3.5, spec §9): cycles and day logs as the API's JSON,
//! plus the snapshot cursor. Every screen reads from here, so the app works offline.

use super::Cache;
use crate::error::{Error, Result};
use api_types::{
    BbtLog, Cycle, DayLog, LifeStageEntry, Pregnancy, Reminder, Snapshot, TestLog, TestType,
};
use jiff::civil::Date;
use rusqlite::{OptionalExtension, params};

/// `kv` key of the last applied snapshot `rev`.
const SYNC_REV: &str = "sync_rev";

pub(super) const SCHEMA: &str = "
    create table if not exists cycles (id text primary key, start text not null, json text not null);
    create table if not exists day_logs (date text primary key, json text not null);
    create table if not exists bbt_logs (date text primary key, json text not null);
    create table if not exists test_logs (
        date text not null,
        kind text not null,
        json text not null,
        primary key (date, kind)
    );
    create table if not exists life_stages (
        id text primary key,
        started_on text not null,
        json text not null
    );
    create table if not exists pregnancies (
        id text primary key,
        lmp_date text not null,
        json text not null
    );
    create table if not exists reminders (
        id text primary key,
        kind text not null,
        json text not null
    );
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
        Self::apply_page(&tx, since, snap)?;
        tx.commit()?;
        Ok(())
    }

    fn apply_page(tx: &rusqlite::Transaction<'_>, since: i64, snap: &Snapshot) -> Result<()> {
        if since == 0 {
            tx.execute_batch(
                "delete from cycles; delete from day_logs; delete from bbt_logs; \
                 delete from test_logs; delete from life_stages; delete from pregnancies; \
                 delete from reminders;",
            )?;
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
        for b in &snap.bbt {
            tx.execute(
                "insert or replace into bbt_logs (date, json) values (?1, ?2)",
                params![b.date.to_string(), to_json(b)?],
            )?;
        }
        for date in &snap.deleted_bbt {
            tx.execute("delete from bbt_logs where date = ?1", [date.to_string()])?;
        }
        for t in &snap.tests {
            tx.execute(
                "insert or replace into test_logs (date, kind, json) values (?1, ?2, ?3)",
                params![t.date.to_string(), t.kind.as_str(), to_json(t)?],
            )?;
        }
        for dt in &snap.deleted_tests {
            tx.execute(
                "delete from test_logs where date = ?1 and kind = ?2",
                params![dt.date.to_string(), dt.kind.as_str()],
            )?;
        }
        for s in &snap.life_stages {
            tx.execute(
                "insert or replace into life_stages (id, started_on, json) values (?1, ?2, ?3)",
                params![s.id, s.started_on.to_string(), to_json(s)?],
            )?;
        }
        for id in &snap.deleted_life_stages {
            tx.execute("delete from life_stages where id = ?1", [id])?;
        }
        for p in &snap.pregnancies {
            tx.execute(
                "insert or replace into pregnancies (id, lmp_date, json) values (?1, ?2, ?3)",
                params![p.id, p.lmp_date.to_string(), to_json(p)?],
            )?;
        }
        for id in &snap.deleted_pregnancies {
            tx.execute("delete from pregnancies where id = ?1", [id])?;
        }
        for r in &snap.reminders {
            tx.execute(
                "insert or replace into reminders (id, kind, json) values (?1, ?2, ?3)",
                params![r.id, r.kind.as_str(), to_json(r)?],
            )?;
        }
        for id in &snap.deleted_reminders {
            tx.execute("delete from reminders where id = ?1", [id])?;
        }
        tx.execute(
            "insert or replace into kv (key, value) values (?1, ?2)",
            params![SYNC_REV, snap.rev.to_string()],
        )?;
        Ok(())
    }

    pub fn restore_guest(&self, data: api_types::TrackingBackup) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        if self.get(super::GUEST_MODE)?.is_none() || self.get(super::REFRESH_TOKEN)?.is_some() {
            return Err(Error::SignedOut);
        }
        let today = crate::commands::settings::today(Some(&self.guest_me()?));
        data.validate(today)
            .map_err(|message| Error::Api(message.into()))?;
        self.patch_guest_me(&api_types::MePatch {
            units: Some(data.units),
            typical_cycle_length: Some(data.typical_cycle_length),
            luteal_length: Some(data.luteal_length),
            ..Default::default()
        })?;
        self.set(super::LIFE_STAGE, &to_json(&data.mode(today))?)?;
        let snap = Snapshot {
            cycles: data.cycles,
            logs: data.logs,
            bbt: data.bbt,
            tests: data.tests,
            life_stages: data.life_stages,
            pregnancies: data.pregnancies,
            reminders: self.reminders()?,
            ..Default::default()
        };
        Self::apply_page(&tx, 0, &snap)?;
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

    /// All cached BBT logs, oldest first.
    pub fn bbt_logs(&self) -> Result<Vec<BbtLog>> {
        self.read_all("select json from bbt_logs order by date")
    }

    /// All cached LH and pregnancy test logs, oldest first.
    pub fn test_logs(&self) -> Result<Vec<TestLog>> {
        self.read_all("select json from test_logs order by date, kind")
    }

    /// All cached life-stage entries, oldest first.
    pub fn life_stages(&self) -> Result<Vec<LifeStageEntry>> {
        self.read_all("select json from life_stages order by started_on, id")
    }

    /// All cached pregnancy records, newest first.
    pub fn pregnancies(&self) -> Result<Vec<Pregnancy>> {
        self.read_all("select json from pregnancies order by lmp_date desc, id desc")
    }

    /// All cached reminder rules.
    pub fn reminders(&self) -> Result<Vec<Reminder>> {
        self.read_all("select json from reminders order by kind, id")
    }

    /// True when any life stage, pregnancy, cycle, day log, BBT log or test log is cached.
    pub fn has_tracking_data(&self) -> Result<bool> {
        let has: bool = self.0.query_row(
            "select exists(select 1 from life_stages) \
             or exists(select 1 from pregnancies) \
             or exists(select 1 from cycles) \
             or exists(select 1 from day_logs) \
             or exists(select 1 from bbt_logs) \
             or exists(select 1 from test_logs)",
            [],
            |r| r.get(0),
        )?;
        Ok(has)
    }

    pub fn upsert_cycle(&self, c: &Cycle) -> Result<()> {
        self.0.execute(
            "insert or replace into cycles (id, start, json) values (?1, ?2, ?3)",
            params![c.id, c.start.to_string(), to_json(c)?],
        )?;
        Ok(())
    }

    pub fn cycle_by_id(&self, id: &str) -> Result<Option<Cycle>> {
        self.read_one("select json from cycles where id = ?1", [id])
    }

    pub fn delete_cycle_local(&self, id: &str) -> Result<()> {
        self.0.execute("delete from cycles where id = ?1", [id])?;
        Ok(())
    }

    pub fn upsert_day_log(&self, log: &DayLog) -> Result<()> {
        self.0.execute(
            "insert or replace into day_logs (date, json) values (?1, ?2)",
            params![log.date.to_string(), to_json(log)?],
        )?;
        Ok(())
    }

    pub fn delete_day_log_local(&self, date: Date) -> Result<()> {
        self.0
            .execute("delete from day_logs where date = ?1", [date.to_string()])?;
        Ok(())
    }

    pub fn upsert_bbt_log(&self, bbt: &BbtLog) -> Result<()> {
        self.0.execute(
            "insert or replace into bbt_logs (date, json) values (?1, ?2)",
            params![bbt.date.to_string(), to_json(bbt)?],
        )?;
        Ok(())
    }

    pub fn delete_bbt_log_local(&self, date: Date) -> Result<()> {
        self.0
            .execute("delete from bbt_logs where date = ?1", [date.to_string()])?;
        Ok(())
    }

    pub fn upsert_test_log(&self, test: &TestLog) -> Result<()> {
        self.0.execute(
            "insert or replace into test_logs (date, kind, json) values (?1, ?2, ?3)",
            params![test.date.to_string(), test.kind.as_str(), to_json(test)?],
        )?;
        Ok(())
    }

    pub fn delete_test_log_local(&self, date: Date, kind: TestType) -> Result<()> {
        self.0.execute(
            "delete from test_logs where date = ?1 and kind = ?2",
            params![date.to_string(), kind.as_str()],
        )?;
        Ok(())
    }

    pub fn upsert_life_stage(&self, entry: &LifeStageEntry) -> Result<()> {
        self.0.execute(
            "insert or replace into life_stages (id, started_on, json) values (?1, ?2, ?3)",
            params![entry.id, entry.started_on.to_string(), to_json(entry)?],
        )?;
        Ok(())
    }

    pub fn upsert_pregnancy(&self, p: &Pregnancy) -> Result<()> {
        self.0.execute(
            "insert or replace into pregnancies (id, lmp_date, json) values (?1, ?2, ?3)",
            params![p.id, p.lmp_date.to_string(), to_json(p)?],
        )?;
        Ok(())
    }

    pub fn pregnancy_by_id(&self, id: &str) -> Result<Option<Pregnancy>> {
        self.read_one("select json from pregnancies where id = ?1", [id])
    }

    fn read_one<T: serde::de::DeserializeOwned, P: rusqlite::Params>(
        &self,
        sql: &str,
        params: P,
    ) -> Result<Option<T>> {
        self.0
            .query_row(sql, params, |r| r.get::<_, String>(0))
            .optional()?
            .map(|json| serde_json::from_str(&json).map_err(Error::internal))
            .transpose()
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
    use jiff::civil::Date;

    fn d(s: &str) -> Date {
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
        assert!(!cache.has_tracking_data().unwrap());

        let bbt_entry = api_types::BbtLog {
            date: d("2026-01-12"),
            celsius: 36.65,
            time: Some("06:45".into()),
            disturbed: false,
            version: 1,
        };
        let test_entry = api_types::TestLog {
            date: d("2026-01-13"),
            kind: api_types::TestType::Lh,
            result: api_types::TestResult::Peak,
            version: 1,
        };
        let page = Snapshot {
            cycles: vec![cycle("b", "2026-02-01"), cycle("a", "2026-01-01")],
            logs: vec![log("2026-01-02"), log("2026-01-03")],
            bbt: vec![bbt_entry.clone()],
            tests: vec![test_entry.clone()],
            rev: 10,
            more: true,
            ..Snapshot::default()
        };
        cache.apply(0, &page).unwrap();
        assert!(cache.has_tracking_data().unwrap());
        assert_eq!(cache.sync_rev().unwrap(), 10);
        let ids: Vec<_> = cache.cycles().unwrap().into_iter().map(|c| c.id).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(cache.bbt_logs().unwrap(), vec![bbt_entry]);
        assert_eq!(cache.test_logs().unwrap(), vec![test_entry]);

        let delta = Snapshot {
            deleted_cycles: vec!["a".into()],
            deleted_logs: vec![d("2026-01-02")],
            deleted_bbt: vec![d("2026-01-12")],
            deleted_tests: vec![api_types::DeletedTest {
                date: d("2026-01-13"),
                kind: api_types::TestType::Lh,
            }],
            rev: 12,
            ..Snapshot::default()
        };
        cache.apply(10, &delta).unwrap();
        assert_eq!(cache.cycles().unwrap().len(), 1);
        assert_eq!(cache.day_logs().unwrap(), vec![log("2026-01-03")]);
        assert!(cache.bbt_logs().unwrap().is_empty());
        assert!(cache.test_logs().unwrap().is_empty());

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
