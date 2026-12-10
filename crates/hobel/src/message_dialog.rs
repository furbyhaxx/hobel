//! Native modal message dialogs for questions and fatal notices.
//!
//! Unlike in-window overlays such as `hobel-kit`'s `Dialog`, [`MessageDialog`] talks directly to
//! the operating system. Desktop apps can show a blocking dialog before `App::run`, when startup
//! fails, or to confirm an action during `on_close` or `on_quit`.
//!
//! - **macOS**: AppKit `NSAlert` (`setMessageText:`, `setInformativeText:`, `setAlertStyle:`,
//!   `addButtonWithTitle:`, `runModal`), calling `NSApplication.sharedApplication` first so it
//!   works before any window exists. Must be invoked on the main thread; returns
//!   [`MessageResult::Unsupported`] if called off the main thread.
//! - **Windows**: Win32 `TaskDialogIndirect` loaded dynamically from `comctl32.dll` (via
//!   `LOAD_LIBRARY_SEARCH_SYSTEM32`) so binaries without a Common Controls v6 manifest still
//!   launch cleanly and fall back automatically to `MessageBoxW`.
//! - **Linux**: `zenity` with `kdialog` fallback when a graphical session (`DISPLAY` or
//!   `WAYLAND_DISPLAY`) is present; returns [`MessageResult::Unsupported`] when headless or when
//!   neither helper is installed (never panics).
//! - **Android**: [`MessageDialog::show_then`] presents an `AlertDialog` without blocking when
//!   called on the UI thread with an attached `Activity`.
//! - **Web, iOS, and headless runs**: return [`MessageResult::Unsupported`].

#[cfg(any(test, target_os = "android"))]
pub(crate) mod android;
#[cfg(any(test, target_os = "linux"))]
mod linux;
#[cfg(any(test, target_os = "macos"))]
mod macos;
#[cfg(test)]
mod tests;
#[cfg(any(test, target_os = "windows"))]
mod windows;

/// Severity and system icon shown by a [`MessageDialog`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MessageKind {
    /// Informational notice (default).
    #[default]
    Info,
    /// Caution or confirmation before an important action.
    Warning,
    /// Critical failure or error condition.
    Error,
}

/// Semantic role of a [`MessageButton`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MessageButtonRole {
    /// Standard action button.
    #[default]
    Normal,
    /// Primary / default action button activated by Enter / Return.
    Default,
    /// Cancel / dismiss button activated by Escape or closing the dialog.
    Cancel,
    /// Destructive action button (styled as destructive on macOS 11+ via
    /// `NSButton::setHasDestructiveAction`).
    Destructive,
}

/// A button shown in a [`MessageDialog`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MessageButton {
    label: String,
    role: MessageButtonRole,
}

impl MessageButton {
    /// Creates a standard action button with `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), role: MessageButtonRole::Normal }
    }

    /// Creates a primary / default action button activated by Enter / Return.
    pub fn default_action(label: impl Into<String>) -> Self {
        Self { label: label.into(), role: MessageButtonRole::Default }
    }

    /// Creates a cancel button activated by Escape or dismissing the dialog.
    pub fn cancel(label: impl Into<String>) -> Self {
        Self { label: label.into(), role: MessageButtonRole::Cancel }
    }

    /// Creates a destructive action button (for example `"Quit Anyway"` or `"Delete"`).
    pub fn destructive(label: impl Into<String>) -> Self {
        Self { label: label.into(), role: MessageButtonRole::Destructive }
    }

    /// Overrides the button's semantic [`MessageButtonRole`].
    pub fn with_role(mut self, role: MessageButtonRole) -> Self {
        self.role = role;
        self
    }

    /// The button's visible text label.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The button's semantic role.
    pub fn role(&self) -> MessageButtonRole {
        self.role
    }
}

impl From<&str> for MessageButton {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for MessageButton {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// Outcome of presenting a [`MessageDialog`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MessageResult {
    /// The user clicked the button at this 0-based index into
    /// [`MessageDialog::effective_buttons`].
    Clicked(usize),
    /// The dialog was shown and dismissed without selecting a button (or closed when no button had
    /// [`MessageButtonRole::Cancel`]).
    Dismissed,
    /// No native message dialog could be shown on this platform or environment (for example
    /// headless mode, Web, iOS, Android without an attached `Activity`, off-main-thread macOS,
    /// or Linux without `zenity` / `kdialog`). Apps can fall back to an in-window dialog.
    Unsupported,
}

impl MessageResult {
    /// Returns the clicked button index, or `None` if dismissed or unsupported.
    pub fn clicked(self) -> Option<usize> {
        match self {
            Self::Clicked(index) => Some(index),
            Self::Dismissed | Self::Unsupported => None,
        }
    }

    /// Returns `true` if the dialog was dismissed without selecting a button.
    pub fn is_dismissed(self) -> bool {
        matches!(self, Self::Dismissed)
    }

    /// Returns `true` if a native dialog was presented (either clicked or dismissed).
    pub fn is_supported(self) -> bool {
        !matches!(self, Self::Unsupported)
    }
}

/// Builder for a platform-native modal message dialog.
///
/// Desktop dialogs work before any Hobel window exists, including on early startup errors and
/// during `on_close` / `on_quit` shutdown hooks. On Android, use [`Self::show_then`].
/// When no buttons are configured, a single default `"OK"` button is presented.
///
/// ```no_run
/// use hobel::{MessageButton, MessageDialog};
///
/// let answer = MessageDialog::warning("Quit with running tasks?")
///     .title("Confirm Quit")
///     .detail("Background uploads will be cancelled if you quit now.")
///     .button(MessageButton::destructive("Quit"))
///     .button(MessageButton::cancel("Cancel"))
///     .show();
/// if answer == Some(0) {
///     // Proceed with quit.
/// }
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MessageDialog {
    title: String,
    message: String,
    detail: Option<String>,
    kind: MessageKind,
    buttons: Vec<MessageButton>,
}

impl MessageDialog {
    /// Creates an informational dialog with the primary `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self::info(message)
    }

    /// Creates an informational dialog ([`MessageKind::Info`]).
    pub fn info(message: impl Into<String>) -> Self {
        Self {
            title: String::new(),
            message: message.into(),
            detail: None,
            kind: MessageKind::Info,
            buttons: Vec::new(),
        }
    }

    /// Creates a warning dialog ([`MessageKind::Warning`]).
    pub fn warning(message: impl Into<String>) -> Self {
        Self::info(message).kind(MessageKind::Warning)
    }

    /// Creates an error dialog ([`MessageKind::Error`]).
    pub fn error(message: impl Into<String>) -> Self {
        Self::info(message).kind(MessageKind::Error)
    }

    /// Sets the dialog window title (shown in the titlebar on Windows and Linux, and used as a
    /// fallback heading on macOS if `message` is empty).
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the primary message heading.
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = message.into();
        self
    }

    /// Sets optional secondary explanatory text shown below the primary message.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        let text = detail.into();
        self.detail = if text.is_empty() { None } else { Some(text) };
        self
    }

    /// Sets the dialog severity ([`MessageKind`]).
    pub fn kind(mut self, kind: MessageKind) -> Self {
        self.kind = kind;
        self
    }

    /// Appends one button to the dialog.
    pub fn button(mut self, button: impl Into<MessageButton>) -> Self {
        self.buttons.push(button.into());
        self
    }

    /// Appends multiple buttons to the dialog.
    pub fn buttons<I, B>(mut self, buttons: I) -> Self
    where
        I: IntoIterator<Item = B>,
        B: Into<MessageButton>,
    {
        self.buttons.extend(buttons.into_iter().map(Into::into));
        self
    }

    /// Convenience helper that appends a primary default button and a cancel button.
    pub fn ok_cancel(
        self,
        ok_label: impl Into<String>,
        cancel_label: impl Into<String>,
    ) -> Self {
        self.button(MessageButton::default_action(ok_label))
            .button(MessageButton::cancel(cancel_label))
    }

    /// Configured window title (empty if unset).
    pub fn title_text(&self) -> &str {
        &self.title
    }

    /// Configured primary message text.
    pub fn message_text(&self) -> &str {
        &self.message
    }

    /// Configured secondary detail text, if any.
    pub fn detail_text(&self) -> Option<&str> {
        self.detail.as_deref()
    }

    /// Configured severity kind.
    pub fn message_kind(&self) -> MessageKind {
        self.kind
    }

    /// Explicitly configured buttons (may be empty before [`Self::effective_buttons`] applies the
    /// default `"OK"` button).
    pub fn button_list(&self) -> &[MessageButton] {
        &self.buttons
    }

    /// Returns the buttons that will be presented, defaulting to a single `"OK"` default button
    /// when no buttons were added.
    pub fn effective_buttons(&self) -> Vec<MessageButton> {
        if self.buttons.is_empty() {
            vec![MessageButton::default_action("OK")]
        } else {
            self.buttons.clone()
        }
    }

    /// Resolves the 0-based index of the default button in [`Self::effective_buttons`]:
    ///
    /// 1. The first button with [`MessageButtonRole::Default`].
    /// 2. Otherwise the first button with [`MessageButtonRole::Normal`].
    /// 3. Otherwise the first button with [`MessageButtonRole::Cancel`] (avoiding accidental Enter
    ///    activation of a destructive button unless it was explicitly marked `Default`).
    /// 4. Otherwise `0`.
    pub fn default_button_index(&self) -> Option<usize> {
        let buttons = self.effective_buttons();
        resolve_default_button_index(&buttons)
    }

    /// Resolves the 0-based index of the first button with [`MessageButtonRole::Cancel`] in
    /// [`Self::effective_buttons`], if any.
    pub fn cancel_button_index(&self) -> Option<usize> {
        let buttons = self.effective_buttons();
        resolve_cancel_button_index(&buttons)
    }

    /// Reports whether blocking native message dialogs ([`Self::try_show`]) are available.
    ///
    /// Always returns `false` in headless/test runs and on Web, Android, and iOS.
    pub fn is_supported() -> bool {
        if headless() {
            return false;
        }
        system::is_supported()
    }

    /// Presents the native modal message dialog and returns the full [`MessageResult`], letting
    /// callers distinguish user dismissal ([`MessageResult::Dismissed`]) from an unavailable
    /// platform backend ([`MessageResult::Unsupported`]).
    ///
    /// On Android, Web, iOS, and in headless runs and tests, this returns
    /// [`MessageResult::Unsupported`] without showing UI. On Android, use [`Self::show_then`].
    pub fn try_show(&self) -> MessageResult {
        if headless() {
            return MessageResult::Unsupported;
        }
        system::show(self)
    }

    /// Presents the native modal message dialog and returns the 0-based index of the clicked
    /// button, or `None` if dismissed or unsupported.
    ///
    /// On Android this always returns `None`. Use [`Self::show_then`] instead.
    pub fn show(&self) -> Option<usize> {
        self.try_show().clicked()
    }

    /// Presents the dialog and calls `callback` once with its result.
    ///
    /// On Android, call this on the Hobel UI thread. Presentation returns immediately and the
    /// result arrives on that thread. If no Activity can present it, the callback receives
    /// [`MessageResult::Unsupported`]; it may run inline if there is no Hobel host on this thread.
    /// Back and outside taps select the first cancel button, or return [`MessageResult::Dismissed`]
    /// when there is none.
    ///
    /// On other platforms, this calls [`Self::try_show`] and delivers the result inline.
    pub fn show_then(self, callback: impl FnOnce(MessageResult) + 'static) {
        #[cfg(target_os = "android")]
        if !headless() {
            android::show(self, callback);
            return;
        }
        callback(self.try_show());
    }
}

pub(crate) fn resolve_default_button_index(buttons: &[MessageButton]) -> Option<usize> {
    if buttons.is_empty() {
        return None;
    }
    buttons
        .iter()
        .position(|b| b.role() == MessageButtonRole::Default)
        .or_else(|| buttons.iter().position(|b| b.role() == MessageButtonRole::Normal))
        .or_else(|| buttons.iter().position(|b| b.role() == MessageButtonRole::Cancel))
        .or(Some(0))
}

pub(crate) fn resolve_cancel_button_index(buttons: &[MessageButton]) -> Option<usize> {
    buttons.iter().position(|b| b.role() == MessageButtonRole::Cancel)
}

#[cfg(any(test, target_os = "android", target_os = "windows", target_os = "linux"))]
pub(crate) fn combined_body(message: &str, detail: Option<&str>) -> String {
    match (message.is_empty(), detail.filter(|d| !d.is_empty())) {
        (false, Some(detail)) => format!("{message}\n\n{detail}"),
        (false, None) => message.to_owned(),
        (true, Some(detail)) => detail.to_owned(),
        (true, None) => String::new(),
    }
}

fn headless() -> bool {
    cfg!(test)
        || crate::credentials::headless_runtime_noted()
        || crate::tooling::headless_run().is_some()
        || crate::is_headless()
}

#[cfg(target_os = "macos")]
use macos::live as system;
#[cfg(target_os = "windows")]
use windows::live as system;
#[cfg(target_os = "linux")]
use linux::live as system;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod system {
    use super::{MessageDialog, MessageResult};

    pub(super) fn is_supported() -> bool {
        false
    }

    pub(super) fn show(_dialog: &MessageDialog) -> MessageResult {
        MessageResult::Unsupported
    }
}
