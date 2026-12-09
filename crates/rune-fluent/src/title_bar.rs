//! App content in Rune's custom window titlebar.

use rune::{Color, Cx, Direction, El, Titlebar, col, el, row, text};

use crate::FluentTheme;

/// A window header with a truncating title and optional leading and trailing content.
pub struct TitleBar {
    key: String,
    title: String,
    leading: Option<El>,
    center: Option<El>,
    trailing: Option<El>,
    direction: Direction,
    fill: Option<Color>,
}

impl TitleBar {
    pub const HEIGHT: f32 = 48.0;

    /// Pass this to `App::titlebar` or `WindowSpec::titlebar` to extend the window into
    /// the header while keeping Rune's system-integrated caption controls.
    pub const fn chrome() -> Titlebar {
        Titlebar::new(Self::HEIGHT)
    }

    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            leading: None,
            center: None,
            trailing: None,
            direction: Direction::Ltr,
            fill: None,
        }
    }

    /// Content before the title, such as an app icon or back button.
    pub fn leading(mut self, content: El) -> Self {
        self.leading = Some(content);
        self
    }

    /// Places sized content, such as a search box, between two flexible gutters.
    /// Make the content shrinkable if it should fit smaller windows.
    pub fn center(mut self, content: El) -> Self {
        self.center = Some(content);
        self
    }

    /// Content after the title, such as a search field or command group.
    pub fn trailing(mut self, content: El) -> Self {
        self.trailing = Some(content);
        self
    }

    /// Overrides the canvas color, for example to reveal an active window backdrop.
    pub fn fill(mut self, fill: Color) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Match the surrounding app's direction. For RTL windows also configure
    /// `rune::labels::set_direction` so the host caption controls follow that direction.
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = if direction == Direction::Rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        };
        self
    }

    /// Reserves the current window's caption and full-screen reveal insets. Free space in
    /// the band moves the window. Interactive slots and their inner gaps stay in the app.
    pub fn build<S>(self, cx: &Cx<S>, theme: &FluentTheme) -> El {
        let insets = cx.chrome_insets();
        let (start, end) = insets.inline_padding(self.direction);
        let height = if insets.height > 0.0 {
            insets.height
        } else {
            Self::HEIGHT
        };
        let slot = |key, child| row().key(key).center_y().no_window_drag().child(child);
        let has_center = self.center.is_some();
        let mut band = row()
            .key("band")
            .dir(self.direction)
            .w_full()
            .h(height)
            .pl(start + 12.0)
            .pr(end + 12.0)
            .gap(8.0)
            .center_y()
            .children(self.leading.map(|child| slot("leading", child)))
            .child(
                text(self.title)
                    .key("title")
                    .font(FluentTheme::CAPTION)
                    .color(theme.text())
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .selection_enabled(false)
                    .truncate(),
            )
            .children(
                self.center
                    .map(|child| slot("center", child).min_w(0.0).shrink()),
            )
            .children(has_center.then(|| el().key("end-gutter").grow(1.0).min_w(0.0)))
            .children(self.trailing.map(|child| slot("trailing", child)));
        if insets.height > 0.0 {
            band = band.window_drag();
        }
        col()
            .key(self.key)
            .w_full()
            .fill(self.fill.unwrap_or_else(|| theme.canvas()))
            .children((insets.top > 0.0).then(|| el().key("reveal").h(insets.top)))
            .child(band)
    }
}
