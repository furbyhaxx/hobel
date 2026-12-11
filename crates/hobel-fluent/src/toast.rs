//! Fluent rendering for the Kit notification queue.

use std::rc::Rc;

use hobel::{El, Tx, col, row};
use hobel_kit::ToastRegion;

use crate::{Button, ButtonAppearance, FluentTheme, ToastQueue, notice};

type Lens<S> = dyn for<'s> Fn(&'s mut S) -> &'s mut ToastQueue<S>;

/// A bottom-end notification region. Place it in the window's overlay layer and
/// connect `ToastQueue::poll` to the window's poll callback.
pub struct Toaster {
    key: String,
    label: String,
}

impl Toaster {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
        }
    }

    pub fn build<S: 'static>(
        self,
        queue: &ToastQueue<S>,
        theme: &FluentTheme,
        kit: &hobel_kit::Kit,
        access: impl for<'s> Fn(&'s mut S) -> &'s mut ToastQueue<S> + 'static,
    ) -> El {
        let access: Rc<Lens<S>> = Rc::new(access);
        let mut region = ToastRegion::new()
            .label(self.label)
            .spacing([0.0, 16.0, 16.0, 16.0], 16.0);
        for entry in queue.entries() {
            let id = entry.id;
            let toast = &entry.options;
            let key = format!("{}-{id}", self.key);
            let status = notice::message(
                toast.title(),
                toast.message(),
                toast.severity(),
                theme,
                None,
            );
            let close = toast.can_dismiss().then(|| {
                let access = Rc::clone(&access);
                let focus = toast.focus_return().map(str::to_owned);
                let surface = key.clone();
                notice::close_button(
                    notice::close_visual(format!("{key}-dismiss"), theme),
                    move |s, tx| {
                        restore_focus(tx, &surface, focus.as_deref());
                        access(s).dismiss(id, tx);
                    },
                    None,
                )
            });
            let action = toast.action_label().map(|label| {
                let access = Rc::clone(&access);
                let focus = toast.focus_return().map(str::to_owned);
                let surface = key.clone();
                Button::new(format!("{key}-action"), label)
                    .appearance(ButtonAppearance::Subtle)
                    .build(theme, move |s, tx| {
                        if let Some(run) = access(s).take_action(id, tx) {
                            restore_focus(tx, &surface, focus.as_deref());
                            run(s, tx);
                        }
                    })
            });
            let tile = col()
                .key(key)
                .w(336.0)
                .min_w(0.0)
                .padding(12.0)
                .gap(4.0)
                .radius(8.0)
                .fill(theme.surface())
                .outline(1.0, -1.0, theme.stroke)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_start()
                        .child(status.grow(1.0))
                        .children(close),
                )
                .children(action.map(|button| row().pl(14.0).child(button)));
            region = region.toast(kit.elevate(tile, &kit.elevation.floating));
        }
        let layer_key = format!("{}-layer", self.key);
        region
            .build_with(kit, |stack| {
                let focus_key = self.key.clone();
                let focus_access = Rc::clone(&access);
                stack
                    .key(self.key.clone())
                    .on_focus_within_change(move |s, focused, tx| {
                        focus_access(s).hold(focused || tx.is_hovered(&focus_key), tx);
                        tx.live_only();
                    })
                    .on_hover_change(move |s, over, tx| {
                        access(s).hold(over || tx.focus_within(&self.key), tx);
                        tx.live_only();
                    })
            })
            .key(layer_key)
    }
}

fn restore_focus(tx: &mut Tx, surface: &str, target: Option<&str>) {
    if tx.focus_within(surface)
        && let Some(target) = target
    {
        tx.return_focus(target.to_owned(), tx.by_keys());
    }
}
