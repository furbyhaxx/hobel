use crate::IslandsTheme;
use hobel::{El, row};

/// Status segments in reading order on either side of a flexible spacer.
#[derive(Default)]
pub struct StatusBar {
    /// Breadcrumbs, branch and edit mode.
    pub leading: Vec<El>,
    /// Cursor, encoding, connection and background tasks.
    pub trailing: Vec<El>,
}
impl StatusBar {
    /// Keeps both collections reachable when the window narrows.
    pub fn build(self, theme: IslandsTheme) -> El {
        let m = theme.metrics();
        let group = |items| row().center_y().gap(m.gap).shrink().scroll_x().children(items);
        row()
            .w_full()
            .h(m.status_bar_height * theme.text_scale())
            .center_y()
            .px(m.gap)
            .gap(m.gap)
            .role("status")
            .label("Status bar")
            .children([group(self.leading).grow(1.), group(self.trailing)])
    }
}
