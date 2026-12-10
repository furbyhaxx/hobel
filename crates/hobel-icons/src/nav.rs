//! Navigation, directional indicators, shell panels, and window controls.

use hobel_text::Icon;

/// Lucide `arrow-down` icon (24×24 viewBox).
pub static ARROW_DOWN: Icon = Icon {
    name: "lucide-arrow-down",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14" /><path d="m19 12-7 7-7-7" /></g>"#,
};
/// Lucide `arrow-left` icon (24×24 viewBox).
pub static ARROW_LEFT: Icon = Icon {
    name: "lucide-arrow-left",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m12 19-7-7 7-7" /><path d="M19 12H5" /></g>"#,
};
/// Lucide `arrow-right` icon (24×24 viewBox).
pub static ARROW_RIGHT: Icon = Icon {
    name: "lucide-arrow-right",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14" /><path d="m12 5 7 7-7 7" /></g>"#,
};
/// Lucide `arrow-up` icon (24×24 viewBox).
pub static ARROW_UP: Icon = Icon {
    name: "lucide-arrow-up",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12 7-7 7 7" /><path d="M12 19V5" /></g>"#,
};
/// Lucide `arrow-up-right` icon (24×24 viewBox).
pub static ARROW_UP_RIGHT: Icon = Icon {
    name: "lucide-arrow-up-right",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M7 7h10v10" /><path d="M7 17 17 7" /></g>"#,
};
/// Lucide `check` icon (24×24 viewBox).
pub static CHECK: Icon = Icon {
    name: "lucide-check",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5" /></g>"#,
};
/// Lucide `chevrons-left` icon (24×24 viewBox).
pub static CHEVRONS_LEFT: Icon = Icon {
    name: "lucide-chevrons-left",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m11 17-5-5 5-5" /><path d="m18 17-5-5 5-5" /></g>"#,
};
/// Lucide `chevrons-right` icon (24×24 viewBox).
pub static CHEVRONS_RIGHT: Icon = Icon {
    name: "lucide-chevrons-right",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 17 5-5-5-5" /><path d="m13 17 5-5-5-5" /></g>"#,
};
/// Lucide `chevrons-up-down` icon (24×24 viewBox).
pub static CHEVRONS_UP_DOWN: Icon = Icon {
    name: "lucide-chevrons-up-down",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m7 15 5 5 5-5" /><path d="m7 9 5-5 5 5" /></g>"#,
};
/// Lucide `chevron-down` icon (24×24 viewBox).
pub static CHEVRON_DOWN: Icon = Icon {
    name: "lucide-chevron-down",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6" /></g>"#,
};
/// Lucide `chevron-left` icon (24×24 viewBox).
pub static CHEVRON_LEFT: Icon = Icon {
    name: "lucide-chevron-left",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m15 18-6-6 6-6" /></g>"#,
};
/// Lucide `chevron-right` icon (24×24 viewBox).
pub static CHEVRON_RIGHT: Icon = Icon {
    name: "lucide-chevron-right",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6" /></g>"#,
};
/// Lucide `chevron-up` icon (24×24 viewBox).
pub static CHEVRON_UP: Icon = Icon {
    name: "lucide-chevron-up",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m18 15-6-6-6 6" /></g>"#,
};
/// Lucide `compass` icon (24×24 viewBox).
pub static COMPASS: Icon = Icon {
    name: "lucide-compass",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10" /><path d="m16.24 7.76-1.804 5.411a2 2 0 0 1-1.265 1.265L7.76 16.24l1.804-5.411a2 2 0 0 1 1.265-1.265z" /></g>"#,
};
/// Lucide `corner-down-left` icon (24×24 viewBox).
pub static CORNER_DOWN_LEFT: Icon = Icon {
    name: "lucide-corner-down-left",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 4v7a4 4 0 0 1-4 4H4" /><path d="m9 10-5 5 5 5" /></g>"#,
};
/// Lucide `corner-up-left` icon (24×24 viewBox).
pub static CORNER_UP_LEFT: Icon = Icon {
    name: "lucide-corner-up-left",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 20v-7a4 4 0 0 0-4-4H4" /><path d="M9 14 4 9l5-5" /></g>"#,
};
/// Lucide `external-link` icon (24×24 viewBox).
pub static EXTERNAL_LINK: Icon = Icon {
    name: "lucide-external-link",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6" /><path d="M10 14 21 3" /><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" /></g>"#,
};
/// Lucide `grip-vertical` icon (24×24 viewBox).
pub static GRIP_VERTICAL: Icon = Icon {
    name: "lucide-grip-vertical",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="9" cy="12" r="1" /><circle cx="9" cy="5" r="1" /><circle cx="9" cy="19" r="1" /><circle cx="15" cy="12" r="1" /><circle cx="15" cy="5" r="1" /><circle cx="15" cy="19" r="1" /></g>"#,
};
/// Lucide `home` icon (24×24 viewBox).
pub static HOME: Icon = Icon {
    name: "lucide-home",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8" /><path d="M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></g>"#,
};
/// Lucide `layout-grid` icon (24×24 viewBox).
pub static LAYOUT_GRID: Icon = Icon {
    name: "lucide-layout-grid",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="7" height="7" x="3" y="3" rx="1" /><rect width="7" height="7" x="14" y="3" rx="1" /><rect width="7" height="7" x="14" y="14" rx="1" /><rect width="7" height="7" x="3" y="14" rx="1" /></g>"#,
};
/// Lucide `list` icon (24×24 viewBox).
pub static LIST: Icon = Icon {
    name: "lucide-list",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 5h.01" /><path d="M3 12h.01" /><path d="M3 19h.01" /><path d="M8 5h13" /><path d="M8 12h13" /><path d="M8 19h13" /></g>"#,
};
/// Lucide `maximize-2` icon (24×24 viewBox).
pub static MAXIMIZE_2: Icon = Icon {
    name: "lucide-maximize-2",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6" /><path d="m21 3-7 7" /><path d="m3 21 7-7" /><path d="M9 21H3v-6" /></g>"#,
};
/// Lucide `menu` icon (24×24 viewBox).
pub static MENU: Icon = Icon {
    name: "lucide-menu",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 5h16" /><path d="M4 12h16" /><path d="M4 19h16" /></g>"#,
};
/// Lucide `minimize-2` icon (24×24 viewBox).
pub static MINIMIZE_2: Icon = Icon {
    name: "lucide-minimize-2",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m14 10 7-7" /><path d="M20 10h-6V4" /><path d="m3 21 7-7" /><path d="M4 14h6v6" /></g>"#,
};
/// Lucide `minus` icon (24×24 viewBox).
pub static MINUS: Icon = Icon {
    name: "lucide-minus",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14" /></g>"#,
};
/// Lucide `more-horizontal` icon (24×24 viewBox).
pub static MORE_HORIZONTAL: Icon = Icon {
    name: "lucide-more-horizontal",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="1" /><circle cx="19" cy="12" r="1" /><circle cx="5" cy="12" r="1" /></g>"#,
};
/// Lucide `more-vertical` icon (24×24 viewBox).
pub static MORE_VERTICAL: Icon = Icon {
    name: "lucide-more-vertical",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="1" /><circle cx="12" cy="5" r="1" /><circle cx="12" cy="19" r="1" /></g>"#,
};
/// Lucide `panel-bottom` icon (24×24 viewBox).
pub static PANEL_BOTTOM: Icon = Icon {
    name: "lucide-panel-bottom",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2" /><path d="M3 15h18" /></g>"#,
};
/// Lucide `panel-left` icon (24×24 viewBox).
pub static PANEL_LEFT: Icon = Icon {
    name: "lucide-panel-left",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2" /><path d="M9 3v18" /></g>"#,
};
/// Lucide `panel-left-close` icon (24×24 viewBox).
pub static PANEL_LEFT_CLOSE: Icon = Icon {
    name: "lucide-panel-left-close",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2" /><path d="M9 3v18" /><path d="m16 15-3-3 3-3" /></g>"#,
};
/// Lucide `panel-left-open` icon (24×24 viewBox).
pub static PANEL_LEFT_OPEN: Icon = Icon {
    name: "lucide-panel-left-open",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2" /><path d="M9 3v18" /><path d="m14 9 3 3-3 3" /></g>"#,
};
/// Lucide `panel-right` icon (24×24 viewBox).
pub static PANEL_RIGHT: Icon = Icon {
    name: "lucide-panel-right",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2" /><path d="M15 3v18" /></g>"#,
};
/// Lucide `plus` icon (24×24 viewBox).
pub static PLUS: Icon = Icon {
    name: "lucide-plus",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14" /><path d="M12 5v14" /></g>"#,
};
/// Lucide `x` icon (24×24 viewBox).
pub static X: Icon = Icon {
    name: "lucide-x",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18" /><path d="m6 6 12 12" /></g>"#,
};
