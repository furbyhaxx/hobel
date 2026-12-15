//! Build Android pages from window specifications.

use std::{rc::Rc, sync::Arc};

use crate::runtime::{SharedState, SharedWindowDefaults};
use crate::{WindowHandle, WindowSpec};

use super::{lifecycle, PageEntry, PageLinks, PendingPage, Turn, TypedPage};

impl PageEntry {
    pub(crate) fn from_spec<S: 'static>(
        spec: WindowSpec<S>,
        handle: Option<WindowHandle>,
        secondary: bool,
    ) -> Self {
        let WindowSpec {
            mut app,
            options,
            key,
            on_created,
        } = spec;
        let handle = handle.unwrap_or_else(|| WindowHandle::new(&key));
        handle.seed_keep_awake(app.keep_awake);
        let start_visible = app.open && options.visible;
        let transparent = options.transparent;
        let wide_color = app.wide_color;
        let keep_running = app.keep_running || secondary;
        let color_scheme = app.color_scheme;
        let compositor = app.compositor.take();
        let on_window = app.on_window.take();
        let on_window_released = app.on_window_released.take();
        let on_ready = app.on_ready.take();
        #[cfg(target_os = "android")]
        let frame_reports =
            crate::frame::encoded::FrameReports::new(app.on_frame_encoded.take(), Some(&key));
        let on_close_request = app.on_close_request;
        let on_close = app.on_close;
        let on_open_url = app.on_open_url;
        let turn_scope = app.turn_scope;
        let lifecycle = lifecycle::Hooks::from_app(&app);
        let shared_defaults = SharedWindowDefaults::from_app(&app);
        let shared_state = app.shared_state.take();
        let (app_spec, state, shared, runtime_config) = app.into_parts(None);
        let pending = match shared_state {
            Some(ss) => {
                ss.install(state);
                ss.set_defaults(shared_defaults.clone());
                PendingPage::PrimaryShared {
                    spec: app_spec,
                    shared_state: ss,
                    runtime_config,
                }
            }
            None => PendingPage::Owned {
                spec: app_spec,
                state,
                runtime_config,
            },
        };
        Self(Box::new(TypedPage {
            key,
            keep_running,
            start_visible,
            transparent,
            wide_color,
            color_scheme,
            handle,
            shared,
            shared_waker: Arc::new(|| {}),
            shared_defaults: Some(shared_defaults),
            compositor,
            on_created,
            on_window,
            on_window_released,
            on_ready,
            on_close_request,
            on_close,
            links: PageLinks::new(on_open_url),
            lifecycle,
            turn_scope,
            turn: Turn::Between,
            pending: Some(pending),
            rt: None,
            pending_features: None,
            #[cfg(target_os = "android")]
            clipboard: crate::clipboard::Client::default(),
            #[cfg(target_os = "android")]
            frame_capture: crate::frame::capture::CaptureClient::default(),
            #[cfg(target_os = "android")]
            ime_window: super::ImeWindow::default(),
            #[cfg(target_os = "android")]
            clock: None,
            #[cfg(target_os = "android")]
            renderer: None,
            #[cfg(target_os = "android")]
            renderer_generation: 0,
            #[cfg(target_os = "android")]
            frame_reports,
            ready_notified: false,
            announced: false,
        }))
    }

    pub(crate) fn from_shared_spec<S: 'static>(
        spec: crate::SharedWindowSpec<S>,
        shared_state: Rc<SharedState<S>>,
        handle: WindowHandle,
    ) -> Self {
        let key = spec.key.clone();
        let keep_running = spec.keep_running;
        let start_visible = spec.options.visible;
        let transparent = spec.options.transparent;
        let color_scheme = spec.color_scheme;
        let on_close_request = spec.on_close_request;
        let on_close = spec.on_close;
        let on_created = spec
            .on_created
            .map(|f| Box::new(f) as Box<dyn FnOnce(WindowHandle)>);
        let on_ready = spec
            .on_ready
            .map(|mut f| Box::new(move |h: &WindowHandle| f(h)) as crate::app::OnWindow);
        let defaults = shared_state.defaults();
        Self(Box::new(TypedPage {
            key,
            keep_running,
            start_visible,
            transparent,
            wide_color: false,
            color_scheme,
            handle,
            shared: Arc::default(),
            shared_waker: Arc::new(|| {}),
            shared_defaults: Some(defaults),
            compositor: None,
            on_created,
            on_window: None,
            on_window_released: None,
            on_ready,
            on_close_request,
            on_close,
            links: PageLinks::new(None),
            lifecycle: lifecycle::Hooks::default(),
            turn_scope: None,
            turn: Turn::Between,
            pending: Some(PendingPage::SharedSecondary {
                spec: Box::new(crate::SharedWindowSpec {
                    on_created: None,
                    on_ready: None,
                    ..spec
                }),
                shared_state,
            }),
            rt: None,
            pending_features: None,
            #[cfg(target_os = "android")]
            clipboard: crate::clipboard::Client::default(),
            #[cfg(target_os = "android")]
            frame_capture: crate::frame::capture::CaptureClient::default(),
            #[cfg(target_os = "android")]
            ime_window: super::ImeWindow::default(),
            #[cfg(target_os = "android")]
            clock: None,
            #[cfg(target_os = "android")]
            renderer: None,
            #[cfg(target_os = "android")]
            renderer_generation: 0,
            #[cfg(target_os = "android")]
            frame_reports: crate::frame::encoded::FrameReports::new(None, None),
            ready_notified: false,
            announced: false,
        }))
    }
}
