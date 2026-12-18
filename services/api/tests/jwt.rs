use api::auth::jwt::{ACCESS_TTL_SECS, Jwt};
use api::crypto::random_uuid;

#[test]
fn issued_token_verifies_until_expiry() {
    let jwt = Jwt::new(&[3; 32]).unwrap();
    let (user, session) = (random_uuid().unwrap(), random_uuid().unwrap());
    let token = jwt.issue(user, session, 1_000);

    let claims = jwt.verify(&token, 1_000 + ACCESS_TTL_SECS - 1).unwrap();
    assert_eq!((claims.sub, claims.sid), (user, session));
    assert!(jwt.verify(&token, 1_000 + ACCESS_TTL_SECS).is_none());
}

#[test]
fn rejects_other_key_tampering_and_garbage() {
    let jwt = Jwt::new(&[3; 32]).unwrap();
    let token = jwt.issue(random_uuid().unwrap(), random_uuid().unwrap(), 1_000);

    assert!(Jwt::new(&[4; 32]).unwrap().verify(&token, 1_000).is_none());

    // Swap in another user's payload under the original signature.
    let other = jwt.issue(random_uuid().unwrap(), random_uuid().unwrap(), 1_000);
    let parts: Vec<&str> = token.split('.').collect();
    let other_payload = other.split('.').nth(1).unwrap();
    let forged = format!("{}.{}.{}", parts[0], other_payload, parts[2]);
    assert!(jwt.verify(&forged, 1_000).is_none());

    // `alg: none` header with the original payload and no signature.
    let none = format!("eyJhbGciOiJub25lIn0.{}.", parts[1]);
    assert!(jwt.verify(&none, 1_000).is_none());

    for garbage in ["", ".", "a.b", "a.b.c", "x.y.z.w"] {
        assert!(jwt.verify(garbage, 1_000).is_none(), "{garbage:?}");
    }
}

#[test]
fn key_must_be_32_bytes() {
    assert!(Jwt::new(&[3; 16]).is_none());
}
