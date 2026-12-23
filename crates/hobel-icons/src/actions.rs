//! Actions, status indicators, toggles, and view controls.

use hobel_text::Icon;

/// Lucide `archive-arrow-up` icon (24×24 viewBox).
pub static ARCHIVE_ARROW_UP: Icon = Icon {
    name: "lucide-archive-arrow-up",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 13v8" /><path d="M20 8v11a2 2 0 0 1-2 2h-2" /><path d="M4 8v11a2 2 0 0 0 2 2h2" /><path d="m9 16 3-3 3 3" /><rect x="2" y="3" width="20" height="5" rx="1" /></g>"#,
};
/// Lucide `bell-ring` icon (24×24 viewBox).
pub static BELL_RING: Icon = Icon {
    name: "lucide-bell-ring",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10.268 21a2 2 0 0 0 3.464 0" /><path d="M22 8c0-2.3-.8-4.3-2-6" /><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326" /><path d="M4 2C2.8 3.7 2 5.7 2 8" /></g>"#,
};
/// Lucide `circle-check` icon (24×24 viewBox).
pub static CIRCLE_CHECK: Icon = Icon {
    name: "lucide-circle-check",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10" /><path d="m16 9-5.5 5.5L8 12" /></g>"#,
};
/// Lucide `circle-dashed` icon (24×24 viewBox).
pub static CIRCLE_DASHED: Icon = Icon {
    name: "lucide-circle-dashed",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10.1 2.182a10 10 0 0 1 3.8 0" /><path d="M13.9 21.818a10 10 0 0 1-3.8 0" /><path d="M17.609 3.721a10 10 0 0 1 2.69 2.7" /><path d="M2.182 13.9a10 10 0 0 1 0-3.8" /><path d="M20.279 17.609a10 10 0 0 1-2.7 2.69" /><path d="M21.818 10.1a10 10 0 0 1 0 3.8" /><path d="M3.721 6.391a10 10 0 0 1 2.7-2.69" /><path d="M6.391 20.279a10 10 0 0 1-2.69-2.7" /></g>"#,
};
/// Lucide `circle-dot` icon (24×24 viewBox).
pub static CIRCLE_DOT: Icon = Icon {
    name: "lucide-circle-dot",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="1" /><circle cx="12" cy="12" r="10" /></g>"#,
};
/// Lucide `circle-minus` icon (24×24 viewBox).
pub static CIRCLE_MINUS: Icon = Icon {
    name: "lucide-circle-minus",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10" /><path d="M8 12h8" /></g>"#,
};
/// Lucide `circle-plus` icon (24×24 viewBox).
pub static CIRCLE_PLUS: Icon = Icon {
    name: "lucide-circle-plus",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10" /><path d="M8 12h8" /><path d="M12 8v8" /></g>"#,
};
/// Lucide `circle-question-mark` icon (24×24 viewBox).
pub static CIRCLE_QUESTION_MARK: Icon = Icon {
    name: "lucide-circle-question-mark",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10" /><path d="M9 9.5a3 2.5 0 0 1 6 0c0 2-2 2-3 3.5" /><path d="M12 17h.01" /></g>"#,
};
/// Lucide `ellipsis` icon (24×24 viewBox).
pub static ELLIPSIS: Icon = Icon {
    name: "lucide-ellipsis",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="1" /><circle cx="19" cy="12" r="1" /><circle cx="5" cy="12" r="1" /></g>"#,
};
/// Lucide `ellipsis-vertical` icon (24×24 viewBox).
pub static ELLIPSIS_VERTICAL: Icon = Icon {
    name: "lucide-ellipsis-vertical",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="1" /><circle cx="12" cy="5" r="1" /><circle cx="12" cy="19" r="1" /></g>"#,
};
/// Lucide `flag` icon (24×24 viewBox).
pub static FLAG: Icon = Icon {
    name: "lucide-flag",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 22V4a1 1 0 0 1 .4-.8A6 6 0 0 1 8 2c3 0 5 2 7.333 2q2 0 3.067-.8A1 1 0 0 1 20 4v10a1 1 0 0 1-.4.8A6 6 0 0 1 16 16c-3 0-5-2-8-2a6 6 0 0 0-4 1.528" /></g>"#,
};
/// Lucide `list-filter` icon (24×24 viewBox).
pub static LIST_FILTER: Icon = Icon {
    name: "lucide-list-filter",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 5h20" /><path d="M6 12h12" /><path d="M9 19h6" /></g>"#,
};
/// Lucide `loader-circle` icon (24×24 viewBox).
pub static LOADER_CIRCLE: Icon = Icon {
    name: "lucide-loader-circle",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-6.219-8.56" /></g>"#,
};
/// Lucide `lock-open` icon (24×24 viewBox).
pub static LOCK_OPEN: Icon = Icon {
    name: "lucide-lock-open",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="11" x="3" y="11" rx="2" ry="2" /><path d="M7 11V7a5 5 0 0 1 9.9-1" /></g>"#,
};
/// Lucide `move` icon (24×24 viewBox).
pub static MOVE: Icon = Icon {
    name: "lucide-move",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2v20" /><path d="m15 19-3 3-3-3" /><path d="m19 9 3 3-3 3" /><path d="M2 12h20" /><path d="m5 9-3 3 3 3" /><path d="m9 5 3-3 3 3" /></g>"#,
};
/// Lucide `square-pen` icon (24×24 viewBox).
pub static SQUARE_PEN: Icon = Icon {
    name: "lucide-square-pen",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" /><path d="M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z" /></g>"#,
};
