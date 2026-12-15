//! Declarative [`Navigator`] view builder over [`NavStack<R>`].
//!
//! Keeps the active route mounted, mounts the underlying previous route behind it (inert) when
//! `can_pop()` so interactive Android predictive-Back drags reveal the previous screen smoothly
//! via `Cx::predictive_back()` (`Live` scale, offset, and scrim opacity — zero view commits per
//! drag frame), automatically wires `El::on_escape` when `can_pop()`, and preserves `El::matched`
//! shared-element flights across route transitions.

use hobel::{Color, Cx, El, MotionIntent, Spring, SpringPair, Transition, Tx, el};

use super::{NavDirection, NavEntry, NavStack, RouteCodec, Router, TransitionKind};

/// Route transition style for [`Navigator`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NavTransition {
    /// Horizontal spring slide with subtle scrim on the underlying page (default).
    /// Respects `cx.is_reduced_motion()` by falling back to a crossfade.
    #[default]
    Slide,
    /// Opacity crossfade between routes.
    Fade,
    /// Instant swap with no enter/exit transition.
    None,
}

/// Default spring for route slide/fade transitions.
const NAV_SPRING: Spring = Spring::new(0.32, 0.0);

/// Default horizontal slide distance in logical points when pushing/popping routes.
const SLIDE_OFFSET_PT: f32 = 36.0;

/// Spring used when a cancelled predictive-Back gesture returns to rest.
const BACK_CANCEL_SPRING: Spring = Spring::new(0.28, 0.0);

type PopHandler = Box<dyn FnOnce(El) -> El>;

/// Declarative navigator view over a [`NavStack<R>`].
///
/// ```no_run
/// use hobel::{Cx, El, text};
/// use hobel_kit::{NavStack, NavTransition, Navigator};
///
/// #[derive(Clone, PartialEq)]
/// enum Route { Home, Detail(u32) }
///
/// struct App { nav: NavStack<Route> }
///
/// fn view(s: &App, cx: &mut Cx<App>) -> El {
///     Navigator::new("main-nav", &s.nav, |route, _cx| match route {
///         Route::Home => text("Home"),
///         Route::Detail(id) => text(format!("Detail {id}")),
///     })
///     .transition(NavTransition::Slide)
///     .on_pop(|s: &mut App| { s.nav.pop(); })
///     .build(cx)
/// }
/// ```
pub struct Navigator<'a, R, S, F> {
    key: String,
    entries: NavigatorEntries<'a, R>,
    render: F,
    transition: NavTransition,
    scrim_color: Color,
    on_pop: Option<PopHandler>,
    _state: std::marker::PhantomData<S>,
}

struct NavigatorEntries<'a, R> {
    top: &'a NavEntry<R>,
    preview: Option<&'a NavEntry<R>>,
    direction: TransitionKind,
    handles_back: bool,
}

impl<'a, R, S, F> Navigator<'a, R, S, F>
where
    S: 'static,
    F: FnMut(&R, &mut Cx<S>) -> El,
{
    /// Creates a new [`Navigator`] keyed `key` over `stack`, rendering each mounted route with `render`.
    pub fn new(key: impl Into<String>, stack: &'a NavStack<R>, render: F) -> Self {
        Self::with_entries(
            key,
            NavigatorEntries {
                top: stack.current_entry(),
                preview: stack.previous_entry(),
                direction: stack.last_transition(),
                handles_back: stack.can_pop(),
            },
            render,
        )
    }

    /// Creates a navigator over a typed router without copying its history.
    ///
    /// Wire [`Self::on_pop_tx`] to `RouterEvent::Back`. A guard suppresses the drag preview,
    /// but the commit still reaches the handler so it can ask for confirmation.
    pub fn for_router(key: impl Into<String>, router: &'a Router<R>, render: F) -> Self
    where
        R: RouteCodec,
    {
        let direction = match router.last_direction() {
            Some(NavDirection::Forward) => TransitionKind::Push,
            Some(NavDirection::Back) => TransitionKind::Pop,
            Some(NavDirection::Replace) => TransitionKind::Replace,
            None => TransitionKind::None,
        };
        Self::with_entries(
            key,
            NavigatorEntries {
                top: router.current_entry(),
                preview: router.previous_entry(),
                direction,
                handles_back: router.can_go_back(),
            },
            render,
        )
    }

    fn with_entries(key: impl Into<String>, entries: NavigatorEntries<'a, R>, render: F) -> Self {
        Self {
            key: key.into(),
            entries,
            render,
            transition: NavTransition::Slide,
            scrim_color: Color::BLACK,
            on_pop: None,
            _state: std::marker::PhantomData,
        }
    }

    /// Sets the route transition style (`Slide`, `Fade`, or `None`). Defaults to [`NavTransition::Slide`].
    pub fn transition(mut self, transition: NavTransition) -> Self {
        self.transition = transition;
        self
    }

    /// Sets the scrim tint painted over the underlying route during slide transitions and
    /// predictive-Back drags. Defaults to `Color::BLACK` (modulated by live scrim opacity).
    pub fn scrim_color(mut self, color: Color) -> Self {
        self.scrim_color = color;
        self
    }

    /// Registers the pop callback invoked when Escape (desktop) or Android Back commits while
    /// an earlier entry exists. At the root Escape/Back is not consumed, leaving Back to the OS.
    pub fn on_pop(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_pop = Some(Box::new(move |container: El| {
            container.on_escape(move |s: &mut S, _tx| f(s))
        }));
        self
    }

    /// Registers a pop callback receiving [`Tx`] (for example to sync URLs or request instant commits).
    pub fn on_pop_tx(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_pop = Some(Box::new(move |container: El| container.on_escape(f)));
        self
    }

    /// Builds the navigator element tree.
    pub fn build(mut self, cx: &mut Cx<S>) -> El {
        let can_preview = self.entries.preview.is_some();
        let reduced = cx.is_reduced_motion();
        let back = cx.predictive_back();
        let last = self.entries.direction;
        let top_entry = self.entries.top;
        let prev_entry = self.entries.preview;

        let top_key = format!("{}/route-{}", self.key, top_entry.id);
        let mut children: Vec<El> = Vec::with_capacity(if prev_entry.is_some() { 3 } else { 1 });

        // When Back can preview an earlier route, keep it mounted (inert) beneath the top route
        // so interactive Android predictive-Back gestures reveal the previous screen smoothly
        // with zero view commits during the drag. Memoize the resting previous route by
        // `(self.key, prev.id, back.active)` so ordinary commits on the top route skip rebuilding
        // the hidden underlying route's tree completely.
        if let Some(prev) = prev_entry {
            let prev_key = format!("{}/route-{}", self.key, prev.id);
            let prev_render = &mut self.render;
            let prev_layer = hobel::memo(prev_key.clone(), (prev.id, back.active), || {
                let prev_content = (prev_render)(&prev.route, cx);
                el()
                    .key(prev_key)
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .inert()
                    .child(prev_content.w_full().h_full())
            });
            children.push(prev_layer);

            let scrim = el()
                .key(format!("{}/scrim", self.key))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .fill(self.scrim_color)
                .live_opacity(back.scrim_opacity.smooth(BACK_CANCEL_SPRING))
                .inert();
            children.push(scrim);
        }

        let top_content = (self.render)(&top_entry.route, cx);
        let mut top_layer = el()
            .key(top_key)
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .child(top_content.w_full().h_full());

        top_layer = apply_route_transition(top_layer, self.transition, last, reduced);

        if can_preview {
            // Bind predictive-Back live scale and offset with a cancel spring:
            // during active drags, `Runtime::set_back_gesture` uses `Live::snap` so the route
            // tracks the finger 1:1; on cancel, `Runtime::end_back_gesture(false)` uses
            // `Live::set` so the smoothed bindings spring cleanly back to rest.
            top_layer = top_layer
                .origin(0.5, 0.5)
                .live_scale(back.scale.smooth(BACK_CANCEL_SPRING))
                .live_offset(back.offset.smooth(BACK_CANCEL_SPRING));
        }

        children.push(top_layer);

        let mut container = el()
            .key(self.key)
            .w_full()
            .h_full()
            .clip_soft(0.0)
            .children(children);

        if self.entries.handles_back
            && let Some(bind_pop) = self.on_pop
        {
            container = bind_pop(container);
        }

        container
    }
}

fn apply_route_transition(
    el: El,
    style: NavTransition,
    kind: TransitionKind,
    reduced_motion: bool,
) -> El {
    let springs = SpringPair { enter: NAV_SPRING, exit: NAV_SPRING };
    match style {
        NavTransition::None => el
            .transition(Transition::none())
            .motion_intent(MotionIntent::CUT),
        NavTransition::Fade => {
            let t = Transition::opacity().springs(springs);
            el.transition(t)
        }
        NavTransition::Slide => {
            if reduced_motion {
                let t = Transition::opacity().springs(springs);
                return el.transition(t);
            }
            let dx = match kind {
                TransitionKind::Pop => -SLIDE_OFFSET_PT,
                TransitionKind::Push | TransitionKind::Replace | TransitionKind::None => {
                    SLIDE_OFFSET_PT
                }
            };
            // Slide horizontally without full-screen group opacity so route pushes/pops stay in a
            // single render pass instead of allocating and compositing a full-screen offscreen layer.
            let t = Transition::offset(dx, 0.0).springs(springs);
            el.transition(t)
        }
    }
}
