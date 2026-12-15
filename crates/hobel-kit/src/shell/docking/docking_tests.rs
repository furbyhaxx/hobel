#![allow(clippy::unwrap_used)]

use std::borrow::Cow;
use std::time::Duration;

use hobel::test::TestApp;
use hobel::{Cx, El, Key, Mods, text};

use super::*;
use crate::Kit;
use crate::shell::{SIDEBAR, SplitAxis};

const FIRST: DockNodeId = DockNodeId(10);
const SECOND: DockNodeId = DockNodeId(20);
const DIVIDER: DockNodeId = DockNodeId(30);
const SEARCH: ToolWindowId = ToolWindowId(1);
const OUTPUT: ToolWindowId = ToolWindowId(2);
const HISTORY: ToolWindowId = ToolWindowId(3);
const DETAIL: ToolWindowId = ToolWindowId(4);

fn leaf(id: DockNodeId, tabs: &[u64], active: usize) -> DockNode {
    DockNode::Tabs { id, tabs: tabs.iter().copied().map(DockTabId).collect(), active }
}

fn split(first: DockNode, second: DockNode) -> DockNode {
    DockNode::Split {
        id: DIVIDER,
        axis: SplitAxis::Horizontal,
        ratio: 0.417,
        first: Box::new(first),
        second: Box::new(second),
    }
}

fn fixture() -> DockingModel {
    let mut stripes = ToolStripeModel::default();
    for (slot, tool) in StripeSlot::ALL.into_iter().zip([SEARCH, OUTPUT, HISTORY, DETAIL]) {
        assert!(stripes.register(tool, slot));
    }
    stripes.show(SEARCH);
    stripes.show(OUTPUT);
    stripes.collapse(DockRegion::Bottom);
    stripes.show(HISTORY);
    stripes.show(DETAIL);
    stripes.set_ratio(DockRegion::RightBottom, 0.381);
    DockingModel::new(split(leaf(FIRST, &[1, 2], 1), leaf(SECOND, &[3], 0)), stripes).unwrap()
}

#[test]
fn docking_tool_icons_move_across_all_groups_and_reorder_in_place() {
    let mut model = fixture();
    let tools = model.stripes_mut();
    let mut drag = StripeDragState::default();
    assert!(drag.step(tools, StripeDragEvent::Start(SEARCH)));
    drag.step(tools, StripeDragEvent::Hover(Some((StripeSlot::RightTop, 0))));
    drag.step(tools, StripeDragEvent::Cancel);
    assert_eq!(tools.tools(StripeSlot::LeftTop), &[SEARCH]);
    for (slot, existing) in
        [(StripeSlot::LeftBottom, OUTPUT), (StripeSlot::RightTop, HISTORY), (StripeSlot::RightBottom, DETAIL)]
    {
        drag.step(tools, StripeDragEvent::Start(SEARCH));
        drag.step(tools, StripeDragEvent::Hover(Some((slot, 0))));
        drag.step(tools, StripeDragEvent::Drop);
        assert_eq!(tools.tools(slot), &[SEARCH, existing]);
        assert_eq!(tools.open_tool(slot.region()), Some(SEARCH));
        drag.step(tools, StripeDragEvent::Start(SEARCH));
        drag.step(tools, StripeDragEvent::Hover(Some((slot, 1))));
        drag.step(tools, StripeDragEvent::Drop);
        assert_eq!(tools.tools(slot), &[existing, SEARCH]);
    }
    drag.step(tools, StripeDragEvent::Start(SEARCH));
    drag.step(tools, StripeDragEvent::Hover(Some((StripeSlot::LeftTop, 0))));
    drag.step(tools, StripeDragEvent::Drop);
    assert_eq!(tools.tools(StripeSlot::LeftTop), &[SEARCH]);
    assert_eq!(tools.open_tool(DockRegion::RightBottom), None);
    assert!(!tools.register(SEARCH, StripeSlot::RightTop));
    assert_eq!(tools.stripe_width(), 48.0);
    tools.stripe_labels = true;
    assert_eq!(tools.stripe_width(), 80.0);
}

#[test]
fn docking_context_policy_reopens_only_remembered_tools() {
    let mut model = fixture();
    let stripes = model.stripes_mut();
    stripes.collapse(DockRegion::Left);
    stripes.switch_context();
    assert_eq!(stripes.open_tool(DockRegion::Left), None);
    assert_eq!(stripes.open_tool(DockRegion::Bottom), None);
    stripes.switch_policy = SwitchCollapsePolicy::ReopenLastOpen;
    stripes.switch_context();
    assert_eq!(stripes.open_tool(DockRegion::Left), Some(SEARCH));
    assert_eq!(stripes.open_tool(DockRegion::Bottom), Some(OUTPUT));
    assert_eq!(stripes.open_tool(DockRegion::Right), Some(HISTORY));
}

#[test]
fn docking_five_zones_insert_in_reading_order_and_prune_vacated_leaves() {
    let bounds = [20.0, 40.0, 400.0, 200.0];
    for (point, zone, rect, axis_side) in [
        ([40.0, 140.0], DropZone::Left, [20.0, 40.0, 200.0, 200.0], Some((SplitAxis::Horizontal, true))),
        ([400.0, 140.0], DropZone::Right, [220.0, 40.0, 200.0, 200.0], Some((SplitAxis::Horizontal, false))),
        ([220.0, 50.0], DropZone::Top, [20.0, 40.0, 400.0, 100.0], Some((SplitAxis::Vertical, true))),
        ([220.0, 230.0], DropZone::Bottom, [20.0, 140.0, 400.0, 100.0], Some((SplitAxis::Vertical, false))),
        ([220.0, 140.0], DropZone::Center, [120.0, 90.0, 200.0, 100.0], None),
    ] {
        assert_eq!(DropZone::hit_test(bounds, point), Some(zone));
        assert_eq!(zone.preview_rect(bounds), rect);
        let mut model = fixture();
        assert!(model.dock_tab(DockTabId(3), FIRST, zone));
        assert!(model.root().find(SECOND).is_none());
        if let Some((axis, moved_first)) = axis_side {
            let DockNode::Split { axis: actual, ratio, first, second, .. } = model.root() else {
                panic!("expected split for {zone:?}")
            };
            assert_eq!((*actual, *ratio), (axis, 0.5));
            let (moved, original) = if moved_first { (first, second) } else { (second, first) };
            assert_eq!(moved.active_tab(), Some(DockTabId(3)));
            assert_eq!(original.id(), FIRST);
            assert_eq!(original.active_tab(), Some(DockTabId(2)));
        } else {
            assert_eq!(model.root(), &leaf(FIRST, &[1, 2, 3], 2));
        }
    }
    assert_eq!(DropZone::hit_test(bounds, [45.0, 41.0]), Some(DropZone::Top));
    assert_eq!(DropZone::hit_test(bounds, [f32::NAN, 50.0]), None);
    assert_eq!(DropZone::hit_test(bounds, [420.0, 240.0]), None);
}

#[test]
fn docking_tear_off_redock_and_empty_center_preserve_tab_identity() {
    let mut model = fixture();
    assert!(!model.dock_tab(DockTabId(3), SECOND, DropZone::Top));
    assert!(model.tear_off_tab(DockTabId(2)));
    assert_eq!(model.root().find(FIRST).unwrap().active_tab(), Some(DockTabId(1)));
    assert!(model.tear_off_tab(DockTabId(1)));
    assert!(model.tear_off_tab(DockTabId(3)));
    assert_eq!(model.root(), &leaf(SECOND, &[], 0));
    assert!(!model.open_tab(DockTabId(2), SECOND));
    assert!(!model.redock_tab(DockTabId(2), FIRST, DropZone::Center));
    assert!(model.redock_tab(DockTabId(2), SECOND, DropZone::Bottom));
    assert_eq!(model.root(), &leaf(SECOND, &[2], 0));
    assert_eq!(model.detached_tabs(), &[DockTabId(1), DockTabId(3)]);
}

#[test]
fn docking_model_cycles_only_open_panes_and_wraps_in_reverse() {
    let mut model = fixture();
    let order = [
        MaximiseTarget::Tool(SEARCH),
        MaximiseTarget::Leaf(FIRST),
        MaximiseTarget::Leaf(SECOND),
        MaximiseTarget::Tool(HISTORY),
        MaximiseTarget::Tool(DETAIL),
    ];
    for pane in order.into_iter().chain([order[0]]) {
        assert_eq!(model.focus_next_pane(), pane);
    }
    for pane in order.into_iter().rev() {
        assert_eq!(model.focus_prev_pane(), pane);
    }
    model.stripes_mut().collapse(DockRegion::Left);
    assert_eq!(model.focused_pane(), None);
    assert_eq!(model.focus_next_pane(), MaximiseTarget::Leaf(FIRST));
    model.maximise_tool(OUTPUT);
    assert_eq!(model.focus_next_pane(), MaximiseTarget::Tool(OUTPUT));
}

#[test]
fn docking_maximise_switch_and_restore_are_lossless_and_factory_resets() {
    let mut model = fixture();
    model.focus_pane(MaximiseTarget::Leaf(SECOND));
    let original = model.clone();
    assert!(!model.maximise_leaf(DIVIDER));
    assert!(model.maximise_leaf(FIRST));
    assert!(model.activate_tab(DockTabId(1)));
    model.set_split_ratio(DIVIDER, 0.83);
    assert!(model.maximise_tool(OUTPUT));
    model.stripes_mut().show(OUTPUT);
    model.stripes_mut().collapse(DockRegion::Left);
    model.stripes_mut().set_ratio(DockRegion::RightBottom, 0.72);
    assert!(model.restore());
    assert_eq!(model, original);
    assert!(!model.restore());
    assert!(model.maximise_leaf(SECOND));
    model.reset_to_defaults(DockingModel::default);
    assert_eq!(model, DockingModel::default());
}

#[test]
fn docking_codec_round_trips_even_with_a_restore_snapshot() {
    let mut model = fixture();
    model.stripes_mut().stripe_labels = true;
    model.stripes_mut().switch_policy = SwitchCollapsePolicy::ReopenLastOpen;
    model.tear_off_tab(DockTabId(2));
    model.focus_pane(MaximiseTarget::Tool(SEARCH));
    let initial = model.clone();
    assert!(model.maximise_tool(DETAIL));
    model.stripes_mut().move_tool(DETAIL, StripeSlot::LeftBottom, 1);
    let layout = model.encode_layout();
    let mut decoded = DockingModel::decode_layout(&layout).unwrap();
    assert_eq!(decoded, model);
    assert_eq!(decoded.encode_layout(), layout);
    assert!(decoded.restore());
    assert_eq!(decoded, initial);
}

#[test]
fn docking_codec_rejects_truncated_overdeep_and_inconsistent_values() {
    let valid = fixture().encode_layout();
    for (index, _) in valid.match_indices(' ') {
        assert!(DockingModel::decode_layout(&valid[..index]).is_err());
    }
    assert!(DockingModel::decode_layout(&format!("{valid} garbage")).is_err());
    assert_eq!(DockingModel::decode_layout("dock2"), Err(DockCodecError::UnsupportedVersion));
    assert_eq!(
        DockingModel::decode_layout(&format!("dock1{}", " h 0 3f000000".repeat(5000))),
        Err(DockCodecError::InvalidTree(DockLayoutError::TooDeep))
    );
    assert_eq!(
        DockingModel::decode_layout(&valid.replacen(" t 20 0 3 .", " t 20 9 3 .", 1)),
        Err(DockCodecError::InvalidTree(DockLayoutError::InvalidActive(SECOND)))
    );
    assert_eq!(
        DockingModel::decode_layout(&valid.replacen(" t 20 0 3 .", " t 20 0 1 .", 1)),
        Err(DockCodecError::InvalidTree(DockLayoutError::DuplicateTab(DockTabId(1))))
    );
    assert_eq!(
        DockingModel::decode_layout(&valid.replacen(" 3e800000 1 1 1 .", " 3e800000 9 9 1 .", 1)),
        Err(DockCodecError::InvalidReference)
    );
}

#[derive(Default)]
struct App {
    workspace: DockWorkspaceState,
    torn: Option<DockTabId>,
}

fn workspace(app: &App, cx: &mut Cx<App>) -> El {
    let kit = Kit::for_cx(cx.system_dark(), cx);
    DockWorkspace::new("dock", &app.workspace, |app: &mut App| &mut app.workspace)
        .on_tear_off(|app, tab, _, _| app.torn = Some(tab))
        .build(
            &kit,
            |tab| Cow::Owned(format!("Document {}", tab.0)),
            |tool| ToolStripeItem::new(format!("Tool {}", tool.0), &SIDEBAR),
            |content| match content {
                DockContent::Document { active, .. } => {
                    text(format!("Page {}", active.map_or(0, |tab| tab.0))).color(kit.c.text_strong)
                }
                DockContent::Tool(tool) => text(format!("Panel {}", tool.0)).color(kit.c.text_strong),
            },
        )
}

fn test_app() -> TestApp<App> {
    let mut app =
        TestApp::new((1000.0, 640.0), App { workspace: DockWorkspaceState::new(fixture()), torn: None }, workspace);
    app.pump_and_settle(Duration::from_secs(1)).unwrap();
    app
}

fn center(rect: [f32; 4]) -> (f32, f32) {
    (rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5)
}

#[test]
fn docking_view_maximises_tools_and_leaves_restores_and_sleeps_at_idle() {
    let mut app = test_app();
    let initial = app.state().workspace.model().clone();
    let stage = app.key("dock").rect;
    let before = app.key("dock-leaf-10").rect;
    assert!(before[2] < stage[2]);
    assert!(app.key("dock-tool-4").rect[1] > app.key("dock-tool-3").rect[1]);
    app.tap_key("dock-leaf-10-maximise");
    assert_eq!(app.key("dock-leaf-10").rect, stage);
    assert!(app.find_key("dock-tool-3").is_none());
    app.press_back();
    assert_eq!(app.key("dock-leaf-10").rect, before);
    app.tap_key("dock-tool-4-maximise");
    assert_eq!(app.key("dock-tool-4").rect, stage);
    assert!(app.find_key("dock-leaf-10").is_none());
    app.tap_key("dock-tool-4-restore");
    assert_eq!(app.state().workspace.model().root(), initial.root());
    assert_eq!(app.state().workspace.model().stripes(), initial.stripes());
    assert!(app.find_text("Page 2").is_some());
    app.pump_and_settle(Duration::from_secs(1)).unwrap();
    let (width, height, _) = app.render_rgba().unwrap();
    assert_eq!((width, height), (2000, 1280));
    assert_eq!((0..60).filter(|_| app.tick()).count(), 0);
    assert!(app.runtime().wake_deadline().is_none());
}

#[test]
fn docking_view_moves_tabs_with_preview_and_cycles_panes_with_keys() {
    let mut app = test_app();
    let tab = center(app.key("t-2").rect);
    let second = center(app.key("dock-leaf-20").rect);
    app.runtime_mut().pointer_down(tab.0, tab.1);
    app.tick();
    app.runtime_mut().pointer_move(second.0, second.1);
    app.tick();
    assert!(app.find_key("dock-drop-preview").is_some());
    app.runtime_mut().pointer_up(second.0, second.1);
    app.tick();
    assert!(app.find_key("dock-drop-preview").is_none());
    assert_eq!(app.state().workspace.model().root().find(SECOND).unwrap().active_tab(), Some(DockTabId(2)));
    app.press_key(Key::Function(6));
    assert_eq!(app.state().workspace.model().focused_pane(), Some(MaximiseTarget::Tool(HISTORY)));
    app.press_key_with_mods(Key::Function(6), Mods { shift: true, ..Mods::default() });
    assert_eq!(app.state().workspace.model().focused_pane(), Some(MaximiseTarget::Leaf(SECOND)));
    let moved_tab = center(app.key("t-2").rect);
    app.drag(moved_tab, (moved_tab.0, 680.0), 8);
    assert_eq!(app.state().torn, Some(DockTabId(2)));
    assert_eq!(app.state().workspace.model().detached_tabs(), &[DockTabId(2)]);
    assert_eq!(app.state().workspace.model().root().find(SECOND).unwrap().active_tab(), Some(DockTabId(3)));
}

#[test]
fn docking_view_drops_tool_icons_into_empty_opposite_groups() {
    let mut app = test_app();
    let source = center(app.key("dock-stripe-item-1").rect);
    let bottom = center(app.key("dock-stripe-group-3").rect);
    app.drag(source, bottom, 8);
    let stripes = app.state().workspace.model().stripes();
    assert_eq!(stripes.tools(StripeSlot::RightBottom), &[SEARCH, DETAIL]);
    assert_eq!(stripes.open_tool(DockRegion::Left), None);
    assert_eq!(stripes.open_tool(DockRegion::RightBottom), Some(SEARCH));
    let source = center(app.key("dock-stripe-item-1").rect);
    let empty = center(app.key("dock-stripe-group-0").rect);
    app.drag(source, empty, 8);
    assert_eq!(app.state().workspace.model().stripes().tools(StripeSlot::LeftTop), &[SEARCH]);
}
