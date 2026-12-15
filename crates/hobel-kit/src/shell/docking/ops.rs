use super::model::{MAX_DEPTH, empty_leaf};
use super::{DockNode, DockNodeId, DockTabId, DockingModel, MaximiseState, MaximiseTarget};
use crate::shell::SplitAxis;

/// A tab's landing position relative to a leaf.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DropZone {
    /// Insert a split with the new leaf on the left.
    Left,
    /// Insert a split with the new leaf on the right.
    Right,
    /// Insert a split with the new leaf on top.
    Top,
    /// Insert a split with the new leaf at the bottom.
    Bottom,
    /// Merge the tab into the existing leaf.
    Center,
}

impl DropZone {
    /// Determines the zone in a `[left, top, width, height]` rectangle.
    /// Each outer quarter is an edge; in the corners the nearest normalized edge wins
    /// (left/right win ties). The inner half in both directions is the center.
    pub fn hit_test([x, y, w, h]: [f32; 4], [px, py]: [f32; 2]) -> Option<Self> {
        if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
            return None;
        }
        let (u, v) = ((px - x) / w, (py - y) / h);
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
            return None;
        }
        let (_, zone) =
            [(u, Self::Left), (1.0 - u, Self::Right), (v, Self::Top), (1.0 - v, Self::Bottom)].into_iter().fold(
                (0.25, Self::Center),
                |(nearest, zone), (distance, candidate)| {
                    if distance < nearest { (distance, candidate) } else { (nearest, zone) }
                },
            );
        Some(zone)
    }

    /// The preview `[left, top, width, height]` in the same coordinate space as the leaf.
    /// Edge previews show the actual new half-pane; center highlights the merge target.
    pub fn preview_rect(self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        match self {
            Self::Left => [x, y, w * 0.5, h],
            Self::Right => [x + w * 0.5, y, w * 0.5, h],
            Self::Top => [x, y, w, h * 0.5],
            Self::Bottom => [x, y + h * 0.5, w, h * 0.5],
            Self::Center => [x + w * 0.25, y + h * 0.25, w * 0.5, h * 0.5],
        }
    }

    const fn split(self) -> Option<(SplitAxis, bool)> {
        match self {
            Self::Left => Some((SplitAxis::Horizontal, true)),
            Self::Right => Some((SplitAxis::Horizontal, false)),
            Self::Top => Some((SplitAxis::Vertical, true)),
            Self::Bottom => Some((SplitAxis::Vertical, false)),
            Self::Center => None,
        }
    }
}

impl DockingModel {
    /// Appends a new tab to an existing leaf, selecting it. The identifier must not be in use.
    /// Layout edits are disabled while maximised.
    pub fn open_tab(&mut self, tab: DockTabId, leaf: DockNodeId) -> bool {
        if !matches!(self.maximise, MaximiseState::Normal)
            || self.root.leaf_for_tab(tab).is_some()
            || self.detached.contains(&tab)
        {
            return false;
        }
        self.insert_tab(tab, leaf)
    }

    /// Moves a docked tab to a leaf or splits beside it, pruning vacated leaves.
    /// A drop beside the tab's own single-tab leaf cannot create a split and does nothing.
    pub fn dock_tab(&mut self, tab: DockTabId, target_leaf: DockNodeId, zone: DropZone) -> bool {
        let Some(source) = self.root.leaf_for_tab(tab) else { return false };
        if !self.can_dock(tab, Some(source), target_leaf, zone) {
            return false;
        }
        if source == target_leaf && zone == DropZone::Center {
            return self.activate_tab(tab);
        }
        self.remove_tab(source, tab);
        self.land_tab(tab, target_leaf, zone);
        self.root.prune();
        true
    }

    /// Moves a docked tab into the detached list. The app supplies and owns its new host.
    pub fn tear_off_tab(&mut self, tab: DockTabId) -> bool {
        if !matches!(self.maximise, MaximiseState::Normal) {
            return false;
        }
        let Some(leaf) = self.root.leaf_for_tab(tab) else { return false };
        self.remove_tab(leaf, tab);
        self.root.prune();
        self.focused = self.focused_pane();
        self.detached.push(tab);
        true
    }

    /// Returns a detached tab to the dock, merging or splitting at the given destination.
    /// An empty root accepts the tab without creating an empty neighboring pane.
    pub fn redock_tab(&mut self, tab: DockTabId, target_leaf: DockNodeId, zone: DropZone) -> bool {
        let Some(index) = self.detached.iter().position(|&id| id == tab) else { return false };
        if !self.can_dock(tab, None, target_leaf, zone) {
            return false;
        }
        self.detached.remove(index);
        self.land_tab(tab, target_leaf, zone);
        true
    }

    pub(super) fn can_dock(
        &self,
        tab: DockTabId,
        source: Option<DockNodeId>,
        target_leaf: DockNodeId,
        zone: DropZone,
    ) -> bool {
        if !matches!(self.maximise, MaximiseState::Normal) {
            return false;
        }
        let Some(DockNode::Tabs { tabs, .. }) = self.root.find(target_leaf) else { return false };
        if zone == DropZone::Center || tabs.is_empty() {
            return true;
        }
        if source == Some(target_leaf) && tabs == &[tab] {
            return false;
        }
        self.root.depth_of(target_leaf).is_some_and(|depth| depth < MAX_DEPTH)
    }

    pub(super) fn reorder_tab(&mut self, leaf: DockNodeId, tab: DockTabId, target_index: usize) -> bool {
        if !matches!(self.maximise, MaximiseState::Normal) {
            return false;
        }
        let Some(DockNode::Tabs { tabs, active, .. }) = self.root.find_mut(leaf) else { return false };
        let Some(index) = tabs.iter().position(|&item| item == tab) else { return false };
        let target_index = target_index.min(tabs.len() - 1);
        if index == target_index {
            return false;
        }
        let selected = tabs.get(*active).copied();
        tabs.remove(index);
        tabs.insert(target_index, tab);
        *active = tabs.iter().position(|&id| Some(id) == selected).unwrap_or(0);
        true
    }

    fn insert_tab(&mut self, tab: DockTabId, leaf: DockNodeId) -> bool {
        let Some(DockNode::Tabs { tabs, active, .. }) = self.root.find_mut(leaf) else { return false };
        *active = tabs.len();
        tabs.push(tab);
        self.focused = Some(MaximiseTarget::Leaf(leaf));
        true
    }

    fn remove_tab(&mut self, source: DockNodeId, tab: DockTabId) {
        if let Some(DockNode::Tabs { tabs, active, .. }) = self.root.find_mut(source)
            && let Some(index) = tabs.iter().position(|&id| id == tab)
        {
            tabs.remove(index);
            *active = (*active - usize::from(index < *active)).min(tabs.len().saturating_sub(1));
        }
    }

    fn land_tab(&mut self, tab: DockTabId, leaf: DockNodeId, zone: DropZone) {
        let split = zone
            .split()
            .filter(|_| matches!(self.root.find(leaf), Some(DockNode::Tabs { tabs, .. }) if !tabs.is_empty()));
        let Some((axis, new_first)) = split else {
            self.insert_tab(tab, leaf);
            return;
        };
        let split_id = unused_id(&self.root, highest_id(&self.root).wrapping_add(1));
        let new_id = unused_id(&self.root, split_id.0.wrapping_add(1));
        if let Some(target) = self.root.find_mut(leaf) {
            let old = Box::new(std::mem::replace(target, empty_leaf(leaf)));
            let new = Box::new(DockNode::Tabs { id: new_id, tabs: vec![tab], active: 0 });
            let (first, second) = if new_first { (new, old) } else { (old, new) };
            *target = DockNode::Split { id: split_id, axis, ratio: 0.5, first, second };
            self.focused = Some(MaximiseTarget::Leaf(new_id));
        }
    }
}

fn highest_id(node: &DockNode) -> u64 {
    match node {
        DockNode::Tabs { id, .. } => id.0,
        DockNode::Split { id, first, second, .. } => id.0.max(highest_id(first)).max(highest_id(second)),
    }
}

fn unused_id(root: &DockNode, mut candidate: u64) -> DockNodeId {
    while root.find(DockNodeId(candidate)).is_some() {
        candidate = candidate.wrapping_add(1);
    }
    DockNodeId(candidate)
}
