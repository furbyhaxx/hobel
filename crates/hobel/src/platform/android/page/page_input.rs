//! Input dispatch for the top page of an Android activity.

use super::{AndroidPage, StackEnv, TypedPage};
use crate::input::host_events::{MouseButtonInput, mouse_button_core, physical_point, wheel_core};
use crate::platform::android::{machine, pointer::Effect};
use crate::runtime::Waker;

impl<S: 'static> TypedPage<S> {
    pub(super) fn deliver_pointer(&mut self, effect: Effect) {
        self.in_turn(|page| {
            let Some(rt) = &mut page.rt else { return };
            rt.with_driver(&mut |core, app| match effect {
                Effect::Move((x, y)) => {
                    let (x, y) = physical_point(core, x.into(), y.into());
                    core.pointer_move(app, x, y);
                }
                Effect::Leave => core.pointer_leave(),
                Effect::Cancel => core.cancel_pointer(),
                Effect::Button { at: (x, y), button, pressed, mods } => {
                    let (x, y) = physical_point(core, x.into(), y.into());
                    mouse_button_core(core, app, MouseButtonInput {
                        x, y, button, pressed, mods,
                        ctrl_click_is_secondary: false,
                        queue_mods_on_primary_down: true,
                    }, &mut false);
                }
                Effect::Wheel { at: (x, y), input } => {
                    let (x, y) = physical_point(core, x.into(), y.into());
                    if core.pointer() != Some((x, y)) {
                        core.pointer_move(app, x, y);
                    }
                    wheel_core(core, input);
                }
            });
        });
    }

    pub(super) fn deliver_escape(&mut self, env: StackEnv, wake: &Waker) -> bool {
        self.ensure_runtime(env, wake);
        self.in_turn(|page| {
            let Some(rt) = &mut page.rt else { return false };
            #[cfg(target_os = "android")]
            let was_animating = rt.core().animating
                || page.compositor.as_ref().is_some_and(|c| c.animating())
                || rt.core().frame.compositor_redraw_requested();
            let mut consumed = false;
            rt.with_driver(&mut |core, app| {
                if core.commit.commits == 0 {
                    core.frame(app, 0.0);
                }
                consumed = machine::dispatch_back_escape_core(core, app);
                crate::platform::embed_frame::flush_requests_with(core, app, true);
            });
            #[cfg(target_os = "android")]
            {
                page.clipboard.flush_core(rt.core_mut());
                if !was_animating && consumed && let Some(clock) = &mut page.clock {
                    clock.hold(crate::time::now());
                }
            }
            consumed
        })
    }
}
