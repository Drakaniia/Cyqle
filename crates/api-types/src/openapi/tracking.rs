//! OpenAPI paths for the Phase 3 tracking routes (cycles, day logs, catalog, predictions,
//! snapshot).

#![allow(
    dead_code,
    reason = "the functions only carry #[utoipa::path] attributes"
)]

use utoipa::OpenApi;

use crate::{
    BbtLog, BbtLogPut, Confidence, Cycle, CycleCreate, CyclePatch, DayData, DayLog, DayLogConflict,
    DayLogPut, DeletedTest, DeviceInfo, DeviceRegister, ExcludeReason, Flow, Forecast, LifeStage,
    LifeStageCreate, LifeStageEntry, Mucus, OvulationSource, Page, Prediction, Pregnancy,
    PregnancyCreate, PregnancyOutcome, PregnancyPatch, Problem, Projection, Reminder,
    ReminderPutItem, ReminderSchedule, ReminderType, RemindersPut, Sex, Snapshot, Symptom,
    SymptomCatalog, SymptomCategory, TestLog, TestLogPut, TestResult, TestType,
};

#[derive(OpenApi)]
#[openapi(
    paths(
        list_cycles, create_cycle, patch_cycle, delete_cycle, list_logs, put_log, delete_log,
        list_bbt, put_bbt, delete_bbt, list_tests, put_test, delete_test,
        list_life_stages, create_life_stage, list_pregnancies, create_pregnancy, patch_pregnancy,
        list_reminders, put_reminders, register_device,
        symptom_catalog, predictions, snapshot
    ),
    components(schemas(
        Cycle, CycleCreate, CyclePatch, ExcludeReason, Page<Cycle>, Flow, Mucus, Sex, DayData,
        DayLogPut, DayLog, DayLogConflict, BbtLog, BbtLogPut, TestType, TestResult, TestLog,
        TestLogPut, DeletedTest, LifeStage, LifeStageEntry, LifeStageCreate, PregnancyOutcome,
        Pregnancy, PregnancyCreate, PregnancyPatch, ReminderType, ReminderSchedule, Reminder,
        ReminderPutItem, RemindersPut, DeviceRegister, DeviceInfo, SymptomCategory, Symptom,
        SymptomCatalog, Prediction, Forecast, Projection, Confidence, OvulationSource, Snapshot,
    ))
)]
pub struct TrackingDoc;

#[utoipa::path(
    get, path = "/v1/cycles", tag = "cycles", security(("bearerAuth" = [])),
    params(
        ("cursor" = Option<String>, Query, description = "`next` of the previous page"),
        ("limit" = Option<i64>, Query, description = "1 to 200, default 200")
    ),
    responses(
        (status = 200, description = "Periods, newest first", body = Page<Cycle>),
        (status = 400, description = "Invalid cursor or limit", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
fn list_cycles() {}

#[utoipa::path(
    post, path = "/v1/cycles", tag = "cycles", security(("bearerAuth" = [])),
    params(("Idempotency-Key" = Option<String>, Header, description = "Replays the stored reply for 24 h")),
    request_body = CycleCreate,
    responses(
        (status = 201, description = "Created", body = Cycle, headers(("ETag" = String))),
        (status = 409, description = "Overlaps another period", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "End before start, date in the future, or idempotency key reused", body = Problem, content_type = "application/problem+json")
    )
)]
fn create_cycle() {}

#[utoipa::path(
    patch, path = "/v1/cycles/{id}", tag = "cycles", security(("bearerAuth" = [])),
    params(
        ("id" = String, Path),
        ("If-Match" = String, Header, description = "Current ETag version"),
        ("Idempotency-Key" = Option<String>, Header)
    ),
    request_body = CyclePatch,
    responses(
        (status = 200, description = "Updated", body = Cycle, headers(("ETag" = String))),
        (status = 404, description = "Not found", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Overlaps another period", body = Problem, content_type = "application/problem+json"),
        (status = 412, description = "Version changed", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid dates", body = Problem, content_type = "application/problem+json"),
        (status = 428, description = "If-Match required", body = Problem, content_type = "application/problem+json")
    )
)]
fn patch_cycle() {}

#[utoipa::path(
    delete, path = "/v1/cycles/{id}", tag = "cycles", security(("bearerAuth" = [])),
    params(
        ("id" = String, Path),
        ("If-Match" = String, Header),
        ("Idempotency-Key" = Option<String>, Header)
    ),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "Not found", body = Problem, content_type = "application/problem+json"),
        (status = 412, description = "Version changed", body = Problem, content_type = "application/problem+json")
    )
)]
fn delete_cycle() {}

#[utoipa::path(
    get, path = "/v1/logs", tag = "logs", security(("bearerAuth" = [])),
    params(
        ("from" = String, Query, description = "First date, YYYY-MM-DD"),
        ("to" = String, Query, description = "Last date, inclusive; at most 400 days after `from`")
    ),
    responses(
        (status = 200, description = "Day logs, oldest first", body = Vec<DayLog>),
        (status = 400, description = "Invalid date range", body = Problem, content_type = "application/problem+json")
    )
)]
fn list_logs() {}

#[utoipa::path(
    put, path = "/v1/logs/{date}", tag = "logs", security(("bearerAuth" = [])),
    params(
        ("date" = String, Path, description = "YYYY-MM-DD"),
        ("If-Match" = String, Header, description = "Version the client last saw; \"0\" when it saw no log"),
        ("Idempotency-Key" = Option<String>, Header)
    ),
    request_body = DayLogPut,
    responses(
        (status = 200, description = "Replaced", body = DayLog, headers(("ETag" = String))),
        (status = 201, description = "Created", body = DayLog, headers(("ETag" = String))),
        (status = 409, description = "Changed on another device", body = DayLogConflict, content_type = "application/problem+json"),
        (status = 422, description = "Invalid log or date in the future", body = Problem, content_type = "application/problem+json")
    )
)]
fn put_log() {}

#[utoipa::path(
    delete, path = "/v1/logs/{date}", tag = "logs", security(("bearerAuth" = [])),
    params(
        ("date" = String, Path),
        ("If-Match" = String, Header),
        ("Idempotency-Key" = Option<String>, Header)
    ),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "No log that day", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Changed on another device", body = DayLogConflict, content_type = "application/problem+json")
    )
)]
fn delete_log() {}

#[utoipa::path(
    get, path = "/v1/bbt", tag = "fertility", security(("bearerAuth" = [])),
    params(
        ("from" = String, Query, description = "First date, YYYY-MM-DD"),
        ("to" = String, Query, description = "Last date, inclusive; at most 400 days after `from`")
    ),
    responses(
        (status = 200, description = "BBT logs in °C, oldest first", body = Vec<BbtLog>),
        (status = 400, description = "Invalid date range", body = Problem, content_type = "application/problem+json")
    )
)]
fn list_bbt() {}

#[utoipa::path(
    put, path = "/v1/bbt/{date}", tag = "fertility", security(("bearerAuth" = [])),
    params(
        ("date" = String, Path, description = "YYYY-MM-DD"),
        ("If-Match" = String, Header, description = "Version the client last saw; \"0\" when absent"),
        ("Idempotency-Key" = Option<String>, Header)
    ),
    request_body = BbtLogPut,
    responses(
        (status = 200, description = "Replaced", body = BbtLog, headers(("ETag" = String))),
        (status = 201, description = "Created", body = BbtLog, headers(("ETag" = String))),
        (status = 412, description = "Version changed", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid temperature, time, or future date", body = Problem, content_type = "application/problem+json")
    )
)]
fn put_bbt() {}

#[utoipa::path(
    delete, path = "/v1/bbt/{date}", tag = "fertility", security(("bearerAuth" = [])),
    params(
        ("date" = String, Path),
        ("If-Match" = String, Header),
        ("Idempotency-Key" = Option<String>, Header)
    ),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "No BBT log that day", body = Problem, content_type = "application/problem+json"),
        (status = 412, description = "Version changed", body = Problem, content_type = "application/problem+json")
    )
)]
fn delete_bbt() {}

#[utoipa::path(
    get, path = "/v1/tests", tag = "fertility", security(("bearerAuth" = [])),
    params(
        ("from" = String, Query, description = "First date, YYYY-MM-DD"),
        ("to" = String, Query, description = "Last date, inclusive; at most 400 days after `from`")
    ),
    responses(
        (status = 200, description = "LH and pregnancy test logs, oldest first", body = Vec<TestLog>),
        (status = 400, description = "Invalid date range", body = Problem, content_type = "application/problem+json")
    )
)]
fn list_tests() {}

#[utoipa::path(
    put, path = "/v1/tests/{date}", tag = "fertility", security(("bearerAuth" = [])),
    params(
        ("date" = String, Path, description = "YYYY-MM-DD"),
        ("If-Match" = String, Header, description = "Version the client last saw; \"0\" when absent"),
        ("Idempotency-Key" = Option<String>, Header)
    ),
    request_body = TestLogPut,
    responses(
        (status = 200, description = "Replaced", body = TestLog, headers(("ETag" = String))),
        (status = 201, description = "Created", body = TestLog, headers(("ETag" = String))),
        (status = 412, description = "Version changed", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid test result or future date", body = Problem, content_type = "application/problem+json")
    )
)]
fn put_test() {}

#[utoipa::path(
    delete, path = "/v1/tests/{date}/{type}", tag = "fertility", security(("bearerAuth" = [])),
    params(
        ("date" = String, Path),
        ("type" = TestType, Path),
        ("If-Match" = String, Header),
        ("Idempotency-Key" = Option<String>, Header)
    ),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "No test log for that day and type", body = Problem, content_type = "application/problem+json"),
        (status = 412, description = "Version changed", body = Problem, content_type = "application/problem+json")
    )
)]
fn delete_test() {}

#[utoipa::path(
    get, path = "/v1/life-stages", tag = "modes", security(("bearerAuth" = [])),
    responses(
        (status = 200, description = "Dated life-stage history, oldest first", body = Vec<LifeStageEntry>),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
fn list_life_stages() {}

#[utoipa::path(
    post, path = "/v1/life-stages", tag = "modes", security(("bearerAuth" = [])),
    params(("Idempotency-Key" = Option<String>, Header)),
    request_body = LifeStageCreate,
    responses(
        (status = 201, description = "Created or updated", body = LifeStageEntry, headers(("ETag" = String))),
        (status = 409, description = "Active pregnancy must be ended via PATCH /v1/pregnancy/{id}", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid mode or date", body = Problem, content_type = "application/problem+json")
    )
)]
fn create_life_stage() {}

#[utoipa::path(
    get, path = "/v1/pregnancies", tag = "modes", security(("bearerAuth" = [])),
    responses(
        (status = 200, description = "Pregnancy records, newest first", body = Vec<Pregnancy>),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
fn list_pregnancies() {}

#[utoipa::path(
    post, path = "/v1/pregnancy", tag = "modes", security(("bearerAuth" = [])),
    params(("Idempotency-Key" = Option<String>, Header)),
    request_body = PregnancyCreate,
    responses(
        (status = 201, description = "Pregnancy started", body = Pregnancy, headers(("ETag" = String))),
        (status = 409, description = "An ongoing pregnancy already exists", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid LMP or due date", body = Problem, content_type = "application/problem+json")
    )
)]
fn create_pregnancy() {}

#[utoipa::path(
    patch, path = "/v1/pregnancy/{id}", tag = "modes", security(("bearerAuth" = [])),
    params(
        ("id" = String, Path),
        ("If-Match" = String, Header, description = "Current ETag version"),
        ("Idempotency-Key" = Option<String>, Header)
    ),
    request_body = PregnancyPatch,
    responses(
        (status = 200, description = "Updated", body = Pregnancy, headers(("ETag" = String))),
        (status = 404, description = "Not found", body = Problem, content_type = "application/problem+json"),
        (status = 412, description = "Version changed", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid dates or transition", body = Problem, content_type = "application/problem+json")
    )
)]
fn patch_pregnancy() {}

#[utoipa::path(
    get, path = "/v1/reminders", tag = "reminders", security(("bearerAuth" = [])),
    responses(
        (status = 200, description = "User's configured reminders", body = Vec<Reminder>),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
fn list_reminders() {}

#[utoipa::path(
    put, path = "/v1/reminders", tag = "reminders", security(("bearerAuth" = [])),
    params(("Idempotency-Key" = Option<String>, Header)),
    request_body = RemindersPut,
    responses(
        (status = 200, description = "Updated reminder set", body = Vec<Reminder>),
        (status = 422, description = "Invalid schedule or too many reminders", body = Problem, content_type = "application/problem+json")
    )
)]
fn put_reminders() {}

#[utoipa::path(
    post, path = "/v1/devices", tag = "reminders", security(("bearerAuth" = [])),
    request_body = DeviceRegister,
    responses(
        (status = 200, description = "Device registered or updated", body = DeviceInfo),
        (status = 422, description = "Invalid device payload", body = Problem, content_type = "application/problem+json")
    )
)]
fn register_device() {}

#[utoipa::path(
    get, path = "/v1/catalog/symptoms", tag = "catalog",
    params(("version" = Option<i32>, Query, description = "Cached version; 304 when current")),
    responses(
        (status = 200, description = "The catalog", body = SymptomCatalog),
        (status = 304, description = "The cached version is current")
    )
)]
fn symptom_catalog() {}

#[utoipa::path(
    get, path = "/v1/predictions", tag = "predictions", security(("bearerAuth" = [])),
    responses(
        (status = 200, description = "Engine output for the user's local today", body = Prediction),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
fn predictions() {}

#[utoipa::path(
    get, path = "/v1/snapshot", tag = "sync", security(("bearerAuth" = [])),
    params(("since" = Option<i64>, Query, description = "The `rev` of the last snapshot; 0 or absent for a full read")),
    responses(
        (status = 200, description = "Changes after `since`, oldest first", body = Snapshot),
        (status = 400, description = "Invalid since", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
fn snapshot() {}
