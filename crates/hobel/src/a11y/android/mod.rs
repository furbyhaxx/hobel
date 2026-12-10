//! Android accessibility (TalkBack) adapter, scroll pacing, and per-role focusability rules.
//!
//! Initial tree construction, node grouping, and scroll pacing are host-testable.

pub(crate) mod focusable;
#[cfg(test)]
mod focusable_tests;
#[cfg(test)]
mod query_tests;
pub(crate) mod throttle;
#[cfg(test)]
mod throttle_tests;

#[cfg(any(test, all(feature = "accessibility", target_os = "android")))]
use accesskit::{ActivationHandler, TreeUpdate};

#[cfg(any(test, all(feature = "accessibility", target_os = "android")))]
use crate::{a11y::AccessibilityLink, runtime::HostRuntime};

#[cfg(any(test, all(feature = "accessibility", target_os = "android")))]
struct QueryTree(Option<TreeUpdate>);

#[cfg(any(test, all(feature = "accessibility", target_os = "android")))]
impl ActivationHandler for QueryTree {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.take()
    }
}

/// Gets a complete tree from the current page before replying to Android's first query.
#[cfg(any(test, all(feature = "accessibility", target_os = "android")))]
pub(crate) fn initial_update<S: 'static>(
    rt: &mut HostRuntime<S>,
    link: &mut AccessibilityLink,
) -> Option<(TreeUpdate, bool)> {
    link.activate();
    let mut initial = None;
    rt.with_driver(&mut |core, app| {
        link.receive(core, "");
        if core.a11y_activation_build_pending() {
            core.frame(app, 0.0);
        }
        initial = link.update(core).map(|update| (update, core.a11y_scroll_active()));
    });
    initial
}

#[cfg(all(feature = "accessibility", target_os = "android"))]
mod bridge {
    use std::time::Duration;

    use accesskit_android::jni::JNIEnv;
    use accesskit_android::jni::objects::JObject;
    use accesskit_android::jni::sys::{jfloat, jint};
    use accesskit_android::{PlatformAction, QueuedEvents};

    use crate::a11y::{AccessibilityLink, Actions};
    use crate::machine::{Attempt, Seq};
    use crate::runtime::RuntimeCore;
    use crate::time::Instant;

    use super::{QueryTree, TreeUpdate};
    use super::focusable::{AndroidTreeIndex, NodeQuery};
    use super::throttle::{self, Effect, Event, State};

    const FOCUS_INPUT: jint = 1;
    const FOCUS_ACCESSIBILITY: jint = 2;
    const HOVER_MOVE: jint = 7;
    const HOVER_ENTER: jint = 9;

    /// Outcome of a frame or wake accessibility sync turn.
    pub(crate) struct SyncOutcome {
        /// Events that must be raised on the UI thread after releasing host borrows.
        pub(crate) events: Option<QueuedEvents>,
        /// Delayed wake to schedule when scroll updates are held inside the 100 ms cooldown.
        pub(crate) wake_after: Option<(Attempt, Duration)>,
    }

    /// Per-view Android accessibility adapter bridging `AccessibilityLink`,
    /// `accesskit_android::Adapter`, per-role focusability indexing, and scroll pacing.
    pub(crate) struct Adapter {
        link: AccessibilityLink,
        actions: Actions,
        inner: accesskit_android::Adapter,
        index: AndroidTreeIndex,
        throttle: State,
        seq: Seq,
    }

    impl Adapter {
        pub(crate) fn new(wake: crate::Waker) -> Self {
            let link = AccessibilityLink::with_wake(wake);
            let actions = Actions(link.shared.clone());
            Self {
                link,
                actions,
                inner: accesskit_android::Adapter::default(),
                index: AndroidTreeIndex::default(),
                throttle: State::default(),
                seq: Seq::default(),
            }
        }

        /// Drains activation requests and actions queued by TalkBack into `rt`.
        pub(crate) fn receive(&mut self, rt: &mut RuntimeCore, name: &str) -> bool {
            self.link.receive(rt, name)
        }

        /// Runs scroll-paced tree synchronization at the end of a UI frame.
        pub(crate) fn sync_on_frame(&mut self, rt: &mut RuntimeCore, now: Instant) -> SyncOutcome {
            let scrolling = rt.a11y_scroll_active();
            self.apply_throttle(rt, Event::Frame { now, scrolling })
        }

        /// Runs a scheduled scroll-pacing wake for `attempt`.
        pub(crate) fn sync_on_wake(
            &mut self,
            rt: &mut RuntimeCore,
            attempt: Attempt,
            now: Instant,
        ) -> SyncOutcome {
            let scrolling = rt.a11y_scroll_active();
            self.apply_throttle(rt, Event::Wake { attempt, now, scrolling })
        }

        /// Drops any pending scroll-hold timer (on pause, surface detach, or shutdown).
        pub(crate) fn reset_throttle(&mut self) {
            let _ = throttle::step(&mut self.seq, &mut self.throttle, Event::Reset);
        }

        fn apply_throttle(&mut self, rt: &mut RuntimeCore, event: Event) -> SyncOutcome {
            let mut outcome = SyncOutcome {
                events: None,
                wake_after: None,
            };
            if !self.index.has_tree() {
                return outcome;
            }
            for effect in throttle::step(&mut self.seq, &mut self.throttle, event) {
                match effect {
                    Effect::SyncNow => {
                        if let Some(update) = self.link.update(rt) {
                            self.index.apply_update(&update);
                            outcome.events = self.inner.update_if_active(|| update);
                        }
                    }
                    Effect::WakeAfter { attempt, delay } => {
                        outcome.wake_after = Some((attempt, delay));
                    }
                }
            }
            outcome
        }

        /// Replaces the platform tree with `initial`'s whole tree once a client is connected
        /// (another page came to the top of the view).
        pub(crate) fn reseed(
            &mut self,
            initial: impl FnOnce(&mut AccessibilityLink) -> Option<(TreeUpdate, bool)>,
        ) -> Option<QueuedEvents> {
            if !self.index.has_tree() {
                return None;
            }
            let (tree, scrolling) = initial(&mut self.link)?;
            self.index.apply_update(&tree);
            self.reset_throttle();
            let now = crate::time::now();
            let _ = throttle::step(&mut self.seq, &mut self.throttle, Event::Frame { now, scrolling });
            self.inner.update_if_active(|| tree)
        }

        fn prepare_query(
            &mut self,
            initial: impl FnOnce(&mut AccessibilityLink) -> Option<(TreeUpdate, bool)>,
        ) -> Option<QueryTree> {
            if self.index.has_tree() {
                return Some(QueryTree(None));
            }
            let (tree, scrolling) = initial(&mut self.link)?;
            self.index.apply_update(&tree);
            let now = crate::time::now();
            let _ = throttle::step(&mut self.seq, &mut self.throttle, Event::Frame { now, scrolling });
            Some(QueryTree(Some(tree)))
        }

        pub(crate) fn create_accessibility_node_info<'local>(
            &mut self,
            env: &mut JNIEnv<'local>,
            host: &JObject,
            virtual_view_id: jint,
            initial: impl FnOnce(&mut AccessibilityLink) -> Option<(TreeUpdate, bool)>,
        ) -> JObject<'local> {
            let Some(mut tree) = self.prepare_query(initial) else {
                return JObject::null();
            };
            self.inner.create_accessibility_node_info(&mut tree, env, host, virtual_view_id)
        }

        pub(crate) fn find_focus<'local>(
            &mut self,
            env: &mut JNIEnv<'local>,
            host: &JObject,
            focus_type: jint,
            initial: impl FnOnce(&mut AccessibilityLink) -> Option<(TreeUpdate, bool)>,
        ) -> JObject<'local> {
            if !matches!(focus_type, FOCUS_INPUT | FOCUS_ACCESSIBILITY) {
                return JObject::null();
            }
            let was_cold = !self.index.has_tree();
            let Some(mut tree) = self.prepare_query(initial) else {
                return JObject::null();
            };
            if was_cold {
                // AccessKit activates on an input-focus query, not an accessibility-focus query.
                let node = self.inner.find_focus(&mut tree, env, host, FOCUS_INPUT);
                return if focus_type == FOCUS_INPUT && !self.index.focus_is_root() {
                    node
                } else {
                    JObject::null()
                };
            }
            if focus_type == FOCUS_INPUT && self.index.focus_is_root() {
                return JObject::null();
            }
            self.inner.find_focus(&mut tree, env, host, focus_type)
        }

        pub(crate) fn perform_action(
            &mut self,
            virtual_view_id: jint,
            action: &PlatformAction,
        ) -> Option<QueuedEvents> {
            self.inner.perform_action(&mut self.actions, virtual_view_id, action)
        }

        pub(crate) fn on_hover_event(
            &mut self,
            action: jint,
            x: jfloat,
            y: jfloat,
            initial: impl FnOnce(&mut AccessibilityLink) -> Option<(TreeUpdate, bool)>,
        ) -> Option<QueuedEvents> {
            if !self.index.has_tree() && !matches!(action, HOVER_ENTER | HOVER_MOVE) {
                return None;
            }
            let mut tree = self.prepare_query(initial)?;
            self.inner.on_hover_event(&mut tree, action, x, y)
        }

        pub(crate) fn node_flags(&mut self, query: &NodeQuery<'_>) -> jint {
            self.index.flags_for_query(query)
        }
    }
}

#[cfg(all(feature = "accessibility", target_os = "android"))]
pub(crate) use bridge::{Adapter, SyncOutcome};
