use accesskit::{Action, ActivationHandler, Live, Role};

use crate::a11y::AccessibilityLink;
use crate::runtime::HostRuntime;
use crate::{Cx, El, Env, LiveRegion, Runtime, TextEdit, col, row, text, text_input};

use super::focusable::{AndroidTreeIndex, FLAG_HEADING, FLAG_SCREEN_READER_FOCUSABLE, NodeQuery};
use super::{QueryTree, initial_update};

fn form(edit: &TextEdit, cx: &mut Cx<TextEdit>) -> El {
    let [top, _, _, left] = cx.safe_area();
    col()
        .pt(top)
        .pl(left)
        .child(text("Settings").key("title").label("Settings").role("heading").level(1).size(100.0, 24.0))
        .child(row().key("save").role("button").label("Save").size(120.0, 48.0).focusable(true).on_press(|_: &mut TextEdit| {}))
        .child(text_input(edit, crate::tok::type_::BODY).key("name").label("Name").single_line().on_edit(|edit| edit))
        .child(row().key("wifi").role("switch").label("Wi-Fi").size(120.0, 48.0).checked(true).focusable(true).on_press(|_: &mut TextEdit| {}))
}

#[test]
fn first_query_returns_laid_out_controls_without_an_extra_frame() {
    let mut rt = HostRuntime::from(Runtime::new(TextEdit::new(""), form, (400.0, 600.0), Env::new(true, 2.5)));
    rt.core_mut().set_safe_area([24.0, 0.0, 16.0, 8.0]);
    let mut link = AccessibilityLink::new();
    let (update, _) = initial_update(&mut rt, &mut link).expect("first query must build an update");
    let mut activation = QueryTree(Some(update));
    let update = activation.request_initial_tree().expect("complete tree in the same query");
    let root_id = update.tree.as_ref().expect("full tree metadata").root;
    let (_, root) = update.nodes.iter().find(|(id, _)| *id == root_id).expect("root node");
    for (key, role, label) in [
        ("save", Role::Button, "Save"),
        ("name", Role::TextInput, "Name"),
        ("wifi", Role::Switch, "Wi-Fi"),
    ] {
        let (id, node) = update.nodes.iter().find(|(_, node)| node.author_id() == Some(key)).unwrap();
        assert!(root.children().contains(id));
        assert_eq!((node.role(), node.label()), (role, Some(label)));
        assert!(node.supports_action(Action::Focus), "{key} supports Focus");
    }

    let (title, _) = update.nodes.iter().find(|(_, node)| node.author_id() == Some("title")).unwrap();
    let mut index = AndroidTreeIndex::default();
    index.apply_update(&update);
    assert!(index.focus_is_root(), "the passive host is not an input-focus result");
    assert_eq!(index.indexed_bounds(*title), Some([20, 60, 270, 120]));
    assert_eq!(
        index.flags_for_query(&NodeQuery {
            class_name: "android.view.View",
            bounds_px: Some([20, 60, 270, 120]),
            content_description: Some("Settings"),
            text: index_title_text(&update),
            child_count: 0,
            focusable: false,
            clickable: false,
        }),
        FLAG_HEADING | FLAG_SCREEN_READER_FOCUSABLE,
    );
}

fn index_title_text(update: &accesskit::TreeUpdate) -> Option<&str> {
    update.nodes.iter().find_map(|(_, node)| (node.role() == Role::TextRun).then(|| node.value()).flatten())
}

#[test]
fn announcement_updates_preserve_politeness_without_changing_focus() {
    let mut rt = HostRuntime::from(Runtime::new(TextEdit::new(""), form, (400.0, 600.0), Env::new(true, 2.5)));
    let mut link = AccessibilityLink::new();
    let (initial, _) = initial_update(&mut rt, &mut link).unwrap();
    for (words, how, live) in [
        ("Saved", LiveRegion::Polite, Live::Polite),
        ("Connection lost", LiveRegion::Assertive, Live::Assertive),
    ] {
        rt.update(|_, tx| tx.announce(words, how));
        rt.with_driver(&mut |core, app| { core.frame(app, 0.0); });
        let update = link.update(rt.core_mut()).expect("announcement updates the tree");
        assert_eq!(update.focus, initial.focus);
        assert!(update.nodes.iter().any(|(_, node)| {
            node.role() == Role::Status && node.live() == Some(live)
                && node.label().is_some_and(|label| label.trim_end_matches('\u{200b}') == words)
        }));
    }
}
