use super::config;

#[test]
fn only_debuggable_launches_with_valid_ports_and_tokens_enable_inspection() {
    for port in [1, 19847, 65535] {
        let session = config(true, port, Some("dev-session".into())).unwrap();
        assert_eq!(i32::from(session.port.get()), port);
        assert_eq!(session.token, "dev-session");
    }
    for port in [-1, 0, 65536, i32::MAX] {
        assert!(config(true, port, Some("dev-session".into())).is_none());
    }
    for token in [None, Some(""), Some("multi\nline"), Some("multi\rline")] {
        assert!(config(true, 19847, token.map(str::to_owned)).is_none());
    }
    assert!(config(false, 19847, Some("dev-session".into())).is_none());
}
