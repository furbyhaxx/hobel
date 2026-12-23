//! Calendars, timers, sun/moon cycles, and weather icons.

use hobel_text::Icon;

/// Lucide `alarm-clock` icon (24×24 viewBox).
pub static ALARM_CLOCK: Icon = Icon {
    name: "lucide-alarm-clock",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="13" r="8" /><path d="M12 9v4l2 2" /><path d="M5 3 2 6" /><path d="m22 6-3-3" /><path d="M6.38 18.7 4 21" /><path d="M17.64 18.67 20 21" /></g>"#,
};
/// Lucide `calendar-check` icon (24×24 viewBox).
pub static CALENDAR_CHECK: Icon = Icon {
    name: "lucide-calendar-check",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 2v3" /><path d="M16 2v3" /><rect x="3" y="3" width="18" height="18" rx="2" /><path d="M3 9h18" /><path d="m9 15 2 2 4-4" /></g>"#,
};
/// Lucide `calendar-days` icon (24×24 viewBox).
pub static CALENDAR_DAYS: Icon = Icon {
    name: "lucide-calendar-days",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 2v3" /><path d="M16 2v3" /><rect x="3" y="3" width="18" height="18" rx="2" /><path d="M3 9h18" /><path d="M8 13h.01" /><path d="M12 13h.01" /><path d="M16 13h.01" /><path d="M8 17h.01" /><path d="M12 17h.01" /><path d="M16 17h.01" /></g>"#,
};
/// Lucide `calendar-plus` icon (24×24 viewBox).
pub static CALENDAR_PLUS: Icon = Icon {
    name: "lucide-calendar-plus",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M16 18h6" /><path d="M16 2v3" /><path d="M19 15v6" /><path d="M21 11.5V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h8.3" /><path d="M3 9h18" /><path d="M8 2v3" /></g>"#,
};
/// Lucide `cloud-rain` icon (24×24 viewBox).
pub static CLOUD_RAIN: Icon = Icon {
    name: "lucide-cloud-rain",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242" /><path d="M16 14v6" /><path d="M8 14v6" /><path d="M12 16v6" /></g>"#,
};
/// Lucide `cloud-sun` icon (24×24 viewBox).
pub static CLOUD_SUN: Icon = Icon {
    name: "lucide-cloud-sun",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2v2" /><path d="m4.93 4.93 1.41 1.41" /><path d="M20 12h2" /><path d="m19.07 4.93-1.41 1.41" /><path d="M15.947 12.65a4 4 0 0 0-5.925-4.128" /><path d="M13 22H7a5 5 0 1 1 4.9-6H13a3 3 0 0 1 0 6" /></g>"#,
};
/// Lucide `hourglass` icon (24×24 viewBox).
pub static HOURGLASS: Icon = Icon {
    name: "lucide-hourglass",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 22h14" /><path d="M5 2h14" /><path d="M17 22v-4.172a2 2 0 0 0-.586-1.414L12 12l-4.414 4.414A2 2 0 0 0 7 17.828V22" /><path d="M7 2v4.172a2 2 0 0 0 .586 1.414L12 12l4.414-4.414A2 2 0 0 0 17 6.172V2" /></g>"#,
};
/// Lucide `snowflake` icon (24×24 viewBox).
pub static SNOWFLAKE: Icon = Icon {
    name: "lucide-snowflake",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m10 20-1.25-2.5L6 18" /><path d="M10 4 8.75 6.5 6 6" /><path d="m14 20 1.25-2.5L18 18" /><path d="m14 4 1.25 2.5L18 6" /><path d="m17 21-3-6h-4" /><path d="m17 3-3 6 1.5 3" /><path d="M2 12h6.5L10 9" /><path d="m20 10-1.5 2 1.5 2" /><path d="M22 12h-6.5L14 15" /><path d="m4 10 1.5 2L4 14" /><path d="m7 21 3-6-1.5-3" /><path d="m7 3 3 6h4" /></g>"#,
};
/// Lucide `sunrise` icon (24×24 viewBox).
pub static SUNRISE: Icon = Icon {
    name: "lucide-sunrise",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v6" /><path d="M16 17a4 4 0 0 0-8 0" /><path d="m19.07 9.93-1.41 1.41" /><path d="M2 17h2" /><path d="M20 17h2" /><path d="M22 21H2" /><path d="m4.93 9.93 1.41 1.41" /><path d="m9 6 3-3 3 3" /></g>"#,
};
/// Lucide `sunset` icon (24×24 viewBox).
pub static SUNSET: Icon = Icon {
    name: "lucide-sunset",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 9V3" /><path d="m15 6-3 3-3-3" /><path d="M16 17a4 4 0 0 0-8 0" /><path d="m19.07 9.93-1.41 1.41" /><path d="M2 17h2" /><path d="M20 17h2" /><path d="M22 21H2" /><path d="m4.93 9.93 1.41 1.41" /></g>"#,
};
/// Lucide `thermometer` icon (24×24 viewBox).
pub static THERMOMETER: Icon = Icon {
    name: "lucide-thermometer",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 4v10.54a4 4 0 1 1-4 0V4a2 2 0 0 1 4 0" /></g>"#,
};
/// Lucide `umbrella` icon (24×24 viewBox).
pub static UMBRELLA: Icon = Icon {
    name: "lucide-umbrella",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 13v7a2 2 0 0 0 4 0" /><path d="M12 2v2" /><path d="M20.992 13a1 1 0 0 0 .97-1.274 10.284 10.284 0 0 0-19.923 0A1 1 0 0 0 3 13z" /></g>"#,
};
/// Lucide `wind` icon (24×24 viewBox).
pub static WIND: Icon = Icon {
    name: "lucide-wind",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.8 19.6A2 2 0 1 0 14 16H2" /><path d="M17.5 8a2.5 2.5 0 1 1 2 4H2" /><path d="M9.8 4.4A2 2 0 1 1 11 8H2" /></g>"#,
};
