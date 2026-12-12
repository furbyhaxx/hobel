//! Navigation and scroll geometry shared by Fluent desktop workspaces.
use hobel::{El, ScrollSpec, Tx, col, row};

use crate::{FluentTheme, NavigationItem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneMode {
    Menu,
    Rail,
    Expanded,
}

/// The responsive navigation pane, icon rail, or compact menu for an app shell.
#[derive(Clone, Copy)]
pub struct NavigationView {
    mode: PaneMode,
}

impl NavigationView {
    pub const fn new(mode: PaneMode) -> Self {
        Self { mode }
    }

    /// A named navigation landmark. In menu mode, mount it inside your disclosure surface.
    pub fn pane(self, name: &str) -> El {
        col()
            .key("navigation")
            .role("navigation")
            .label(name)
            .px(if self.mode == PaneMode::Rail {
                8.0
            } else {
                16.0
            })
            .pt(8.0)
            .pb(16.0)
            .gap(4.0)
    }

    /// Give a destination the presentation for the current mode. Keep its key across resizes.
    pub fn item<S: 'static>(
        self,
        item: NavigationItem,
        theme: &FluentTheme,
        action: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        item.compact(self.mode == PaneMode::Rail)
            .build(theme, action)
    }

    /// Mount a single scrolling page, with the pane visible alongside it in pane and rail modes.
    pub fn workspace(self, pane: El, page: El, viewport: impl FnOnce(El) -> El) -> El {
        self.mode.workspace(pane, page, viewport)
    }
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
