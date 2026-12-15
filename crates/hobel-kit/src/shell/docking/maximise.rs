use super::{DockNode, DockNodeId, DockTabId, DockingModel, ToolStripeModel, ToolWindowId};

/// A central tab leaf or a tool window.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum MaximiseTarget {
    /// A leaf in the central document tree.
    Leaf(DockNodeId),
    /// A registered tool window.
    Tool(ToolWindowId),
}

/// The exact state restored on leaving a maximised pane.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutSnapshot {
    pub(super) root: DockNode,
    pub(super) stripes: Box<ToolStripeModel>,
    pub(super) focused: Option<MaximiseTarget>,
}

/// Whether the workspace shows its full layout or only one pane.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum MaximiseState {
    /// The split tree and open tool regions are mounted.
    #[default]
    Normal,
    /// One pane fills the stage. The normal layout is retained for exact restore.
    Maximised {
        /// The only pane currently mounted.
        target: MaximiseTarget,
        /// The pre-maximise split sizes, active tabs, tool regions and focus.
        snapshot: LayoutSnapshot,
    },
}

impl DockingModel {
    /// Whether the workspace is showing a single maximised pane.
    pub const fn maximise_state(&self) -> &MaximiseState {
        &self.maximise
    }

    /// Maximises an existing document leaf. An unknown id or split id changes nothing.
    pub fn maximise_leaf(&mut self, node: DockNodeId) -> bool {
        matches!(self.root.find(node), Some(DockNode::Tabs { .. })) && self.maximise(MaximiseTarget::Leaf(node))
    }

    /// Maximises a registered tool, even if its region is currently collapsed.
    pub fn maximise_tool(&mut self, tool: ToolWindowId) -> bool {
        self.stripes.slot_of(tool).is_some() && self.maximise(MaximiseTarget::Tool(tool))
    }

    fn maximise(&mut self, next: MaximiseTarget) -> bool {
        if let MaximiseState::Maximised { target, .. } = &mut self.maximise {
            if *target == next {
                return false;
            }
            *target = next;
        } else {
            self.maximise = MaximiseState::Maximised {
                target: next,
                snapshot: LayoutSnapshot {
                    root: self.root.clone(),
                    stripes: Box::new(self.stripes.clone()),
                    focused: self.focused,
                },
            };
        }
        self.focused = Some(next);
        true
    }

    /// Restores the exact pre-maximise layout and focus. Returns false if already restored.
    pub fn restore(&mut self) -> bool {
        let MaximiseState::Maximised { snapshot, .. } = std::mem::take(&mut self.maximise) else { return false };
        self.root = snapshot.root;
        self.stripes = *snapshot.stripes;
        self.focused = snapshot.focused;
        true
    }

    /// Replaces the workspace with the app's factory layout, discarding any active maximise.
    pub fn reset_to_defaults(&mut self, factory: impl FnOnce() -> Self) {
        *self = factory();
        self.restore();
    }

    /// Closes a detached tab after its host closes it. A docked or unknown tab is unchanged.
    pub fn forget_detached_tab(&mut self, tab: DockTabId) -> bool {
        let Some(index) = self.detached.iter().position(|&id| id == tab) else { return false };
        self.detached.remove(index);
        true
    }
}
