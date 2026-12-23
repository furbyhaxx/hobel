//! Preview runtime state, responsive chrome (Desktop / Phone / Split), `@hobel/preview` JS
//! module (`submit`, `draft`, `fieldValue`, `setFieldValue`, `notify`), and native/WASM reload.

use std::cell::RefCell;
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::rc::Rc;
use hobel::{App, AppSpec, Color, Cx, El, ScrollSpec, Tx, Waker, col, row, spacer, text};
use hobel_script::{Script, ScriptOptions, Sources};
use serde::{Deserialize, Serialize};

use crate::catalog::{ThemeMeta, WidgetMeta, catalog_json};
use crate::js_api::install_preview_module;
use crate::store::{HasWidgetStore, WidgetStore};
use crate::theme::{PreviewTheme, ResolvedTheme, palette_for};
use crate::widgets::{PreviewRegistry, WidgetContext, register_all_widgets};

/// Viewport layout mode controlled by `--viewport` or the preview toolbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewportMode {
    #[default]
    Desktop,
    Phone,
    Split,
}

impl ViewportMode {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "phone" | "mobile" => Self::Phone,
            "split" | "both" | "dual" => Self::Split,
            _ => Self::Desktop,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::Phone => "phone",
            Self::Split => "split",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Desktop => "Desktop",
            Self::Phone => "Phone",
            Self::Split => "Split",
        }
    }
}

/// Initial configuration for a preview session.
#[derive(Clone, Debug)]
pub struct PreviewConfig {
    pub title: String,
    pub theme: PreviewTheme,
    pub dark: Option<bool>,
    pub viewport: ViewportMode,
    pub frameless: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub watch_dir: Option<PathBuf>,
    #[cfg(not(target_arch = "wasm32"))]
    pub answers_path: Option<PathBuf>,
}

impl Default for PreviewConfig {
    fn default() -> Self {
        Self {
            title: "Hobel Preview".to_owned(),
            theme: PreviewTheme::Kit,
            dark: None,
            viewport: ViewportMode::Desktop,
            frameless: false,
            #[cfg(not(target_arch = "wasm32"))]
            watch_dir: None,
            #[cfg(not(target_arch = "wasm32"))]
            answers_path: None,
        }
    }
}

/// JSON payload returned by `GET /api/bundle` and pushed into [`hobel_preview_reload`].
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct BundlePayload {
    #[serde(default)]
    pub rev: u64,
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// Host-precompiled `.psbc` bytecode keyed by module path (base64-encoded).
    #[serde(default)]
    pub bytecode: BTreeMap<String, String>,
    /// Compile/load error reported by the dev server (shown in banner while keeping last good view).
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub config: Option<BundleConfig>,
}

/// Optional preview chrome settings embedded in a [`BundlePayload`].
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct BundleConfig {
    pub title: Option<String>,
    pub theme: Option<String>,
    pub dark: Option<bool>,
    pub viewport: Option<String>,
    pub frameless: Option<bool>,
}

/// Callback invoked when a script calls `preview.submit(payload)` in custom Rust hosts.
pub type SubmitSink = Rc<dyn Fn(serde_json::Value) -> Result<u64, String>>;

/// Shared preview metadata readable by `@hobel/preview` JS bindings.
#[derive(Clone)]
pub(crate) struct SharedPreviewMeta {
    pub(crate) theme: Rc<RefCell<PreviewTheme>>,
    pub(crate) viewport: Rc<RefCell<ViewportMode>>,
    pub(crate) dark: Rc<RefCell<bool>>,
    pub(crate) toast: Rc<RefCell<Option<String>>>,
}

/// Live runtime state owned by the preview player window.
pub struct PreviewState {
    pub script: Script,
    pub widgets: WidgetStore,
    pub theme: PreviewTheme,
    pub dark_override: Option<bool>,
    pub viewport: ViewportMode,
    pub frameless: bool,
    pub title: String,
    pub rev: u64,
    pub reload_count: u64,
    pub last_reload_ms: Option<f64>,
    pub last_error: Option<String>,
    pub toast: Option<String>,
    registry: PreviewRegistry,
    shared_meta: SharedPreviewMeta,
    dirty_view: bool,
    has_script: bool,
}

impl HasWidgetStore for PreviewState {
    fn widget_store(&self) -> &WidgetStore {
        &self.widgets
    }

    fn widget_store_mut(&mut self) -> &mut WidgetStore {
        &mut self.widgets
    }
}

impl PreviewState {
    /// Constructs a live preview state from `sources`, `config`, `registry`, and optional custom
    /// `submit_sink`.
    pub fn new(
        sources: Sources,
        config: PreviewConfig,
        registry: PreviewRegistry,
        submit_sink: Option<SubmitSink>,
    ) -> Self {
        let widgets = WidgetStore::new();
        let store_handle = widgets.handle();
        let shared_theme = Rc::new(RefCell::new(config.theme.clone()));
        let shared_viewport = Rc::new(RefCell::new(config.viewport));
        let shared_dark = Rc::new(RefCell::new(config.dark.unwrap_or(true)));
        let shared_toast: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let shared_meta = SharedPreviewMeta {
            theme: Rc::clone(&shared_theme),
            viewport: Rc::clone(&shared_viewport),
            dark: Rc::clone(&shared_dark),
            toast: Rc::clone(&shared_toast),
        };

        let custom_themes = Rc::new(registry.custom_themes.clone());
        let palette = palette_for(Rc::clone(&shared_theme), custom_themes);

        #[cfg(not(target_arch = "wasm32"))]
        let answers_path = config.answers_path.clone();

        let meta_for_js = shared_meta.clone();
        let store_for_js = store_handle.clone();
        let mut opts = ScriptOptions::new()
            .palette(palette)
            .setup(move |host| {
                install_preview_module(
                    host,
                    &meta_for_js,
                    &store_for_js,
                    submit_sink.clone(),
                    #[cfg(not(target_arch = "wasm32"))]
                    answers_path.clone(),
                )
            });

        opts = register_all_widgets::<Self>(opts, Rc::clone(&shared_theme), store_handle, &registry);

        let has_script = sources.paths().next().is_some();
        let script = Script::with_options("preview", sources, opts);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = &config.watch_dir
            && let Err(e) = script.watch(dir)
        {
            eprintln!("hobel-preview: not watching {}: {e}", dir.display());
        }

        let last_error = if has_script {
            script.error().map(|e| e.message)
        } else {
            None
        };
        Self {
            script,
            widgets,
            theme: config.theme,
            dark_override: config.dark,
            viewport: config.viewport,
            frameless: config.frameless,
            title: config.title,
            rev: 0,
            reload_count: 0,
            last_reload_ms: None,
            last_error,
            toast: None,
            registry,
            shared_meta,
            dirty_view: false,
            has_script,
        }
    }


    /// Applies a JSON [`BundlePayload`] fetched from `/api/bundle` or pushed over SSE, preserving
    /// every host-owned widget in [`WidgetStore`].
    pub fn apply_bundle_json(&mut self, raw: &str, tx: Option<&mut Tx>) -> Result<(), String> {
        let payload: BundlePayload =
            serde_json::from_str(raw).map_err(|e| format!("invalid preview bundle JSON: {e}"))?;
        self.apply_bundle(payload, tx)
    }

    /// Applies a parsed [`BundlePayload`] and hot-reloads the script VM in place.
    pub fn apply_bundle(
        &mut self,
        payload: BundlePayload,
        tx: Option<&mut Tx>,
    ) -> Result<(), String> {
        if let Some(cfg) = payload.config {
            if let Some(title) = cfg.title {
                self.title = title;
            }
            if let Some(theme) = cfg.theme {
                self.set_theme(PreviewTheme::parse(&theme));
            }
            if let Some(dark) = cfg.dark {
                self.dark_override = Some(dark);
                *self.shared_meta.dark.borrow_mut() = dark;
            }
            if let Some(vp) = cfg.viewport {
                self.set_viewport(ViewportMode::parse(&vp));
            }
            if let Some(frameless) = cfg.frameless {
                self.frameless = frameless;
            }
        }

        if let Some(err) = payload.error {
            self.last_error = Some(err.clone());
            self.dirty_view = true;
            return Err(err);
        }

        let mut sources = Sources::new();
        for (path, b64) in payload.bytecode {
            let bytes = decode_base64(&b64)
                .map_err(|e| format!("invalid base64 bytecode for {path}: {e}"))?;
            sources = sources.with_psbc(path, bytes);
        }
        for (path, content) in payload.files {
            sources = sources.with(path, content);
        }
        if let Some(entry) = payload.entry {
            sources = sources.entry(entry);
        }

        self.widgets.sync_snapshot();
        match self.script.reload(sources) {
            Ok(report) => {
                self.rev = payload.rev;
                self.reload_count = self.reload_count.saturating_add(1);
                self.last_reload_ms = Some((report.compile + report.swap).as_secs_f64() * 1000.0);
                self.last_error = None;
                self.has_script = true;
                self.dirty_view = true;
                if let Some(tx) = tx {
                    tx.instant();
                }
                Ok(())
            }
            Err(err) => {
                self.last_error = Some(err.message.clone());
                self.dirty_view = true;
                Err(err.message)
            }
        }
    }

    /// Switches the active design system live without losing widget state.
    pub fn set_theme(&mut self, theme: PreviewTheme) {
        self.theme = theme.clone();
        *self.shared_meta.theme.borrow_mut() = theme;
        self.dirty_view = true;
    }

    /// Switches viewport mode (`desktop` | `phone` | `split`).
    pub fn set_viewport(&mut self, mode: ViewportMode) {
        self.viewport = mode;
        *self.shared_meta.viewport.borrow_mut() = mode;
        self.dirty_view = true;
    }

    /// Toggles dark / light appearance override.
    pub fn toggle_dark(&mut self, system_dark: bool) {
        let next = !self.effective_dark(system_dark);
        self.dark_override = Some(next);
        *self.shared_meta.dark.borrow_mut() = next;
        self.dirty_view = true;
    }

    pub fn effective_dark(&self, system_dark: bool) -> bool {
        self.dark_override.unwrap_or(system_dark)
    }

    pub fn resolved_theme(&self, system_dark: bool) -> ResolvedTheme {
        ResolvedTheme::resolve(
            &self.theme,
            self.effective_dark(system_dark),
            &self.registry.custom_themes,
        )
    }

    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = self.script.poll(now, tx);
        if std::mem::take(&mut self.dirty_view) {
            changed = true;
        }
        if let Some(msg) = self.shared_meta.toast.borrow_mut().take() {
            self.toast = Some(msg);
            changed = true;
        }
        self.widgets.sync_snapshot();
        changed
    }

    pub fn view(&self, cx: &mut Cx<Self>) -> El {
        let dark = self.effective_dark(cx.system_dark());
        *self.shared_meta.dark.borrow_mut() = dark;
        let t = self.resolved_theme(cx.system_dark());

        let content = self.render_viewport(cx, &t);

        let mut root = col().w_full().h_full().fill(t.canvas);
        if !self.frameless {
            root = root.child(self.toolbar(&t, dark));
        }
        if let Some(err) = &self.last_error {
            root = root.child(error_banner(err, &t));
        }
        if let Some(msg) = &self.toast {
            root = root.child(toast_banner(msg, &t));
        }
        root.child(content.grow(1.0).min_h(0.0))
    }

    fn render_viewport(&self, cx: &mut Cx<Self>, t: &ResolvedTheme) -> El {
        if !self.has_script {
            return col()
                .key("preview-loading")
                .w_full()
                .h_full()
                .center()
                .gap(8.0)
                .padding(24.0)
                .child(text("Hobel Preview").font(t.kit.ty.ui_medium).color(t.text))
                .child(
                    text("Loading live preview bundle...")
                        .font(t.kit.ty.small_medium)
                        .color(t.text_secondary),
                );
        }
        let dark = self.effective_dark(cx.system_dark());
        match self.viewport {
            ViewportMode::Desktop => {
                *self.shared_meta.viewport.borrow_mut() = ViewportMode::Desktop;
                let surface = self.script.render_uncached::<Self>("render", dark);
                col()
                    .key("preview-desktop")
                    .w_full()
                    .h_full()
                    .scroll(ScrollSpec::default())
                    .child(surface)
            }
            ViewportMode::Phone => {
                *self.shared_meta.viewport.borrow_mut() = ViewportMode::Phone;
                let surface = self.script.render_uncached::<Self>("render", dark);
                row()
                    .key("preview-phone-stage")
                    .w_full()
                    .h_full()
                    .center()
                    .padding(20.0)
                    .child(phone_frame(surface, t))
            }
            ViewportMode::Split => {
                *self.shared_meta.viewport.borrow_mut() = ViewportMode::Desktop;
                let desktop = self.script.render_uncached::<Self>("render", dark);
                *self.shared_meta.viewport.borrow_mut() = ViewportMode::Phone;
                let phone = self.script.render_uncached::<Self>("render", dark);
                *self.shared_meta.viewport.borrow_mut() = ViewportMode::Split;
                row()
                    .key("preview-split-stage")
                    .w_full()
                    .h_full()
                    .gap(16.0)
                    .padding(16.0)
                    .child(
                        col()
                            .key("split-desktop")
                            .grow(1.0)
                            .min_w(0.0)
                            .h_full()
                            .radius(10.0)
                            .fill(t.surface)
                            .border(1.0, t.border)
                            .clip_rounded(10.0)
                            .scroll(ScrollSpec::default())
                            .child(desktop),
                    )
                    .child(phone_frame(phone, t))
            }
        }
    }

    fn toolbar(&self, t: &ResolvedTheme, dark: bool) -> El {
        let mut theme_pills = row().gap(4.0).center_y();
        let mut all_themes: Vec<PreviewTheme> = PreviewTheme::builtins().to_vec();
        for custom in &self.registry.custom_themes {
            all_themes.push(PreviewTheme::Custom(custom.name.clone()));
        }
        for candidate in all_themes {
            let active = candidate == self.theme;
            let label = candidate.label().to_owned();
            let id = candidate.as_str().to_owned();
            let next = candidate.clone();
            theme_pills = theme_pills.child(
                row()
                    .key(format!("tb-theme-{id}"))
                    .px(8.0)
                    .py(4.0)
                    .radius(5.0)
                    .fill(if active { t.accent } else { Color::TRANSPARENT })
                    .hover_fill(if active { t.accent } else { t.kit.c.hover })
                    .role("button")
                    .focusable(true)
                    .on_press_tx(move |s: &mut Self, tx: &mut Tx| {
                        s.set_theme(next.clone());
                        tx.instant();
                    })
                    .child(
                        text(label)
                            .font(t.kit.ty.small_medium)
                            .color(if active { t.on_accent } else { t.text_secondary }),
                    ),
            );
        }

        let mut vp_pills = row().gap(4.0).center_y();
        for mode in [ViewportMode::Desktop, ViewportMode::Phone, ViewportMode::Split] {
            let active = mode == self.viewport;
            vp_pills = vp_pills.child(
                row()
                    .key(format!("tb-vp-{}", mode.as_str()))
                    .px(8.0)
                    .py(4.0)
                    .radius(5.0)
                    .fill(if active { t.card } else { Color::TRANSPARENT })
                    .border(if active { 1.0 } else { 0.0 }, t.border)
                    .hover_fill(t.kit.c.hover)
                    .role("button")
                    .focusable(true)
                    .on_press_tx(move |s: &mut Self, tx: &mut Tx| {
                        s.set_viewport(mode);
                        tx.instant();
                    })
                    .child(
                        text(mode.label())
                            .font(t.kit.ty.small_medium)
                            .color(if active { t.text } else { t.text_secondary }),
                    ),
            );
        }

        let status = match self.last_reload_ms {
            Some(ms) => format!("rev {} · {:.0} ms", self.reload_count, ms),
            None => "ready".to_owned(),
        };

        let dark_btn = row()
            .key("tb-dark-toggle")
            .px(8.0)
            .py(4.0)
            .radius(5.0)
            .fill(t.card)
            .border(1.0, t.border)
            .hover_fill(t.kit.c.hover)
            .role("button")
            .focusable(true)
            .on_press_tx(move |s: &mut Self, tx: &mut Tx| {
                s.toggle_dark(dark);
                tx.instant();
            })
            .child(
                text(if dark { "Dark" } else { "Light" })
                    .font(t.kit.ty.small_medium)
                    .color(t.text),
            );

        row()
            .key("preview-toolbar")
            .w_full()
            .h(42.0)
            .px(12.0)
            .gap(12.0)
            .center_y()
            .fill(t.surface)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
            .child(
                text(self.title.clone())
                    .font(t.kit.ty.body_medium)
                    .color(t.text),
            )
            .child(theme_pills)
            .child(spacer())
            .child(vp_pills)
            .child(dark_btn)
            .child(
                text(status)
                    .font(t.kit.ty.small_medium)
                    .color(t.text_secondary),
            )
    }
}

fn phone_frame(surface: El, t: &ResolvedTheme) -> El {
    col()
        .key("phone-frame")
        .w(390.0)
        .h_full()
        .max_h(844.0)
        .radius(24.0)
        .fill(t.canvas)
        .border(2.0, t.border)
        .clip_rounded(24.0)
        .scroll(ScrollSpec::default())
        .child(surface)
}

fn error_banner(message: &str, t: &ResolvedTheme) -> El {
    row()
        .key("preview-error-banner")
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .fill(t.danger.alpha(0.16))
        .border_sides([0.0, 0.0, 1.0, 0.0], t.danger.alpha(0.45))
        .child(
            text(format!("Reload error (showing last good view): {message}"))
                .font(t.kit.ty.small_medium)
                .color(t.danger)
                .wrap()
                .grow(1.0),
        )
}

fn toast_banner(message: &str, t: &ResolvedTheme) -> El {
    row()
        .key("preview-toast-banner")
        .w_full()
        .px(12.0)
        .py(6.0)
        .gap(8.0)
        .center_y()
        .fill(t.success.alpha(0.14))
        .border_sides([0.0, 0.0, 1.0, 0.0], t.success.alpha(0.40))
        .child(
            text(message)
                .font(t.kit.ty.small_medium)
                .color(t.success)
                .grow(1.0),
        )
        .child(
            row()
                .key("toast-close")
                .px(6.0)
                .py(2.0)
                .radius(4.0)
                .role("button")
                .focusable(true)
                .on_press_tx(|s: &mut PreviewState, _tx: &mut Tx| {
                    s.toast = None;
                })
                .child(text("Dismiss").font(t.kit.ty.small_medium).color(t.text_secondary)),
        )
}


/// Builder for launching a built-in or app-customized Hobel preview player (native & `wasm32`).
pub struct PreviewApp {
    config: PreviewConfig,
    sources: Option<Sources>,
    registry: PreviewRegistry,
    submit_sink: Option<SubmitSink>,
}

impl Default for PreviewApp {
    fn default() -> Self {
        Self::new()
    }
}

impl PreviewApp {
    pub fn new() -> Self {
        Self {
            config: PreviewConfig::default(),
            sources: None,
            registry: PreviewRegistry::new(),
            submit_sink: None,
        }
    }

    pub fn config(mut self, config: PreviewConfig) -> Self {
        self.config = config;
        self
    }

    pub fn sources(mut self, sources: Sources) -> Self {
        self.sources = Some(sources);
        self
    }

    /// Registers a custom Rust widget with catalog metadata, resolved theme, and [`StoreHandle`].
    pub fn with_widget(
        mut self,
        meta: WidgetMeta,
        builder: impl Fn(&mut hobel_script::NodeArgs, &WidgetContext) -> Result<El, String> + 'static,
    ) -> Self {
        self.registry.widget(meta, builder);
        self
    }

    /// Registers a raw [`hobel_script::HostNode`] onto `@hobel/ui`.
    pub fn with_host_node(mut self, node: hobel_script::HostNode) -> Self {
        self.registry.host_node(node);
        self
    }

    /// Registers a custom theme selectable in the preview toolbar and via `--theme <name>`.
    pub fn with_theme(
        mut self,
        name: impl Into<String>,
        description: impl Into<String>,
        kit: impl Fn(bool) -> hobel_kit::Kit + 'static,
        palette: Option<hobel_script::Palette>,
    ) -> Self {
        self.registry.theme(name, description, kit, palette);
        self
    }

    /// Overrides the `preview.submit(payload)` destination (useful for embedded hosts and tests).
    pub fn with_submit_sink(mut self, sink: SubmitSink) -> Self {
        self.submit_sink = Some(sink);
        self
    }

    /// Serializes the full built-in + custom widget and theme catalog as JSON.
    pub fn catalog_json(&self) -> String {
        let extra_widgets: Vec<WidgetMeta> = self.registry.custom_widget_meta();
        let extra_themes: &[ThemeMeta] = self.registry.custom_theme_meta();
        catalog_json(&extra_widgets, extra_themes)
    }

    /// Builds the initial [`PreviewState`] (useful for headless `Runtime` tests).
    pub fn build_state(self) -> PreviewState {
        let sources = self.sources.unwrap_or_else(default_placeholder_sources);
        PreviewState::new(sources, self.config, self.registry, self.submit_sink)
    }

    /// Builds a configured [`hobel::App`] ready for desktop or `wasm32`.
    pub fn into_app(self) -> App<PreviewState> {
        fn placeholder_init() -> PreviewState {
            PreviewApp::new().build_state()
        }
        let mut spec = AppSpec::new(
            "Hobel Preview",
            (1120.0, 760.0),
            placeholder_init,
            |s: &PreviewState, cx: &mut Cx<PreviewState>| s.view(cx),
        );
        spec.setup = Some(|s: &mut PreviewState, waker: Waker| {
            s.script.set_waker(waker);
        });
        spec.poll = Some(|s: &mut PreviewState, now: f64, tx: &mut Tx| s.poll(now, tx));

        let sources = self.sources.unwrap_or_else(default_placeholder_sources);
        let config = self.config;
        let registry = self.registry;
        let submit_sink = self.submit_sink;
        App::new(spec)
            .init(move || PreviewState::new(sources, config, registry, submit_sink))
            .full_viewport()
    }

    /// Starts the preview player on desktop or `wasm32`.
    pub fn run(self) {
        #[cfg(target_arch = "wasm32")]
        {
            crate::web_bridge::run_wasm(self);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.into_app().run();
        }
    }
}

/// Empty initial sources on `wasm32`; native Rust placeholder renders until `/api/bundle` lands.
pub fn default_placeholder_sources() -> Sources {
    Sources::new()
}

fn decode_base64(input: &str) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return Err("invalid base64 byte"),
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Ok(out)
}
