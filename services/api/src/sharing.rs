//! Partner sharing (roadmap Epic 6.1, spec §3.11, gate G5).
//!
//! Invite links are single-use, expire after 48 hours, and store only the keyed HMAC hash of the
//! token. Partner summary responses are strictly filtered by the active grant's scopes and never
//! include symptoms, mood, notes, flow, BBT readings, or test results.

mod activity;
pub use activity::act;

use crate::crypto::{ServerKeys, random_bytes};
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::write::read_context;
use crate::{me, predictions};
use api_types::{
    PartnerFertileWindow, PartnerIdentity, PartnerNextPeriod, PartnerPeriod, PartnerPregnancy,
    PartnerSummary, PendingInvite, ShareGrant, ShareGrantPatch, ShareInviteCreate,
    ShareInviteResponse, ShareRedeemRequest, ShareScope, SharesList,
};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use cycle_engine::{Input, Prediction, predict};
use jiff::civil::Date;
use std::collections::HashMap;
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

const INVITE_URL_PREFIX: &str = "cyqle://invite/";
const MAX_PARTNER_PERIODS: usize = 12;

/// Creates a single-use invite valid for 48 hours. Returns the raw token once.
pub async fn create_invite(
    client: &mut Client,
    keys: &ServerKeys,
    owner: Uuid,
    req: &ShareInviteCreate,
) -> ApiResult<ShareInviteResponse> {
    let scopes = normalize_scopes(&req.scopes)?;
    let scope_strs: Vec<String> = scopes.iter().map(|s| s.as_str().to_string()).collect();
    let token = B64.encode(random_bytes::<32>()?);
    let token_hash = invite_hash(keys, &token);

    let tx = as_user(client, owner).await?;
    let rows = tx
        .query_typed(
            "insert into share_invites (owner_id, token_hash, scopes, expires_at) \
             values ($1, $2, $3, now() + interval '48 hours') \
             returning id, extract(epoch from expires_at)::bigint",
            &[
                (&owner, Type::UUID),
                (&token_hash, Type::BYTEA),
                (&scope_strs, Type::TEXT_ARRAY),
            ],
        )
        .await?;
    let row = rows
        .first()
        .ok_or_else(|| ApiError::Internal("insert share_invites returned no row".into()))?;
    tx.execute_typed(
        "insert into audit_log (user_id, event) values ($1, 'share_invite_created')",
        &[(&owner, Type::UUID)],
    )
    .await?;
    tx.commit().await?;

    let id: Uuid = row.get(0);
    let expires_at: i64 = row.get(1);
    Ok(ShareInviteResponse {
        id: id.to_string(),
        invite_url: format!("{INVITE_URL_PREFIX}{token}"),
        token,
        scopes,
        expires_at,
    })
}

/// Redeems a single-use invite token for `partner`. Runs as owner role since the partner does not
/// know `owner_id` before verifying the token hash.
pub async fn redeem_invite(
    client: &mut Client,
    keys: &ServerKeys,
    partner: Uuid,
    req: &ShareRedeemRequest,
) -> ApiResult<ShareGrant> {
    let token = extract_token(&req.token);
    if token.is_empty() {
        return Err(ApiError::client(400, "Invalid Invite Token"));
    }
    let token_hash = invite_hash(keys, token);

    let tx = client.transaction().await?;
    let rows = tx
        .query_typed(
            "select i.id, i.owner_id, i.scopes \
             from share_invites i \
             join users u on u.id = i.owner_id \
             where i.token_hash = $1 and i.redeemed_at is null \
               and i.expires_at > now() and u.deleted_at is null \
             for update of i",
            &[(&token_hash, Type::BYTEA)],
        )
        .await?;
    let Some(invite) = rows.first() else {
        return Err(ApiError::client(404, "Invite Invalid Or Expired"));
    };
    let invite_id: Uuid = invite.get(0);
    let owner_id: Uuid = invite.get(1);
    let scope_strs: Vec<String> = invite.get(2);
    if owner_id == partner {
        return Err(ApiError::client(400, "Cannot Redeem Own Invite"));
    }

    tx.execute_typed(
        "update share_invites set redeemed_by = $2, redeemed_at = now() where id = $1",
        &[(&invite_id, Type::UUID), (&partner, Type::UUID)],
    )
    .await?;

    let existing = tx
        .query_typed(
            "update share_grants set scopes = $3, updated_at = now() \
             where owner_id = $1 and partner_id = $2 and revoked_at is null \
             returning id, extract(epoch from created_at)::bigint",
            &[
                (&owner_id, Type::UUID),
                (&partner, Type::UUID),
                (&scope_strs, Type::TEXT_ARRAY),
            ],
        )
        .await?;

    let (grant_id, created_at): (Uuid, i64) = if let Some(row) = existing.first() {
        (row.get(0), row.get(1))
    } else {
        let rows = tx
            .query_typed(
                "insert into share_grants (owner_id, partner_id, scopes) \
                 values ($1, $2, $3) \
                 returning id, extract(epoch from created_at)::bigint",
                &[
                    (&owner_id, Type::UUID),
                    (&partner, Type::UUID),
                    (&scope_strs, Type::TEXT_ARRAY),
                ],
            )
            .await?;
        let row = rows
            .first()
            .ok_or_else(|| ApiError::Internal("insert share_grants returned no row".into()))?;
        (row.get(0), row.get(1))
    };

    tx.execute_typed(
        "insert into audit_log (user_id, event) values ($1, 'share_invite_redeemed')",
        &[(&owner_id, Type::UUID)],
    )
    .await?;
    tx.commit().await?;
    let partner_info = me::peer_identity(client, keys, owner_id).await?;

    Ok(ShareGrant {
        id: grant_id.to_string(),
        owner_id: owner_id.to_string(),
        partner_id: partner.to_string(),
        scopes: parse_scopes(&scope_strs)?,
        created_at,
        partner: partner_info,
    })
}

/// Lists active grants owned by `user`, grants received by `user`, and pending invites.
pub async fn list(client: &mut Client, keys: &ServerKeys, user: Uuid) -> ApiResult<SharesList> {
    let tx = as_user(client, user).await?;
    let grant_rows = tx
        .query_typed(
            "select id, owner_id, partner_id, scopes, extract(epoch from created_at)::bigint \
             from share_grants \
             where revoked_at is null \
             order by created_at desc",
            &[],
        )
        .await?;
    let invite_rows = tx
        .query_typed(
            "select id, scopes, extract(epoch from expires_at)::bigint, \
                    extract(epoch from created_at)::bigint \
             from share_invites \
             where owner_id = $1 and redeemed_at is null and expires_at > now() \
             order by created_at desc",
            &[(&user, Type::UUID)],
        )
        .await?;
    let edits = activity::history(&tx, user, None).await?;
    let check_ins = activity::check_ins(&tx, user, None).await?;
    tx.commit().await?;

    let mut owned = Vec::new();
    let mut received = Vec::new();
    let mut peers: HashMap<Uuid, Option<PartnerIdentity>> = HashMap::new();
    for row in grant_rows {
        let id: Uuid = row.get(0);
        let owner_id: Uuid = row.get(1);
        let partner_id: Uuid = row.get(2);
        let scope_strs: Vec<String> = row.get(3);
        let peer_id = if owner_id == user {
            partner_id
        } else {
            owner_id
        };
        peers.entry(peer_id).or_insert(None);
        let grant = ShareGrant {
            id: id.to_string(),
            owner_id: owner_id.to_string(),
            partner_id: partner_id.to_string(),
            scopes: parse_scopes(&scope_strs)?,
            created_at: row.get(4),
            partner: None,
        };
        if owner_id == user {
            owned.push(grant);
        } else {
            received.push(grant);
        }
    }

    let peer_ids: Vec<Uuid> = peers.keys().copied().collect();
    for peer_id in peer_ids {
        peers.insert(peer_id, me::peer_identity(client, keys, peer_id).await?);
    }
    for grant in &mut owned {
        if let Ok(pid) = Uuid::try_parse(&grant.partner_id) {
            grant.partner = peers.get(&pid).cloned().flatten();
        }
    }
    for grant in &mut received {
        if let Ok(oid) = Uuid::try_parse(&grant.owner_id) {
            grant.partner = peers.get(&oid).cloned().flatten();
        }
    }

    let mut pending_invites = Vec::with_capacity(invite_rows.len());
    for row in invite_rows {
        let id: Uuid = row.get(0);
        let scope_strs: Vec<String> = row.get(1);
        pending_invites.push(PendingInvite {
            id: id.to_string(),
            scopes: parse_scopes(&scope_strs)?,
            expires_at: row.get(2),
            created_at: row.get(3),
        });
    }

    Ok(SharesList {
        owned,
        received,
        pending_invites,
        edits,
        check_ins,
    })
}

/// Updates the granted scopes on an active share. Only the owner may change scopes.
pub async fn patch_grant(
    client: &mut Client,
    keys: &ServerKeys,
    owner: Uuid,
    grant_id: Uuid,
    req: &ShareGrantPatch,
) -> ApiResult<ShareGrant> {
    let scopes = normalize_scopes(&req.scopes)?;
    let scope_strs: Vec<String> = scopes.iter().map(|s| s.as_str().to_string()).collect();

    let tx = as_user(client, owner).await?;
    let rows = tx
        .query_typed(
            "update share_grants set scopes = $3, updated_at = now() \
             where id = $1 and owner_id = $2 and revoked_at is null \
             returning owner_id, partner_id, extract(epoch from created_at)::bigint",
            &[
                (&grant_id, Type::UUID),
                (&owner, Type::UUID),
                (&scope_strs, Type::TEXT_ARRAY),
            ],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Err(ApiError::client(404, "Share Not Found"));
    };
    tx.execute_typed(
        "insert into audit_log (user_id, event) values ($1, 'share_scope_updated')",
        &[(&owner, Type::UUID)],
    )
    .await?;
    tx.commit().await?;

    let owner_id: Uuid = row.get(0);
    let partner_id: Uuid = row.get(1);
    let partner = me::peer_identity(client, keys, partner_id).await?;
    Ok(ShareGrant {
        id: grant_id.to_string(),
        owner_id: owner_id.to_string(),
        partner_id: partner_id.to_string(),
        scopes,
        created_at: row.get(2),
        partner,
    })
}

/// Revokes an active grant (owner revokes access, or partner leaves). Instant effect.
pub async fn revoke_grant(client: &mut Client, user: Uuid, grant_id: Uuid) -> ApiResult<()> {
    let tx = as_user(client, user).await?;
    let rows = tx
        .query_typed(
            "update share_grants set revoked_at = now(), updated_at = now() \
             where id = $1 and (owner_id = $2 or partner_id = $2) and revoked_at is null \
             returning owner_id",
            &[(&grant_id, Type::UUID), (&user, Type::UUID)],
        )
        .await?;
    if rows.is_empty() {
        return Err(ApiError::client(404, "Share Not Found"));
    }
    tx.execute_typed(
        "insert into audit_log (user_id, event) values ($1, 'share_revoked')",
        &[(&user, Type::UUID)],
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Verifies an active `full_control` grant from `owner_id` to `partner`.
/// Returns 404 when no grant exists or `full_control` is not enabled.
pub async fn require_full_control(
    client: &mut Client,
    partner: Uuid,
    owner_id: Uuid,
) -> ApiResult<()> {
    let tx = as_user(client, owner_id).await?;
    let rows = tx
        .query_typed(
            "select 1 from share_grants g \
             join users u on u.id = g.owner_id \
             where g.owner_id = $1 and g.partner_id = $2 \
               and g.revoked_at is null and u.deleted_at is null \
               and 'full_control' = any(g.scopes)",
            &[(&owner_id, Type::UUID), (&partner, Type::UUID)],
        )
        .await?;
    tx.commit().await?;
    if rows.is_empty() {
        return Err(ApiError::client(404, "Share Not Found"));
    }
    Ok(())
}

/// Returns the scope-filtered read-only summary for `partner` viewing `owner_id`.
/// Returns 404 if no active grant exists or the owner's account is soft-deleted.
pub async fn partner_summary(
    client: &mut Client,
    keys: &ServerKeys,
    partner: Uuid,
    owner_id: Uuid,
) -> ApiResult<PartnerSummary> {
    let tx = as_user(client, owner_id).await?;
    let (dek, today) = read_context(&tx, keys, owner_id).await?;
    let grants = tx
        .query_typed(
            "select id, scopes from share_grants where owner_id=$1 and partner_id=$2
         and revoked_at is null for share",
            &[(&owner_id, Type::UUID), (&partner, Type::UUID)],
        )
        .await?;
    let grant = grants
        .first()
        .ok_or_else(|| ApiError::client(404, "Share Not Found"))?;
    let id: Uuid = grant.get(0);
    let scopes = parse_scopes(&grant.get::<_, Vec<String>>(1))?;
    let input = predictions::input(&tx, &dek, owner_id).await?;
    let mut summary =
        build_partner_summary(owner_id, &scopes, today, &input, &predict(&input, today));
    if scopes.contains(&ShareScope::EditPeriods)
        && let Some(periods) = &mut summary.periods
    {
        let rows = activity::editable(&tx, owner_id).await?;
        for period in periods {
            if let Some(row) = rows.iter().find(|r| r.get::<_, Date>(1) == period.start) {
                period.target = Some(api_types::PeriodTarget {
                    id: row.get::<_, Uuid>(0).to_string(),
                    version: row.get(6),
                });
            }
        }
    }
    if scopes.contains(&ShareScope::PeriodDates) {
        summary.edits = activity::history(&tx, owner_id, Some(id)).await?;
    }
    summary.owner = me::identity(&tx, keys, owner_id).await?;
    summary.check_in = activity::check_ins(&tx, owner_id, Some(id)).await?.pop();
    tx.commit().await?;
    Ok(summary)
}

/// Pure scope-filtering projection from engine state to `PartnerSummary`.
/// Never touches day logs, symptoms, mood, notes, flow, BBT values, or LH results.
pub fn build_partner_summary(
    owner_id: Uuid,
    scopes: &[ShareScope],
    today: Date,
    input: &Input,
    prediction: &Prediction,
) -> PartnerSummary {
    let has_periods = scopes.contains(&ShareScope::PeriodDates);
    let has_predictions = scopes.contains(&ShareScope::Predictions);
    let has_fertile = scopes.contains(&ShareScope::FertileWindow);

    let periods = if has_periods {
        let mut list: Vec<PartnerPeriod> = input
            .periods
            .iter()
            .filter(|p| !p.excluded)
            .map(|p| PartnerPeriod {
                target: None,
                start: p.start,
                end: p.end,
            })
            .collect();
        list.sort_by_key(|a| std::cmp::Reverse(a.start));
        list.truncate(MAX_PARTNER_PERIODS);
        Some(list)
    } else {
        None
    };

    let (cycle_day, next_period, pregnancy) =
        if has_predictions || scopes.contains(&ShareScope::Pregnancy) {
            match prediction {
                Prediction::Empty => (None, None, None),
                Prediction::Pregnant {
                    due_date,
                    gestational_age_days,
                } if scopes.contains(&ShareScope::Pregnancy) => (
                    None,
                    None,
                    Some(PartnerPregnancy {
                        due_date: *due_date,
                        gestational_age_days: *gestational_age_days,
                    }),
                ),
                Prediction::Pregnant { .. } => (None, None, None),
                Prediction::Cycle(_) if !has_predictions => (None, None, None),
                Prediction::Cycle(forecast) => {
                    let next = forecast.next.first().map(|p| PartnerNextPeriod {
                        start: p.start,
                        range: p.range,
                        confidence: forecast.confidence,
                        irregular: forecast.irregular,
                        late_by: forecast.late_by,
                    });
                    (Some(forecast.cycle_day), next, None)
                }
            }
        } else {
            (None, None, None)
        };

    let fertile_window = if has_fertile {
        match prediction {
            Prediction::Cycle(forecast) => forecast.next.first().map(|p| PartnerFertileWindow {
                start: p.fertile.0,
                end: p.fertile.1,
                precise: p.precise,
                ovulation: p.precise.then_some(p.ovulation),
            }),
            Prediction::Empty | Prediction::Pregnant { .. } => None,
        }
    } else {
        None
    };

    PartnerSummary {
        owner_id: owner_id.to_string(),
        owner: None,
        scopes: scopes.to_vec(),
        as_of: today,
        edits: Vec::new(),
        check_in: None,
        periods,
        cycle_day,
        next_period,
        fertile_window,
        pregnancy,
    }
}

fn normalize_scopes(scopes: &[ShareScope]) -> ApiResult<Vec<ShareScope>> {
    if scopes.is_empty() {
        return Err(ApiError::client(400, "At Least One Scope Required"));
    }
    if scopes.contains(&ShareScope::EditPeriods) && !scopes.contains(&ShareScope::PeriodDates) {
        return Err(ApiError::client(400, "Editing Requires Period Dates"));
    }
    let mut out = scopes.to_vec();
    out.sort();
    out.dedup();
    Ok(out)
}

fn parse_scopes(raw: &[String]) -> ApiResult<Vec<ShareScope>> {
    raw.iter()
        .map(|s| {
            ShareScope::parse(s)
                .ok_or_else(|| ApiError::Internal(format!("unknown share scope {s:?}")))
        })
        .collect()
}

fn extract_token(raw: &str) -> &str {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix(INVITE_URL_PREFIX)
        .unwrap_or(trimmed)
        .trim()
}

fn invite_hash(keys: &ServerKeys, token: &str) -> Vec<u8> {
    keys.secret_hash("share_invite", token.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cycle_engine::{BbtReading, Period};

    fn sample_input() -> Input {
        Input {
            periods: vec![
                Period {
                    start: Date::new(2026, 9, 1).unwrap(),
                    end: Some(Date::new(2026, 9, 5).unwrap()),
                    excluded: false,
                    keep_outlier: false,
                },
                Period {
                    start: Date::new(2026, 9, 29).unwrap(),
                    end: Some(Date::new(2026, 10, 3).unwrap()),
                    excluded: false,
                    keep_outlier: false,
                },
                Period {
                    start: Date::new(2026, 10, 27).unwrap(),
                    end: Some(Date::new(2026, 10, 31).unwrap()),
                    excluded: false,
                    keep_outlier: false,
                },
                Period {
                    start: Date::new(2026, 11, 24).unwrap(),
                    end: Some(Date::new(2026, 11, 28).unwrap()),
                    excluded: false,
                    keep_outlier: false,
                },
            ],
            bbt: vec![BbtReading {
                date: Date::new(2026, 12, 8).unwrap(),
                celsius: 36.8,
                disturbed: false,
            }],
            lh_positive: vec![Date::new(2026, 12, 7).unwrap()],
            fertile_mucus: vec![Date::new(2026, 12, 6).unwrap()],
            stages: vec![],
            luteal_override: None,
            typical_length: Some(28),
        }
    }

    #[test]
    fn default_scopes_omit_fertile_window_and_never_leak_private_fields() {
        let today = Date::new(2026, 12, 10).unwrap();
        let input = sample_input();
        let pred = predict(&input, today);
        let summary = build_partner_summary(
            Uuid::nil(),
            &[ShareScope::PeriodDates, ShareScope::Predictions],
            today,
            &input,
            &pred,
        );

        assert!(summary.periods.is_some());
        assert!(summary.next_period.is_some());
        assert!(summary.fertile_window.is_none());

        let json = serde_json::to_string(&summary).unwrap();
        for forbidden in [
            "symptoms",
            "notes",
            "mood",
            "bbt",
            "celsius",
            "36.8",
            "lh",
            "fertile_window",
            "ovulation",
            "flow",
        ] {
            assert!(!json.contains(forbidden), "leaked {forbidden} in {json}");
        }
    }

    #[test]
    fn fertile_scope_includes_window_without_leaking_bbt_or_lh() {
        let today = Date::new(2026, 12, 10).unwrap();
        let input = sample_input();
        let pred = predict(&input, today);
        let summary = build_partner_summary(
            Uuid::nil(),
            &[ShareScope::FertileWindow],
            today,
            &input,
            &pred,
        );

        assert!(summary.periods.is_none());
        assert!(summary.next_period.is_none());
        assert!(summary.fertile_window.is_some());

        let json = serde_json::to_string(&summary).unwrap();
        for forbidden in ["bbt", "celsius", "36.8", "ovulation_source", "lh", "mucus"] {
            assert!(!json.contains(forbidden), "leaked {forbidden} in {json}");
        }
    }

    #[test]
    fn extract_token_accepts_raw_or_deep_link() {
        assert_eq!(extract_token("cyqle://invite/abc123"), "abc123");
        assert_eq!(extract_token("  abc123  "), "abc123");
    }

    #[test]
    fn edit_periods_requires_period_dates() {
        assert!(normalize_scopes(&[ShareScope::EditPeriods]).is_err());
        assert!(normalize_scopes(&[ShareScope::PeriodDates, ShareScope::EditPeriods]).is_ok());
    }

    #[test]
    fn pregnancy_scope_gates_pregnancy_summary() {
        let today = Date::new(2026, 12, 10).unwrap();
        let input = sample_input();
        let pred = Prediction::Pregnant {
            due_date: Date::new(2027, 6, 15).unwrap(),
            gestational_age_days: 90,
        };
        let without = build_partner_summary(
            Uuid::nil(),
            &[ShareScope::PeriodDates, ShareScope::Predictions],
            today,
            &input,
            &pred,
        );
        assert!(without.pregnancy.is_none());
        let with =
            build_partner_summary(Uuid::nil(), &[ShareScope::Pregnancy], today, &input, &pred);
        assert_eq!(
            with.pregnancy.as_ref().map(|p| p.gestational_age_days),
            Some(90)
        );
    }

    #[test]
    fn partner_identity_never_serializes_birth_date() {
        let id = PartnerIdentity {
            display_name: Some("Maya".into()),
            avatar: api_types::Avatar::Rose,
            photo: None,
        };
        let json = serde_json::to_string(&id).unwrap();
        assert!(!json.contains("birth_date"));
        assert!(json.contains("Maya"));
    }
}
