//! Workbench names for Lucide icons and three original line glyphs.

use hobel::Icon;

static GIT_BRANCH: Icon = Icon {
    name: "islands-git-branch",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2"><circle cx="6" cy="5" r="2.5"/><circle cx="18" cy="5" r="2.5"/><circle cx="6" cy="19" r="2.5"/><path d="M6 7.5v9M18 7.5C18 15 6 10 6 16"/></g>"#,
};
static LAYERS: Icon = Icon {
    name: "islands-layers",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" d="M3 7l9-4 9 4-9 4zM3 12l9 4 9-4M3 17l9 4 9-4"/>"#,
};
static COMMAND: Icon = Icon {
    name: "islands-command",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" d="M9 9H6a3 3 0 1 1 3-3v12a3 3 0 1 1-3-3h12a3 3 0 1 1-3 3V6a3 3 0 1 1 3 3Z"/>"#,
};

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

/// All workbench icons in ascending name order.
pub fn entries() -> &'static [(&'static str, &'static Icon)] {
    ICONS
}

/// Looks up a case-sensitive snake_case workbench name.
pub fn lookup(name: &str) -> Option<&'static Icon> {
    ICONS
        .binary_search_by_key(&name, |(key, _)| key)
        .ok()
        .map(|i| ICONS[i].1)
}
