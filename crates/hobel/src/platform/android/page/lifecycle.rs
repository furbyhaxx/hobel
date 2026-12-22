//! Lifecycle delivery and cache reclamation for Android's in-activity pages.

use super::{AndroidPage, TypedPage};
use crate::platform::android::{machine::Presentation, preferences::Preferences};
use crate::runtime::Waker;
use crate::{App, Tx};

/// Display, inset, and theme state shared across every page in the Android activity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StackEnv {
    pub(crate) viewport: (f32, f32),
    pub(crate) scale: f32,
    pub(crate) dark: bool,
    pub(crate) safe_area: [f32; 4],
    pub(crate) keyboard_inset: f32,
    pub(crate) touch_slop: Option<f32>,
    pub(crate) double_tap_secs: Option<f64>,
    pub(crate) touch_long_press: Option<f64>,
    pub(crate) preferences: Preferences,
    pub(crate) presentation: Presentation,
}

impl Default for StackEnv {
    fn default() -> Self {
        Self {
            viewport: (360.0, 800.0),
            scale: 1.0,
            dark: true,
            safe_area: [0.0; 4],
            keyboard_inset: 0.0,
            touch_slop: None,
            double_tap_secs: None,
            touch_long_press: None,
            preferences: Preferences::default(),
            presentation: Presentation::Focused,
        }
    }
}

type MemoryHook<S> = fn(&mut S, &mut Tx) -> bool;

pub(super) struct Hooks<S> {
    rest: Option<MemoryHook<S>>,
    memory_warning: Option<MemoryHook<S>>,
}

impl<S> Default for Hooks<S> {
    fn default() -> Self {
        Self { rest: None, memory_warning: None }
    }
}

impl<S: 'static> Hooks<S> {
    pub(super) fn from_app(app: &App<S>) -> Self {
        Self { rest: app.on_rest, memory_warning: app.on_memory_warning }
    }
}

impl<S: 'static> TypedPage<S> {
    pub(super) fn activate(&mut self, active: bool, env: StackEnv, wake: &Waker) {
        if active {
            self.ensure_runtime(env, wake);
            self.sync_env(env);
            self.sync_preferences(env.preferences);
            self.apply_presentation(env.presentation);
            if let Some(rt) = &mut self.rt {
                #[cfg(target_os = "android")]
                { rt.core_mut().edit.ime_reset = true; }
                rt.core_mut().invalidate();
            }
        } else {
            self.handle.set_non_winit_scale(None);
            self.apply_presentation(Presentation::Hidden);
        }
    }

    pub(super) fn apply_presentation(&mut self, presentation: Presentation) {
        let visible = presentation != Presentation::Hidden;
        let focused = presentation == Presentation::Focused;
        self.shared.set_visible(visible);
        self.in_turn(|page| {
            if let Some(rt) = &mut page.rt {
                rt.with_driver(&mut |core, app| {
                    if !focused && core.window_has_focus() {
                        core.window_focus(app, false);
                    }
                    core.set_live_visible(app, visible);
                    if focused {
                        core.window_focus(app, true);
                    }
                });
                #[cfg(target_os = "android")]
                if !visible {
                    rt.core_mut().finish_composition();
                }
            }
        });
        #[cfg(target_os = "android")]
        if !visible { self.ime_window.clear(); }
    }

    pub(super) fn close(&mut self) {
        self.notify_released();
        self.ready_notified = false;
        self.handle.set_ready(false);
        self.handle.set_non_winit_scale(None);
        self.apply_presentation(Presentation::Hidden);
    }

    pub(super) fn trim(
        &mut self,
        all: bool,
        memory_warning: bool,
        #[cfg(target_os = "android")] device: Option<&wgpu::Device>,
    ) {
        self.in_turn(|page| {
            let Some(rt) = &mut page.rt else { return };
            #[cfg(target_os = "android")]
            crate::platform::embed::trim_caches(rt.core_mut(), page.renderer.as_mut().zip(device), all);
            #[cfg(not(target_os = "android"))]
            {
                let core = rt.core_mut();
                if all { core.drop_images(); }
                core.rest();
            }
            if let Some(rest) = page.lifecycle.rest {
                rt.update_if(rest);
            }
            if memory_warning && let Some(warn) = page.lifecycle.memory_warning {
                rt.update_if(warn);
            }
        });
    }
}
