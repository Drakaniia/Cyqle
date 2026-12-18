//! `GET /v1/catalog/symptoms` (roadmap Epic 3.3, spec §3.2). Shared data, read as the owner role.
//! The version is the highest `added_in`/`retired_in`, so a migration that adds or retires an
//! entry bumps it and apps refresh their cached copy.

use crate::error::{ApiError, ApiResult};
use api_types::{Symptom, SymptomCatalog, SymptomCategory};
use tokio_postgres::Client;

/// The catalog, or `None` when `known` is already the current version.
pub async fn symptoms(client: &Client, known: Option<i32>) -> ApiResult<Option<SymptomCatalog>> {
    let rows = client
        .query_typed(
            "select key, category, sort, retired_in is not null, \
             max(greatest(added_in, coalesce(retired_in, 0))) over () \
             from symptom_catalog order by category, sort",
            &[],
        )
        .await?;
    let version = rows.first().map_or(0, |r| r.get(4));
    if known == Some(version) {
        return Ok(None);
    }
    let items = rows
        .iter()
        .map(|r| {
            let category: String = r.get(1);
            Ok(Symptom {
                key: r.get(0),
                category: SymptomCategory::parse(&category).ok_or_else(|| {
                    ApiError::Internal(format!("symptom_catalog.category: {category}"))
                })?,
                sort: r.get(2),
                retired: r.get(3),
            })
        })
        .collect::<ApiResult<_>>()?;
    Ok(Some(SymptomCatalog { version, items }))
}
