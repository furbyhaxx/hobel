use crate::{Cx, El, Env, Runtime, TextEdit, TextStyle, TouchPhase, col, text, text_input};

fn field_view(edit: &TextEdit, _: &mut Cx<TextEdit>) -> El {
    col().size(300.0, 80.0).child(
        text_input(edit, TextStyle::new(14.0, 400.0))
            .key("ed")
            .on_edit(|e: &mut TextEdit| e)
            .size(280.0, 32.0),
    )
}

fn collapse<S: 'static>(rt: &mut Runtime<S>) -> bool {
    let (core, mut app) = rt.split_mut();
    core.collapse_touch_selection(&mut app)
}

#[test]
fn back_collapses_field_range_to_its_moving_end() {
    let mut edit = TextEdit::new("alpha beta gamma");
    edit.focused = true;
    edit.set_selection(6, 10);
    let mut rt = Runtime::new(edit, field_view, (300.0, 80.0), Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(collapse(&mut rt));
    rt.frame(0.0);
    assert_eq!(rt.state.range(), (10, 10));
    assert!(!collapse(&mut rt), "a caret has nothing to collapse");

    // Dragging the start handle leaves the moving end at the start.
    rt.update(|e, _| e.set_selection(10, 6));
    rt.frame(0.0);
    assert!(collapse(&mut rt));
    rt.frame(0.0);
    assert_eq!(rt.state.range(), (6, 6));
}

#[test]
fn back_deselects_selectable_text() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().size(300.0, 80.0)
            .child(text("first line here").font(TextStyle::new(14.0, 400.0)).key("l1").selectable(true))
    }
    let mut rt = Runtime::new((), view, (300.0, 80.0), Env::new(true, 1.0));
    rt.core_mut().host.text_menus = true;
    rt.frame(0.0);
    let (_, ly) = rt.find("l1").unwrap();
    let x = rt.presented("l1").unwrap().0[0] + 10.0;
    rt.touch(1, TouchPhase::Started, x, ly, 0.0);
    rt.frame(0.6);
    rt.touch(1, TouchPhase::Ended, x, ly, 0.6);
    rt.frame(0.0);
    assert_eq!(rt.selected_text().as_deref(), Some("first"));
    assert!(collapse(&mut rt));
    rt.frame(0.0);
    assert_eq!(rt.selected_text(), None);
    assert!(rt.core().touch_selection_snapshot().is_none());
}
