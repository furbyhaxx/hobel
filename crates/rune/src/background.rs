//! Schedule periodic work with Android's framework job scheduler.

use std::fmt;

/// A periodic job and the constraints Android should honor before starting it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackgroundTask {
    /// An app-local job ID in `0..=i32::MAX`. Reusing an ID replaces its previous job.
    pub id: u32,
    /// Minimum time between runs in minutes (at least 15). Android may defer a run.
    pub interval_mins: u32,
    /// Require network connectivity.
    pub require_network: bool,
    /// Require unmetered connectivity; implies `require_network`.
    pub require_unmetered: bool,
    /// Only run while the device is charging.
    pub require_charging: bool,
    /// Keep the job scheduled across a reboot. The manifest needs `RECEIVE_BOOT_COMPLETED`.
    pub persisted: bool,
}

/// Why an operation on the job scheduler did not succeed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackgroundError {
    /// The scheduler is unavailable or not enabled in the app's manifest.
    Unsupported,
    /// The job ID or interval is outside the supported range.
    InvalidTask(&'static str),
    /// Android did not accept the operation.
    Failed(String),
}

impl fmt::Display for BackgroundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => f.write_str("background jobs are unsupported"),
            Self::InvalidTask(message) => f.write_str(message),
            Self::Failed(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for BackgroundError {}

fn validate_id(id: u32) -> Result<i32, BackgroundError> {
    i32::try_from(id).map_err(|_| BackgroundError::InvalidTask("job ID exceeds i32::MAX"))
}

impl BackgroundTask {
    fn validate(self) -> Result<(i32, i64), BackgroundError> {
        let id = validate_id(self.id)?;
        if self.interval_mins < 15 {
            return Err(BackgroundError::InvalidTask("job interval must be at least 15 minutes"));
        }
        Ok((id, i64::from(self.interval_mins) * 60_000))
    }
}

/// Schedules or replaces a periodic job. Enable `android-app --background-jobs` first.
/// Returns [`BackgroundError::Unsupported`] on desktop, web and headless hosts.
pub fn schedule(task: BackgroundTask) -> Result<(), BackgroundError> {
    let (id, interval_ms) = task.validate()?;
    #[cfg(target_os = "android")]
    if !crate::share::headless() {
        return crate::platform::android::bridge::jobs::schedule(id, interval_ms, task);
    }
    let _ = (id, interval_ms);
    Err(BackgroundError::Unsupported)
}

/// Cancels the periodic job with this ID. An already-running callback may finish.
pub fn cancel(id: u32) -> Result<(), BackgroundError> {
    let id = validate_id(id)?;
    #[cfg(target_os = "android")]
    if !crate::share::headless() {
        return crate::platform::android::bridge::jobs::cancel(id);
    }
    let _ = id;
    Err(BackgroundError::Unsupported)
}

#[cfg(any(target_os = "android", test))]
#[derive(Default)]
struct Handler(std::sync::Mutex<Option<fn(u32)>>);

#[cfg(any(target_os = "android", test))]
impl Handler {
    fn set(&self, callback: fn(u32)) { *crate::sync::lock_unpoisoned(&self.0) = Some(callback); }

    fn run(&self, id: u32) -> bool {
        let callback = *crate::sync::lock_unpoisoned(&self.0);
        if let Some(callback) = callback {
            callback(id);
            true
        } else { false }
    }
}

#[cfg(target_os = "android")]
static HANDLER: std::sync::LazyLock<Handler> = std::sync::LazyLock::new(Handler::default);

/// Installs or replaces the process-wide Android job handler. Register it in the
/// `android_main!` entry function (not in a window hook) so a cold job can find it. Android
/// runs it on a worker thread without a window. Do the work before returning.
pub fn on_run(callback: fn(u32)) -> Result<(), BackgroundError> {
    #[cfg(target_os = "android")]
    if !crate::share::headless() {
        HANDLER.set(callback);
        return Ok(());
    }
    let _ = callback;
    Err(BackgroundError::Unsupported)
}

#[cfg(target_os = "android")]
pub(crate) fn run_android(id: u32) -> bool { HANDLER.run(id) }

#[cfg(target_os = "android")]
pub(crate) fn has_android_handler() -> bool { crate::sync::lock_unpoisoned(&HANDLER.0).is_some() }

#[cfg(test)]
#[path = "background/tests.rs"]
mod tests;
