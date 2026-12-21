//! Machine-readable widget and theme catalog emitted by `hobel preview --catalog`.

use serde::Serialize;

/// Metadata for a single widget prop.
#[derive(Clone, Debug, Serialize)]
pub struct PropMeta {
    pub name: String,
    pub kind: String,
    pub required: bool,
    pub description: String,
}

/// Metadata for one registered preview widget (built-in or custom).
#[derive(Clone, Debug, Serialize)]
pub struct WidgetMeta {
    pub name: String,
    pub group: String,
    pub stateful: bool,
    pub description: String,
    pub props: Vec<PropMeta>,
}

/// Metadata for one preview theme.
#[derive(Clone, Debug, Serialize)]
pub struct ThemeMeta {
    pub id: String,
    pub label: String,
    pub description: String,
}

/// Complete catalog returned by [`catalog_json`].
#[derive(Clone, Debug, Serialize)]
pub struct PreviewCatalog {
    pub version: String,
    pub modules: Vec<String>,
    pub themes: Vec<ThemeMeta>,
    pub widgets: Vec<WidgetMeta>,
}

fn prop(name: &str, kind: &str, required: bool, description: &str) -> PropMeta {
    PropMeta {
        name: name.to_owned(),
        kind: kind.to_owned(),
        required,
        description: description.to_owned(),
    }
}

fn widget(
    name: &str,
    group: &str,
    stateful: bool,
    description: &str,
    props: Vec<PropMeta>,
) -> WidgetMeta {
    WidgetMeta {
        name: name.to_owned(),
        group: group.to_owned(),
        stateful,
        description: description.to_owned(),
        props,
    }
}

/// Built-in themes available in every `hobel-preview` player.
pub fn builtin_themes() -> Vec<ThemeMeta> {
    vec![
        ThemeMeta {
            id: "kit".into(),
            label: "Kit".into(),
            description: "Hobel Kit neutral semantic theme (light & dark)".into(),
        },
        ThemeMeta {
            id: "opencode".into(),
            label: "OpenCode".into(),
            description: "OpenCode theme tokens over Hobel Kit".into(),
        },
        ThemeMeta {
            id: "fluent".into(),
            label: "Fluent".into(),
            description: "Fluent 2 desktop productivity components and surfaces".into(),
        },
        ThemeMeta {
            id: "islands".into(),
            label: "Islands".into(),
            description: "JetBrains Islands Dark floating workbench skin".into(),
        },
        ThemeMeta {
            id: "islands-navy".into(),
            label: "Islands Navy".into(),
            description: "Islands Deep Navy palette".into(),
        },
        ThemeMeta {
            id: "islands-slate".into(),
            label: "Islands Slate".into(),
            description: "Islands Cool Slate palette".into(),
        },
    ]
}

/// Built-in widgets registered across theme-adaptive, rich, Fluent, and Islands groups.
pub fn builtin_widgets() -> Vec<WidgetMeta> {
    vec![
        // Theme-adaptive inputs (stateful where text/open state lives in Rust)
        widget(
            "button",
            "adaptive",
            false,
            "Theme-adaptive action button (Kit / Fluent / Islands)",
            vec![
                prop("label", "string", false, "Button text (or pass string child)"),
                prop("variant", "primary|secondary|outline|ghost|subtle|danger", false, "Visual emphasis"),
                prop("disabled", "boolean", false, "Disables interaction"),
                prop("onPress", "function", false, "Invoked on click or keyboard activation"),
            ],
        ),
        widget(
            "textInput",
            "adaptive",
            true,
            "Host-owned single-line TextEdit input surviving script hot reload",
            vec![
                prop("key", "string", true, "Stable widget key preserving typed text across reloads"),
                prop("label", "string", false, "Optional field label"),
                prop("placeholder", "string", false, "Hint text when empty"),
                prop("defaultValue", "string", false, "Initial text on first mount"),
                prop("hint", "string", false, "Supporting description below the input"),
                prop("error", "string", false, "Validation message (marks field invalid)"),
                prop("secure", "boolean", false, "Masks text like a password field"),
                prop("disabled", "boolean", false, "Disables editing"),
                prop("onChange", "function({value})", false, "Called whenever text changes"),
                prop("onSubmit", "function({value})", false, "Called on Enter"),
            ],
        ),
        widget(
            "textArea",
            "adaptive",
            true,
            "Host-owned multiline TextEdit area surviving script hot reload",
            vec![
                prop("key", "string", true, "Stable widget key preserving typed notes across reloads"),
                prop("label", "string", false, "Optional field label"),
                prop("placeholder", "string", false, "Hint text when empty"),
                prop("defaultValue", "string", false, "Initial text on first mount"),
                prop("rows", "number", false, "Visible line height (default 4)"),
                prop("hint", "string", false, "Supporting description"),
                prop("error", "string", false, "Validation message"),
                prop("disabled", "boolean", false, "Disables editing"),
                prop("onChange", "function({value})", false, "Called whenever text changes"),
            ],
        ),
        widget(
            "searchBox",
            "adaptive",
            true,
            "Host-owned search field with leading/trailing search icon",
            vec![
                prop("key", "string", true, "Stable widget key"),
                prop("placeholder", "string", false, "Search placeholder"),
                prop("defaultValue", "string", false, "Initial query"),
                prop("onChange", "function({value})", false, "Called when query changes"),
                prop("onSubmit", "function({value})", false, "Called on Enter"),
            ],
        ),
        widget(
            "checkbox",
            "adaptive",
            false,
            "Themed checkbox control",
            vec![
                prop("label", "string", false, "Checkbox label"),
                prop("description", "string", false, "Supporting copy"),
                prop("checked", "boolean", false, "Checked state"),
                prop("disabled", "boolean", false, "Disables interaction"),
                prop("onChange", "function({checked})", false, "Called with next boolean value"),
            ],
        ),
        widget(
            "switch",
            "adaptive",
            false,
            "Themed toggle switch (Kit / Fluent)",
            vec![
                prop("label", "string", false, "Switch label"),
                prop("description", "string", false, "Supporting copy"),
                prop("checked", "boolean", false, "On/off state"),
                prop("disabled", "boolean", false, "Disables interaction"),
                prop("onChange", "function({checked})", false, "Called with next boolean value"),
            ],
        ),
        widget(
            "radioGroup",
            "adaptive",
            false,
            "Single-choice radio group",
            vec![
                prop("label", "string", false, "Group legend"),
                prop("options", "array<string|{value,label,description?}>", true, "Choice items"),
                prop("value", "string", false, "Currently selected option value"),
                prop("disabled", "boolean", false, "Disables all options"),
                prop("onChange", "function({value})", false, "Called with chosen option value"),
            ],
        ),
        widget(
            "select",
            "adaptive",
            true,
            "Host-owned expandable dropdown select",
            vec![
                prop("key", "string", true, "Stable widget key for open/closed state"),
                prop("label", "string", false, "Field label"),
                prop("options", "array<string|{value,label}>", true, "Selectable items"),
                prop("value", "string", false, "Selected value"),
                prop("placeholder", "string", false, "Placeholder when nothing selected"),
                prop("disabled", "boolean", false, "Disables interaction"),
                prop("onChange", "function({value})", false, "Called when an item is picked"),
            ],
        ),
        widget(
            "segmented",
            "adaptive",
            false,
            "Segmented pill selector",
            vec![
                prop("options", "array<string|{value,label}>", true, "Segments"),
                prop("value", "string", false, "Selected segment value"),
                prop("disabled", "boolean", false, "Disables interaction"),
                prop("onChange", "function({value})", false, "Called with chosen segment value"),
            ],
        ),
        widget(
            "slider",
            "adaptive",
            true,
            "Accessible range slider with drag and keyboard stepping",
            vec![
                prop("key", "string", true, "Stable slider key"),
                prop("label", "string", false, "Optional label"),
                prop("min", "number", false, "Minimum value (default 0)"),
                prop("max", "number", false, "Maximum value (default 100)"),
                prop("step", "number", false, "Step increment (default 1)"),
                prop("value", "number", false, "Current value"),
                prop("disabled", "boolean", false, "Disables interaction"),
                prop("onChange", "function({value})", false, "Called as value changes"),
            ],
        ),
        widget(
            "rating",
            "adaptive",
            true,
            "Interactive star rating control",
            vec![
                prop("key", "string", true, "Stable rating key"),
                prop("max", "number", false, "Maximum stars (default 5)"),
                prop("value", "number", false, "Current rating"),
                prop("onChange", "function({value})", false, "Called when score changes"),
            ],
        ),
        // Display & layout containers
        widget(
            "card",
            "adaptive",
            false,
            "Themed card surface with optional title, subtitle, and children",
            vec![
                prop("title", "string", false, "Card heading"),
                prop("subtitle", "string", false, "Supporting text"),
                prop("accent", "color", false, "Optional accent rule color"),
            ],
        ),
        widget(
            "badge",
            "adaptive",
            false,
            "Compact status pill",
            vec![
                prop("label", "string", false, "Badge text (or string child)"),
                prop("variant", "default|accent|success|warning|danger", false, "Color treatment"),
            ],
        ),
        widget(
            "tag",
            "adaptive",
            false,
            "Removable or selectable tag chip",
            vec![
                prop("label", "string", false, "Tag text"),
                prop("onDismiss", "function", false, "Optional dismiss callback"),
            ],
        ),
        widget(
            "divider",
            "adaptive",
            false,
            "Horizontal or vertical separator line",
            vec![
                prop("vertical", "boolean", false, "Vertical rule when true"),
                prop("label", "string", false, "Optional centered divider label"),
            ],
        ),
        widget(
            "notice",
            "adaptive",
            false,
            "Inline status callout / InfoBar",
            vec![
                prop("title", "string", false, "Heading"),
                prop("message", "string", false, "Body copy (or string child)"),
                prop("severity", "info|success|warning|error", false, "Intent"),
            ],
        ),
        widget(
            "accordion",
            "adaptive",
            true,
            "Collapsible disclosure panel",
            vec![
                prop("key", "string", true, "Stable key for open/closed state"),
                prop("title", "string", true, "Header title"),
                prop("defaultOpen", "boolean", false, "Initially expanded"),
            ],
        ),
        widget(
            "tabs",
            "adaptive",
            false,
            "Horizontal tab bar",
            vec![
                prop("items", "array<string|{id,label}>", true, "Tab definitions"),
                prop("active", "string", false, "Active tab id"),
                prop("onChange", "function({id})", false, "Called when a tab is pressed"),
            ],
        ),
        widget(
            "progress",
            "adaptive",
            false,
            "Determinate or indeterminate progress bar",
            vec![
                prop("value", "number", false, "Fraction 0..1 (omit for indeterminate)"),
                prop("label", "string", false, "Optional label"),
            ],
        ),
        widget(
            "skeleton",
            "adaptive",
            false,
            "Placeholder skeleton geometry",
            vec![
                prop("w", "number", false, "Width in points"),
                prop("h", "number", false, "Height in points"),
                prop("radius", "number", false, "Corner radius"),
            ],
        ),
        widget(
            "avatar",
            "adaptive",
            false,
            "Initials avatar badge",
            vec![
                prop("name", "string", true, "Full name for initials"),
                prop("size", "number", false, "Diameter in points (default 32)"),
            ],
        ),
        widget(
            "listRow",
            "adaptive",
            false,
            "Selectable list row",
            vec![
                prop("label", "string", true, "Primary row text"),
                prop("subtitle", "string", false, "Secondary text"),
                prop("selected", "boolean", false, "Selected highlight"),
                prop("onPress", "function", false, "Row click callback"),
            ],
        ),
        widget(
            "settingsRow",
            "adaptive",
            false,
            "Title + description row with trailing control children",
            vec![
                prop("title", "string", true, "Setting name"),
                prop("description", "string", false, "Helper text"),
            ],
        ),
        widget(
            "table",
            "adaptive",
            false,
            "Data table rendered with Hobel Kit styling",
            vec![
                prop("columns", "array<string|{key,label}>", true, "Column headers"),
                prop("rows", "array<array|object>", true, "Row cells"),
                prop("onRowPress", "function({index})", false, "Called when a row is clicked"),
            ],
        ),
        widget(
            "dialog",
            "adaptive",
            false,
            "Modal dialog card rendered when open=true",
            vec![
                prop("open", "boolean", true, "Whether dialog is visible"),
                prop("title", "string", false, "Dialog title"),
                prop("onClose", "function", false, "Close callback"),
            ],
        ),
        widget(
            "keybind",
            "adaptive",
            false,
            "Keyboard shortcut keycap chip",
            vec![prop("keys", "string", false, "Shortcut text (e.g. 'Cmd+K')")],
        ),
        // Rich media & data
        widget(
            "markdown",
            "rich",
            false,
            "Native Hobel Kit Markdown renderer with syntax highlighting and inline Mermaid diagrams",
            vec![
                prop("source", "string", false, "Markdown source (or string child)"),
                prop("onLink", "function({url})", false, "Called when a link is clicked"),
            ],
        ),
        widget(
            "mermaid",
            "rich",
            false,
            "Native GPU-rendered Mermaid diagram (17 diagram types)",
            vec![prop("source", "string", false, "Mermaid source (or string child)")],
        ),
        widget(
            "codeBlock",
            "rich",
            false,
            "Syntax-highlighted code block",
            vec![
                prop("code", "string", false, "Code text (or string child)"),
                prop("language", "string", false, "Language tag (rust, tsx, json, sh, ...)"),
            ],
        ),
        widget(
            "barChart",
            "rich",
            false,
            "Native Hobel Kit bar chart",
            vec![
                prop("data", "array<{label,value}>", true, "Series bars"),
                prop("h", "number", false, "Chart height in points (default 160)"),
            ],
        ),
        widget(
            "lineChart",
            "rich",
            false,
            "Native Hobel Kit line chart",
            vec![
                prop("data", "array<{label,value}|number>", true, "Series points"),
                prop("h", "number", false, "Chart height in points (default 160)"),
            ],
        ),
        // Explicit Fluent 2 widgets
        widget(
            "fluentButton",
            "fluent",
            false,
            "Explicit Fluent 2 Button",
            vec![
                prop("label", "string", false, "Button label"),
                prop("appearance", "primary|secondary|outline|subtle|transparent", false, "Fluent appearance"),
                prop("disabled", "boolean", false, "Disabled state"),
                prop("onPress", "function", false, "Click handler"),
            ],
        ),
        widget(
            "fluentCard",
            "fluent",
            false,
            "Explicit Fluent 2 Card",
            vec![prop("title", "string", false, "Card header")],
        ),
        widget(
            "fluentSwitch",
            "fluent",
            false,
            "Explicit Fluent 2 Switch",
            vec![
                prop("label", "string", false, "Switch label"),
                prop("checked", "boolean", false, "On/off state"),
                prop("onChange", "function({checked})", false, "Toggle handler"),
            ],
        ),
        widget(
            "fluentInfoBar",
            "fluent",
            false,
            "Explicit Fluent 2 InfoBar",
            vec![
                prop("title", "string", true, "Headline"),
                prop("body", "string", false, "Message body"),
                prop("severity", "info|success|warning|error", false, "Intent"),
            ],
        ),
        widget(
            "fluentBadge",
            "fluent",
            false,
            "Explicit Fluent 2 InfoBadge",
            vec![
                prop("label", "string", false, "Badge text"),
                prop("severity", "info|success|warning|error", false, "Intent"),
            ],
        ),
        widget(
            "fluentSettingsRow",
            "fluent",
            false,
            "Explicit Fluent 2 SettingsRow",
            vec![
                prop("title", "string", true, "Title"),
                prop("description", "string", false, "Description"),
            ],
        ),
        // Explicit Islands widgets
        widget(
            "islandsHeader",
            "islands",
            false,
            "JetBrains Islands pane header bar",
            vec![prop("title", "string", true, "Island title")],
        ),
        widget(
            "islandsCard",
            "islands",
            false,
            "JetBrains Islands accent card",
            vec![prop("accent", "color", false, "Leading 3 pt accent bar color")],
        ),
        widget(
            "islandsListRow",
            "islands",
            false,
            "JetBrains Islands selectable list row",
            vec![
                prop("label", "string", true, "Row text"),
                prop("selected", "boolean", false, "Selected highlight"),
                prop("onPress", "function", false, "Press callback"),
            ],
        ),
        widget(
            "islandsPermissionDock",
            "islands",
            false,
            "JetBrains Islands flush bottom permission prompt dock",
            vec![
                prop("command", "string", true, "Command summary"),
                prop("reason", "string", false, "Explanation"),
                prop("actions", "array<{label,shortcut?}>", false, "Action buttons"),
                prop("onAction", "function({label})", false, "Called when an action is pressed"),
            ],
        ),
        widget(
            "islandsStatusBar",
            "islands",
            false,
            "JetBrains Islands 24 pt status bar",
            vec![
                prop("left", "string", false, "Leading status text"),
                prop("right", "string", false, "Trailing status text"),
            ],
        ),
    ]
}

/// Builds the full catalog including any app-registered custom widgets and themes.
pub fn build_catalog(extra_widgets: &[WidgetMeta], extra_themes: &[ThemeMeta]) -> PreviewCatalog {
    let mut themes = builtin_themes();
    themes.extend_from_slice(extra_themes);
    let mut widgets = builtin_widgets();
    widgets.extend_from_slice(extra_widgets);
    PreviewCatalog {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        modules: vec![
            "@hobel/ui".into(),
            "@hobel/signal".into(),
            "@hobel/preview".into(),
            "@hobel/widgets (when --widgets is supplied)".into(),
        ],
        themes,
        widgets,
    }
}

/// Serializes the catalog as pretty JSON.
pub fn catalog_json(extra_widgets: &[WidgetMeta], extra_themes: &[ThemeMeta]) -> String {
    serde_json::to_string_pretty(&build_catalog(extra_widgets, extra_themes))
        .unwrap_or_else(|_| "{}".to_owned())
}
