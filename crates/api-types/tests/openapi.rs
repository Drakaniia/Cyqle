//! Ensures `infra/openapi.json` matches the spec generated from `api-types`.

#[test]
fn openapi_spec_is_up_to_date() {
    let generated = format!("{}\n", api_types::openapi::spec_json());
    let committed = include_str!("../../../infra/openapi.json");
    assert_eq!(
        committed.replace("\r\n", "\n"),
        generated.replace("\r\n", "\n"),
        "infra/openapi.json is out of date; regenerate with `cargo run -p api-types --features openapi --bin openapi > infra/openapi.json`"
    );
}
