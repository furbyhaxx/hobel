use crate::IslandsTheme;
use hobel::{Cx, El, Tx};
use hobel_kit::{ToolDock, ToolDockEvent, ToolDockItem, ToolDockState};

/// Bottom workspace tools. Call [`ToolDockState::poll`] from the owner's poll hook
/// for the hold preview and apply `Move` events with [`hobel_kit::move_item`].
pub struct IslandsToolDock<'a, S>(ToolDock<'a, S>);

impl<'a, S: 'static> IslandsToolDock<'a, S> {
    /// Binds the gesture state, ordered tools (including badges) and selection/move handler.
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        state: &'a ToolDockState,
        items: &'a [ToolDockItem],
        access: impl Fn(&mut S) -> &mut ToolDockState + 'static,
        handle: impl Fn(&mut S, ToolDockEvent, &mut Tx) + 'static,
    ) -> Self {
        Self(ToolDock::new(key, label, state, items, access, handle))
    }
    /// Underlines the active tool by stable ID.
    pub fn active(self, id: &'a str) -> Self {
        Self(self.0.active(id))
    }
    /// Adds a fixed trailing count pill that opens the tabs sheet.
    pub fn tabs_sheet(
        self,
        count: usize,
        label: impl Into<String>,
        open: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        Self(self.0.tabs_sheet(count, label, open))
    }
    /// Returns no element while the keyboard occupies the bottom edge.
    pub fn build(self, theme: &IslandsTheme, cx: &Cx<S>) -> Option<El> {
        if cx.keyboard_inset() > 0.0 {
            return None;
        }
        let theme = theme.with_context(cx);
        let mut k = super::mobile_kit(&theme);
        // Leave room for the icon and gap inside Kit's 44-point tile.
        k.ty.small_medium.size = k.ty.small_medium.size.min(19.0);
        k.ty.small_medium.line_height = k.ty.small_medium.line_height.min(24.0);
        k.radius.md = 16.0;
        self.0.build(&k, cx)
    }
}
