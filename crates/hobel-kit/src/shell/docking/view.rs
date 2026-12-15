use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use hobel::{El, Icon, Key, KeyEvent, Picked, Tx, col, el, row, text};

use super::{
    DockNode, DockNodeId, DockRegion, DockTabId, DockingModel, DropZone, MaximiseState, MaximiseTarget,
    StripeDragState, StripeSlot, ToolWindowId,
};
use crate::shell::{
    SplitAxis, SplitPane, TabDragMode, TabDragPhase, TabDragState, TabItem, TabOrientation, TabStrip, TabTearOut,
    TearOutSpec,
};
use crate::{Button, ButtonVariant, Kit};

/// A pane to render in a [`DockWorkspace`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DockContent {
    /// The active document, or an empty central leaf if there is no tab.
    Document {
        /// Identity of the leaf containing the document.
        leaf: DockNodeId,
        /// The selected document.
        active: Option<DockTabId>,
    },
    /// The active tool in a region, or its maximised version.
    Tool(ToolWindowId),
}

/// A tool's accessible name and stripe icon, supplied by the app.
#[derive(Clone, Debug)]
pub struct ToolStripeItem<'a> {
    /// Accessible name of the tool and the title shown in its pane header.
    pub title: Cow<'a, str>,
    /// The icon displayed in the tool stripe.
    pub icon: &'static Icon,
}

impl<'a> ToolStripeItem<'a> {
    /// Describes a tool window with its name and icon.
    pub fn new(title: impl Into<Cow<'a, str>>, icon: &'static Icon) -> Self {
        Self { title: title.into(), icon }
    }
}

/// Localizable labels for workspace actions.
#[derive(Clone, Copy, Debug)]
pub struct DockWorkspaceWords<'a> {
    /// Label of the action that expands a pane to fill the stage.
    pub maximise: &'a str,
    /// Label of the action that restores the normal workstation layout.
    pub restore: &'a str,
}

impl Default for DockWorkspaceWords<'_> {
    fn default() -> Self {
        Self { maximise: "Maximise", restore: "Restore" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DropPreview {
    source: DockNodeId,
    target: DockNodeId,
    zone: DropZone,
    size: [f32; 2],
}

/// A workspace's docking model and its transient input state. Persist only the model.
#[derive(Default)]
pub struct DockWorkspaceState {
    model: DockingModel,
    tab_drags: HashMap<DockNodeId, TabDragState>,
    preview: Option<DropPreview>,
    pub(super) stripe_drag: StripeDragState,
}

impl DockWorkspaceState {
    /// Wraps a layout in fresh workspace input state.
    pub fn new(model: DockingModel) -> Self {
        Self { model, ..Self::default() }
    }

    /// Reads the dock arrangement.
    pub const fn model(&self) -> &DockingModel {
        &self.model
    }

    /// Edits the dock arrangement. To replace the whole layout, use [`Self::replace_layout`].
    pub fn model_mut(&mut self) -> &mut DockingModel {
        &mut self.model
    }

    /// Installs a different layout, discarding any gesture in the old one.
    pub fn replace_layout(&mut self, model: DockingModel) {
        *self = Self::new(model);
    }

    fn cancel_gestures(&mut self) {
        self.tab_drags.clear();
        self.preview = None;
        self.stripe_drag = StripeDragState::Idle;
    }

    fn preview_for(&self, leaf: DockNodeId) -> Option<DropPreview> {
        self.preview.filter(|p| {
            p.target == leaf
                && self
                    .tab_drags
                    .get(&p.source)
                    .is_some_and(|drag| matches!(drag.phase(), TabDragPhase::Dragging(TabDragMode::TearOut { .. })))
        })
    }
}

pub(super) type WorkspaceAccess<S> = Rc<dyn for<'s> Fn(&'s mut S) -> &'s mut DockWorkspaceState>;
type Detach<S> = Rc<dyn Fn(&mut S, DockTabId, TabTearOut, &mut Tx)>;

/// Renders an app-owned docking workspace using [`SplitPane`] and [`TabStrip`].
///
/// With focus in the workspace, `F6` and `Shift+F6` cycle the mounted panes. The maximised
/// stage restores on `Escape` or the Restore control. To tear a tab off from its strip, drag
/// it across the strip before moving it to a destination leaf or outside the workspace.
///
/// The app supplies title, icon and content builders and owns any detached-tab host.
/// Use a unique `key` for each workspace mounted in the same window.
pub struct DockWorkspace<'a, S> {
    key: String,
    state: &'a DockWorkspaceState,
    access: WorkspaceAccess<S>,
    words: DockWorkspaceWords<'a>,
    detach: Option<Detach<S>>,
}

impl<'a, S: 'static> DockWorkspace<'a, S> {
    /// Creates a workspace and binds its input handlers to app state.
    pub fn new(
        key: impl Into<String>,
        state: &'a DockWorkspaceState,
        access: impl for<'s> Fn(&'s mut S) -> &'s mut DockWorkspaceState + 'static,
    ) -> Self {
        Self { key: key.into(), state, access: Rc::new(access), words: DockWorkspaceWords::default(), detach: None }
    }

    /// Overrides the header action labels.
    pub fn words(mut self, words: DockWorkspaceWords<'a>) -> Self {
        self.words = words;
        self
    }

    /// Accepts drops outside the workspace and lets the app host the detached document.
    /// Without a callback, outside drops leave the tab docked.
    pub fn on_tear_off(mut self, detach: impl Fn(&mut S, DockTabId, TabTearOut, &mut Tx) + 'static) -> Self {
        self.detach = Some(Rc::new(detach));
        self
    }

    /// Builds the workspace. The content callback runs only for mounted panes.
    pub fn build(
        self,
        k: &Kit,
        title: impl Fn(DockTabId) -> Cow<'a, str>,
        tool: impl Fn(ToolWindowId) -> ToolStripeItem<'a>,
        content: impl Fn(DockContent) -> El,
    ) -> El {
        let mut render = Renderer {
            k,
            workspace: &self,
            tab_title: &title,
            tool_item: &tool,
            content: &content,
            overlays: Vec::new(),
        };
        let maximised = match self.state.model.maximise_state() {
            MaximiseState::Maximised { target, .. } => Some(*target),
            MaximiseState::Normal => None,
        };
        let stage = match maximised {
            Some(MaximiseTarget::Leaf(id)) => {
                self.state.model.root().find(id).map_or_else(el, |leaf| render.node(leaf, true))
            }
            Some(MaximiseTarget::Tool(id)) => render.tool(id, true),
            None => render.normal_stage(),
        };
        let key = self.key.clone();
        let access = Rc::clone(&self.access);
        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .on_key_preview(move |s: &mut S, event: &KeyEvent, tx: &mut Tx| {
                if event.key != Key::Function(6)
                    || event.mods.cmd
                    || event.mods.ctrl
                    || event.mods.logo
                    || event.mods.alt
                {
                    return false;
                }
                let model = &mut access(s).model;
                let next = if event.mods.shift { model.focus_prev_pane() } else { model.focus_next_pane() };
                tx.focus(pane_key(&key, next), true);
                true
            })
            .child(stage.grow(1.0).min_w(0.0).min_h(0.0));
        if maximised.is_some() {
            let access = Rc::clone(&self.access);
            let key = self.key.clone();
            root = root.on_escape(move |s: &mut S, tx| restore(access(s), &key, tx));
        }
        crate::root(root, render.overlays)
    }
}

struct Renderer<'a, 'v, S> {
    k: &'v Kit,
    workspace: &'v DockWorkspace<'a, S>,
    tab_title: &'v dyn Fn(DockTabId) -> Cow<'a, str>,
    tool_item: &'v dyn Fn(ToolWindowId) -> ToolStripeItem<'a>,
    content: &'v dyn Fn(DockContent) -> El,
    overlays: Vec<El>,
}

impl<S: 'static> Renderer<'_, '_, S> {
    fn normal_stage(&mut self) -> El {
        let model = &self.workspace.state.model;
        let stripes = model.stripes();
        let mut center = self.node(model.root(), false);
        if let Some(id) = stripes.open_tool(DockRegion::Bottom) {
            center = self.region_split(DockRegion::Bottom, SplitAxis::Vertical, false, self.tool(id, false), center);
        }
        if let Some(id) = stripes.open_tool(DockRegion::Left) {
            center = self.region_split(DockRegion::Left, SplitAxis::Horizontal, true, self.tool(id, false), center);
        }
        let upper = stripes.open_tool(DockRegion::Right).map(|id| self.tool(id, false));
        let lower = stripes.open_tool(DockRegion::RightBottom).map(|id| self.tool(id, false));
        let right = match (upper, lower) {
            (Some(upper), Some(lower)) => {
                Some(self.region_split(DockRegion::RightBottom, SplitAxis::Vertical, false, lower, upper))
            }
            (upper, lower) => upper.or(lower),
        };
        if let Some(right) = right {
            center = self.region_split(DockRegion::Right, SplitAxis::Horizontal, false, right, center);
        }
        let left_rail = self.rail([StripeSlot::LeftTop, StripeSlot::LeftBottom]);
        let right_rail = self.rail([StripeSlot::RightTop, StripeSlot::RightBottom]);
        row().w_full().h_full().min_w(0.0).min_h(0.0).children([left_rail, center.grow(1.0), right_rail])
    }

    fn rail(&self, slots: [StripeSlot; 2]) -> El {
        super::stripe_view::rail(
            self.k,
            &self.workspace.key,
            self.workspace.state,
            &self.workspace.access,
            self.tool_item,
            slots,
        )
    }

    fn region_split(&self, region: DockRegion, axis: SplitAxis, tool_first: bool, tool: El, rest: El) -> El {
        let share = self.workspace.state.model.stripes().ratio(region);
        let (ratio, first, second) = if tool_first { (share, tool, rest) } else { (1.0 - share, rest, tool) };
        let access = Rc::clone(&self.workspace.access);
        SplitPane::new(axis, ratio, first, second)
            .key(format!("{}-region-{}", self.workspace.key, region.index()))
            .min_sizes(1.0, 1.0)
            .tab_stop(true)
            .on_change(move |s: &mut S, ratio| {
                access(s).model.stripes_mut().set_ratio(region, if tool_first { ratio } else { 1.0 - ratio });
            })
            .build(self.k)
    }

    fn node(&mut self, node: &DockNode, maximised: bool) -> El {
        match node {
            DockNode::Split { id, axis, ratio, first, second } => {
                let id = *id;
                let access = Rc::clone(&self.workspace.access);
                SplitPane::new(*axis, *ratio, self.node(first, false), self.node(second, false))
                    .key(format!("{}-split-{}", self.workspace.key, id.0))
                    .min_sizes(1.0, 1.0)
                    .tab_stop(true)
                    .on_change(move |s: &mut S, ratio| {
                        access(s).model.set_split_ratio(id, ratio);
                    })
                    .build(self.k)
            }
            DockNode::Tabs { id, tabs, .. } => self.leaf(*id, tabs, node.active_tab(), maximised),
        }
    }

    fn pane(&self, target: MaximiseTarget) -> El {
        let access = Rc::clone(&self.workspace.access);
        col()
            .key(pane_key(&self.workspace.key, target))
            .w_full()
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .clip_soft(0.0)
            .focusable(true)
            .tab_index(-1)
            .focus_ring(1.0, -1.0, self.k.c.border_focus)
            .on_focus_within_change(move |s: &mut S, within, tx: &mut Tx| {
                if !within || !access(s).model.focus_pane(target) {
                    tx.live_only();
                }
            })
    }

    fn action(&self, target: MaximiseTarget, maximised: bool) -> El {
        let access = Rc::clone(&self.workspace.access);
        let key = self.workspace.key.clone();
        let (label, suffix) = if maximised {
            (self.workspace.words.restore, "restore")
        } else {
            (self.workspace.words.maximise, "maximise")
        };
        Button::new(label)
            .variant(ButtonVariant::Ghost)
            .on_press_tx(move |s: &mut S, tx| {
                let state = access(s);
                if maximised {
                    restore(state, &key, tx);
                } else {
                    match target {
                        MaximiseTarget::Leaf(id) => state.model.maximise_leaf(id),
                        MaximiseTarget::Tool(id) => state.model.maximise_tool(id),
                    };
                    state.cancel_gestures();
                    tx.focus(format!("{}-restore", pane_key(&key, target)), true);
                }
            })
            .build(self.k)
            .key(format!("{}-{suffix}", pane_key(&self.workspace.key, target)))
    }

    fn tool(&self, id: ToolWindowId, maximised: bool) -> El {
        let target = MaximiseTarget::Tool(id);
        let name = (self.tool_item)(id).title;
        let header = row()
            .w_full()
            .min_w(0.0)
            .center_y()
            .fill(self.k.c.bg_deep)
            .child(
                text(name)
                    .font(self.k.ty.ui_medium)
                    .color(self.k.c.text_strong)
                    .px(8.0)
                    .truncate()
                    .min_w(0.0)
                    .grow(1.0),
            )
            .child(self.action(target, maximised));
        self.pane(target).children([header, content_box((self.content)(DockContent::Tool(id)))])
    }

    fn leaf(&mut self, id: DockNodeId, tabs: &[DockTabId], active: Option<DockTabId>, maximised: bool) -> El {
        let workspace = self.workspace;
        let target = MaximiseTarget::Leaf(id);
        let drag = workspace.state.tab_drags.get(&id);
        let tab_strip_key = format!("{}-tabs-{}", workspace.key, id.0);
        let active_text = active.map(|tab| tab.0.to_string());
        let access = Rc::clone(&workspace.access);
        let mut strip = TabStrip::new(tab_strip_key.clone(), TabOrientation::Horizontal)
            .tabs(tabs.iter().map(|tab| TabItem::new(tab.0.to_string(), (self.tab_title)(*tab)).closable(false)))
            .active(active_text.as_deref())
            .viewport_width(hobel::memo::layout_size(&tab_strip_key).map(|size| size[0]))
            .on_select(move |s: &mut S, tab, tx| {
                if let Ok(raw) = tab.parse()
                    && access(s).model.activate_tab(DockTabId(raw))
                {
                    return;
                }
                tx.live_only();
            });
        let idle = TabDragState::default();
        if !maximised {
            let access = Rc::clone(&workspace.access);
            let reorder = Rc::clone(&workspace.access);
            let hover = Rc::clone(&workspace.access);
            let drop = Rc::clone(&workspace.access);
            let hover_key = workspace.key.clone();
            let drop_key = workspace.key.clone();
            let detach = workspace.detach.clone();
            strip = strip
                .drag_state(drag.unwrap_or(&idle), move |s| access(s).tab_drags.entry(id).or_default())
                .tear_out(Some(TearOutSpec { lone: true, ..TearOutSpec::default() }))
                .on_reorder(move |s: &mut S, event, tx| {
                    if let Ok(raw) = event.id.parse()
                        && reorder(s).model.reorder_tab(id, DockTabId(raw), event.to)
                    {
                        return;
                    }
                    tx.live_only();
                })
                .on_tear_move(move |s: &mut S, event, tx| {
                    if !event.torn {
                        hover(s).preview = None;
                        return;
                    }
                    let Ok(raw) = event.id.parse() else { return };
                    let [x, y] = event.window_point;
                    let access = Rc::clone(&hover);
                    let prefix = leaf_prefix(&hover_key);
                    tx.elements_at_in(hover_key.clone(), x, y, move |s: &mut S, picked, tx| {
                        let state = access(s);
                        let next = hit_leaf(&picked, &prefix, [x, y])
                            .filter(|&(target, zone, _)| state.model.can_dock(DockTabId(raw), Some(id), target, zone));
                        let next = next.map(|(target, zone, size)| DropPreview { source: id, target, zone, size });
                        if std::mem::replace(&mut state.preview, next) != next {
                            tx.instant();
                        }
                    });
                })
                .on_tear_out(move |s: &mut S, event, tx| {
                    let Ok(raw) = event.id.parse() else { return };
                    drop(s).preview = None;
                    let Some([x, y]) = event.window_point else { return };
                    let tab = DockTabId(raw);
                    let access = Rc::clone(&drop);
                    let detach = detach.clone();
                    let prefix = leaf_prefix(&drop_key);
                    let key = drop_key.clone();
                    tx.elements_at_in(drop_key.clone(), x, y, move |s: &mut S, picked, tx| {
                        let state = access(s);
                        if let Some((target, zone, _)) = hit_leaf(&picked, &prefix, [x, y]) {
                            if state.model.dock_tab(tab, target, zone) {
                                state.tab_drags.retain(|&leaf, _| state.model.root.find(leaf).is_some());
                                if let Some(pane) = state.model.focused_pane() {
                                    tx.focus(pane_key(&key, pane), false);
                                }
                            }
                        } else if let Some(detach) = detach.filter(|_| picked.is_empty())
                            && state.model.tear_off_tab(tab)
                        {
                            state.tab_drags.retain(|&leaf, _| state.model.root.find(leaf).is_some());
                            detach(s, tab, event, tx);
                        }
                    });
                });
        }
        let header = row()
            .w_full()
            .min_w(0.0)
            .center_y()
            .fill(self.k.c.bg_deep)
            .child(strip.build_layered(self.k, &mut self.overlays).grow(1.0).min_w(0.0))
            .child(self.action(target, maximised));
        let mut pane = self
            .pane(target)
            .children([header, content_box((self.content)(DockContent::Document { leaf: id, active }))]);
        if !maximised && let Some(preview) = workspace.state.preview_for(id) {
            let [x, y, w, h] = preview.zone.preview_rect([0.0, 0.0, preview.size[0], preview.size[1]]);
            pane = pane.child(
                el().key(format!("{}-drop-preview", workspace.key))
                    .pin(Some(x), Some(y), None, None)
                    .size(w, h)
                    .fill(self.k.alpha(self.k.c.border_focus, 0.20))
                    .border(1.0, self.k.c.border_focus)
                    .inert(),
            );
        }
        pane
    }
}

fn content_box(content: El) -> El {
    col().w_full().grow(1.0).min_w(0.0).min_h(0.0).clip_soft(0.0).child(content)
}

fn restore(state: &mut DockWorkspaceState, key: &str, tx: &mut Tx) {
    if state.model.restore() {
        state.cancel_gestures();
        if let Some(pane) = state.model.focused_pane() {
            tx.focus(pane_key(key, pane), true);
        }
    }
}

fn leaf_prefix(workspace: &str) -> String {
    format!("{workspace}-leaf-")
}

pub(super) fn pane_key(workspace: &str, pane: MaximiseTarget) -> String {
    match pane {
        MaximiseTarget::Leaf(id) => format!("{workspace}-leaf-{}", id.0),
        MaximiseTarget::Tool(id) => format!("{workspace}-tool-{}", id.0),
    }
}

fn hit_leaf(picked: &[Picked], prefix: &str, point: [f32; 2]) -> Option<(DockNodeId, DropZone, [f32; 2])> {
    picked.iter().find_map(|hit| {
        let id = DockNodeId(hit.key()?.strip_prefix(prefix)?.parse().ok()?);
        let rect = hit.rect();
        Some((id, DropZone::hit_test(rect, point)?, [rect[2], rect[3]]))
    })
}
