//! Pulls the server's changes into the cache (Epic 3.5, spec §9): snapshot pages, then the
//! account settings and the symptom catalog. Runs on launch, on foreground and after each write.

use crate::api::Api;
use crate::cache;
use crate::error::{Error, Result};
use crate::session::State;
use api_types::{
    BbtLogPut, CycleCreate, CyclePatch, DayLogPut, LifeStage, LifeStageCreate, MePatch,
    PregnancyCreate, PregnancyOutcome, PregnancyPatch, SymptomCatalog, TestLogPut,
};
use tauri::{AppHandle, Runtime};

pub async fn pull<R: Runtime>(state: &mut State, app: &AppHandle<R>, api: &Api) -> Result<()> {
    if !state.signed_in(app)? {
        let known = catalog(state, app)?.map(|c| c.version);
        if let Ok(Some(fresh)) = api.catalog(known).await {
            let json = serde_json::to_string(&fresh).map_err(Error::internal)?;
            state.cache(app)?.set(cache::CATALOG, &json)?;
        }
        return Ok(());
    }

    if state.cache(app)?.get(cache::GUEST_MODE)?.is_some() {
        push_guest_data(state, app, api).await?;
    }
    let mut since = state.cache(app)?.sync_rev()?;
    loop {
        let snap = state
            .authed(app, api, |t| async move { api.snapshot(&t, since).await })
            .await?;
        state.cache(app)?.apply(since, &snap)?;
        since = snap.rev;
        if !snap.more {
            break;
        }
    }

    let (me, _) = state
        .authed(app, api, |t| async move { api.me(&t).await })
        .await?;
    let me = serde_json::to_string(&me).map_err(Error::internal)?;
    state.cache(app)?.set(cache::ME, &me)?;

    let known = catalog(state, app)?.map(|c| c.version);
    if let Some(fresh) = api.catalog(known).await? {
        let json = serde_json::to_string(&fresh).map_err(Error::internal)?;
        state.cache(app)?.set(cache::CATALOG, &json)?;
    }
    let now = chrono::Utc::now().timestamp().to_string();
    state.cache(app)?.set(cache::LAST_SYNCED_AT, &now)?;
    Ok(())
}

/// The cached catalog, if a sync has fetched one.
pub fn catalog<R: Runtime>(
    state: &mut State,
    app: &AppHandle<R>,
) -> Result<Option<SymptomCatalog>> {
    state
        .cache(app)?
        .get(cache::CATALOG)?
        .map(|json| serde_json::from_str(&json).map_err(Error::internal))
        .transpose()
}

async fn push_guest_data<R: Runtime>(
    state: &mut State,
    app: &AppHandle<R>,
    api: &Api,
) -> Result<()> {
    let (has_me, me, cycles, logs, bbt, tests, life_stages, pregnancies, fallback_stage) = {
        let c = state.cache(app)?;
        (
            c.get(cache::ME)?.is_some(),
            c.guest_me()?,
            c.cycles()?,
            c.day_logs()?,
            c.bbt_logs()?,
            c.test_logs()?,
            c.life_stages()?,
            c.pregnancies()?,
            c.get(cache::LIFE_STAGE)?
                .and_then(|s| serde_json::from_str::<LifeStage>(&s).ok()),
        )
    };

    // Personal details only travel via the explicit post-sign-in choice.
    if has_me
        && (me.locale != "en"
            || me.timezone != "UTC"
            || me.typical_cycle_length.is_some()
            || me.luteal_length.is_some()
            || me.units.temperature != api_types::Temperature::C)
    {
        let patch = MePatch {
            locale: (me.locale != "en").then_some(me.locale),
            timezone: (me.timezone != "UTC").then_some(me.timezone),
            units: (me.units.temperature != api_types::Temperature::C).then_some(me.units),
            typical_cycle_length: me.typical_cycle_length.map(Some),
            luteal_length: me.luteal_length.map(Some),
            ..MePatch::default()
        };
        state
            .authed(app, api, |t| {
                let patch = &patch;
                async move {
                    let Some((_, version)) = api.me(&t).await? else {
                        return Ok(None);
                    };
                    api.patch_me(&t, version, patch).await
                }
            })
            .await?;
    }

    if life_stages.is_empty() {
        if let Some(stage) = fallback_stage
            && stage != LifeStage::Pregnancy
        {
            let body = LifeStageCreate {
                mode: stage,
                started_on: None,
            };
            state
                .authed(app, api, |t| {
                    let body = &body;
                    async move { api.create_life_stage(&t, body).await }
                })
                .await?;
        }
    } else {
        for s in life_stages {
            if s.mode == LifeStage::Pregnancy {
                continue;
            }
            let body = LifeStageCreate {
                mode: s.mode,
                started_on: Some(s.started_on),
            };
            state
                .authed(app, api, |t| {
                    let body = &body;
                    async move { api.create_life_stage(&t, body).await }
                })
                .await?;
        }
    }

    for p in pregnancies.into_iter().rev() {
        let body = PregnancyCreate {
            lmp_date: p.lmp_date,
            due_override: p.due_override,
            started_on: None,
        };
        let created = state
            .authed(app, api, |t| {
                let body = &body;
                async move { api.create_pregnancy(&t, body).await }
            })
            .await?;
        if p.outcome != PregnancyOutcome::Ongoing {
            let patch = PregnancyPatch {
                outcome: Some(p.outcome),
                ended_on: p.ended_on,
                ..PregnancyPatch::default()
            };
            let id = created.id;
            state
                .authed(app, api, |t| {
                    let id = &id;
                    let patch = &patch;
                    async move { api.patch_pregnancy(&t, id, created.version, patch).await }
                })
                .await?;
        }
    }

    for c in cycles {
        let body = CycleCreate {
            start: c.start,
            end: None,
        };
        let created = state
            .authed(app, api, |t| {
                let body = &body;
                async move { api.create_cycle(&t, body).await }
            })
            .await?;
        if c.end.is_some() || c.excluded || c.keep_outlier {
            let patch = CyclePatch {
                end: c.end.map(Some),
                excluded: Some(c.excluded),
                exclude_reason: Some(c.exclude_reason),
                keep_outlier: Some(c.keep_outlier),
                ..CyclePatch::default()
            };
            let id = created.id;
            state
                .authed(app, api, |t| {
                    let id = &id;
                    let patch = &patch;
                    async move { api.patch_cycle(&t, id, created.version, patch).await }
                })
                .await?;
        }
    }

    for log in logs {
        let body = DayLogPut {
            flow: log.flow,
            data: log.data,
        };
        let date = log.date;
        state
            .authed(app, api, |t| {
                let body = &body;
                async move { api.put_log(&t, date, 0, body).await }
            })
            .await?;
    }

    for b in bbt {
        let body = BbtLogPut {
            celsius: b.celsius,
            time: b.time,
            disturbed: b.disturbed,
        };
        let date = b.date;
        state
            .authed(app, api, |t| {
                let body = &body;
                async move { api.put_bbt(&t, date, 0, body).await }
            })
            .await?;
    }

    for test in tests {
        let body = TestLogPut {
            kind: test.kind,
            result: test.result,
        };
        let date = test.date;
        state
            .authed(app, api, |t| {
                let body = &body;
                async move { api.put_test(&t, date, 0, body).await }
            })
            .await?;
    }

    state.cache(app)?.remove(cache::GUEST_MODE)
}
