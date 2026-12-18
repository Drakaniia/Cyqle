//! Data rights & session management HTTP calls (roadmap Epic 6.5, spec §3.12, §8.2, §8.4).

use super::{Api, ok, problem, read, url};
use crate::error::Result;
use api_types::{AccountDeleteResponse, ExportResponse, SessionInfo};

impl Api {
    pub async fn list_sessions(&self, token: &str) -> Result<Option<Vec<SessionInfo>>> {
        let Some(resp) = self.send(self.0.get(url("/v1/me/sessions")), token).await? else {
            return Ok(None);
        };
        Ok(Some(read(resp).await?))
    }

    pub async fn revoke_session(&self, token: &str, id: &str) -> Result<Option<()>> {
        let path = format!("/v1/me/sessions/{id}");
        let Some(resp) = self.send(self.0.delete(url(&path)), token).await? else {
            return Ok(None);
        };
        ok(resp).await?;
        Ok(Some(()))
    }

    pub async fn request_export(&self, token: &str) -> Result<Option<ExportResponse>> {
        let Some(resp) = self.send(self.0.post(url("/v1/me/export")), token).await? else {
            return Ok(None);
        };
        Ok(Some(read(resp).await?))
    }

    pub async fn download_export_bytes(&self, token: &str, path: &str) -> Result<Option<Vec<u8>>> {
        let Some(resp) = self.send(self.0.get(url(path)), token).await? else {
            return Ok(None);
        };
        if resp.status().is_success() {
            Ok(Some(resp.bytes().await?.to_vec()))
        } else {
            Err(problem(resp).await)
        }
    }

    pub async fn delete_account(&self, token: &str) -> Result<Option<AccountDeleteResponse>> {
        let Some(resp) = self.send(self.0.delete(url("/v1/me")), token).await? else {
            return Ok(None);
        };
        Ok(Some(read(resp).await?))
    }
}
