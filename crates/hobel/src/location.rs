//! Request a single foreground location fix on Android or the web.
//!
//! Android apps must declare `ACCESS_COARSE_LOCATION`, and also `ACCESS_FINE_LOCATION` to
//! request precise access. Web geolocation requires a secure context. Desktop, iOS, and
//! headless runs return [`LocationResult::Unsupported`].

use std::time::Duration;

use crate::Tx;

#[cfg(target_os = "android")]
use crate::platform::android::bridge::request_location as request;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
use web::request;

/// Desired precision for one location fix.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LocationAccuracy {
    /// Prefer approximate location and lower power use. A browser may still provide a precise fix.
    #[default]
    Coarse,
    /// Prefer a precise fix; the platform may still return an approximate fix.
    Fine,
}

/// A position and the measurements available with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocationFix {
    latitude: f64,
    longitude: f64,
    accuracy_m: Option<f32>,
    altitude_m: Option<f64>,
    timestamp_ms: Option<u64>,
}

impl LocationFix {
    /// Latitude in degrees, between −90 and 90.
    pub fn latitude(&self) -> f64 {
        self.latitude
    }
    /// Longitude in degrees, between −180 and 180.
    pub fn longitude(&self) -> f64 {
        self.longitude
    }
    /// Horizontal accuracy in meters, when reported by the platform.
    pub fn accuracy_m(&self) -> Option<f32> {
        self.accuracy_m
    }
    /// Altitude in meters above the WGS84 ellipsoid, when available.
    pub fn altitude_m(&self) -> Option<f64> {
        self.altitude_m
    }
    /// The time of the fix in milliseconds since the Unix epoch, when available.
    pub fn timestamp_ms(&self) -> Option<u64> {
        self.timestamp_ms
    }

    #[cfg(any(target_os = "android", target_arch = "wasm32", test))]
    fn from_platform(
        latitude: f64,
        longitude: f64,
        accuracy_m: Option<f32>,
        altitude_m: Option<f64>,
        timestamp_ms: Option<u64>,
    ) -> LocationResult {
        if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
            return LocationResult::Failed("platform returned invalid location coordinates".into());
        }
        LocationResult::Fix(Self {
            latitude,
            longitude,
            accuracy_m: accuracy_m.filter(|m| m.is_finite() && *m >= 0.0),
            altitude_m: altitude_m.filter(|m| m.is_finite()),
            timestamp_ms,
        })
    }
}

/// Outcome of asking for one location fix.
#[derive(Clone, Debug, PartialEq)]
pub enum LocationResult {
    /// The platform supplied a position.
    Fix(LocationFix),
    /// The app did not get permission to access location.
    Denied,
    /// Location services are disabled or could not provide a fix.
    Unavailable,
    /// This platform or environment has no location integration.
    Unsupported,
    /// The request was invalid, timed out, or otherwise failed.
    Failed(String),
}

/// Options for one location fix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocationRequest {
    accuracy: LocationAccuracy,
    timeout: Duration,
}

impl Default for LocationRequest {
    fn default() -> Self {
        Self {
            accuracy: LocationAccuracy::Coarse,
            timeout: Duration::from_secs(15),
        }
    }
}

impl LocationRequest {
    /// Creates a coarse request with a 15-second timeout.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the preferred accuracy of the fix.
    pub fn accuracy(mut self, accuracy: LocationAccuracy) -> Self {
        self.accuracy = accuracy;
        self
    }

    /// Sets how long to wait for a fix after permission is granted. Accepts 1 ms to
    /// `u32::MAX` ms, rounded down to whole milliseconds.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Requests a position and calls `reply` once on the UI thread. Call in response to
    /// a user action. Invalid requests and unsupported platforms reply inline.
    pub fn request_then(self, reply: impl FnOnce(LocationResult) + 'static) {
        let Some(ms) = self.timeout_ms() else {
            reply(LocationResult::Failed(
                "location timeout must be between 1 and 4294967295 milliseconds".into(),
            ));
            return;
        };
        if cfg!(test)
            || crate::credentials::headless_runtime_noted()
            || crate::tooling::headless_run().is_some()
            || crate::is_headless()
        {
            reply(LocationResult::Unsupported);
            return;
        }
        request(self.accuracy, ms, reply);
    }

    fn timeout_ms(self) -> Option<u32> {
        u32::try_from(self.timeout.as_millis())
            .ok()
            .filter(|&ms| ms > 0)
    }
}

impl Tx {
    /// Requests one location fix during a user action, using [`LocationRequest::request_then`].
    /// Use an app handle to update Hobel state from the reply.
    ///
    /// ```no_run
    /// use hobel::{LocationRequest, LocationResult, el};
    /// let _ = el().on_press_tx(|_: &mut (), tx| {
    ///     tx.request_location(LocationRequest::new(), |result| {
    ///         if let LocationResult::Fix(fix) = result {
    ///             println!("{}, {}", fix.latitude(), fix.longitude());
    ///         }
    ///     });
    /// });
    /// ```
    pub fn request_location(
        &mut self,
        request: LocationRequest,
        reply: impl FnOnce(LocationResult) + 'static,
    ) {
        request.request_then(reply);
    }
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
fn request(_: LocationAccuracy, _: u32, reply: impl FnOnce(LocationResult) + 'static) {
    reply(LocationResult::Unsupported);
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn android_result(
    status: i32,
    latitude: f64,
    longitude: f64,
    accuracy: f32,
    altitude: f64,
    timestamp: i64,
    message: Option<String>,
) -> LocationResult {
    match status {
        0 => LocationFix::from_platform(
            latitude,
            longitude,
            Some(accuracy),
            Some(altitude),
            u64::try_from(timestamp).ok(),
        ),
        1 => LocationResult::Denied,
        2 => LocationResult::Unavailable,
        3 => LocationResult::Unsupported,
        4 => LocationResult::Failed("location request timed out".into()),
        _ => LocationResult::Failed(
            message.unwrap_or_else(|| "Android location request failed".into()),
        ),
    }
}

#[cfg(test)]
mod tests;
