use crate::FluentTheme;
use hobel::{Anim, Cursor, El, Orientation, Tx, col, el, row, text};
use hobel_kit::headless::{TabState, Tabs};

pub use hobel_kit::headless::TabActivation;
pub use hobel_kit::headless::TabItem;

/// A Fluent tab list and the associated panel. The application owns selection.
pub struct TabBar {
    tabs: Tabs,
    orientation: Orientation,
}

impl TabBar {
    /// Use a stable group key, a localized label and the selected tab's index.
    pub fn new(key: impl Into<String>, label: impl Into<String>, selected: usize) -> Self {
        Self {
            tabs: Tabs::new(key).label(label).selected(selected),
            orientation: Orientation::Horizontal,
        }
    }

    pub fn tabs(mut self, tabs: impl IntoIterator<Item = TabItem>) -> Self {
        self.tabs = self.tabs.tabs(tabs);
        self
    }

    /// Set the arrow-key axis. Use a vertical list where horizontal labels would overflow.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn activation(mut self, activation: TabActivation) -> Self {
        self.tabs = self.tabs.activation(activation);
        self
    }

    /// Returns the tab list and its currently selected panel for placement in the app's layout.
    pub fn build_parts<S: 'static>(
        self,
        theme: &FluentTheme,
        on_select: impl Fn(&mut S, usize, &str, &mut Tx) + 'static,
    ) -> (El, Option<El>) {
        let vertical = self.orientation == Orientation::Vertical;
        let theme = *theme;
        let list = if vertical { col() } else { row() };
        self.tabs
            .orientation(self.orientation)
            .tablist(list.w_full().gap(4.0))
            .render_tab(move |state| tab(state, vertical, &theme))
            .on_select_tx(on_select)
            .build_parts()
    }
}

fn tab(state: TabState<'_>, vertical: bool, t: &FluentTheme) -> El {
    let ink = if state.disabled {
        t.disabled_text()
    } else if state.selected {
        t.text()
    } else {
        t.secondary_text()
    };
    let indicator = if vertical {
        el().w(3.0).pin(Some(0.0), Some(8.0), None, Some(8.0))
    } else {
        el().h(2.0).pin(Some(8.0), None, Some(8.0), Some(0.0))
    };
    let mut visual = row()
        .min_h(34.0)
        .px(12.0)
        .center_y()
        .radius(4.0)
        .focus_ring(2.0, -1.0, t.focus())
        .child(
            text(state.label)
                .font(FluentTheme::BODY)
                .color(ink)
                .group_color(t.selected_text())
                .a11y_hidden(),
        )
        .children(
            state
                .selected
                .then(|| indicator.fill(t.accent()).a11y_hidden()),
        );
    if !state.disabled {
        visual = visual
            .cursor(Cursor::Pointer)
            .hover_group_pointer()
            .hover_fill(t.hover())
            .press_fill(t.pressed);
        if t.forced_colors() {
            visual = visual
                .hover_motion(Anim::INSTANT, Anim::INSTANT)
                .press_motion(Anim::INSTANT, Anim::INSTANT);
        }
    }
    visual
}
