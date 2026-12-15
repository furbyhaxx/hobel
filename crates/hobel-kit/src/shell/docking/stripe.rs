use super::model::valid_ratio;

/// App-supplied stable identity of a tool window.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ToolWindowId(pub u64);

/// Position of a tool's icon on one of the two vertical stripes.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum StripeSlot {
    /// Upper group on the left stripe.
    LeftTop,
    /// Lower group on the left stripe.
    LeftBottom,
    /// Upper group on the right stripe.
    RightTop,
    /// Lower group on the right stripe.
    RightBottom,
}

/// The region that hosts the active tool from a stripe group.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DockRegion {
    /// Primary left dock.
    Left,
    /// Horizontal dock below the central document tree.
    Bottom,
    /// Primary right dock.
    Right,
    /// Split below the primary right dock, or the full right region when alone.
    RightBottom,
}

impl StripeSlot {
    /// All four groups, in left-top, left-bottom, right-top, right-bottom order.
    pub const ALL: [Self; 4] = [Self::LeftTop, Self::LeftBottom, Self::RightTop, Self::RightBottom];

    /// Where this group's active tool is mounted.
    pub const fn region(self) -> DockRegion {
        match self {
            Self::LeftTop => DockRegion::Left,
            Self::LeftBottom => DockRegion::Bottom,
            Self::RightTop => DockRegion::Right,
            Self::RightBottom => DockRegion::RightBottom,
        }
    }
}

impl DockRegion {
    pub(super) const fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Bottom => 1,
            Self::Right => 2,
            Self::RightBottom => 3,
        }
    }
}

/// How collapsed tool regions behave when activating a workspace or context.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SwitchCollapsePolicy {
    /// Keep a collapsed region collapsed.
    #[default]
    StayCollapsed,
    /// Reopen each collapsed region's most recently open tool, if it remains in the group.
    ReopenLastOpen,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ToolGroup {
    pub(super) tools: Vec<ToolWindowId>,
    pub(super) open: Option<ToolWindowId>,
    pub(super) last_open: Option<ToolWindowId>,
    pub(super) ratio: f32,
}

impl ToolGroup {
    fn new(ratio: f32) -> Self {
        Self { tools: Vec::new(), open: None, last_open: None, ratio }
    }

    fn show(&mut self, tool: ToolWindowId) {
        self.last_open = Some(tool);
        self.open = Some(tool);
    }
}

/// Tool registration, ordering, and visibility, independent of gestures and rendering.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolStripeModel {
    pub(super) groups: [ToolGroup; 4],
    /// Show labels alongside icons; the view gives each stripe 80 pt instead of 48 pt.
    pub stripe_labels: bool,
    /// Applied by [`Self::switch_context`].
    pub switch_policy: SwitchCollapsePolicy,
}

impl Default for ToolStripeModel {
    fn default() -> Self {
        Self {
            groups: [ToolGroup::new(0.25), ToolGroup::new(0.25), ToolGroup::new(0.25), ToolGroup::new(0.5)],
            stripe_labels: false,
            switch_policy: SwitchCollapsePolicy::default(),
        }
    }
}

impl ToolStripeModel {
    /// Width of one stripe, in logical points.
    pub const fn stripe_width(&self) -> f32 {
        if self.stripe_labels { 80.0 } else { 48.0 }
    }

    /// The tools in a group, in display order.
    pub fn tools(&self, slot: StripeSlot) -> &[ToolWindowId] {
        &self.groups[slot.region().index()].tools
    }

    /// Finds the group to which a registered tool belongs.
    pub fn slot_of(&self, tool: ToolWindowId) -> Option<StripeSlot> {
        StripeSlot::ALL.into_iter().find(|&slot| self.tools(slot).contains(&tool))
    }

    /// Registers a closed tool at the end of a group; duplicate ids change nothing.
    pub fn register(&mut self, tool: ToolWindowId, slot: StripeSlot) -> bool {
        if self.slot_of(tool).is_some() {
            return false;
        }
        self.groups[slot.region().index()].tools.push(tool);
        true
    }

    /// Moves a registered tool to a new group and index (a final index, after removal).
    /// An out-of-range index appends it. An open tool stays open in its new region.
    pub fn move_tool(&mut self, tool: ToolWindowId, target_slot: StripeSlot, target_index: usize) -> bool {
        let Some(source) = self.slot_of(tool) else { return false };
        let from = &mut self.groups[source.region().index()];
        let Some(index) = from.tools.iter().position(|&id| id == tool) else { return false };
        if source == target_slot {
            let target = target_index.min(from.tools.len() - 1);
            if index == target {
                return false;
            }
            let item = from.tools.remove(index);
            from.tools.insert(target, item);
            return true;
        }
        from.tools.remove(index);
        let was_open = from.open == Some(tool);
        let was_last = from.last_open == Some(tool);
        if was_open {
            from.open = None;
        }
        if was_last {
            from.last_open = None;
        }
        let to = &mut self.groups[target_slot.region().index()];
        to.tools.insert(target_index.min(to.tools.len()), tool);
        if was_open {
            to.show(tool);
        } else if was_last && to.last_open.is_none() {
            to.last_open = Some(tool);
        }
        true
    }

    /// The tool currently mounted in a region, if it is expanded.
    pub const fn open_tool(&self, region: DockRegion) -> Option<ToolWindowId> {
        self.groups[region.index()].open
    }

    /// Shows a registered tool in its bound region, replacing that region's current tool.
    pub fn show(&mut self, tool: ToolWindowId) -> bool {
        let Some(slot) = self.slot_of(tool) else { return false };
        let group = &mut self.groups[slot.region().index()];
        let changed = group.open != Some(tool);
        group.show(tool);
        changed
    }

    /// Collapses a region without forgetting which tool was open.
    pub fn collapse(&mut self, region: DockRegion) -> bool {
        self.groups[region.index()].open.take().is_some()
    }

    /// Opens or collapses a registered tool using its current region.
    pub fn toggle(&mut self, tool: ToolWindowId) -> bool {
        let Some(slot) = self.slot_of(tool) else { return false };
        if self.open_tool(slot.region()) == Some(tool) { self.collapse(slot.region()) } else { self.show(tool) }
    }

    /// Applies the incoming workspace's collapse policy without changing tool order.
    pub fn switch_context(&mut self) {
        if self.switch_policy == SwitchCollapsePolicy::ReopenLastOpen {
            for group in &mut self.groups {
                if group.open.is_none() {
                    group.open = group.last_open;
                }
            }
        }
    }

    /// Fraction taken by this tool region. `Right` sizes the whole right dock;
    /// `RightBottom` divides it vertically when both right tools are open.
    pub const fn ratio(&self, region: DockRegion) -> f32 {
        self.groups[region.index()].ratio
    }

    /// Updates a tool region's split ratio. Invalid ratios leave it unchanged.
    pub fn set_ratio(&mut self, region: DockRegion, ratio: f32) -> bool {
        valid_ratio(ratio) && std::mem::replace(&mut self.groups[region.index()].ratio, ratio) != ratio
    }
}

/// An intent sent to the stripe drag reducer by a view or another input adapter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StripeDragEvent {
    /// Lift a registered tool.
    Start(ToolWindowId),
    /// Position over a group and its final insertion index, or outside every group.
    Hover(Option<(StripeSlot, usize)>),
    /// Commit the current drop target to the stripe model.
    Drop,
    /// End the drag without moving the tool.
    Cancel,
}

/// The in-progress stripe drag, kept separately from the persisted tool layout.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum StripeDragState {
    /// No tool is held.
    #[default]
    Idle,
    /// A registered tool is held and may be over a drop target.
    Dragging {
        /// The held tool.
        tool: ToolWindowId,
        /// Target group and index after removing the held tool from its old location.
        target: Option<(StripeSlot, usize)>,
    },
}

impl StripeDragState {
    /// Advances the gesture, returning whether the gesture or tool layout changed.
    pub fn step(&mut self, stripes: &mut ToolStripeModel, event: StripeDragEvent) -> bool {
        match event {
            StripeDragEvent::Start(tool) if stripes.slot_of(tool).is_some() => {
                let next = Self::Dragging { tool, target: None };
                std::mem::replace(self, next) != next
            }
            StripeDragEvent::Hover(next) => match self {
                Self::Dragging { target, .. } => std::mem::replace(target, next) != next,
                Self::Idle => false,
            },
            StripeDragEvent::Drop | StripeDragEvent::Cancel => {
                let Self::Dragging { tool, target } = std::mem::take(self) else { return false };
                if event == StripeDragEvent::Drop
                    && let Some((slot, index)) = target
                {
                    stripes.move_tool(tool, slot, index);
                }
                true
            }
            StripeDragEvent::Start(_) => false,
        }
    }
}
