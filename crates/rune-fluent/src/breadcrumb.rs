use crate::FluentTheme;
use rune::{El, Tx, row, text};
use rune_kit::headless;

/// An actionable ancestor in a breadcrumb. Render the current location as a heading.
pub fn breadcrumb_link<S: 'static>(
    key: &str,
    label: &str,
    theme: &FluentTheme,
    go: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    headless::Button::new(
        row()
            .key(key)
            .center_y()
            .min_h(32.0)
            .radius(4.0)
            .hover_fill(theme.hover())
            .press_fill(theme.pressed)
            .hover_group_pointer()
            .focus_ring(2.0, 0.0, theme.focus())
            .child(
                text(label)
                    .font(FluentTheme::TITLE)
                    .color(theme.secondary_text())
                    .group_color(if theme.forced_colors() {
                        theme.selected_text()
                    } else {
                        theme.text()
                    }),
            ),
    )
    .label(label)
    .on_press_tx(go)
    .build()
}
