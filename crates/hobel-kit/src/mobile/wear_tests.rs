use hobel::test::TestApp;
use hobel::{el, text, Cx, El};

use super::{round_list_insets, round_screen_insets, WearScaffold, ROUND_INSET_FACTOR};
use crate::Kit;

#[test]
fn round_insets_match_inscribed_square_and_merge_chin() {
    assert_eq!(round_screen_insets((227.0, 227.0), [0.0; 4], false), [0.0; 4]);
    let expected = (227.0 * ROUND_INSET_FACTOR).ceil();
    assert_eq!(expected, 34.0);
    assert_eq!(round_screen_insets((227.0, 227.0), [0.0, 0.0, 40.0, 0.0], true), [34.0, 34.0, 40.0, 34.0]);

    let list = round_list_insets((227.0, 227.0), [0.0; 4], true);
    assert_eq!(list, [50.0, 12.0, 50.0, 12.0]);
}

#[test]
fn wear_scaffold_pads_content_inside_round_watch_bezel() {
    fn view(_: &(), cx: &mut Cx<()>) -> El {
        let k = Kit::neutral(true);
        WearScaffold::new()
            .title("Watch Demo")
            .child(el().key("row-1").w_full().h(36.0).child(text("Row 1")))
            .child(el().key("row-2").w_full().h(36.0).child(text("Row 2")))
            .build(&k, cx)
    }

    let app = TestApp::watch((), view);
    let content = app.key("wear-content");
    let row1 = app.key("row-1");
    assert_eq!(content.rect[2], 227.0);
    // Horizontal side inset on 227 dp round watch is 12 pt on each side -> row width 203 pt.
    assert!((row1.rect[0] - 12.0).abs() < 0.5, "row1 left inset: {:?}", row1.rect);
    assert!((row1.rect[2] - 203.0).abs() < 0.5, "row1 width: {:?}", row1.rect);
    // Top end-cap inset (50 pt) + title keeps first row comfortably inside the round circle.
    assert!(row1.rect[1] >= 50.0, "row1 top should sit below round top cap: {:?}", row1.rect);
}

#[test]
fn wear_scaffold_inscribed_mode_keeps_controls_inside_inscribed_square() {
    fn view(_: &(), cx: &mut Cx<()>) -> El {
        let k = Kit::neutral(true);
        WearScaffold::new().inscribed().child(el().key("center-box").w_full().h(48.0).child(text("Play"))).build(&k, cx)
    }

    let app = TestApp::watch((), view);
    let box_el = app.key("center-box");
    // Inscribed square for 227 dp diameter has 34 pt inset on each side -> width 159 pt.
    assert!((box_el.rect[0] - 34.0).abs() < 0.5, "left={}", box_el.rect[0]);
    assert!((box_el.rect[2] - 159.0).abs() < 0.5, "width={}", box_el.rect[2]);
}
