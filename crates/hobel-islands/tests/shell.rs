use hobel::{Cx, El, Key, test::TestApp, text};
use hobel_islands::{EditorTab, IslandsDensity, IslandsShell, IslandsTheme, IslandsWorkspace, SidebarSurface};
use hobel_kit::shell::{
    DockNode, DockNodeId, DockTabId, DockingModel, DropZone, MaximiseState, MaximiseTarget, SplitAxis, StripeSlot,
    ToolStripeItem, ToolStripeModel, ToolWindowId,
};

struct State {
    workspace: IslandsWorkspace,
    theme: IslandsTheme,
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = s.theme.for_window(cx);
    IslandsShell::new("desk", &s.workspace, |s: &mut State| &mut s.workspace).build(
        cx,
        theme,
        |id| EditorTab {
            title: format!("Page {}", id.0),
            dirty: id.0 == 1,
            pinned: id.0 == 2,
        },
        |id| ToolStripeItem::new(format!("Tool {}", id.0), &hobel_icons::FOLDER),
        |_| text("Content"),
    )
}
fn app(size: (f32, f32)) -> TestApp<State> {
    let mut stripes = ToolStripeModel::default();
    for (i, slot) in StripeSlot::ALL.into_iter().enumerate() {
        stripes.register(ToolWindowId(i as u64), slot);
    }
    stripes.show(ToolWindowId(0));
    stripes.set_ratio(StripeSlot::LeftTop.region(), 0.237);
    let leaf = |id| {
        Box::new(DockNode::Tabs {
            id: DockNodeId(id),
            tabs: vec![DockTabId(id)],
            active: 0,
        })
    };
    let root = DockNode::Split {
        id: DockNodeId(3),
        axis: SplitAxis::Horizontal,
        ratio: 0.413,
        first: leaf(1),
        second: leaf(2),
    };
    let Ok(model) = DockingModel::new(root, stripes) else {
        panic!("invalid fixture")
    };
    let mut app = TestApp::new(
        size,
        State {
            workspace: IslandsWorkspace::new(model),
            theme: IslandsTheme::default(),
        },
        view,
    );
    app.settle();
    app
}
#[test]
fn mounted_geometry_and_surface_modes() {
    for size in [(1024., 768.), (1440., 900.)] {
        let mut a = app(size);
        for (key, axis, value) in [
            ("toolbar", 3, 44.),
            ("status", 3, 24.),
            ("left", 2, 48.),
            ("right", 2, 48.),
            ("tool-0-header", 3, 40.),
            ("leaf-1-tabs", 3, 32.),
            ("stripe-item-0", 3, 40.),
        ] {
            let rect = a.key(&format!("desk-{key}")).rect;
            assert!((rect[axis] - value).abs() <= 2., "{key}: {rect:?}");
        }
        let [left, top, _, height] = a.key("desk-left").rect;
        let [right, _, width, _] = a.key("desk-right").rect;
        assert_eq!((left, top), (8., 52.));
        assert_eq!(right + width, size.0 - 8.);
        assert_eq!(top + height, size.1 - 32.);
        let first = a.key("desk-leaf-1");
        let second = a.key("desk-leaf-2");
        assert_eq!(first.radius, 10.);
        assert!((second.rect[0] - first.rect[0] - first.rect[2] - 8.).abs() <= 2.);
        a.assert_a11y_guidelines();
        assert!(!a.tick());
        assert!(a.runtime().wake_deadline().is_none());
        a.runtime_mut().update(|s, _| {
            s.theme = s
                .theme
                .stripe_labels(true)
                .density(IslandsDensity::Compact)
                .sidebar_surface(SidebarSurface::OnFrame)
        });
        a.settle();
        assert_eq!(a.key("desk-left").rect[2], 80.);
        assert_eq!(a.key("desk-leaf-1-tabs").rect[3], 28.);
        let t = a.state().theme.tokens();
        assert_eq!(a.key("desk-tool-0").fill, t.frame);
        assert_eq!(a.key("desk-leaf-1").fill, t.island);
        a.runtime_mut().set_system_text_scale(2.);
        a.settle();
        assert_eq!(a.key("desk-leaf-1-tabs").rect[3], 56.);
        a.assert_a11y_guidelines();
        assert!(!a.tick());
    }
}
#[test]
fn maximise_leaf_and_tool_restore_exact_layout() {
    let mut a = app((1440., 900.));
    let original = a.state().workspace.model.clone();
    for (pane, target) in [
        ("leaf-1", MaximiseTarget::Leaf(DockNodeId(1))),
        ("tool-0", MaximiseTarget::Tool(ToolWindowId(0))),
    ] {
        let key = format!("desk-{pane}-maximise");
        let [x, y, _, _] = a.key(&key).rect;
        a.runtime_mut().pointer_move(x + 12., y + 12.);
        a.settle();
        assert_eq!(a.key(&key).opacity, 1.);
        let pane_key = format!("desk-{pane}");
        let before = a.key(&pane_key).rect[2];
        a.tap_key(&key);
        a.advance(0.08);
        let during = a.key(&pane_key).rect[2];
        a.settle();
        assert!(before < during && during < a.key(&pane_key).rect[2]);
        assert!(
            matches!(a.state().workspace.model.maximise_state(),MaximiseState::Maximised{target:t,..} if *t==target)
        );
        let restore = format!("desk-{pane}-restore");
        assert!(a.key(&restore).focused);
        assert!(
            a.runtime()
                .accessibility_tree()
                .nodes
                .iter()
                .any(|(_, n)| n.label() == Some("Restore"))
        );
        a.assert_a11y_guidelines();
        if pane == "leaf-1" {
            a.press_key(Key::Escape);
        } else {
            a.tap_key(&restore);
        }
        a.settle();
        let restored = &a.state().workspace.model;
        assert_eq!(restored.root(), original.root());
        assert_eq!(restored.stripes(), original.stripes());
        assert!(matches!(restored.maximise_state(), MaximiseState::Normal));
        assert!(!a.tick());
    }
}
#[test]
fn split_previews_follow_pointer_then_drop() {
    let mut a = app((1440., 900.));
    let [x, y, _, _] = a.key("desk-tab-1").rect;
    let [left, top, w, h] = a.key("desk-leaf-2").rect;
    a.runtime_mut().pointer_down(x + 10., y + 10.);
    for (u, v, zone) in [
        (0.1, 0.5, DropZone::Left),
        (0.9, 0.5, DropZone::Right),
        (0.5, 0.1, DropZone::Top),
        (0.5, 0.9, DropZone::Bottom),
        (0.5, 0.5, DropZone::Center),
    ] {
        a.runtime_mut().pointer_move(left + u * w, top + v * h);
        a.settle();
        let actual = a.key("desk-drop-preview").rect;
        for (value, wanted) in actual.into_iter().zip(zone.preview_rect([left, top, w, h])) {
            assert!((value - wanted).abs() <= 2., "{zone:?}: {actual:?}");
        }
    }
    a.runtime_mut().pointer_up(left + w * 0.5, top + h * 0.5);
    a.settle();
    assert_eq!(
        a.state().workspace.model.root().leaf_for_tab(DockTabId(1)),
        Some(DockNodeId(2))
    );
    assert!(a.find_key("desk-drop-preview").is_none());
}
#[test]
fn move_across_stripe_groups() {
    let mut a = app((1024., 768.));
    let [x, y, _, _] = a.key("desk-stripe-item-0").rect;
    let [u, v, _, _] = a.key("desk-stripe-item-3").rect;
    a.drag((x + 20., y + 20.), (u + 20., v + 8.), 8);
    a.settle();
    assert_eq!(
        a.state().workspace.model.stripes().tools(StripeSlot::RightBottom),
        &[ToolWindowId(0), ToolWindowId(3)]
    );
}
