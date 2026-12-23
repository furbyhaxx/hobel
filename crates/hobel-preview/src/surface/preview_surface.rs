//! [`PreviewSurface`]: one live preview screen any Hobel app can embed, several at a time.

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use hobel::{Cx, El, ScrollSpec, Tx, Waker, col, text};
use hobel_script::{Reload, Script, ScriptOptions, Sources};

use super::{PreviewHost, SurfaceError, Viewport};
use crate::bundle::BundlePayload;
use crate::js_api::{PreviewModuleEnv, install_preview_module};
use crate::store::WidgetStore;
use crate::theme::{PreviewTheme, ResolvedTheme, palette_for};
use crate::tokens::{SharedTokens, Tokens};
use crate::widgets::{PreviewRegistry, WidgetEnv, register_all_widgets};

static NEXT_SURFACE: AtomicU64 = AtomicU64::new(1);

/// Widgets, theme, and host a [`PreviewSurface`] starts with.
#[derive(Clone, Default)]
pub struct SurfaceOptions {
    registry: PreviewRegistry,
    theme: PreviewTheme,
    host: Option<Rc<dyn PreviewHost>>,
    pub(crate) report_unknown_props: bool,
}

impl SurfaceOptions {
    /// Built-in widgets, the Kit theme, and no host (`preview.submit` and `preview.draft`
    /// reject, `preview.notify` shows nothing).
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `registry`'s custom widgets and themes.
    #[must_use]
    pub fn registry(mut self, registry: PreviewRegistry) -> Self {
        self.registry = registry;
        self
    }

    /// Starts on design system `theme` (a bundle's `config.theme` overrides it).
    #[must_use]
    pub fn theme(mut self, theme: PreviewTheme) -> Self {
        self.theme = theme;
        self
    }

    /// Routes the scripts' `@hobel/preview` calls to `host`.
    #[must_use]
    pub fn host(mut self, host: Rc<dyn PreviewHost>) -> Self {
        self.host = Some(host);
        self
    }
}

#[derive(Clone, Copy)]
enum Content {
    Waiting,
    Loaded,
    Failed,
}

struct SurfaceState {
    bundle: Option<BundlePayload>,
    entry: Option<String>,
    content: Content,
    error: Option<SurfaceError>,
    rev: u64,
}

struct Shared {
    key: String,
    script: Script,
    store: WidgetStore,
    theme: Rc<RefCell<PreviewTheme>>,
    tokens: SharedTokens,
    reloads: Cell<u64>,
    viewport: Rc<RefCell<Viewport>>,
    custom_themes: Rc<Vec<crate::theme::CustomTheme>>,
    state: RefCell<SurfaceState>,
    dirty: Cell<bool>,
}

/// One live preview screen: a bundle's script VM, its widget values, theme, and viewport,
/// rendered by [`Self::view`] inside any Hobel app whose state is `S`.
///
/// A cheap handle: clones share the surface. Each surface owns its VM and [`WidgetStore`], so
/// typing in one leaves every other surface (even of the same bundle) unchanged, and namespaces
/// its elements under [`Self::key`] so identical TSX keys in two surfaces never collide. Widget
/// handlers ignore the host's `S` and act on the surface alone; `S` needs no trait.
///
/// The host calls [`Self::set_waker`] from its setup hook and [`Self::poll`] from its poll hook,
/// so script timers and promises run.
///
/// ```no_run
/// use hobel::{App, AppSpec, Cx, El, Tx, Waker, row};
/// use hobel_preview::{BundlePayload, PreviewSurface, Viewport};
///
/// struct Host {
///     phone: PreviewSurface<Host>,
///     desktop: PreviewSurface<Host>,
/// }
///
/// fn view(s: &Host, cx: &mut Cx<Host>) -> El {
///     row().gap(16.0).child(s.phone.view(cx)).child(s.desktop.view(cx))
/// }
///
/// fn init() -> Host {
///     let bundle = BundlePayload::from_json(r#"{"format":1,"entry":"init.tsx","files":{}}"#)
///         .unwrap_or_default();
///     Host {
///         phone: PreviewSurface::new(bundle.clone(), None, Viewport::phone()),
///         desktop: PreviewSurface::new(bundle, None, Viewport::desktop()),
///     }
/// }
///
/// let mut spec = AppSpec::new("Studio", (1600.0, 1000.0), init, view);
/// spec.setup = Some(|s: &mut Host, waker: Waker| {
///     s.phone.set_waker(waker.clone());
///     s.desktop.set_waker(waker);
/// });
/// spec.poll = Some(|s: &mut Host, now: f64, tx: &mut Tx| {
///     let a = s.phone.poll(now, tx);
///     s.desktop.poll(now, tx) | a
/// });
/// App::new(spec).run();
/// ```
pub struct PreviewSurface<S: 'static> {
    shared: Rc<Shared>,
    host_state: PhantomData<fn(&mut S)>,
}

impl<S: 'static> Clone for PreviewSurface<S> {
    fn clone(&self) -> Self {
        Self {
            shared: Rc::clone(&self.shared),
            host_state: PhantomData,
        }
    }
}

impl<S: 'static> PreviewSurface<S> {
    /// A surface showing `bundle` from `entry` (the bundle's own entry when `None`) as
    /// `viewport`, with built-in widgets and no host.
    pub fn new(bundle: BundlePayload, entry: Option<&str>, viewport: Viewport) -> Self {
        Self::with_options(bundle, entry, viewport, SurfaceOptions::default())
    }

    /// [`Self::new`] with custom widgets, a theme, and a host.
    pub fn with_options(
        bundle: BundlePayload,
        entry: Option<&str>,
        viewport: Viewport,
        options: SurfaceOptions,
    ) -> Self {
        let mut options = options;
        if let Some(theme) = bundle.config.as_ref().and_then(|c| c.theme.as_deref()) {
            options.theme = PreviewTheme::parse(theme);
        }
        let entry = entry.map(str::to_owned);
        match bundle.sources(entry.as_deref()) {
            Ok(sources) => {
                let rev = bundle.rev;
                let surface = Self::start(sources, viewport, options, entry);
                let mut state = surface.shared.state.borrow_mut();
                state.rev = rev;
                if matches!(state.content, Content::Loaded) {
                    state.bundle = Some(bundle);
                }
                drop(state);
                surface
            }
            Err(err) => {
                let surface = Self::start(Sources::new(), viewport, options, entry);
                let mut state = surface.shared.state.borrow_mut();
                state.content = Content::Failed;
                state.error = Some(err);
                drop(state);
                surface
            }
        }
    }

    /// A surface running `sources` directly, without a bundle (native players that compile
    /// and watch a folder themselves).
    pub fn from_sources(sources: Sources, viewport: Viewport, options: SurfaceOptions) -> Self {
        Self::start(sources, viewport, options, None)
    }

    fn start(
        sources: Sources,
        viewport: Viewport,
        options: SurfaceOptions,
        entry: Option<String>,
    ) -> Self {
        let id = NEXT_SURFACE.fetch_add(1, Ordering::Relaxed);
        let store = WidgetStore::new();
        let theme = Rc::new(RefCell::new(options.theme));
        let viewport = Rc::new(RefCell::new(viewport));
        let custom_themes = Rc::new(options.registry.custom_themes.clone());
        let (initial_tokens, token_error) = match Tokens::read(&sources) {
            Ok(tokens) => (tokens, None),
            Err(err) => (Tokens::default(), Some(err)),
        };
        let tokens = Rc::new(RefCell::new(initial_tokens));
        let module_env = PreviewModuleEnv {
            tokens: Rc::clone(&tokens),
            theme: Rc::clone(&theme),
            viewport: Rc::clone(&viewport),
            store: store.clone(),
            host: options.host,
        };
        let widget_env = WidgetEnv {
            tokens: Rc::clone(&tokens),
            active_theme: Rc::clone(&theme),
            custom_themes: Rc::clone(&custom_themes),
            store: store.clone(),
            viewport: Rc::clone(&viewport),
        };
        let opts = ScriptOptions::new()
            .strict_props(cfg!(debug_assertions) && !options.report_unknown_props)
            .palette(palette_for(
                Rc::clone(&theme),
                Rc::clone(&custom_themes),
                Rc::clone(&tokens),
            ))
            .setup(move |host| install_preview_module(host, &module_env));
        let opts = register_all_widgets::<S>(opts, &widget_env, &options.registry);

        let has_files = sources.paths().next().is_some();
        let script = Script::with_options(&format!("preview-{id}"), sources, opts);
        let (content, error) = match (has_files, script.error()) {
            (false, _) => (Content::Waiting, None),
            (true, None) => (Content::Loaded, None),
            (true, Some(err)) => (Content::Failed, Some(SurfaceError::Script(err.message))),
        };
        Self {
            shared: Rc::new(Shared {
                key: format!("preview-surface-{id}"),
                reloads: Cell::new(script.metrics().reloads),
                tokens,
                script,
                store,
                theme,
                viewport,
                custom_themes,
                state: RefCell::new(SurfaceState {
                    bundle: None,
                    entry,
                    content,
                    error: token_error.or(error),
                    rev: 0,
                }),
                dirty: Cell::new(false),
            }),
            host_state: PhantomData,
        }
    }

    /// Hot-swaps the surface to `bundle`, keeping every typed text, open disclosure, slider,
    /// and rating. On failure the last good view stays up under an error banner.
    ///
    /// # Errors
    ///
    /// [`SurfaceError::Format`] for a bundle of another format, [`SurfaceError::Compile`] when
    /// the producer reported a compile error, and the bytecode and script load errors.
    pub fn apply_bundle(&self, bundle: BundlePayload) -> Result<Reload, SurfaceError> {
        let entry = self.shared.state.borrow().entry.clone();
        let result = bundle.sources(entry.as_deref()).and_then(|sources| {
            let tokens = Tokens::read(&sources)?;
            let previous = self.shared.tokens.replace(tokens);
            let theme = self.theme();
            if let Some(name) = bundle.config.as_ref().and_then(|c| c.theme.as_deref()) {
                self.set_theme(PreviewTheme::parse(name));
            }
            let result = self.reload(sources);
            if result.is_err() {
                self.shared.tokens.replace(previous);
                self.set_theme(theme);
            }
            result
        });
        let mut state = self.shared.state.borrow_mut();
        match &result {
            Ok(_) => {
                state.rev = bundle.rev;
                state.bundle = Some(bundle);
            }
            Err(err) => state.error = Some(err.clone()),
        }
        drop(state);
        self.shared.dirty.set(true);
        result
    }

    /// [`Self::apply_bundle`] for bundle JSON text.
    ///
    /// # Errors
    ///
    /// [`SurfaceError::InvalidJson`] plus everything [`Self::apply_bundle`] returns.
    pub fn apply_bundle_json(&self, raw: &str) -> Result<Reload, SurfaceError> {
        match BundlePayload::from_json(raw) {
            Ok(bundle) => self.apply_bundle(bundle),
            Err(err) => {
                self.shared.state.borrow_mut().error = Some(err.clone());
                self.shared.dirty.set(true);
                Err(err)
            }
        }
    }

    fn reload(&self, sources: Sources) -> Result<Reload, SurfaceError> {
        let report = self
            .shared
            .script
            .reload(sources)
            .map_err(|e| SurfaceError::Script(e.message))?;
        self.shared
            .reloads
            .set(self.shared.script.metrics().reloads);
        let mut state = self.shared.state.borrow_mut();
        state.content = Content::Loaded;
        state.error = None;
        Ok(report)
    }

    /// Shows module `path` of the current bundle instead of its entry; later bundles keep it.
    ///
    /// # Errors
    ///
    /// The script load error when `path` doesn't run; the previous screen stays up.
    pub fn set_entry(&self, path: &str) -> Result<(), SurfaceError> {
        let bundle = {
            let mut state = self.shared.state.borrow_mut();
            state.entry = Some(path.to_owned());
            state.bundle.clone()
        };
        let sources = match bundle {
            Some(bundle) => bundle.sources(Some(path))?,
            None => self.shared.script.sources().entry(path),
        };
        let result = self.reload(sources).map(|_| ());
        if let Err(err) = &result {
            self.shared.state.borrow_mut().error = Some(err.clone());
        }
        self.shared.dirty.set(true);
        result
    }

    /// Renders as `viewport` from now on.
    pub fn set_viewport(&self, viewport: Viewport) {
        *self.shared.viewport.borrow_mut() = viewport;
        self.shared.dirty.set(true);
    }

    /// Records the viewport a host renders the surface as each frame, without asking for a new
    /// view (the player sizes its surface to the window).
    #[cfg(feature = "player")]
    pub(crate) fn sync_viewport(&self, viewport: Viewport) {
        *self.shared.viewport.borrow_mut() = viewport;
    }

    /// Switches the design system live, keeping every widget value.
    pub fn set_theme(&self, theme: PreviewTheme) {
        *self.shared.theme.borrow_mut() = theme;
        self.shared.script.set_palette(palette_for(
            Rc::clone(&self.shared.theme),
            Rc::clone(&self.shared.custom_themes),
            Rc::clone(&self.shared.tokens),
        ));
        self.shared.dirty.set(true);
    }

    /// Wakes the host's frame loop when a script timer or promise settles; call it from the
    /// host's setup hook.
    pub fn set_waker(&self, waker: Waker) {
        self.shared.script.set_waker(waker);
    }

    /// Runs due script timers, promise completions, and file-watch reloads; true when the
    /// surface needs a new view. Call it from the host's poll hook.
    pub fn poll(&self, now: f64, tx: &mut Tx) -> bool {
        let ran = self.shared.script.poll(now, tx);
        let reloads = self.shared.script.metrics().reloads;
        if self.shared.reloads.replace(reloads) != reloads {
            let mut state = self.shared.state.borrow_mut();
            match Tokens::read(&self.shared.script.sources()) {
                Ok(tokens) => {
                    self.shared.tokens.replace(tokens);
                    state.error = None;
                    state.content = Content::Loaded;
                }
                Err(err) => state.error = Some(err),
            }
        }
        self.shared.dirty.replace(false) | ran
    }

    /// Re-runs the scripts when files under `dir` change (native only).
    ///
    /// # Errors
    ///
    /// [`SurfaceError::Watch`] when `dir` can't be watched.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn watch(&self, dir: &std::path::Path) -> Result<(), SurfaceError> {
        self.shared
            .script
            .watch(dir)
            .map_err(|e| SurfaceError::Watch(e.to_string()))
    }

    /// The surface's element, `viewport.w` × `viewport.h` points, keyed [`Self::key`].
    pub fn view(&self, cx: &Cx<S>) -> El {
        let viewport = *self.shared.viewport.borrow();
        self.view_as(cx, viewport)
    }

    /// The surface rendered as `viewport` this once (the player's split view shows one surface
    /// as desktop and phone side by side).
    pub(crate) fn view_as(&self, cx: &Cx<S>, viewport: Viewport) -> El {
        let shared = &self.shared;
        let stored = shared.viewport.replace(viewport);
        shared.script.set_reduced_motion(cx.is_reduced_motion());
        let theme = self
            .resolved_theme(viewport.dark)
            .text_scaled(viewport.text_scale);
        let (content, error) = {
            let state = shared.state.borrow();
            (state.content, state.error.as_ref().map(ToString::to_string))
        };
        let body = match content {
            Content::Loaded => shared.script.render_uncached::<S>("render", viewport.dark),
            Content::Waiting => notice_panel(
                "Waiting for a preview bundle…",
                &theme,
                theme.text_secondary,
            ),
            Content::Failed => notice_panel(
                error.as_deref().unwrap_or("The preview failed."),
                &theme,
                theme.danger,
            ),
        };
        shared.viewport.replace(stored);
        let [top, right, bottom, left] = viewport.safe_area;
        let mut root = col()
            .key(shared.key.as_str())
            .size(viewport.w, viewport.h)
            .fill(theme.canvas)
            .clip_rounded(0.0);
        if let (Content::Loaded, Some(message)) = (&content, &error) {
            root = root.child(error_banner(message, &theme));
        }
        root.child(
            col()
                .key("content")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(
                    col()
                        .key("insets")
                        .w_full()
                        .pt(top)
                        .pr(right)
                        .pb(bottom)
                        .pl(left)
                        .child(body),
                ),
        )
    }

    /// Base design system with the last successfully loaded token overrides, before text scaling.
    pub fn resolved_theme(&self, dark: bool) -> ResolvedTheme {
        ResolvedTheme::resolve(
            &self.shared.theme.borrow(),
            dark,
            &self.shared.custom_themes,
        )
        .with_tokens(self.shared.tokens.borrow().mode(dark))
    }

    /// The key of the surface's root element; every element it renders sits under it.
    pub fn key(&self) -> &str {
        &self.shared.key
    }

    /// The viewport the surface renders as.
    pub fn viewport(&self) -> Viewport {
        *self.shared.viewport.borrow()
    }

    /// The active design system.
    pub fn theme(&self) -> PreviewTheme {
        self.shared.theme.borrow().clone()
    }

    /// The error the surface shows, if any.
    pub fn error(&self) -> Option<SurfaceError> {
        self.shared.state.borrow().error.clone()
    }

    /// The revision of the last bundle applied.
    pub fn rev(&self) -> u64 {
        self.shared.state.borrow().rev
    }

    /// The surface's stateful widget values.
    pub fn store(&self) -> &WidgetStore {
        &self.shared.store
    }

    /// The surface's script VM (call exports, read its log).
    pub fn script(&self) -> &Script {
        &self.shared.script
    }
}

fn notice_panel(message: &str, t: &ResolvedTheme, color: hobel::Color) -> El {
    col().key("notice").w_full().padding(24.0).gap(8.0).child(
        text(message.to_owned())
            .font(t.kit.ty.small_medium)
            .color(color)
            .wrap(),
    )
}

fn error_banner(message: &str, t: &ResolvedTheme) -> El {
    col()
        .key("error-banner")
        .w_full()
        .px(12.0)
        .py(8.0)
        .fill(t.danger.alpha(0.16))
        .border_sides([0.0, 0.0, 1.0, 0.0], t.danger.alpha(0.45))
        .child(
            text(format!("Reload error (showing last good view): {message}"))
                .font(t.kit.ty.small_medium)
                .color(t.danger)
                .wrap(),
        )
}
