//! Tracking endpoints: snapshot, catalog, cycles, day logs and account settings (Epics 3.1 to
//! 3.5). Each authed call returns `None` when the token was refused.

use super::{Api, ok, read};
use crate::error::{Error, Result};
use api_types::{
    BbtLog, BbtLogPut, Cycle, CycleCreate, CyclePatch, DayLog, DayLogConflict, DayLogPut,
    DeviceInfo, DeviceRegister, LifeStageCreate, LifeStageEntry, Me, MePatch, Pregnancy,
    PregnancyCreate, PregnancyPatch, Reminder, RemindersPut, Snapshot, SymptomCatalog, TestLog,
    TestLogPut, TestType,
};
use jiff::civil::Date;
use reqwest::{Response, StatusCode};

impl Api {
    pub async fn replace_tracking(
        &self,
        token: &str,
        data: &api_types::TrackingBackup,
    ) -> Result<Option<()>> {
        let req = self.0.put(super::url("/v1/tracking-backup")).json(data);
        match self.send(req, token).await? {
            Some(resp) => ok(resp).await.map(Some),
            None => Ok(None),
        }
    }

    pub async fn snapshot(&self, token: &str, since: i64) -> Result<Option<Snapshot>> {
        let req = self
            .0
            .get(self.scoped_url(&format!("/v1/snapshot?since={since}")));
        read_some(self.send(req, token).await?).await
    }

    /// `None` when `known` is still the current version (304). The catalog is public.
    pub async fn catalog(&self, known: Option<i32>) -> Result<Option<SymptomCatalog>> {
        let path = match known {
            Some(v) => format!("/v1/catalog/symptoms?version={v}"),
            None => "/v1/catalog/symptoms".into(),
        };
        let resp = self.0.get(super::url(&path)).send().await?;
        if resp.status() == StatusCode::NOT_MODIFIED {
            return Ok(None);
        }
        read(resp).await.map(Some)
    }

    pub async fn patch_me(&self, token: &str, version: i32, body: &MePatch) -> Result<Option<Me>> {
        let req = self
            .0
            .patch(self.scoped_url("/v1/me"))
            .header("if-match", format!("\"{version}\""))
            .json(body);
        read_some(self.send(req, token).await?).await
    }

    pub async fn create_cycle(&self, token: &str, body: &CycleCreate) -> Result<Option<Cycle>> {
        let req = self.0.post(self.scoped_url("/v1/cycles")).json(body);
        read_some(self.send(req, token).await?).await
    }

    pub async fn patch_cycle(
        &self,
        token: &str,
        id: &str,
        version: i32,
        body: &CyclePatch,
    ) -> Result<Option<Cycle>> {
        let req = self
            .0
            .patch(self.scoped_url(&format!("/v1/cycles/{id}")))
            .header("if-match", format!("\"{version}\""))
            .json(body);
        read_some(self.send(req, token).await?).await
    }

    pub async fn delete_cycle(&self, token: &str, id: &str, version: i32) -> Result<Option<()>> {
        let req = self
            .0
            .delete(self.scoped_url(&format!("/v1/cycles/{id}")))
            .header("if-match", format!("\"{version}\""));
        match self.send(req, token).await? {
            Some(resp) => ok(resp).await.map(Some),
            None => Ok(None),
        }
    }

    /// `version` 0 means "no log for this day yet". A 409 is `Error::Conflict` with the server's
    /// copy, for the keep-mine-or-theirs prompt.
    pub async fn put_log(
        &self,
        token: &str,
        date: Date,
        version: i32,
        body: &DayLogPut,
    ) -> Result<Option<DayLog>> {
        let req = self
            .0
            .put(self.scoped_url(&format!("/v1/logs/{date}")))
            .header("if-match", format!("\"{version}\""))
            .json(body);
        match self.send(req, token).await? {
            Some(resp) => log_reply(resp).await.map(Some),
            None => Ok(None),
        }
    }

    pub async fn delete_log(&self, token: &str, date: Date, version: i32) -> Result<Option<()>> {
        let req = self
            .0
            .delete(self.scoped_url(&format!("/v1/logs/{date}")))
            .header("if-match", format!("\"{version}\""));
        match self.send(req, token).await? {
            Some(resp) if resp.status() == StatusCode::CONFLICT => Err(conflict(resp).await),
            Some(resp) => ok(resp).await.map(Some),
            None => Ok(None),
        }
    }

    pub async fn put_bbt(
        &self,
        token: &str,
        date: Date,
        version: i32,
        body: &BbtLogPut,
    ) -> Result<Option<BbtLog>> {
        let req = self
            .0
            .put(self.scoped_url(&format!("/v1/bbt/{date}")))
            .header("if-match", format!("\"{version}\""))
            .json(body);
        read_some(self.send(req, token).await?).await
    }

    pub async fn delete_bbt(&self, token: &str, date: Date, version: i32) -> Result<Option<()>> {
        let req = self
            .0
            .delete(self.scoped_url(&format!("/v1/bbt/{date}")))
            .header("if-match", format!("\"{version}\""));
        match self.send(req, token).await? {
            Some(resp) => ok(resp).await.map(Some),
            None => Ok(None),
        }
    }

    pub async fn put_test(
        &self,
        token: &str,
        date: Date,
        version: i32,
        body: &TestLogPut,
    ) -> Result<Option<TestLog>> {
        let req = self
            .0
            .put(self.scoped_url(&format!("/v1/tests/{date}")))
            .header("if-match", format!("\"{version}\""))
            .json(body);
        read_some(self.send(req, token).await?).await
    }

    pub async fn delete_test(
        &self,
        token: &str,
        date: Date,
        kind: TestType,
        version: i32,
    ) -> Result<Option<()>> {
        let req = self
            .0
            .delete(self.scoped_url(&format!("/v1/tests/{date}/{}", kind.as_str())))
            .header("if-match", format!("\"{version}\""));
        match self.send(req, token).await? {
            Some(resp) => ok(resp).await.map(Some),
            None => Ok(None),
        }
    }

    pub async fn create_life_stage(
        &self,
        token: &str,
        body: &LifeStageCreate,
    ) -> Result<Option<LifeStageEntry>> {
        let req = self.0.post(self.scoped_url("/v1/life-stages")).json(body);
        read_some(self.send(req, token).await?).await
    }

    pub async fn create_pregnancy(
        &self,
        token: &str,
        body: &PregnancyCreate,
    ) -> Result<Option<Pregnancy>> {
        let req = self.0.post(self.scoped_url("/v1/pregnancy")).json(body);
        read_some(self.send(req, token).await?).await
    }

    pub async fn patch_pregnancy(
        &self,
        token: &str,
        id: &str,
        version: i32,
        body: &PregnancyPatch,
    ) -> Result<Option<Pregnancy>> {
        let req = self
            .0
            .patch(self.scoped_url(&format!("/v1/pregnancy/{id}")))
            .header("if-match", format!("\"{version}\""))
            .json(body);
        read_some(self.send(req, token).await?).await
    }

    pub async fn put_reminders(
        &self,
        token: &str,
        body: &RemindersPut,
    ) -> Result<Option<Vec<Reminder>>> {
        let req = self.0.put(self.scoped_url("/v1/reminders")).json(body);
        read_some(self.send(req, token).await?).await
    }

    pub async fn register_device(
        &self,
        token: &str,
        body: &DeviceRegister,
    ) -> Result<Option<DeviceInfo>> {
        let req = self.0.post(super::url("/v1/devices")).json(body);
        read_some(self.send(req, token).await?).await
    }
}

async fn read_some<T: serde::de::DeserializeOwned>(resp: Option<Response>) -> Result<Option<T>> {
    match resp {
        Some(resp) => read(resp).await.map(Some),
        None => Ok(None),
    }
}

async fn log_reply(resp: Response) -> Result<DayLog> {
    if resp.status() == StatusCode::CONFLICT {
        return Err(conflict(resp).await);
    }
    read(resp).await
}

async fn conflict(resp: Response) -> Error {
    match resp.json::<DayLogConflict>().await {
        Ok(c) => Error::Conflict(c.current.map(Box::new)),
        Err(e) => Error::internal(format!("conflict body: {e}")),
    }
}
