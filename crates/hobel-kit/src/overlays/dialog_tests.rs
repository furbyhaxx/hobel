use hobel::{Cx, Env, Key, KeyEvent, Mods, Runtime, TouchPhase, col, el};

use super::*;

#[derive(Default)]
struct App {
    open: bool,
    shown: bool,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let k = Kit::neutral(true);
    let mut layer = Vec::new();
    Dialog::new("d", "Delete “Notes”?")
        .open(s.open)
        .close_button(s.shown)
        .on_close(|s: &mut App| s.open = false)
        .child(col().w(200.0).h(40.0))
        .build(&k, &mut layer);
    crate::root(col().w_full().h_full(), layer)
}

fn close_button_shown(rt: &Runtime<App>) -> bool {
    rt.elements().into_iter().any(|e| e.key.as_deref() == Some("close"))
}

#[test]
fn close_button_false_leaves_out_the_x_and_escape_still_closes() {
    let mut rt = Runtime::new(App { open: true, shown: true }, view, (400.0, 300.0), Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(close_button_shown(&rt), "the default shows it");

    let mut rt = Runtime::new(App { open: true, shown: false }, view, (400.0, 300.0), Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(!close_button_shown(&rt), "close_button(false) leaves it out");
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(1.0);
    assert!(!rt.state.open, "Escape still requests dismissal");
}

#[derive(Default)]
struct Form {
    sheet: bool,
    saved: bool,
}

fn form(s: &Form, _: &mut Cx<Form>) -> El {
    let k = Kit::neutral(true);
    let mut layer = Vec::new();
    let dialog = Dialog::new("form", "Edit note").open(true)
        .child(col().w_full().children((0..20).map(|i| el().key(format!("field-{i}")).h(30.0))))
        .footer(el().key("save").w_full().h(44.0).on_press(|s: &mut Form| s.saved = true));
    let dialog = if s.sheet { dialog.bottom_aligned() } else { dialog };
    dialog.build(&k, &mut layer);
    crate::root(el(), layer)
}

fn rect(rt: &Runtime<Form>, key: &str) -> [f32; 4] {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect
}

fn bottom([_, y, _, h]: [f32; 4]) -> f32 { y + h }

#[test]
fn keyboard_bounds_dialog_without_moving_footer_when_body_scrolls() {
    let mut rt = Runtime::new(Form::default(), form, (500.0, 620.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let zero_insets = [16.0, 126.0, 468.0, 368.0];
    assert_eq!(rect(&rt, "form-dialog"), zero_insets);

    rt.set_safe_area([30.0, 60.0, 20.0, 50.0]);
    rt.set_keyboard_inset(300.0);
    rt.frame(0.0);

    let panel = rect(&rt, "form-dialog");
    assert_eq!(panel, [66.0, 46.0, 358.0, 258.0]);
    assert_eq!(bottom(panel), 620.0 - 300.0 - 16.0);
    assert_eq!(rect(&rt, "form-scrim"), [0.0, 0.0, 500.0, 620.0]);
    let footer = rect(&rt, "save");
    assert_eq!(bottom(footer), bottom(panel));

    let [x, y, w, h] = rect(&rt, "body");
    let first = rect(&rt, "field-0");
    rt.wheel(x + w / 2.0, y + h / 2.0, -90.0);
    for _ in 0..30 { rt.frame(1.0 / 60.0); }
    assert!(rect(&rt, "field-0")[1] < first[1] - 10.0);
    assert_eq!(rect(&rt, "save"), footer);

    let [x, y, w, h] = footer;
    rt.touch(1, TouchPhase::Started, x + w / 2.0, y + h / 2.0, 1.0);
    rt.touch(1, TouchPhase::Ended, x + w / 2.0, y + h / 2.0, 1.01);
    rt.frame(0.0);
    assert!(rt.state.saved);

    rt.set_safe_area([0.0; 4]);
    rt.set_keyboard_inset(0.0);
    rt.frame(0.0);
    assert_eq!(rect(&rt, "form-dialog"), zero_insets);
}

#[test]
fn bottom_sheet_tracks_each_keyboard_sample_and_restores_the_safe_bottom() {
    let mut rt = Runtime::new(Form { sheet: true, ..Form::default() }, form, (500.0, 700.0), Env::new(true, 1.0));
    rt.set_safe_area([24.0, 0.0, 34.0, 0.0]);
    for keyboard in [0.0, 120.0, 300.0, 180.0, 12.0, 0.0] {
        rt.set_keyboard_inset(keyboard);
        rt.frame(0.0);
        let panel = rect(&rt, "form-dialog");
        assert_eq!(bottom(panel), 700.0 - 34.0_f32.max(keyboard) - 16.0);
        assert!(panel[1] >= 24.0);
    }
}

#[test]
fn toast_stays_above_keyboard_within_the_safe_width() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        let k = Kit::neutral(true);
        let toast = crate::Toast::new("saved", "Saved").build(&k);
        crate::root(el(), [crate::ToastRegion::new().toast(toast).build(&k)])
    }
    let mut rt = Runtime::new((), view, (330.0, 600.0), Env::new(true, 1.0));
    rt.set_safe_area([20.0, 12.0, 16.0, 24.0]);
    rt.set_keyboard_inset(300.0);
    rt.frame(0.0);
    let [x, y, w, h] = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("saved")).unwrap().rect;
    assert!(x >= 24.0);
    assert_eq!(x + w, 330.0 - 12.0 - 32.0);
    assert_eq!(y + h, 600.0 - 300.0 - 48.0);
}
