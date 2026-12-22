//! Debug launch credentials. The receiver validates the loopback endpoint and secret.
#[cfg(target_os = "android")]
static SESSION: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
pub(crate) fn set_android(port: u16, secret: String) {
    let _ = SESSION.set((format!("127.0.0.1:{port}"), secret));
}

pub(super) fn credentials() -> Option<(String, String)> {
    #[cfg(target_os = "android")]
    return SESSION.get().cloned();

    #[cfg(target_os = "ios")]
    Some((
        std::env::var("HOBEL_DEV_TOKENS_ADDR").ok()?,
        std::env::var("HOBEL_DEV_TOKENS_SECRET").ok()?,
    ))
}
