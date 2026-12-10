use super::{AuthSessionRequest, AuthSessionResult};

#[test]
fn auth_session_requires_an_http_url_and_a_bare_scheme() {
    let request =
        AuthSessionRequest::new(" HTTPS://example.com/authorize?state=a ", "Com.Example-App");
    assert_eq!(
        request.validate().unwrap(),
        "https://example.com/authorize?state=a"
    );
    assert_eq!(request.callback_scheme(), "com.example-app");
    for url in [
        "https:///missing-host",
        "javascript:alert(1)",
        "mailto:x@example.com",
        "https:// example.com",
    ] {
        assert!(AuthSessionRequest::new(url, "example").validate().is_err());
    }
    for scheme in ["", "app://", "2app", "javaScript", "hobel app"] {
        assert!(AuthSessionRequest::new("https://example.com", scheme)
            .validate()
            .is_err());
    }
}

#[test]
fn auth_session_matches_only_the_exact_callback_scheme() {
    let request = AuthSessionRequest::new("https://example.com", "com.example");
    assert!(request.matches_callback("COM.EXAMPLE://callback?code=1"));
    assert!(request.matches_callback("com.example:/callback"));
    for url in [
        "com.example: ",
        "com.example:",
        "com.example://",
        "com.example2://callback",
        "https://com.example",
    ] {
        assert!(!request.matches_callback(url), "matched {url}");
    }
    crate::Tx::default().open_auth_session(request, |answer| {
        assert_eq!(answer, AuthSessionResult::Unsupported)
    });
}
