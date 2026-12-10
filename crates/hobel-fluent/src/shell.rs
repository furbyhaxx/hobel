//! Navigation and scroll geometry shared by Fluent desktop workspaces.
use hobel::{El, ScrollSpec, col, row};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneMode {
    Menu,
    Rail,
    Expanded,
}

impl PaneMode {
    pub fn at(width: f32) -> Self {
        if width >= 1000.0 {
            Self::Expanded
        } else if width >= 720.0 {
            Self::Rail
        } else {
            Self::Menu
        }
    }
    pub fn width(self) -> f32 {
        match self {
            Self::Menu => 0.0,
            Self::Rail => 64.0,
            Self::Expanded => 292.0,
        }
    }

    /// Place the pane alongside one scrollable page. Compact navigation is supplied by the title bar.
    pub fn workspace(self, pane: El, page: El, viewport: impl FnOnce(El) -> El) -> El {
        let content = col()
            .key("viewport")
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(page);
        row()
            .key("workspace")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .children((self != Self::Menu).then_some(pane.w(self.width()).min_w(self.width())))
            .child(viewport(content))
    }
}
