use std::collections::HashSet;
use std::fmt;

use super::{DockRegion, MaximiseState, MaximiseTarget, ToolStripeModel};
use crate::shell::SplitAxis;

/// Largest level index permitted in a docking tree (the root is level zero).
pub(super) const MAX_DEPTH: usize = 48;

/// Stable identity of a leaf or divider in the central dock.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct DockNodeId(pub u64);

/// App-supplied stable identity of a document tab.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct DockTabId(pub u64);

/// A split or tab group in the central dock.
#[derive(Clone, Debug, PartialEq)]
pub enum DockNode {
    /// A divider between two panes, in visual order.
    Split {
        /// Stable identity of the divider.
        id: DockNodeId,
        /// Whether the panes sit side by side or stack vertically.
        axis: SplitAxis,
        /// Fraction of the available size given to `first`, between zero and one.
        ratio: f32,
        /// Leading or upper pane.
        first: Box<DockNode>,
        /// Trailing or lower pane.
        second: Box<DockNode>,
    },
    /// A leaf with its documents in display order.
    Tabs {
        /// Stable identity of the leaf.
        id: DockNodeId,
        /// Tabs in the leaf; only an unsplit root may be empty.
        tabs: Vec<DockTabId>,
        /// Selected index, or zero when empty.
        active: usize,
    },
}

impl DockNode {
    /// The identity of this node, independent of its path in the tree.
    pub const fn id(&self) -> DockNodeId {
        match *self {
            Self::Split { id, .. } | Self::Tabs { id, .. } => id,
        }
    }

    /// Finds a node by identity.
    pub fn find(&self, wanted: DockNodeId) -> Option<&Self> {
        if self.id() == wanted {
            return Some(self);
        }
        match self {
            Self::Split { first, second, .. } => first.find(wanted).or_else(|| second.find(wanted)),
            Self::Tabs { .. } => None,
        }
    }

    /// The leaf containing a docked tab, if any.
    pub fn leaf_for_tab(&self, tab: DockTabId) -> Option<DockNodeId> {
        match self {
            Self::Split { first, second, .. } => first.leaf_for_tab(tab).or_else(|| second.leaf_for_tab(tab)),
            Self::Tabs { id, tabs, .. } => tabs.contains(&tab).then_some(*id),
        }
    }

    /// The selected tab if this node is a populated leaf.
    pub fn active_tab(&self) -> Option<DockTabId> {
        match self {
            Self::Tabs { tabs, active, .. } => tabs.get(*active).copied(),
            Self::Split { .. } => None,
        }
    }

    pub(super) fn find_mut(&mut self, wanted: DockNodeId) -> Option<&mut Self> {
        if self.id() == wanted {
            return Some(self);
        }
        match self {
            Self::Split { first, second, .. } => first.find_mut(wanted).or_else(|| second.find_mut(wanted)),
            Self::Tabs { .. } => None,
        }
    }

    pub(super) fn depth_of(&self, wanted: DockNodeId) -> Option<usize> {
        if self.id() == wanted {
            return Some(0);
        }
        match self {
            Self::Split { first, second, .. } => {
                first.depth_of(wanted).or_else(|| second.depth_of(wanted)).map(|depth| depth + 1)
            }
            Self::Tabs { .. } => None,
        }
    }

    pub(super) fn visit_leaves(&self, visit: &mut impl FnMut(DockNodeId)) {
        match self {
            Self::Split { first, second, .. } => {
                first.visit_leaves(visit);
                second.visit_leaves(visit);
            }
            Self::Tabs { id, .. } => visit(*id),
        }
    }

    fn is_empty_leaf(&self) -> bool {
        matches!(self, Self::Tabs { tabs, .. } if tabs.is_empty())
    }

    pub(super) fn prune(&mut self) {
        let Self::Split { first, second, .. } = self else { return };
        first.prune();
        second.prune();
        let empty = if first.is_empty_leaf() {
            std::mem::swap(first, second);
            true
        } else {
            second.is_empty_leaf()
        };
        if empty {
            let Self::Split { first, .. } = std::mem::replace(self, empty_leaf(DockNodeId(0))) else { return };
            *self = *first;
        }
    }
}

pub(super) const fn empty_leaf(id: DockNodeId) -> DockNode {
    DockNode::Tabs { id, tabs: Vec::new(), active: 0 }
}

pub(super) fn valid_ratio(ratio: f32) -> bool {
    (0.0..=1.0).contains(&ratio)
}

/// An invalid docking tree supplied to [`DockingModel::new`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DockLayoutError {
    /// Node identifiers must be unique within the central dock.
    DuplicateNode(DockNodeId),
    /// A tab may not appear more than once in the workspace.
    DuplicateTab(DockTabId),
    /// The divider ratio is not finite or not in `0..=1`.
    InvalidRatio(DockNodeId),
    /// The active index does not identify a tab (or is nonzero in an empty leaf).
    InvalidActive(DockNodeId),
    /// The split tree exceeds the supported nesting depth.
    TooDeep,
}

impl fmt::Display for DockLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateNode(id) => write!(f, "duplicate dock node {}", id.0),
            Self::DuplicateTab(id) => write!(f, "duplicate dock tab {}", id.0),
            Self::InvalidRatio(id) => write!(f, "invalid ratio in split {}", id.0),
            Self::InvalidActive(id) => write!(f, "invalid active tab in leaf {}", id.0),
            Self::TooDeep => f.write_str("dock tree is too deep"),
        }
    }
}

impl std::error::Error for DockLayoutError {}

/// The app-owned arrangement of documents and tools, with no view or platform state.
#[derive(Clone, Debug, PartialEq)]
pub struct DockingModel {
    pub(super) root: DockNode,
    pub(super) stripes: ToolStripeModel,
    pub(super) detached: Vec<DockTabId>,
    pub(super) focused: Option<MaximiseTarget>,
    pub(super) maximise: MaximiseState,
}

impl Default for DockingModel {
    fn default() -> Self {
        Self {
            root: empty_leaf(DockNodeId(0)),
            stripes: ToolStripeModel::default(),
            detached: Vec::new(),
            focused: None,
            maximise: MaximiseState::Normal,
        }
    }
}

impl DockingModel {
    /// Builds a workspace from a central tree and tool stripes. Empty branches are pruned.
    pub fn new(mut root: DockNode, stripes: ToolStripeModel) -> Result<Self, DockLayoutError> {
        Self::validate_tree(&root, &mut HashSet::new())?;
        root.prune();
        Ok(Self { root, stripes, ..Self::default() })
    }

    pub(super) fn validate_tree(node: &DockNode, tabs: &mut HashSet<DockTabId>) -> Result<(), DockLayoutError> {
        let mut nodes = HashSet::new();
        let mut stack = vec![(node, 0)];
        while let Some((node, depth)) = stack.pop() {
            if depth > MAX_DEPTH {
                return Err(DockLayoutError::TooDeep);
            }
            if !nodes.insert(node.id()) {
                return Err(DockLayoutError::DuplicateNode(node.id()));
            }
            match node {
                DockNode::Split { id, ratio, first, second, .. } => {
                    if !valid_ratio(*ratio) {
                        return Err(DockLayoutError::InvalidRatio(*id));
                    }
                    stack.push((second, depth + 1));
                    stack.push((first, depth + 1));
                }
                DockNode::Tabs { id, tabs: members, active } => {
                    if *active >= members.len().max(1) {
                        return Err(DockLayoutError::InvalidActive(*id));
                    }
                    for &tab in members {
                        if !tabs.insert(tab) {
                            return Err(DockLayoutError::DuplicateTab(tab));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// The central document tree. Its root is always present, even with no documents.
    pub const fn root(&self) -> &DockNode {
        &self.root
    }

    /// Tool placements and open regions.
    pub const fn stripes(&self) -> &ToolStripeModel {
        &self.stripes
    }

    /// Edits tool placements and open regions. Changes made while maximised are reverted by restore.
    pub fn stripes_mut(&mut self) -> &mut ToolStripeModel {
        &mut self.stripes
    }

    /// Tabs whose content is hosted outside the dock by the app, in tear-off order.
    pub fn detached_tabs(&self) -> &[DockTabId] {
        &self.detached
    }

    /// Resizes a central divider. An unknown id or invalid ratio changes nothing.
    pub fn set_split_ratio(&mut self, node: DockNodeId, value: f32) -> bool {
        if !valid_ratio(value) {
            return false;
        }
        let Some(DockNode::Split { ratio, .. }) = self.root.find_mut(node) else { return false };
        std::mem::replace(ratio, value) != value
    }

    /// Selects a tab in its existing leaf and makes that leaf the current pane.
    pub fn activate_tab(&mut self, tab: DockTabId) -> bool {
        if let Some(id) = self.root.leaf_for_tab(tab)
            && let Some(DockNode::Tabs { tabs, active, .. }) = self.root.find_mut(id)
            && let Some(index) = tabs.iter().position(|&item| item == tab)
        {
            let changed = std::mem::replace(active, index) != index;
            let focused = self.focus_pane(MaximiseTarget::Leaf(id));
            return changed || focused;
        }
        false
    }

    /// Last selected pane, if it is still mounted.
    pub fn focused_pane(&self) -> Option<MaximiseTarget> {
        self.focused.filter(|&pane| self.is_mounted(pane))
    }

    /// Records focus on a mounted leaf or tool window.
    pub fn focus_pane(&mut self, pane: MaximiseTarget) -> bool {
        self.is_mounted(pane) && self.focused.replace(pane) != Some(pane)
    }

    pub(super) fn is_mounted(&self, pane: MaximiseTarget) -> bool {
        if let MaximiseState::Maximised { target, .. } = self.maximise {
            return pane == target;
        }
        match pane {
            MaximiseTarget::Leaf(id) => matches!(self.root.find(id), Some(DockNode::Tabs { .. })),
            MaximiseTarget::Tool(id) => {
                self.stripes.slot_of(id).is_some_and(|slot| self.stripes.open_tool(slot.region()) == Some(id))
            }
        }
    }

    /// Focuses the next pane in spatial order, wrapping to the start.
    pub fn focus_next_pane(&mut self) -> MaximiseTarget {
        self.cycle_focus(false)
    }

    /// Focuses the previous pane in spatial order, wrapping to the end.
    pub fn focus_prev_pane(&mut self) -> MaximiseTarget {
        self.cycle_focus(true)
    }

    fn cycle_focus(&mut self, backwards: bool) -> MaximiseTarget {
        if let MaximiseState::Maximised { target, .. } = self.maximise {
            return target;
        }
        let (mut first, mut last, mut neighbour) = (None, None, None);
        let current = self.focused;
        let mut visit = |pane| {
            first.get_or_insert(pane);
            if backwards && Some(pane) == current {
                neighbour = last;
            } else if !backwards && current.is_some() && last == current {
                neighbour = Some(pane);
            }
            last = Some(pane);
        };
        if let Some(tool) = self.stripes.open_tool(DockRegion::Left) {
            visit(MaximiseTarget::Tool(tool));
        }
        self.root.visit_leaves(&mut |id| visit(MaximiseTarget::Leaf(id)));
        for region in [DockRegion::Bottom, DockRegion::Right, DockRegion::RightBottom] {
            if let Some(tool) = self.stripes.open_tool(region) {
                visit(MaximiseTarget::Tool(tool));
            }
        }
        let next = neighbour.or(if backwards { last } else { first }).unwrap_or(MaximiseTarget::Leaf(self.root.id()));
        self.focused = Some(next);
        next
    }
}
