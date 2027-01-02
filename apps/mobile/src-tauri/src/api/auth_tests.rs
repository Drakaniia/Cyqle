use super::*;

#[test]
fn neon_sign_in_preserves_signed_cookie_for_token_exchange() {
    let response = tauri::http::Response::builder()
        .header("set-auth-token", "alternative")
        .header("set-cookie", "other=value; Secure")
        .header(
            "set-cookie",
            "__Secure-neon-auth.session_token=opaque.sig%3D; Path=/; HttpOnly; Secure",
        )
        .body(r#"{"token":"opaque"}"#)
        .unwrap()
        .into();
    let session = tauri::async_runtime::block_on(Api::neon_session(response)).unwrap();
    let request = apply_neon_auth(Api::new().unwrap().0.get(neon_url("/token")), &session)
        .build()
        .unwrap();
    assert_eq!(
        request.headers()["cookie"],
        "__Secure-neon-auth.session_token=opaque.sig%3D"
    );
    assert!(!request.headers().contains_key("authorization"));
}

#[test]
fn neon_sign_in_keeps_token_fallbacks_without_a_session_cookie() {
    for (body, expected) in [(r#"{"token":"opaque"}"#, "opaque"), ("{}", "alternative")] {
        let response = tauri::http::Response::builder()
            .header("set-auth-token", "alternative")
            .header("set-cookie", "__Secure-neon-auth.session_token=; Max-Age=0")
            .body(body)
            .unwrap()
            .into();
        let session = tauri::async_runtime::block_on(Api::neon_session(response)).unwrap();
        assert_eq!(session, expected);
    }
}
