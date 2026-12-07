//! Cross-platform system share sheet (`Intent.ACTION_SEND` on Android, `navigator.share` on Web).
//!
//! Use [`ShareRequest::text`] (or [`Tx::share_text`](crate::Tx::share_text)) to share text with
//! another app. Platforms without a native share sheet (desktop Linux/macOS/Windows, iOS, and
//! headless/test runs) return [`ShareResult::Unsupported`] without launching anything or
//! pretending the share succeeded.
//!
//! ```no_run
//! use rune::{ShareRequest, ShareResult, el};
//!
//! let _ = el().on_press_tx(|_: &mut (), tx| {
//!     tx.share_then(
//!         ShareRequest::text("Check out this note").title("Share note"),
//!         |result| {
//!             if result == ShareResult::Unsupported {
//!                 // Offer a clipboard copy fallback in app UI.
//!             }
//!         },
//!     );
//! });
//! ```

#[cfg(target_os = "android")]
mod android;
#[cfg(target_arch = "wasm32")]
mod web;

/// Outcome of presenting a system share sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShareResult {
    /// The system share sheet was launched (Android) or resolved successfully (Web).
    Shared,
    /// The person dismissed or cancelled the share sheet (`AbortError` on Web).
    Dismissed,
    /// This platform or environment has no system share sheet (desktop, headless, or browsers
    /// without `navigator.share`).
    Unsupported,
    /// The share request was invalid or the platform failed to launch the share sheet.
    Failed(String),
}

impl ShareResult {
    /// Returns `true` when the share completed or the chooser launched.
    pub fn is_shared(&self) -> bool {
        matches!(self, Self::Shared)
    }

    /// Returns `true` when a share sheet is supported on this platform.
    pub fn is_supported(&self) -> bool {
        !matches!(self, Self::Unsupported)
    }
}

/// Content to hand to the platform's system share sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareRequest {
    text: String,
    title: Option<String>,
    subject: Option<String>,
}

impl ShareRequest {
    /// Creates a share request carrying plain `text`.
    pub fn text(text: impl Into<String>) -> Self {
        Self { text: text.into(), title: None, subject: None }
    }

    /// Sets the chooser title (Android `Intent.createChooser` title; Web `ShareData.title`).
    pub fn title(mut self, title: impl Into<String>) -> Self {
        let title = title.into();
        self.title = if title.is_empty() { None } else { Some(title) };
        self
    }

    /// Sets an optional subject line (Android `Intent.EXTRA_SUBJECT`; falls back to Web
    /// `ShareData.title` when `title` is unset).
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        let subject = subject.into();
        self.subject = if subject.is_empty() { None } else { Some(subject) };
        self
    }

    /// The text payload to share.
    pub fn text_content(&self) -> &str {
        &self.text
    }

    /// The optional chooser title.
    pub fn title_text(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The optional subject line.
    pub fn subject_text(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// Validates the request before passing it to a platform host.
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.text.is_empty() {
            return Err("nothing to share".into());
        }
        if self.text.contains('\0')
            || self.title.as_deref().is_some_and(|s| s.contains('\0'))
            || self.subject.as_deref().is_some_and(|s| s.contains('\0'))
        {
            return Err("share text contains a NUL character".into());
        }
        Ok(())
    }

    /// Reports whether this platform can present a share sheet in the current environment.
    ///
    /// Returns `false` in headless/test runs, on desktop platforms, and in browsers without
    /// `navigator.share`.
    pub fn is_supported() -> bool {
        if headless() {
            return false;
        }
        system::is_supported()
    }

    /// Presents the system share sheet and invokes `reply` once with the [`ShareResult`].
    ///
    /// Invalid requests (empty text or embedded NULs) fail immediately with
    /// [`ShareResult::Failed`]. On headless runs and desktop platforms, `reply` runs inline with
    /// [`ShareResult::Unsupported`].
    pub fn share_then(self, reply: impl FnOnce(ShareResult) + 'static) {
        if let Err(err) = self.validate() {
            reply(ShareResult::Failed(err));
            return;
        }
        if headless() {
            reply(ShareResult::Unsupported);
            return;
        }
        system::share(self, reply);
    }
}

/// Convenience helper: shares `text` using the platform's system share sheet.
pub fn share_text(text: impl Into<String>, reply: impl FnOnce(ShareResult) + 'static) {
    ShareRequest::text(text).share_then(reply);
}

impl crate::Tx {
    /// Shares plain `text` through the platform's system share sheet (Android `ACTION_SEND`
    /// chooser, Web `navigator.share`). Does nothing on platforms without a share sheet; use
    /// [`Self::share_then`] to observe [`ShareResult::Unsupported`] and offer a fallback.
    pub fn share_text(&mut self, text: impl Into<String>) {
        ShareRequest::text(text).share_then(|_| {});
    }

    /// Presents a [`ShareRequest`] through the platform's system share sheet. Use
    /// [`Self::share_then`] to observe the [`ShareResult`].
    pub fn share(&mut self, request: ShareRequest) {
        request.share_then(|_| {});
    }

    /// Presents a [`ShareRequest`] through the platform's system share sheet and invokes `reply`
    /// once with the [`ShareResult`].
    pub fn share_then(&mut self, request: ShareRequest, reply: impl FnOnce(ShareResult) + 'static) {
        request.share_then(reply);
    }
}

fn headless() -> bool {
    cfg!(test)
        || crate::credentials::headless_runtime_noted()
        || crate::tooling::headless_run().is_some()
        || crate::is_headless()
}

#[cfg(target_os = "android")]
use android as system;
#[cfg(target_arch = "wasm32")]
use web as system;

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
mod system {
    use super::{ShareRequest, ShareResult};

    pub(super) fn is_supported() -> bool {
        false
    }

    pub(super) fn share(_request: ShareRequest, reply: impl FnOnce(ShareResult) + 'static) {
        reply(ShareResult::Unsupported);
    }
}

#[cfg(test)]
#[path = "share/tests.rs"]
mod tests;
