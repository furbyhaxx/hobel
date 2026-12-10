use crate::FluentTheme;
use hobel::{El, Tx, row, text};
use hobel_kit::headless;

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
            .cursor(hobel::Cursor::Pointer)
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

/// A page path with actionable ancestors and a current-page heading.
pub struct BreadcrumbBar;

impl BreadcrumbBar {
    /// Pass ancestors in reading order and a localized name for the navigation landmark.
    pub fn build(
        name: &str,
        ancestors: impl IntoIterator<Item = El>,
        heading: El,
        theme: &FluentTheme,
    ) -> El {
        let mut bar = row()
            .role("navigation")
            .label(name)
            .w_full()
            .center_y()
            .gap(12.0);
        for ancestor in ancestors {
            bar = bar.child(ancestor).child(
                hobel::icon(&hobel_icons::CHEVRON_RIGHT, 17.0)
                    .mirror_in_rtl()
                    .color(theme.secondary_text())
                    .a11y_hidden(),
            );
        }
        bar.child(
            heading
                .role("heading")
                .current(hobel::Current::Page)
                .min_w(0.0)
                .shrink()
                .truncate(),
        )
    }
}
