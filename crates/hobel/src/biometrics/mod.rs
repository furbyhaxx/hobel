//! Ask Android to authenticate the current device user. No biometric data leaves Android.
//!
//! Use this for a local confirmation, not as a sign-in to a remote service. Other platforms
//! and headless runs return [`BiometricResult::Unsupported`].

/// Whether the device can authenticate with the requested methods right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiometricAvailability {
    /// At least one allowed authentication method is ready.
    Available,
    /// The device has an allowed method, but the user hasn't set it up yet.
    NotEnrolled,
    /// No allowed method is usable right now, or the app lacks permission.
    Unavailable,
    /// This platform doesn't provide device authentication through Hobel.
    Unsupported,
}

/// The outcome of one authentication prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BiometricResult {
    /// The system authenticated the user.
    Authenticated,
    /// The user or system cancelled the prompt.
    Cancelled,
    /// The allowed method can't be used right now.
    Unavailable,
    /// No allowed authentication method is set up on the device.
    NotEnrolled,
    /// This platform doesn't provide device authentication through Hobel.
    Unsupported,
    /// The request was invalid, could not start, or failed to complete.
    Failed(String),
}

/// Text and allowed authentication methods for the system prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BiometricPromptSpec {
    pub(crate) title: String,
    pub(crate) subtitle: String,
    pub(crate) description: String,
    pub(crate) cancel_label: String,
    pub(crate) allow_device_credential: bool,
}

impl Default for BiometricPromptSpec {
    fn default() -> Self {
        Self {
            title: "Authenticate".into(),
            subtitle: String::new(),
            description: String::new(),
            cancel_label: "Cancel".into(),
            allow_device_credential: false,
        }
    }
}

impl BiometricPromptSpec {
    /// Starts with an authentication title, a cancel button, and no other text.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the required title. It must not be blank.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the optional subtitle.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// Sets the optional description.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// Sets the cancel button label for biometric-only prompts. It must not be blank.
    /// Android supplies its own buttons when PIN, pattern, or password is allowed.
    pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_label = label.into();
        self
    }

    /// Also allows the device's PIN, pattern, or password on Android 10 and later.
    /// Android 9 still offers biometrics only.
    pub fn allow_device_credential(mut self, allow: bool) -> Self {
        self.allow_device_credential = allow;
        self
    }

    /// Checks whether the authentication methods allowed by this prompt are available.
    pub fn availability(&self) -> BiometricAvailability {
        availability_for(self.allow_device_credential)
    }

    /// Shows the prompt and calls `reply` once on the UI thread. Call from the UI thread;
    /// an unsupported platform or invalid request can reply immediately.
    /// Use an app handle to update Hobel state from an asynchronous reply.
    pub fn authenticate_then(self, reply: impl FnOnce(BiometricResult) + 'static) {
        if crate::system_ui::headless() || !cfg!(target_os = "android") {
            reply(BiometricResult::Unsupported);
            return;
        }
        if let Err(error) = self.validate() {
            reply(BiometricResult::Failed(error.into()));
        } else {
            #[cfg(target_os = "android")]
            crate::platform::android::system_api::authenticate(self, reply);
        }
    }

    fn validate(&self) -> Result<(), &'static str> {
        if self.title.trim().is_empty() {
            return Err("biometric prompt title must not be blank");
        }
        if self.cancel_label.trim().is_empty() {
            return Err("biometric prompt cancel label must not be blank");
        }
        Ok(())
    }
}

/// Checks whether a biometric-only prompt is available without prompting the user.
pub fn availability() -> BiometricAvailability {
    availability_for(false)
}

fn availability_for(allow_device_credential: bool) -> BiometricAvailability {
    if crate::system_ui::headless() {
        return BiometricAvailability::Unsupported;
    }
    #[cfg(target_os = "android")]
    {
        crate::platform::android::system_api::biometric_availability(allow_device_credential)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = allow_device_credential;
        BiometricAvailability::Unsupported
    }
}

impl crate::Tx {
    /// Shows the system authentication prompt. See [`BiometricPromptSpec::authenticate_then`].
    pub fn authenticate_biometrics(
        &mut self,
        spec: BiometricPromptSpec,
        reply: impl FnOnce(BiometricResult) + 'static,
    ) {
        spec.authenticate_then(reply);
    }
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn android_availability(code: i32) -> BiometricAvailability {
    match code {
        0 => BiometricAvailability::Available,
        11 | 14 => BiometricAvailability::NotEnrolled,
        -1 => BiometricAvailability::Unsupported,
        _ => BiometricAvailability::Unavailable,
    }
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn android_result(code: i32, message: Option<String>) -> BiometricResult {
    match code {
        0 => BiometricResult::Authenticated,
        5 | 10 => BiometricResult::Cancelled,
        1 | 7 | 9 | 12 | 15 => BiometricResult::Unavailable,
        11 | 14 => BiometricResult::NotEnrolled,
        -1 => BiometricResult::Unsupported,
        _ => BiometricResult::Failed(
            message
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| format!("Android authentication failed ({code})")),
        ),
    }
}

#[cfg(test)]
mod tests;
