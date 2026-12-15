//! One-thumb workspace controls. Pass the same theme to each surface in a scope.

mod app_bar;
mod composer_box;
mod drawer;
mod sheets;
mod tool_dock;

pub use app_bar::PhoneAppBar;
pub use app_bar::PhoneAppBarAction;
pub use composer_box::ComposerAction;
pub use composer_box::MobileComposerBox;
pub use drawer::IslandsDrawer;
pub use sheets::IslandsBottomSheet;
pub use sheets::MobileQuestionnaireDock;
pub use tool_dock::IslandsToolDock;

use hobel::{Cursor, El, Tx, row};
use hobel_kit::Kit;

type Activate<S> = dyn Fn(&mut S, &mut Tx);
type Handler<S, A> = dyn Fn(&mut S, A, &mut Tx);

fn button(k: &Kit, key: String, label: impl Into<String>, content: El) -> El {
    let target = row()
        .key(key)
        .min_w(44.0)
        .min_h(44.0)
        .center()
        .radius(k.radius.md)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .child(content.a11y_hidden());
    k.focus_ring(k.interactive(target), 2.0, -2.0)
}

fn mobile_kit(theme: &crate::IslandsTheme) -> Kit {
    let mut k = theme.kit();
    let scale = theme.text_scale();
    for style in [
        &mut k.ty.body,
        &mut k.ty.body_medium,
        &mut k.ty.small_medium,
    ] {
        style.size *= scale;
        style.line_height *= scale;
    }
    k
}
