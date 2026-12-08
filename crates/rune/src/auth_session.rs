//! Sign in through an Android browser tab or a web popup and receive a redirect URL.

#[cfg(target_arch = "wasm32")]
mod web;

/// An authorization URL and the scheme expected on its redirect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthSessionRequest {
    url: String,
    callback_scheme: String,
}

/// Outcome of a browser authorization session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthSessionResult {
    /// A redirect matching the requested scheme. Verify the redirect and OAuth `state` before use.
    CallbackUrl(String),
    /// The user returned without a redirect, or closed the popup.
    Cancelled,
    /// No auth browser could be presented on this host (including blocked web popups).
    Unsupported,
    /// The request was invalid or the browser failed to launch.
    Failed(String),
}

impl AuthSessionRequest {
    /// Creates a request for an HTTP(S) URL and a bare callback scheme, without `:` or `://`.
    pub fn new(url: impl Into<String>, callback_scheme: impl Into<String>) -> Self {
        Self { url: url.into(), callback_scheme: callback_scheme.into().to_ascii_lowercase() }
    }

    /// The authorization page URL.
    pub fn url(&self) -> &str { &self.url }

    /// The lowercased expected scheme.
    pub fn callback_scheme(&self) -> &str { &self.callback_scheme }

    /// Opens the browser and reports its outcome once on the UI thread. Call from a user gesture.
    /// Register the Android redirect scheme with `android-app --scheme`. For web, use a same-origin
    /// redirect page; see the platform guide for its message format. On desktop and headless runs
    /// calls back with [`AuthSessionResult::Unsupported`].
    pub fn open_then(mut self, reply: impl FnOnce(AuthSessionResult) + 'static) {
        self.url = match self.validate() {
            Ok(url) => url,
            Err(message) => { reply(AuthSessionResult::Failed(message)); return; }
        };
        if crate::share::headless() {
            reply(AuthSessionResult::Unsupported);
            return;
        }
        #[cfg(target_os = "android")]
        crate::platform::android::bridge::auth::open(self, reply);
        #[cfg(target_arch = "wasm32")]
        web::open(self, reply);
        #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
        reply(AuthSessionResult::Unsupported);
    }

    fn validate(&self) -> Result<String, String> {
        let url = crate::open_url::check(&self.url).map_err(|err| err.to_string())?;
        if !url.starts_with("https://") && !url.starts_with("http://") {
            return Err("the authorization URL must use HTTP or HTTPS".into());
        }
        let scheme = self.callback_scheme.as_str();
        if !scheme.starts_with(|c: char| c.is_ascii_alphabetic()) ||
            !scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b)) ||
            matches!(scheme, "javascript" | "data" | "file" | "intent" | "blob" | "about")
        {
            return Err("invalid authorization callback scheme".into());
        }
        Ok(url)
    }

    #[cfg(any(target_os = "android", target_arch = "wasm32", test))]
    pub(crate) fn matches_callback(&self, url: &str) -> bool {
        let Some((scheme, body)) = url.split_once(':') else { return false };
        scheme.eq_ignore_ascii_case(self.callback_scheme())
            && !body.is_empty() && body != "//" && url.len() <= 16_384
            && !url.chars().any(|c| c.is_control() || c.is_whitespace())
    }
}

impl crate::Tx {
    /// Opens a browser auth session, as in [`AuthSessionRequest::open_then`]. To update app state
    /// from the reply, use [`crate::AppHandle::update`].
    pub fn open_auth_session(&mut self, request: AuthSessionRequest, reply: impl FnOnce(AuthSessionResult) + 'static) {
        request.open_then(reply);
    }
}

#[cfg(test)]
#[path = "auth_session/tests.rs"]
mod tests;
