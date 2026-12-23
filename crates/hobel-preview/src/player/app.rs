//! The preview player: one [`PreviewSurface`] in responsive chrome (Desktop / Phone / Split
//! viewports, theme and dark toggles, reload status, toasts), native and `wasm32`.

use std::cell::RefCell;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::rc::Rc;

use hobel::{App, AppSpec, Color, Cx, El, Tx, Waker, col, row, spacer, text};
use hobel_script::Sources;
use serde::{Deserialize, Serialize};

use super::host::{PlayerHost, SubmitSink};
use crate::bundle::BundlePayload;
use crate::catalog::{ThemeMeta, WidgetMeta, catalog_json};
use crate::surface::{PreviewSurface, SurfaceError, SurfaceOptions, Viewport, ViewportPlatform};
use crate::theme::{PreviewTheme, ResolvedTheme};
use crate::widgets::{PreviewRegistry, WidgetContext};

const STAGE_KEY: &str = "preview-stage";
const TOOLBAR_H: f32 = 42.0;
const PHONE: Viewport = Viewport::phone();
const SPLIT_GAP: f32 = 16.0;
const PHONE_BEZEL: f32 = 2.0;

/// Viewport layout mode controlled by `--viewport` or the preview toolbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewportMode {
    /// The surface fills the window.
    #[default]
    Desktop,
    /// A 390 × 844 phone frame.
    Phone,
    /// Desktop and phone side by side, one surface.
    Split,
}

impl ViewportMode {
    /// Parses `desktop`, `phone` (`mobile`), or `split` (`both`, `dual`); anything else is
    /// desktop.
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "phone" | "mobile" => Self::Phone,
            "split" | "both" | "dual" => Self::Split,
            _ => Self::Desktop,
        }
    }

    /// Lowercase id.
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
    /// Toolbar title.
    pub title: String,
    /// Starting design system.
    pub theme: PreviewTheme,
    /// Forced dark (`Some(true)`) or light appearance; `None` follows the system.
    pub dark: Option<bool>,
    /// Starting viewport mode.
    pub viewport: ViewportMode,
    /// Hides the toolbar.
    pub frameless: bool,
    /// Folder whose changes hot-reload the scripts.
    #[cfg(not(target_arch = "wasm32"))]
    pub watch_dir: Option<PathBuf>,
    /// JSONL file `preview.submit` appends to (stdout when `None`).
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

/// Live state of the player window.
pub struct PreviewState {
    /// The previewed screen.
    pub surface: PreviewSurface<PreviewState>,
    /// Forced appearance; `None` follows the system.
    pub dark_override: Option<bool>,
    /// Viewport mode.
    pub viewport: ViewportMode,
    /// Toolbar hidden.
    pub frameless: bool,
    /// Toolbar title.
    pub title: String,
    /// Bundles applied so far.
    pub reload_count: u64,
    /// Compile plus swap time of the last reload.
    pub last_reload_ms: Option<f64>,
    /// Player-level failure (the bundle couldn't be fetched); script errors show in the surface.
    pub last_error: Option<String>,
    /// Message from `preview.notify`, shown until dismissed.
    pub toast: Option<String>,
    registry: PreviewRegistry,
    toast_inbox: Rc<RefCell<Option<String>>>,
}

impl PreviewState {
    /// A player for `sources` with `config`, custom widgets and themes from `registry`, and
    /// `preview.submit` answers routed to `submit_sink` when given.
    pub fn new(
        sources: Sources,
        config: PreviewConfig,
        registry: PreviewRegistry,
        submit_sink: Option<SubmitSink>,
    ) -> Self {
        let toast_inbox: Rc<RefCell<Option<String>>> = Rc::default();
        let host = PlayerHost {
            toast: Rc::clone(&toast_inbox),
            submit_sink,
            #[cfg(not(target_arch = "wasm32"))]
            answers_path: config.answers_path.clone(),
        };
        let options = SurfaceOptions::new()
            .registry(registry.clone())
            .theme(config.theme.clone())
            .host(Rc::new(host));
        let surface = PreviewSurface::from_sources(
            sources,
            Viewport::desktop().dark(config.dark.unwrap_or(true)),
            options,
        );
        #[cfg(not(target_arch = "wasm32"))]
        let last_error = config
            .watch_dir
            .as_deref()
            .and_then(|dir| surface.watch(dir).err())
            .map(|err| err.to_string());
        #[cfg(target_arch = "wasm32")]
        let last_error = None;
        Self {
            surface,
            dark_override: config.dark,
            viewport: config.viewport,
            frameless: config.frameless,
            title: config.title,
            reload_count: 0,
            last_reload_ms: None,
            last_error,
            toast: None,
            registry,
            toast_inbox,
        }
    }

    /// Applies bundle JSON fetched from `/api/bundle` or pushed over SSE: the bundle's chrome
    /// settings, then a hot reload that keeps every widget value. Returns whether it applied;
    /// a failure shows in the surface.
    pub fn apply_bundle_json(&mut self, raw: &str, tx: &mut Tx) -> bool {
        let applied = match BundlePayload::from_json(raw) {
            Ok(bundle) => self.apply_bundle(bundle).is_ok(),
            Err(_) => self.surface.apply_bundle_json(raw).is_ok(),
        };
        tx.instant();
        applied
    }

    /// Applies a bundle's chrome settings and hot-reloads the surface.
    ///
    /// # Errors
    ///
    /// The surface's error, which it also shows.
    pub fn apply_bundle(&mut self, bundle: BundlePayload) -> Result<(), SurfaceError> {
        if let Some(cfg) = &bundle.config {
            if let Some(title) = &cfg.title {
                self.title.clone_from(title);
            }
            if let Some(dark) = cfg.dark {
                self.dark_override = Some(dark);
            }
            if let Some(vp) = &cfg.viewport {
                self.viewport = ViewportMode::parse(vp);
            }
            if let Some(frameless) = cfg.frameless {
                self.frameless = frameless;
            }
        }
        let report = self.surface.apply_bundle(bundle)?;
        self.last_error = None;
        self.reload_count = self.reload_count.saturating_add(1);
        self.last_reload_ms = Some((report.compile + report.swap).as_secs_f64() * 1000.0);
        Ok(())
    }

    /// Switches the design system live without losing widget state.
    pub fn set_theme(&mut self, theme: PreviewTheme) {
        self.surface.set_theme(theme);
    }

    /// Switches viewport mode (`desktop` | `phone` | `split`).
    pub fn set_viewport(&mut self, mode: ViewportMode) {
        self.viewport = mode;
    }

    /// Flips the appearance away from what `system_dark` and the override give now.
    pub fn toggle_dark(&mut self, system_dark: bool) {
        self.dark_override = Some(!self.effective_dark(system_dark));
    }

    /// The appearance the player shows.
    pub fn effective_dark(&self, system_dark: bool) -> bool {
        self.dark_override.unwrap_or(system_dark)
    }

    /// The chrome's theme.
    pub fn resolved_theme(&self, system_dark: bool) -> ResolvedTheme {
        ResolvedTheme::resolve(
            &self.surface.theme(),
            self.effective_dark(system_dark),
            &self.registry.custom_themes,
        )
    }

    /// Runs the surface's scripts and picks up `preview.notify` toasts.
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = self.surface.poll(now, tx);
        if let Some(msg) = self.toast_inbox.borrow_mut().take() {
            self.toast = Some(msg);
            changed = true;
        }
        changed
    }

    /// The player window.
    pub fn view(&self, cx: &mut Cx<Self>) -> El {
        let dark = self.effective_dark(cx.system_dark());
        let t = self.resolved_theme(cx.system_dark());
        let [stage_w, stage_h] = cx
            .layout_size(STAGE_KEY)
            .unwrap_or([1120.0, 760.0 - TOOLBAR_H]);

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
        let stage = col()
            .key(STAGE_KEY)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(self.render_viewport(cx, &t, dark, [stage_w, stage_h]));
        root.child(stage)
    }

    fn render_viewport(&self, cx: &Cx<Self>, t: &ResolvedTheme, dark: bool, stage: [f32; 2]) -> El {
        let [stage_w, stage_h] = stage;
        let phone_h = (stage_h - 2.0 * (SPLIT_GAP + PHONE_BEZEL)).clamp(1.0, PHONE.h);
        let phone = PHONE.dark(dark).size(PHONE.w, phone_h);
        match self.viewport {
            ViewportMode::Desktop => {
                let desktop = Viewport::new(stage_w.max(1.0), stage_h.max(1.0)).dark(dark);
                self.surface.sync_viewport(desktop);
                self.surface.view(cx)
            }
            ViewportMode::Phone => {
                self.surface.sync_viewport(phone);
                row()
                    .key("preview-phone-stage")
                    .w_full()
                    .h_full()
                    .center()
                    .child(phone_frame(self.surface.view(cx), t))
            }
            ViewportMode::Split => {
                let desktop_w =
                    (stage_w - PHONE.w - 3.0 * SPLIT_GAP - 2.0 * (PHONE_BEZEL + 1.0)).max(1.0);
                let desktop = Viewport::new(desktop_w, (stage_h - 2.0 * SPLIT_GAP - 2.0).max(1.0))
                    .platform(ViewportPlatform::Desktop)
                    .dark(dark);
                self.surface.sync_viewport(desktop);
                row()
                    .key("preview-split-stage")
                    .w_full()
                    .h_full()
                    .gap(SPLIT_GAP)
                    .padding(SPLIT_GAP)
                    .child(
                        col()
                            .key("split-desktop")
                            .padding(1.0)
                            .radius(10.0)
                            .fill(t.border)
                            .clip_rounded(10.0)
                            .child(self.surface.view(cx).clip_rounded(9.0)),
                    )
                    .child(phone_frame(self.surface.view_as(cx, phone), t))
            }
        }
    }

    fn toolbar(&self, t: &ResolvedTheme, dark: bool) -> El {
        let active_theme = self.surface.theme();
        let mut theme_pills = row().gap(4.0).center_y();
        let mut all_themes: Vec<PreviewTheme> = PreviewTheme::builtins().to_vec();
        for custom in &self.registry.custom_themes {
            all_themes.push(PreviewTheme::Custom(custom.name.clone()));
        }
        for candidate in all_themes {
            let active = candidate == active_theme;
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
                    .child(text(label).font(t.kit.ty.small_medium).color(if active {
                        t.on_accent
                    } else {
                        t.text_secondary
                    })),
            );
        }

        let mut vp_pills = row().gap(4.0).center_y();
        for mode in [
            ViewportMode::Desktop,
            ViewportMode::Phone,
            ViewportMode::Split,
        ] {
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
            .h(TOOLBAR_H)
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
        .padding(PHONE_BEZEL)
        .radius(24.0)
        .fill(t.border)
        .clip_rounded(24.0)
        .child(surface.clip_rounded(24.0 - PHONE_BEZEL))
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
            text(message.to_owned())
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
                .child(
                    text("Dismiss")
                        .font(t.kit.ty.small_medium)
                        .color(t.text_secondary),
                ),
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
    /// The built-in player with default settings and no sources yet.
    pub fn new() -> Self {
        Self {
            config: PreviewConfig::default(),
            sources: None,
            registry: PreviewRegistry::new(),
            submit_sink: None,
        }
    }

    /// Replaces the session settings.
    #[must_use]
    pub fn config(mut self, config: PreviewConfig) -> Self {
        self.config = config;
        self
    }

    /// Scripts to run until a bundle arrives.
    #[must_use]
    pub fn sources(mut self, sources: Sources) -> Self {
        self.sources = Some(sources);
        self
    }

    /// Registers a custom Rust widget with catalog metadata, resolved theme, and widget store.
    #[must_use]
    pub fn with_widget(
        mut self,
        meta: WidgetMeta,
        builder: impl Fn(&mut hobel_script::NodeArgs, &WidgetContext) -> Result<El, String> + 'static,
    ) -> Self {
        self.registry.widget(meta, builder);
        self
    }

    /// Registers a raw [`hobel_script::HostNode`] onto `@hobel/ui`.
    #[must_use]
    pub fn with_host_node(mut self, node: hobel_script::HostNode) -> Self {
        self.registry.host_node(node);
        self
    }

    /// Registers a custom theme selectable in the preview toolbar and via `--theme <name>`.
    #[must_use]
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

    /// Overrides the `preview.submit(payload)` destination.
    #[must_use]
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
        let sources = self.sources.unwrap_or_default();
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
            s.surface.set_waker(waker);
        });
        spec.poll = Some(|s: &mut PreviewState, now: f64, tx: &mut Tx| s.poll(now, tx));

        App::new(spec)
            .init(move || self.build_state())
            .full_viewport()
    }

    /// Starts the preview player on desktop or `wasm32`.
    pub fn run(self) {
        #[cfg(target_arch = "wasm32")]
        super::web_bridge::run_wasm(self);
        #[cfg(not(target_arch = "wasm32"))]
        self.into_app().run();
    }
}
