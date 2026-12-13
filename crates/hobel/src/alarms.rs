//! Android wake-up clocks and notification reminders. Calls complete once, possibly inline.
//! Send UI changes back through [`crate::AppHandle`]. Other hosts return [`Error::Unsupported`].

use serde_json::{Value, json};
use std::sync::{Arc, Mutex, Weak};
use std::{fmt, time::Duration};

type Wake = dyn Fn() + Send + Sync;
static LISTENERS: Mutex<Vec<Weak<Wake>>> = Mutex::new(Vec::new());

/// Keeps an in-app ring listener alive until dropped.
#[must_use]
pub struct Subscription {
    _wake: Arc<Wake>,
}

/// Request a fresh [`list`] when the active alarms change while the app is open.
/// This listener never starts the app. Also refresh on launch and resume.
pub fn subscribe(wake: impl Fn() + Send + Sync + 'static) -> Subscription {
    let wake: Arc<Wake> = Arc::new(wake);
    let mut listeners = crate::sync::lock_unpoisoned(&LISTENERS);
    listeners.retain(|s| s.strong_count() != 0);
    listeners.push(Arc::downgrade(&wake));
    Subscription { _wake: wake }
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn changed() {
    let listeners: Vec<_> = crate::sync::lock_unpoisoned(&LISTENERS)
        .iter()
        .filter_map(Weak::upgrade)
        .collect();
    for wake in listeners {
        wake();
    }
}

/// A request that could not be completed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The current host or build lacks this capability.
    Unsupported,
    /// Grant Alarms & reminders access before trying again.
    ExactAccessRequired,
    /// Notifications or the selected channel are disabled.
    NotificationsBlocked,
    /// A field or combination is invalid.
    Invalid(String),
    /// The requested definition no longer exists.
    Missing,
    /// The worker is full or there is no foreground activity for a prompt.
    Busy,
    /// This occurrence has already ended or been replaced.
    Stale,
    /// Storage, playback or Android rejected the request.
    Failed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unsupported => "Alarm feature unavailable on this host",
            Self::ExactAccessRequired => "Allow Alarms & reminders in Settings",
            Self::NotificationsBlocked => "Enable notifications and the alarm channel",
            Self::Invalid(s) | Self::Failed(s) => s,
            Self::Missing => "Alarm not found",
            Self::Busy => "Try again with the app open",
            Self::Stale => "This alarm is no longer ringing",
        })
    }
}
impl std::error::Error for Error {}

/// A single instant, elapsed timer or recurring civil time in the device zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct When(Rule);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    At(i64),
    After(Duration),
    Local {
        hour: u8,
        minute: u8,
        repeat: Repeat,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Repeat {
    Once,
    Daily,
    Weekly(u8),
}

impl When {
    /// A future Unix timestamp in milliseconds.
    pub fn at(millis: i64) -> Self {
        Self(Rule::At(millis))
    }
    /// A positive elapsed interval, rounded up to milliseconds.
    pub fn after(delay: Duration) -> Self {
        Self(Rule::After(delay))
    }
    /// The next occurrence of this local time, once.
    pub fn once_local(hour: u8, minute: u8) -> Self {
        Self(Rule::Local {
            hour,
            minute,
            repeat: Repeat::Once,
        })
    }
    /// Every day at this local time.
    pub fn daily_local(hour: u8, minute: u8) -> Self {
        Self(Rule::Local {
            hour,
            minute,
            repeat: Repeat::Daily,
        })
    }
    /// Selected weekdays at this local time. Bit zero is Monday, bit six Sunday.
    pub fn weekly_local(hour: u8, minute: u8, days: u8) -> Self {
        Self(Rule::Local {
            hour,
            minute,
            repeat: Repeat::Weekly(days),
        })
    }

    fn encode(self, mut request: Value) -> Result<Value, Error> {
        match self.0 {
            Rule::At(ms) if ms > 0 => {
                request["when"] = "at".into();
                request["millis"] = ms.into();
            }
            Rule::After(delay) if !delay.is_zero() => {
                let ms = i64::try_from(delay.as_nanos().div_ceil(1_000_000))
                    .map_err(|_| Error::Invalid("Timer is too long".into()))?;
                request["when"] = "after".into();
                request["millis"] = ms.into();
            }
            Rule::Local {
                hour,
                minute,
                repeat,
            } if hour < 24 && minute < 60 => {
                let (kind, days) = match repeat {
                    Repeat::Once => ("once", 0),
                    Repeat::Daily => ("daily", 127),
                    Repeat::Weekly(days @ 1..=127) => ("weekly", days),
                    Repeat::Weekly(_) => {
                        return Err(Error::Invalid("Select valid weekdays".into()));
                    }
                };
                request["when"] = kind.into();
                request["hour"] = hour.into();
                request["minute"] = minute.into();
                request["days"] = days.into();
            }
            _ => return Err(Error::Invalid("Invalid alarm time".into())),
        }
        Ok(request)
    }
}

/// How tightly Android should schedule a notification reminder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Timing {
    /// May wait through idle.
    #[default]
    Flexible,
    /// Inexact, eligible for delivery during idle.
    WhileIdle,
    /// Exact while awake, subject to Doze.
    Exact,
    /// Exact, eligible during idle and subject to Android idle quotas.
    ExactWhileIdle,
}

/// A scheduled notification. Use [`AlarmClock`] for looping sound and snooze.
#[derive(Clone, Debug)]
#[must_use]
pub struct Alarm {
    id: String,
    when: When,
    title: String,
    body: String,
    sound: bool,
    timing: Timing,
}

impl Alarm {
    /// A flexible silent reminder. Reuse the ID to replace it.
    pub fn new(id: impl Into<String>, when: When, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            when,
            title: title.into(),
            body: String::new(),
            sound: false,
            timing: Timing::Flexible,
        }
    }
    /// Set the notification body.
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }
    /// Select the notification channel with or without sound.
    pub fn sound(mut self, sound: bool) -> Self {
        self.sound = sound;
        self
    }
    /// Select delivery precision. Exact requests never silently fall back.
    pub fn timing(mut self, timing: Timing) -> Self {
        self.timing = timing;
        self
    }
}

/// Clock audio source. Android's alarm volume and audio policy apply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Default system alarm sound.
    System,
    /// Vibration only.
    Silent,
    /// Android raw resource name without the extension, e.g. `hobel_alarm_bell`.
    Bundled(String),
}

impl Tone {
    fn name(&self) -> Result<&str, Error> {
        match self {
            Self::System => Ok("system"),
            Self::Silent => Ok("silent"),
            Self::Bundled(s)
                if s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                    && s.bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
                    && !matches!(s.as_str(), "system" | "silent") =>
            {
                Ok(s)
            }
            _ => Err(Error::Invalid("Invalid raw alarm sound name".into())),
        }
    }
}

/// An exact wake-up owned and played by the app, including before first unlock.
#[derive(Clone, Debug)]
#[must_use]
pub struct AlarmClock {
    id: String,
    when: When,
    label: String,
    tone: Tone,
    vibrate: bool,
    snooze: Duration,
    ring: Duration,
}

impl AlarmClock {
    /// System tone and vibration, ten-minute snooze and fifteen-minute timeout.
    pub fn new(id: impl Into<String>, when: When, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            when,
            label: label.into(),
            tone: Tone::System,
            vibrate: true,
            snooze: Duration::from_secs(600),
            ring: Duration::from_secs(900),
        }
    }
    /// Select the sound, or [`Tone::Silent`] for vibration only.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
    /// Request vibration if the device supports it.
    pub fn vibrate(mut self, enabled: bool) -> Self {
        self.vibrate = enabled;
        self
    }
    /// Set the snooze interval in whole minutes, from 1 to 60.
    pub fn snooze_for(mut self, duration: Duration) -> Self {
        self.snooze = duration;
        self
    }
    /// Set the auto-silence interval in whole minutes, from 1 to 60.
    pub fn ring_for(mut self, duration: Duration) -> Self {
        self.ring = duration;
        self
    }

    fn request(self) -> Result<Value, Error> {
        fn minutes(d: Duration) -> Result<u64, Error> {
            let m = d.as_secs() / 60;
            if !(1..=60).contains(&m) || d != Duration::from_secs(m * 60) {
                return Err(Error::Invalid("Choose 1–60 whole minutes".into()));
            }
            Ok(m)
        }
        if self.tone == Tone::Silent && !self.vibrate {
            return Err(Error::Invalid("Select sound or vibration".into()));
        }
        self.when.encode(json!({"op":"arm", "id":self.id, "label":self.label, "tone":self.tone.name()?,
            "vibrate":self.vibrate, "snooze_minutes":minutes(self.snooze)?, "ring_minutes":minutes(self.ring)?}))
    }
}

/// Snapshot of a definition and its most recent occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Entry {
    /// App-defined replacement and cancellation ID.
    pub id: String,
    /// Opaque ID in Android's next-alarm detail link.
    pub key: String,
    /// Private label, available after unlock.
    pub label: String,
    /// Localized next occurrence, empty when unscheduled.
    pub next: String,
    /// Current registration or delivery state.
    pub state: String,
    /// Last delivery result, empty before first delivery.
    pub outcome: String,
    /// Presentation or delivery limitation, if any.
    pub warning: String,
    /// Whether this definition is enabled.
    pub enabled: bool,
    /// True for clocks, false for reminders.
    pub clock: bool,
    /// Requested haptics.
    pub vibrate: bool,
    /// Civil hour, 0–23.
    pub hour: u8,
    /// Civil minute, 0–59.
    pub minute: u8,
    /// Weekday mask, Monday first. Zero for one-shots.
    pub days: u8,
    /// Clock snooze length.
    pub snooze_minutes: u16,
    /// Clock auto-silence timeout.
    pub ring_minutes: u16,
    /// Clock audio selection.
    pub tone: Tone,
    /// Token for [`snooze`] or [`dismiss`], present only while active.
    pub occurrence: Option<String>,
}

fn malformed() -> Error {
    Error::Failed("Invalid Android alarm response".into())
}

fn entry(v: &Value) -> Result<Entry, Error> {
    let text = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let number = |k: &str| v[k].as_u64().unwrap_or_default();
    Ok(Entry {
        id: v["id"].as_str().ok_or_else(malformed)?.to_owned(),
        key: text("key"),
        label: text("label"),
        next: text("next"),
        state: text("state"),
        outcome: text("outcome"),
        warning: text("warning"),
        enabled: v["enabled"].as_bool().ok_or_else(malformed)?,
        clock: v["clock"].as_bool().ok_or_else(malformed)?,
        vibrate: v["vibrate"].as_bool().unwrap_or_default(),
        hour: number("hour").try_into().map_err(|_| malformed())?,
        minute: number("minute").try_into().map_err(|_| malformed())?,
        days: number("days").try_into().map_err(|_| malformed())?,
        snooze_minutes: number("snooze_minutes")
            .try_into()
            .map_err(|_| malformed())?,
        ring_minutes: number("ring_minutes").try_into().map_err(|_| malformed())?,
        tone: match text("tone").as_str() {
            "system" | "" => Tone::System,
            "silent" => Tone::Silent,
            s => Tone::Bundled(s.into()),
        },
        occurrence: v["occurrence"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
    })
}

fn error(code: &str, message: Option<&str>) -> Error {
    match code {
        "Unsupported" => Error::Unsupported,
        "ExactAccessRequired" => Error::ExactAccessRequired,
        "NotificationsBlocked" => Error::NotificationsBlocked,
        "Invalid" => Error::Invalid(message.unwrap_or("Invalid alarm").into()),
        "Missing" => Error::Missing,
        "Busy" => Error::Busy,
        "Stale" => Error::Stale,
        _ => Error::Failed(message.unwrap_or("Alarm operation failed").into()),
    }
}

fn call<T: 'static>(
    request: Result<Value, Error>,
    parse: fn(&Value) -> Result<T, Error>,
    reply: impl FnOnce(Result<T, Error>) + Send + 'static,
) {
    let request = match request {
        Err(e) => return reply(Err(e)),
        Ok(v) => v,
    };
    if ["id", "occurrence"]
        .iter()
        .any(|k| request[*k].as_str().is_some_and(|s| s.trim().is_empty()))
        || request.to_string().len() > 8192
    {
        return reply(Err(Error::Invalid(
            "Empty ID or alarm larger than 8 KiB".into(),
        )));
    }
    crate::android_request::send("alarms", request, move |response| {
        reply(match response {
            Err(code) => Err(error(&code, None)),
            Ok(v) => match v["error"].as_str() {
                Some(code) => Err(error(code, v["message"].as_str())),
                None => parse(&v),
            },
        })
    });
}

fn saved(v: &Value) -> Result<Entry, Error> {
    entry(&v["entry"])
}
fn allowed(v: &Value) -> Result<bool, Error> {
    v["allowed"].as_bool().ok_or_else(malformed)
}

/// Arm or replace an exact wake-up. Requires `alarm_clock` and notification access.
pub fn arm(clock: AlarmClock, reply: impl FnOnce(Result<Entry, Error>) + Send + 'static) {
    call(clock.request(), saved, reply);
}

/// Schedule or replace a notification reminder. Requires `alarms`.
pub fn schedule(alarm: Alarm, reply: impl FnOnce(Result<Entry, Error>) + Send + 'static) {
    let req = alarm.when.encode(
        json!({"op":"schedule","id":alarm.id,"label":alarm.title,"body":alarm.body,
        "sound":alarm.sound,"timing":format!("{:?}",alarm.timing)}),
    );
    call(req, saved, reply);
}

/// List saved definitions and active tokens.
pub fn list(reply: impl FnOnce(Result<Vec<Entry>, Error>) + Send + 'static) {
    call(
        Ok(json!({"op":"list"})),
        |v| {
            v["entries"]
                .as_array()
                .ok_or_else(malformed)?
                .iter()
                .map(entry)
                .collect()
        },
        reply,
    );
}

/// Resolve a schedule to a localized date and time without arming it.
pub fn next(when: When, reply: impl FnOnce(Result<String, Error>) + Send + 'static) {
    call(
        when.encode(json!({"op":"next"})),
        |v| v["next"].as_str().map(str::to_owned).ok_or_else(malformed),
        reply,
    );
}

/// Disable without deleting, or re-arm a saved definition.
pub fn set_enabled(
    id: &str,
    enabled: bool,
    reply: impl FnOnce(Result<Entry, Error>) + Send + 'static,
) {
    call(
        Ok(json!({"op":"set_enabled","id":id,"enabled":enabled})),
        saved,
        reply,
    );
}

/// Delete a definition, stopping outstanding rings but leaving posted reminders alone.
pub fn cancel(id: &str, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    call(Ok(json!({"op":"cancel","id":id})), |_| Ok(()), reply);
}

/// Silence this occurrence only after its snooze is registered.
pub fn snooze(occurrence: &str, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    call(
        Ok(json!({"op":"snooze","occurrence":occurrence})),
        |_| Ok(()),
        reply,
    );
}

/// Stop one live occurrence. A stale token cannot dismiss a newer ring.
pub fn dismiss(occurrence: &str, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    call(
        Ok(json!({"op":"dismiss","occurrence":occurrence})),
        |_| Ok(()),
        reply,
    );
}

/// Preview a clock sound in the foreground.
pub fn preview(tone: Tone, reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    call(
        tone.name().map(|t| json!({"op":"preview","tone":t})),
        |_| Ok(()),
        reply,
    );
}

/// End the current preview without affecting alarms.
pub fn stop_preview(reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    call(Ok(json!({"op":"stop_preview"})), |_| Ok(()), reply);
}

/// Check Alarms & reminders access without prompting.
pub fn exact_access(reply: impl FnOnce(Result<bool, Error>) + Send + 'static) {
    call(Ok(json!({"op":"exact_access"})), allowed, reply);
}

/// Check full-screen presentation access. This never guarantees a full-screen launch.
pub fn full_screen_access(reply: impl FnOnce(Result<bool, Error>) + Send + 'static) {
    call(Ok(json!({"op":"full_screen_access"})), allowed, reply);
}

/// Open exact scheduling settings from a user gesture. Check access again on resume.
pub fn open_exact_settings(reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    call(Ok(json!({"op":"open_exact_settings"})), |_| Ok(()), reply);
}

/// Open full-screen settings from a user gesture on supported devices.
pub fn open_full_screen_settings(reply: impl FnOnce(Result<(), Error>) + Send + 'static) {
    call(
        Ok(json!({"op":"open_full_screen_settings"})),
        |_| Ok(()),
        reply,
    );
}

#[cfg(test)]
mod tests;
