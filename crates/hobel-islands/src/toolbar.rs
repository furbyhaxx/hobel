use crate::IslandsTheme;
use hobel::{Cx, El, col, el, row};

/// A caption band with app-owned navigation, search and context slots.
#[derive(Default)]
pub struct MainToolbar {
    /// Project and navigation controls.
    pub leading: Option<El>,
    /// Title, search or command trigger.
    pub center: Option<El>,
    /// Context and window actions.
    pub trailing: Option<El>,
}
impl MainToolbar {
    /// Reserves the physical caption buttons and the full-screen reveal area.
    pub fn build<S>(self, cx: &Cx<S>, theme: IslandsTheme) -> El {
        let insets = cx.chrome_insets();
        let m = theme.metrics();
        let slot = |child: Option<El>| row().center_y().shrink().no_window_drag().children(child);
        let band = row()
            .w_full()
            .h((m.toolbar_height * theme.text_scale()).max(insets.height))
            .center_y()
            .gap(m.gap)
            .role("toolbar")
            .label("Main toolbar")
            .window_drag()
            .pl(insets.leading + m.gap)
            .pr(insets.trailing + m.gap)
            .children([
                slot(self.leading),
                row().grow(1.).shrink().center().child(slot(self.center)),
                slot(self.trailing),
            ]);
        if insets.top > 0. {
            col().w_full().child(el().h(insets.top)).child(band)
        } else {
            band
        }
    }
}
