//! Headless widget testing harness for Hobel applications.
//!
//! [`TestApp`] wraps a [`Runtime`] with a fixed virtual clock, ergonomic element queries,
//! pointer/touch/keyboard input drivers, automated accessibility guideline checks, and
//! deterministic CPU-rendered PNG golden assertions.

mod a11y;
#[cfg(test)]
mod foldable_tests;
#[cfg(not(target_arch = "wasm32"))]
mod golden;
mod query;
#[cfg(test)]
mod query_tests;

pub use a11y::{A11yIssue, A11yIssueKind, A11yPolicy};
pub use query::{By, Query, SettleTimeout};

use crate::app::App;
use crate::edit::{Key, KeyEvent, Mods};
use crate::el::El;
use crate::runtime::{Cx, ElementInfo, Env, Runtime, TouchPhase};

/// Default logical viewport size for [`TestApp::phone`] (iPhone-class portrait, in points).
pub const PHONE_SIZE: (f32, f32) = (390.0, 844.0);
/// Default safe-area insets `[top, right, bottom, left]` for [`TestApp::phone`].
pub const PHONE_SAFE_AREA: [f32; 4] = [47.0, 0.0, 34.0, 0.0];
/// Default logical viewport size for [`TestApp::tablet`] (iPad-class portrait, in points).
pub const TABLET_SIZE: (f32, f32) = (820.0, 1180.0);
/// Default safe-area insets `[top, right, bottom, left]` for [`TestApp::tablet`].
pub const TABLET_SAFE_AREA: [f32; 4] = [24.0, 0.0, 20.0, 0.0];
/// Default logical viewport size for [`TestApp::watch`] (Wear OS round 454×454@320 = 227×227 dp).
pub const WATCH_SIZE: (f32, f32) = (227.0, 227.0);

const STEP_DT: f64 = 1.0 / 60.0;
const MAX_SETTLE_FRAMES: usize = 300;

/// Headless driver for testing a Hobel view or [`App`] without opening a window.
pub struct TestApp<S: 'static> {
    rt: Runtime<S>,
    clock: f64,
    next_touch_id: u64,
}

impl<S: 'static> TestApp<S> {
    /// Creates a desktop test harness at `size` logical points (`scale = 2.0`, dark mode)
    /// and renders the initial frame.
    pub fn new(size: (f32, f32), state: S, view: fn(&S, &mut Cx<S>) -> El) -> Self {
        let mut rt = Runtime::new(state, view, size, Env::new(true, 2.0));
        rt.frame(0.0);
        Self { rt, clock: 0.0, next_touch_id: 1 }
    }

    /// Creates a test harness from a configured [`App`] using its default size and `scale = 2.0`,
    /// rendering the initial frame.
    pub fn from_app(app: App<S>) -> Self {
        let size = app.spec.size;
        let mut rt = app.headless_runtime(size, Env::new(true, 2.0));
        rt.frame(0.0);
        Self { rt, clock: 0.0, next_touch_id: 1 }
    }

    /// Creates a phone-sized test harness (`390×844` pt, touch controls enabled, safe area `[47, 0, 34, 0]`).
    pub fn phone(state: S, view: fn(&S, &mut Cx<S>) -> El) -> Self {
        let mut rt = Runtime::new(state, view, PHONE_SIZE, Env::new(true, 2.0));
        rt.set_touch_controls(true);
        rt.set_has_hardware_keyboard(false);
        rt.set_safe_area(PHONE_SAFE_AREA);
        rt.frame(0.0);
        Self { rt, clock: 0.0, next_touch_id: 1 }
    }

    /// Creates a tablet-sized test harness (`820×1180` pt, touch controls enabled, safe area `[24, 0, 20, 0]`).
    pub fn tablet(state: S, view: fn(&S, &mut Cx<S>) -> El) -> Self {
        let mut rt = Runtime::new(state, view, TABLET_SIZE, Env::new(true, 2.0));
        rt.set_touch_controls(true);
        rt.set_has_hardware_keyboard(false);
        rt.set_safe_area(TABLET_SAFE_AREA);
        rt.frame(0.0);
        Self { rt, clock: 0.0, next_touch_id: 1 }
    }

    /// Creates an 820×820 pt half-open book with a 20 pt vertical hinge.
    pub fn foldable_book(state: S, view: fn(&S, &mut Cx<S>) -> El) -> Self {
        Self::foldable(state, view, crate::FoldOrientation::Vertical)
    }

    /// Creates an 820×820 pt half-open tabletop with a 20 pt horizontal hinge.
    pub fn foldable_tabletop(state: S, view: fn(&S, &mut Cx<S>) -> El) -> Self {
        Self::foldable(state, view, crate::FoldOrientation::Horizontal)
    }

    fn foldable(state: S, view: fn(&S, &mut Cx<S>) -> El, orientation: crate::FoldOrientation) -> Self {
        let mut rt = Runtime::new(state, view, (820.0, 820.0), Env::new(true, 2.0));
        rt.set_touch_controls(true);
        rt.set_has_hardware_keyboard(false);
        rt.set_display_features(vec![crate::DisplayFeature {
            bounds: match orientation {
                crate::FoldOrientation::Vertical => crate::Rect::new(400.0, 0.0, 20.0, 820.0),
                crate::FoldOrientation::Horizontal => crate::Rect::new(0.0, 400.0, 820.0, 20.0),
            },
            orientation,
            posture: crate::FoldPosture::HalfOpened,
            is_separating: true,
            occludes: true,
        }]);
        rt.frame(0.0);
        Self { rt, clock: 0.0, next_touch_id: 1 }
    }

    /// Changes the simulated folds and hinges and commits a zero-dt frame.
    pub fn set_display_features(&mut self, features: Vec<crate::DisplayFeature>) {
        self.rt.set_display_features(features);
        self.rt.frame(0.0);
    }

    /// Creates a round Wear OS watch test harness (`227×227` pt, touch controls enabled, `is_round_screen = true`).
    pub fn watch(state: S, view: fn(&S, &mut Cx<S>) -> El) -> Self {
        let mut rt = Runtime::new(state, view, WATCH_SIZE, Env::new(true, 2.0));
        rt.set_touch_controls(true);
        rt.set_has_hardware_keyboard(false);
        rt.set_round_screen(true);
        rt.frame(0.0);
        Self { rt, clock: 0.0, next_touch_id: 1 }
    }

    /// Sets whether the simulated display is circular (`Cx::is_round_screen`) and re-renders.
    pub fn round_screen(mut self, round: bool) -> Self {
        self.rt.set_round_screen(round);
        self.rt.frame(0.0);
        self
    }

    /// Sets system dark mode and re-renders a zero-dt frame.
    pub fn dark(mut self, dark: bool) -> Self {
        self.set_dark(dark);
        self
    }

    /// Sets the device scale factor and re-renders a zero-dt frame.
    pub fn scale(mut self, scale: f32) -> Self {
        let size = self.rt.window_viewport();
        self.rt.set_viewport(size, scale);
        self.rt.frame(0.0);
        self
    }

    /// Enables or disables coarse touch controls (`PrimaryPointer::Touch`) and re-renders.
    pub fn touch(mut self, touch: bool) -> Self {
        self.set_touch(touch);
        self
    }

    /// Sets physical keyboard presence independently of touch controls.
    pub fn has_hardware_keyboard(mut self, present: bool) -> Self {
        self.set_has_hardware_keyboard(present);
        self
    }

    /// Simulates connecting or disconnecting a physical keyboard and commits a zero-dt frame.
    pub fn set_has_hardware_keyboard(&mut self, present: bool) {
        self.rt.set_has_hardware_keyboard(present);
        self.rt.frame(0.0);
    }

    /// Sets safe-area insets `[top, right, bottom, left]` in points and re-renders.
    pub fn safe_area(mut self, insets: [f32; 4]) -> Self {
        self.set_safe_area(insets);
        self
    }

    /// Sets the software keyboard bottom inset in points and re-renders.
    pub fn keyboard_inset(mut self, points: f32) -> Self {
        self.set_keyboard_inset(points);
        self
    }

    /// Updates system dark mode in place and commits a zero-dt frame.
    pub fn set_dark(&mut self, dark: bool) {
        self.rt.set_system_dark(dark);
        self.rt.frame(0.0);
    }

    /// Simulates a Material You change (`[light, dark]` or `None`) and commits a zero-dt frame.
    pub fn set_dynamic_palette(&mut self, palette: Option<[crate::DynamicPalette; 2]>) {
        self.rt.set_dynamic_palette(palette);
        self.rt.frame(0.0);
    }

    /// Updates touch controls mode in place and commits a zero-dt frame.
    pub fn set_touch(&mut self, touch: bool) {
        self.rt.set_touch_controls(touch);
        self.rt.settle_all();
        self.rt.frame(0.0);
    }

    /// Updates safe-area insets `[top, right, bottom, left]` in place and commits a zero-dt frame.
    pub fn set_safe_area(&mut self, insets: [f32; 4]) {
        self.rt.set_safe_area(insets);
        self.rt.frame(0.0);
    }

    /// Updates the software keyboard bottom inset in place and commits a zero-dt frame.
    pub fn set_keyboard_inset(&mut self, points: f32) {
        self.rt.set_keyboard_inset(points);
        self.rt.frame(0.0);
    }

    /// Immutable reference to the app state.
    pub fn state(&self) -> &S {
        &self.rt.state
    }

    /// Mutable reference to the app state.
    pub fn state_mut(&mut self) -> &mut S {
        &mut self.rt.state
    }

    /// Immutable reference to the underlying [`Runtime`].
    pub fn runtime(&self) -> &Runtime<S> {
        &self.rt
    }

    /// Mutable reference to the underlying [`Runtime`].
    pub fn runtime_mut(&mut self) -> &mut Runtime<S> {
        &mut self.rt
    }

    /// Advances the virtual clock by one 60 Hz frame (`1/60` s) and returns whether the runtime
    /// still wants another frame.
    pub fn tick(&mut self) -> bool {
        self.clock += STEP_DT;
        self.rt.frame(STEP_DT)
    }

    /// Advances the virtual clock by `secs` seconds in 60 Hz steps.
    pub fn advance(&mut self, secs: f32) {
        let mut remaining = f64::from(secs.max(0.0));
        if remaining == 0.0 {
            self.rt.frame(0.0);
            return;
        }
        while remaining > STEP_DT {
            self.clock += STEP_DT;
            self.rt.frame(STEP_DT);
            remaining -= STEP_DT;
        }
        if remaining > 0.0 {
            self.clock += remaining;
            self.rt.frame(remaining);
        }
    }

    /// Steps 60 Hz frames until animations settle, capped at 5 seconds (300 frames) to avoid
    /// spinning forever on repeating decorative loops.
    pub fn settle(&mut self) {
        for _ in 0..MAX_SETTLE_FRAMES {
            if !self.tick() {
                break;
            }
        }
    }

    /// All elements in the last committed frame.
    pub fn elements(&self) -> Vec<ElementInfo> {
        self.rt.elements()
    }

    /// Finds the first non-exiting element matching `key` (by `ElementInfo::key`, `test_id`, or `path`).
    pub fn find_key(&self, key: &str) -> Option<ElementInfo> {
        self.rt.elements().into_iter().find(|e| {
            !e.exiting
                && (e.key.as_deref() == Some(key)
                    || e.test_id.as_deref() == Some(key)
                    || e.path == key)
        })
    }

    /// Like [`Self::find_key`], panicking with a list of available keys when missing.
    pub fn key(&self, key: &str) -> ElementInfo {
        self.find_key(key).unwrap_or_else(|| {
            let available: Vec<String> = self
                .rt
                .elements()
                .into_iter()
                .filter(|e| !e.exiting)
                .filter_map(|e| e.key.or(e.test_id))
                .collect();
            panic!("element key {key:?} not found; available keys: {available:?}");
        })
    }

    /// Finds a non-exiting element whose text or label matches `needle` (exact match preferred,
    /// falling back to substring match).
    pub fn find_text(&self, needle: &str) -> Option<ElementInfo> {
        let elements = self.rt.elements();
        if let Some(exact) = elements.iter().find(|e| {
            !e.exiting
                && (e.text.as_deref() == Some(needle) || e.label.as_deref() == Some(needle))
        }) {
            return Some(exact.clone());
        }
        elements.into_iter().find(|e| {
            !e.exiting
                && (e.text.as_deref().is_some_and(|t| t.contains(needle))
                    || e.label.as_deref().is_some_and(|l| l.contains(needle)))
        })
    }

    /// Returns all non-exiting elements with the given role string (for example `"button"`).
    pub fn find_role(&self, role: &str) -> Vec<ElementInfo> {
        self.rt
            .elements()
            .into_iter()
            .filter(|e| !e.exiting && e.role == role)
            .collect()
    }

    /// Taps logical point `(x, y)` using touch events when touch controls are enabled or pointer
    /// events otherwise, then ticks one frame.
    pub fn tap_point(&mut self, x: f32, y: f32) {
        if self.rt.touch_controls() {
            let id = self.next_touch_id;
            self.next_touch_id = self.next_touch_id.wrapping_add(1).max(1);
            self.rt.touch(id, TouchPhase::Started, x, y, self.clock);
            self.rt.touch(id, TouchPhase::Ended, x, y, self.clock);
        } else {
            self.rt.pointer_move(x, y);
            self.rt.pointer_down(x, y);
            self.rt.pointer_up(x, y);
        }
        self.tick();
    }

    /// Taps the center of the element matching `key`.
    pub fn tap_key(&mut self, key: &str) {
        let info = self.key(key);
        let (cx, cy) = rect_center(info.rect);
        self.tap_point(cx, cy);
    }

    /// Taps the center of the element matching `needle` via [`Self::find_text`].
    pub fn tap_text(&mut self, needle: &str) {
        let info = self.find_text(needle).unwrap_or_else(|| {
            let available: Vec<String> = self
                .rt
                .elements()
                .into_iter()
                .filter(|e| !e.exiting)
                .filter_map(|e| e.text.or(e.label))
                .collect();
            panic!("element with text {needle:?} not found; available text/labels: {available:?}");
        });
        let (cx, cy) = rect_center(info.rect);
        self.tap_point(cx, cy);
    }

    /// Drags from `from` to `to` over `steps` frames (at least 1), using touch events in touch
    /// mode or pointer events in hover mode.
    pub fn drag(&mut self, from: (f32, f32), to: (f32, f32), steps: usize) {
        let steps = steps.max(1);
        if self.rt.touch_controls() {
            let id = self.next_touch_id;
            self.next_touch_id = self.next_touch_id.wrapping_add(1).max(1);
            self.rt.touch(id, TouchPhase::Started, from.0, from.1, self.clock);
            self.tick();
            for step in 1..=steps {
                let f = step as f32 / steps as f32;
                let x = from.0 + (to.0 - from.0) * f;
                let y = from.1 + (to.1 - from.1) * f;
                self.rt.touch(id, TouchPhase::Moved, x, y, self.clock);
                self.tick();
            }
            self.rt.touch(id, TouchPhase::Ended, to.0, to.1, self.clock);
            self.tick();
        } else {
            self.rt.pointer_move(from.0, from.1);
            self.rt.pointer_down(from.0, from.1);
            self.tick();
            for step in 1..=steps {
                let f = step as f32 / steps as f32;
                let x = from.0 + (to.0 - from.0) * f;
                let y = from.1 + (to.1 - from.1) * f;
                self.rt.pointer_move(x, y);
                self.tick();
            }
            self.rt.pointer_up(to.0, to.1);
            self.tick();
        }
    }

    /// Offers rich keyboard content to the focused field and ticks if accepted.
    /// Returns false when the field is ineligible or rejects the MIME type or size.
    pub fn commit_ime_content(&mut self, content: crate::ImeContent) -> bool {
        if !self.rt.core_mut().commit_ime_content(content) { return false; }
        self.tick();
        true
    }

    /// Types `s` character-by-character into the focused element and ticks after each character.
    pub fn type_text(&mut self, s: &str) {
        for ch in s.chars() {
            let key = match ch {
                '\n' => Key::Enter,
                '\t' => Key::Tab,
                c => Key::Text(c.to_string()),
            };
            self.rt.key(KeyEvent::from(key));
            self.tick();
        }
    }

    /// Sends a single key press without modifiers and ticks one frame.
    pub fn press_key(&mut self, key: Key) {
        self.rt.key(KeyEvent::from(key));
        self.tick();
    }

    /// Sends a single key press with explicit modifiers and ticks one frame.
    pub fn press_key_with_mods(&mut self, key: Key, mods: Mods) {
        self.rt.key(KeyEvent { key, mods });
        self.tick();
    }

    /// Presses Android's Back ([`Runtime::back`]) and ticks one frame. Returns whether anything
    /// took it; with `false`, Android leaves the app.
    pub fn press_back(&mut self) -> bool {
        self.rt.core_mut().take_key_consumed();
        self.rt.back();
        self.tick();
        self.rt.core_mut().take_key_consumed()
    }

    /// Collects accessibility guideline violations using default [`A11yPolicy`].
    pub fn a11y_issues(&self) -> Vec<A11yIssue> {
        self.a11y_issues_with(&A11yPolicy::default())
    }

    /// Collects accessibility guideline violations using a custom [`A11yPolicy`].
    pub fn a11y_issues_with(&self, policy: &A11yPolicy) -> Vec<A11yIssue> {
        a11y::collect_issues(&self.rt, policy)
    }

    /// Asserts that the current frame passes Hobel's accessibility guidelines.
    pub fn assert_a11y_guidelines(&self) {
        self.assert_a11y_guidelines_with(&A11yPolicy::default());
    }

    /// Asserts that the current frame passes accessibility guidelines under `policy`.
    pub fn assert_a11y_guidelines_with(&self, policy: &A11yPolicy) {
        let issues = self.a11y_issues_with(policy);
        if !issues.is_empty() {
            let mut msg = format!("accessibility guideline check failed ({} issue(s)):\n", issues.len());
            for issue in &issues {
                msg.push_str(&format!("  - {issue}\n"));
            }
            panic!("{msg}");
        }
    }
}

fn rect_center(rect: [f32; 4]) -> (f32, f32) {
    (rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5)
}
