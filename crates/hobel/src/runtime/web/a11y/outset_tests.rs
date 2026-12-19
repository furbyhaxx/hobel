//! `El::hit_outset` in the DOM mirror: the box a control's node takes is its hit area, so a
//! screen reader's touch exploration lands where a finger does.

use serde_json::{Value, json};

use crate::{Cx, El, Env, Runtime, col, el};

fn view(_: &(), _: &mut Cx<()>) -> El {
    col().size(200.0, 120.0).padding(40.0)
        .child(el().key("copy").role("button").label("Copy").size(20.0, 20.0).hit_outset(12.0).on_press(|_: &mut ()| {}))
        .child(el().key("plain").role("button").label("Plain").size(20.0, 20.0).on_press(|_: &mut ()| {}))
}

#[test]
fn a_control_with_an_outset_takes_its_hit_area_as_its_mirror_box() {
    let mut rt = Runtime::new((), view, (200.0, 120.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let items: Vec<Value> = serde_json::from_str(&rt.a11y_json()).unwrap();
    let rect = |key: &str| {
        let suffix = format!("/{key}");
        items.iter().find(|v| v["p"].as_str().is_some_and(|p| p.ends_with(&suffix))).unwrap_or_else(|| panic!("{key}: {items:?}"))["r"].clone()
    };
    assert_eq!(rect("copy"), json!([28.0, 28.0, 44.0, 44.0]));
    assert_eq!(rect("plain"), json!([40.0, 60.0, 20.0, 20.0]));
}
