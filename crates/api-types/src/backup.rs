//! Portable tracking data. Auth, profile, sync cursors and device preferences stay local.
use crate::{
    BbtLog, Cycle, DayLog, LifeStage, LifeStageEntry, Pregnancy, PregnancyOutcome, TestLog, Units,
};
use jiff::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_BACKUP_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackingBackup {
    pub created_at: Timestamp,
    pub units: Units,
    pub typical_cycle_length: Option<i32>,
    pub luteal_length: Option<i32>,
    pub cycles: Vec<Cycle>,
    pub logs: Vec<DayLog>,
    pub bbt: Vec<BbtLog>,
    pub tests: Vec<TestLog>,
    pub life_stages: Vec<LifeStageEntry>,
    pub pregnancies: Vec<Pregnancy>,
}

impl TrackingBackup {
    pub fn mode(&self, today: Date) -> LifeStage {
        self.life_stages
            .iter()
            .filter(|s| s.started_on <= today)
            .max_by_key(|s| s.started_on)
            .map_or(LifeStage::Period, |s| s.mode)
    }

    /// Check collisions before any destructive operation, including SQLite's INSERT OR REPLACE.
    pub fn validate(&self, today: Date) -> Result<(), &'static str> {
        let valid_date = |d: Date| d.year() >= 1900 && d <= today;
        if self
            .typical_cycle_length
            .is_some_and(|n| !(18..=60).contains(&n))
            || self.luteal_length.is_some_and(|n| !(10..=16).contains(&n))
        {
            return Err("Invalid cycle settings");
        }
        let mut ids = HashSet::new();
        let mut periods: Vec<_> = self.cycles.iter().collect();
        periods.sort_unstable_by_key(|c| c.start);
        let mut last = None;
        for c in periods {
            let end = c.end.unwrap_or(c.start);
            if !valid_date(c.start)
                || !valid_date(end)
                || end < c.start
                || last.is_some_and(|d| d >= c.start)
                || c.id.is_empty()
                || !ids.insert(&c.id)
            {
                return Err("Invalid or overlapping periods");
            }
            last = Some(end);
        }
        let mut dates = HashSet::new();
        for l in &self.logs {
            let data = &l.data;
            if !valid_date(l.date)
                || !dates.insert(l.date)
                || data.symptoms.len() > 100
                || data.symptoms.iter().any(|k| {
                    !k.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                        || k.len() > 64
                        || !k
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                })
                || data.tags.len() > 30
                || data
                    .tags
                    .iter()
                    .any(|tag| tag.trim().is_empty() || tag.chars().count() > 40)
                || data.note.as_ref().is_some_and(|n| n.chars().count() > 2000)
            {
                return Err("Invalid daily log");
            }
        }
        dates.clear();
        for b in &self.bbt {
            if !valid_date(b.date)
                || !dates.insert(b.date)
                || !(34.0..=42.0).contains(&b.celsius)
                || b.time.as_ref().is_some_and(|t| !valid_time(t))
            {
                return Err("Invalid temperature log");
            }
        }
        let mut tests = HashSet::new();
        for t in &self.tests {
            if !valid_date(t.date)
                || !tests.insert((t.date, t.kind.as_str()))
                || !t.result.valid_for(t.kind)
            {
                return Err("Invalid test log");
            }
        }
        ids.clear();
        for s in &self.life_stages {
            if s.id.is_empty()
                || !ids.insert(&s.id)
                || !valid_date(s.started_on)
                || s.ended_on
                    .is_some_and(|end| end < s.started_on || !valid_date(end))
            {
                return Err("Invalid life stage");
            }
        }
        let mut pregnancies = HashSet::new();
        let mut ongoing = false;
        for p in &self.pregnancies {
            let active = p.outcome == PregnancyOutcome::Ongoing;
            if p.id.is_empty()
                || !pregnancies.insert(&p.id)
                || !valid_date(p.lmp_date)
                || p.life_stage_id.as_ref().is_some_and(|id| !ids.contains(id))
                || p.due_date <= p.lmp_date
                || p.due_date
                    != p.due_override
                        .unwrap_or_else(|| p.lmp_date + jiff::Span::new().days(280))
                || p.ended_on
                    .is_some_and(|end| end < p.lmp_date || !valid_date(end))
                || active != p.ended_on.is_none()
                || (ongoing && active)
            {
                return Err("Invalid pregnancy history");
            }
            ongoing |= active;
        }
        Ok(())
    }
}

fn valid_time(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && b[..2].iter().chain(&b[3..]).all(u8::is_ascii_digit)
        && &b[..2] < b"24"
        && &b[3..] < b"60"
}
