use crate::editor_tabs::Preview;
use crate::{
    EditorTab, EditorTabs, IslandHeader, IslandsTheme, IslandsTransition, MainToolbar, SidebarSurface, StatusBar,
    ToolStripe,
};
use hobel::{Cx, El, Key, KeyEvent, Tx, col, row};
use hobel_kit::Kit;
use hobel_kit::shell::{
    DockContent, DockNode, DockRegion, DockTabId, DockingModel, MaximiseState, MaximiseTarget, SplitAxis, SplitPane,
    StripeDragState, ToolStripeItem, ToolWindowId,
};
use std::rc::Rc;

/// App-owned layout plus the transient drag state for an Islands shell. Persist only the model.
#[derive(Default)]
pub struct IslandsWorkspace {
    /// Kit owns all edits, split ratios, open regions and maximise snapshots.
    pub model: DockingModel,
    pub(crate) stripe: StripeDragState,
    pub(crate) preview: Option<Preview>,
}
impl IslandsWorkspace {
    /// Starts with no active gesture.
    pub fn new(model: DockingModel) -> Self {
        Self {
            model,
            ..Self::default()
        }
    }
    /// Removes a document, restoring the full layout before the structural change.
    pub fn close(&mut self, id: DockTabId) -> bool {
        if self.model.root().leaf_for_tab(id).is_none() {
            return false;
        }
        self.model.restore();
        self.model.tear_off_tab(id) && self.model.forget_detached_tab(id)
    }
    fn restore(&mut self, key: &str, tx: &mut Tx) {
        if self.model.restore()
            && let Some(target) = self.model.focused_pane()
        {
            tx.focus(pane_key(key, target), true);
        }
    }
}
pub(crate) type Access<S> = Rc<dyn Fn(&mut S) -> &mut IslandsWorkspace>;
type Close<S> = Rc<dyn Fn(&mut S, DockTabId, &mut Tx)>;
/// Desktop workbench, built over the application's Kit docking model.
pub struct IslandsShell<'a, S> {
    pub(crate) key: String,
    pub(crate) state: &'a IslandsWorkspace,
    pub(crate) access: Access<S>,
    pub(crate) close: Option<Close<S>>,
    toolbar: MainToolbar,
    status: StatusBar,
}
impl<'a, S: 'static> IslandsShell<'a, S> {
    /// Binds the shell to a unique window-local key and app state.
    pub fn new(
        key: impl Into<String>,
        state: &'a IslandsWorkspace,
        access: impl Fn(&mut S) -> &mut IslandsWorkspace + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            state,
            access: Rc::new(access),
            close: None,
            toolbar: MainToolbar::default(),
            status: StatusBar::default(),
        }
    }
    /// Supplies the caption and status content.
    pub fn chrome(mut self, toolbar: MainToolbar, status: StatusBar) -> Self {
        self.toolbar = toolbar;
        self.status = status;
        self
    }
    /// Takes over close requests, for instance to confirm unsaved edits before calling [IslandsWorkspace::close].
    pub fn on_close(mut self, close: impl Fn(&mut S, DockTabId, &mut Tx) + 'static) -> Self {
        self.close = Some(Rc::new(close));
        self
    }
    /// Renders only mounted content. F6 cycles panes, Escape restores the split layout.
    pub fn build(
        mut self,
        cx: &Cx<S>,
        theme: IslandsTheme,
        tab: impl Fn(DockTabId) -> EditorTab,
        tool: impl Fn(ToolWindowId) -> ToolStripeItem<'a>,
        content: impl Fn(DockContent) -> El,
    ) -> El {
        let theme = theme.with_context(cx);
        let m = theme.metrics();
        let key = self.key.clone();
        let access = self.access.clone();
        let toolbar = std::mem::take(&mut self.toolbar)
            .build(cx, theme)
            .key(format!("{key}-toolbar"));
        let status = std::mem::take(&mut self.status)
            .build(theme)
            .key(format!("{key}-status"));
        let view = View {
            shell: &self,
            kit: theme.kit(),
            theme,
            tab: &tab,
            tool: &tool,
            content: &content,
        };
        let mut root = col()
            .key(key.clone())
            .w_full()
            .h_full()
            .fill(theme.tokens().frame)
            .child(toolbar)
            .on_key_preview(move |s: &mut S, e: &KeyEvent, tx| {
                if e.key != Key::Function(6) || e.mods.alt || e.mods.ctrl || e.mods.logo || e.mods.cmd {
                    return false;
                }
                let model = &mut access(s).model;
                let target = if e.mods.shift {
                    model.focus_prev_pane()
                } else {
                    model.focus_next_pane()
                };
                tx.focus(pane_key(&key, target), true);
                true
            });
        let model = &self.state.model;
        let stage = match model.maximise_state() {
            MaximiseState::Normal => view.stage(),
            MaximiseState::Maximised { target, .. } => {
                let key = self.key.clone();
                let access = self.access.clone();
                root = root.on_escape(move |s: &mut S, tx| access(s).restore(&key, tx));
                match target {
                    MaximiseTarget::Leaf(id) => {
                        let Some(leaf) = model.root().find(*id) else {
                            unreachable!("Kit retains the maximised leaf")
                        };
                        view.node(leaf)
                    }
                    MaximiseTarget::Tool(id) => view.tool(*id),
                }
            }
        };
        theme.presence(root)
            .child(col().grow(1.).h(0.).min_h(0.).padding(m.gap).child(stage))
            .child(status)
    }
    pub(crate) fn toggle(&self, target: MaximiseTarget) -> impl Fn(&mut S, &mut Tx) + use<S> {
        let access = self.access.clone();
        let key = self.key.clone();
        move |s, tx| {
            let state = access(s);
            state.preview = None;
            state.stripe = StripeDragState::Idle;
            if matches!(state.model.maximise_state(), MaximiseState::Normal) {
                match target {
                    MaximiseTarget::Leaf(id) => state.model.maximise_leaf(id),
                    MaximiseTarget::Tool(id) => state.model.maximise_tool(id),
                };
                tx.focus(format!("{}-restore", pane_key(&key, target)), true);
            } else {
                state.restore(&key, tx);
            }
        }
    }
    pub(crate) fn expanded(&self) -> bool {
        matches!(self.state.model.maximise_state(), MaximiseState::Maximised { .. })
    }
}
pub(crate) fn pane_key(key: &str, target: MaximiseTarget) -> String {
    match target {
        MaximiseTarget::Leaf(id) => format!("{key}-leaf-{}", id.0),
        MaximiseTarget::Tool(id) => format!("{key}-tool-{}", id.0),
    }
}
struct View<'a, 'b, S> {
    shell: &'b IslandsShell<'a, S>,
    theme: IslandsTheme,
    kit: Kit,
    tab: &'b dyn Fn(DockTabId) -> EditorTab,
    tool: &'b dyn Fn(ToolWindowId) -> ToolStripeItem<'a>,
    content: &'b dyn Fn(DockContent) -> El,
}
impl<S: 'static> View<'_, '_, S> {
    fn stage(&self) -> El {
        let model = &self.shell.state.model;
        let stripes = model.stripes();
        let mut center = self.node(model.root());
        let open = |region| stripes.open_tool(region).map(|id| self.tool(id));
        for region in [DockRegion::Bottom, DockRegion::Left] {
            if let Some(tool) = open(region) {
                center = self.region(region, tool, center);
            }
        }
        let right = match (open(DockRegion::Right), open(DockRegion::RightBottom)) {
            (Some(a), Some(b)) => Some(self.region(DockRegion::RightBottom, b, a)),
            (a, b) => a.or(b),
        };
        if let Some(right) = right {
            center = self.region(DockRegion::Right, right, center);
        }
        row().w_full().h_full().gap(self.theme.metrics().gap).children([
            ToolStripe::Left.build(self.shell, self.theme, self.tool),
            center.w(0.).grow(1.).min_w(0.),
            ToolStripe::Right.build(self.shell, self.theme, self.tool),
        ])
    }
    fn region(&self, region: DockRegion, tool: El, other: El) -> El {
        let ratio = self.shell.state.model.stripes().ratio(region);
        let leading = region == DockRegion::Left;
        let axis = if matches!(region, DockRegion::Bottom | DockRegion::RightBottom) {
            SplitAxis::Vertical
        } else {
            SplitAxis::Horizontal
        };
        let split = if leading {
            SplitPane::new(axis, ratio, tool, other)
        } else {
            SplitPane::new(axis, 1. - ratio, other, tool)
        };
        let access = self.shell.access.clone();
        self.split(
            split.on_change(move |s: &mut S, v| {
                access(s)
                    .model
                    .stripes_mut()
                    .set_ratio(region, if leading { v } else { 1. - v });
            }),
            format!("region-{region:?}"),
        )
    }
    fn split(&self, split: SplitPane, suffix: String) -> El {
        split
            .key(format!("{}-{suffix}", self.shell.key))
            .label("Resize panes")
            .tab_stop(true)
            .min_sizes(48., 48.)
            .divider_width(self.theme.metrics().gap)
            .divider_color(self.theme.tokens().frame)
            .active_color(self.theme.tokens().border_focus)
            .build(&self.kit)
    }
    fn node(&self, node: &DockNode) -> El {
        match node {
            DockNode::Split {
                id,
                axis,
                ratio,
                first,
                second,
            } => {
                let access = self.shell.access.clone();
                let id = *id;
                self.split(
                    SplitPane::new(*axis, *ratio, self.node(first), self.node(second)).on_change(
                        move |s: &mut S, v| {
                            access(s).model.set_split_ratio(id, v);
                        },
                    ),
                    format!("split-{}", id.0),
                )
            }
            DockNode::Tabs { id, tabs, .. } => {
                let target = MaximiseTarget::Leaf(*id);
                let strip = EditorTabs {
                    leaf: *id,
                    tabs,
                    active: node.active_tab(),
                };
                let pane = self.pane(
                    target,
                    strip.build(self.shell, self.theme, self.tab),
                    DockContent::Document {
                        leaf: *id,
                        active: node.active_tab(),
                    },
                );
                strip.overlay(self.shell, self.theme, pane)
            }
        }
    }
    fn tool(&self, id: ToolWindowId) -> El {
        let shell = self.shell;
        let target = MaximiseTarget::Tool(id);
        let access = shell.access.clone();
        let key = shell.key.clone();
        let caption = IslandHeader {
            title: (self.tool)(id).title.into_owned(),
            badge: None,
            maximised: shell.expanded(),
        };
        let header = caption.build(
            self.theme,
            &pane_key(&key, target),
            shell.toggle(target),
            move |s: &mut S, tx| {
                let model = &mut access(s).model;
                model.restore();
                if let Some(slot) = model.stripes().slot_of(id) {
                    model.stripes_mut().collapse(slot.region());
                }
                tx.focus(format!("{key}-stripe-item-{}", id.0), true);
            },
        );
        self.pane(target, header, DockContent::Tool(id))
    }
    fn pane(&self, target: MaximiseTarget, header: El, content: DockContent) -> El {
        let access = self.shell.access.clone();
        let t = self.theme.tokens();
        let flat = matches!(target,MaximiseTarget::Tool(id) if self.shell.state.model.stripes().slot_of(id).is_some_and(|slot|slot.region()!=DockRegion::Bottom))
            && self.theme.sidebar_surface == SidebarSurface::OnFrame;
        let radius = if flat { 0. } else { self.theme.metrics().island_radius };
        let key = pane_key(&self.shell.key, target);
        col()
            .matched(key.clone())
            .matched_crop()
            .key(key)
            .w_full()
            .h_full()
            .min_w(0.)
            .min_h(0.)
            .radius(radius)
            .clip_soft(radius)
            .fill(if flat { t.frame } else { t.island })
            .motion(self.theme.spring(IslandsTransition::SplitReflow))
            .focusable(true)
            .tab_index(-1)
            .role("region")
            .label(if matches!(target, MaximiseTarget::Tool(_)) {
                "Tool window"
            } else {
                "Editor"
            })
            .focus_ring(1., -1., t.border_focus)
            .on_focus_within_change(move |s: &mut S, on, tx| {
                if !on || !access(s).model.focus_pane(target) {
                    tx.live_only();
                }
            })
            .child(header)
            .child(
                col()
                    .grow(1.)
                    .min_h(0.)
                    .min_w(0.)
                    .clip_soft(0.)
                    .child((self.content)(content)),
            )
    }
}
