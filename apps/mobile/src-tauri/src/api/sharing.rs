//! Partner sharing HTTP calls (roadmap Epic 6.1, spec §3.11, §7).

use super::{Api, ok, read, url};
use crate::error::Result;
use api_types::{
    PartnerSummary, ShareGrant, ShareGrantPatch, ShareInviteCreate, ShareInviteResponse,
    ShareRedeemRequest, SharesList,
};

impl Api {
    pub async fn share_action(
        &self,
        token: &str,
        body: &api_types::ShareAction,
    ) -> Result<Option<()>> {
        let Some(resp) = self
            .send(self.0.post(url("/v1/shares/activity")).json(body), token)
            .await?
        else {
            return Ok(None);
        };
        ok(resp).await?;
        Ok(Some(()))
    }

    pub async fn list_shares(&self, token: &str) -> Result<Option<SharesList>> {
        let Some(resp) = self.send(self.0.get(url("/v1/shares")), token).await? else {
            return Ok(None);
        };
        Ok(Some(read(resp).await?))
    }

    pub async fn create_share_invite(
        &self,
        token: &str,
        body: &ShareInviteCreate,
    ) -> Result<Option<ShareInviteResponse>> {
        let Some(resp) = self
            .send(self.0.post(url("/v1/shares/invites")).json(body), token)
            .await?
        else {
            return Ok(None);
        };
        Ok(Some(read(resp).await?))
    }

    pub async fn redeem_share_invite(
        &self,
        token: &str,
        body: &ShareRedeemRequest,
    ) -> Result<Option<ShareGrant>> {
        let Some(resp) = self
            .send(self.0.post(url("/v1/shares/redeem")).json(body), token)
            .await?
        else {
            return Ok(None);
        };
        Ok(Some(read(resp).await?))
    }

    pub async fn patch_share_grant(
        &self,
        token: &str,
        id: &str,
        body: &ShareGrantPatch,
    ) -> Result<Option<ShareGrant>> {
        let path = format!("/v1/shares/{id}");
        let Some(resp) = self
            .send(self.0.patch(url(&path)).json(body), token)
            .await?
        else {
            return Ok(None);
        };
        Ok(Some(read(resp).await?))
    }

    pub async fn revoke_share_grant(&self, token: &str, id: &str) -> Result<Option<()>> {
        let path = format!("/v1/shares/{id}");
        let Some(resp) = self.send(self.0.delete(url(&path)), token).await? else {
            return Ok(None);
        };
        ok(resp).await?;
        Ok(Some(()))
    }

    pub async fn partner_summary(
        &self,
        token: &str,
        owner_id: &str,
    ) -> Result<Option<PartnerSummary>> {
        let path = format!("/v1/partner/{owner_id}/summary");
        let Some(resp) = self.send(self.0.get(url(&path)), token).await? else {
            return Ok(None);
        };
        Ok(Some(read(resp).await?))
    }
}
