use super::*;
use api_types::Cycle;
use std::path::Path;

fn guest() -> Cache {
    let cache = Cache::open(Path::new(":memory:"), &[7; 32]).unwrap();
    cache.set(cache::GUEST_MODE, "1").unwrap();
    cache
        .upsert_cycle(&Cycle {
            id: "sample".into(),
            start: "2025-03-02".parse().unwrap(),
            end: Some("2025-03-05".parse().unwrap()),
            version: 1,
            excluded: false,
            keep_outlier: false,
            exclude_reason: None,
        })
        .unwrap();
    cache
}

#[test]
fn plain_and_protected_backups_round_trip_and_detect_damage() {
    let cache = guest();
    let data = collect(&cache, cache.guest_me().unwrap()).unwrap();
    for password in [None, Some("example password")] {
        let file = format::encode(&data, password).unwrap();
        let decoded = format::decode(&file, password).unwrap();
        assert_eq!(decoded.cycles, data.cycles);
        if password.is_some() {
            assert!(format::decode(&file, None).is_err());
            assert!(format::decode(&file, Some("incorrect")).is_err());
            assert_ne!(file, format::encode(&data, password).unwrap());
        }
        let mut damaged = file.clone().into_bytes();
        damaged[70] = if damaged[70] == b'A' { b'B' } else { b'A' };
        assert!(format::decode(&String::from_utf8(damaged).unwrap(), password).is_err());
    }
    for file in [
        "",
        "CYQLE/2/plain\n",
        "CYQLE/1/plain\nAAAA",
        "CYQLE/1/protected\nAAAA",
    ] {
        assert!(format::decode(file, Some("password")).is_err());
    }
}

#[test]
fn replacement_rolls_back_on_write_failure_and_keeps_personal_details() {
    let cache = guest();
    cache
        .patch_guest_me(
            &serde_json::from_value(serde_json::json!({"profile":{"display_name":"Guest"}}))
                .unwrap(),
        )
        .unwrap();
    let mut data = collect(&cache, cache.guest_me().unwrap()).unwrap();
    data.cycles[0].id = "replacement".into();
    data.typical_cycle_length = Some(31);
    let file = format::encode(&data, None).unwrap();
    cache.connection().execute_batch("create trigger fail before insert on cycles begin select raise(abort, 'failure'); end;").unwrap();
    assert!(cache.restore_guest(data).is_err());
    assert_eq!(cache.cycles().unwrap()[0].id, "sample");
    assert_eq!(cache.guest_me().unwrap().typical_cycle_length, None);
    cache
        .connection()
        .execute_batch("drop trigger fail")
        .unwrap();
    cache
        .restore_guest(format::decode(&file, None).unwrap())
        .unwrap();
    assert_eq!(cache.cycles().unwrap()[0].id, "replacement");
    assert_eq!(cache.guest_me().unwrap().typical_cycle_length, Some(31));
    assert_eq!(
        cache.guest_me().unwrap().profile.display_name.as_deref(),
        Some("Guest")
    );
}

#[test]
#[ignore = "set CYQLE_TEST_BACKUP to verify a local conversion without committing personal records"]
fn verify_local_conversion() {
    let file = std::fs::read_to_string(std::env::var("CYQLE_TEST_BACKUP").unwrap()).unwrap();
    let cache = guest();
    let data = format::decode(&file, None).unwrap();
    let expected = data.cycles.clone();
    let length = data.typical_cycle_length;
    cache.restore_guest(data).unwrap();
    let exported = collect(&cache, cache.guest_me().unwrap()).unwrap();
    assert_eq!(exported.cycles, expected);
    assert_eq!(exported.typical_cycle_length, length);
    assert_eq!(
        format::decode(&format::encode(&exported, None).unwrap(), None)
            .unwrap()
            .cycles,
        expected
    );
}
