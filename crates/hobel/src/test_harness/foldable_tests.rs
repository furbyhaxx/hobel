use super::TestApp;
use crate::{Cx, DisplayFeature, El, FoldOrientation, FoldPosture, Rect, col, el, memo, row};
use std::cell::RefCell;

#[test]
fn foldable_panes_avoid_the_entire_hinge() {
    fn panes(_: &(), cx: &mut Cx<()>) -> El {
        let (w, h) = cx.window_size();
        let fold = cx.display_features().iter().find(|f| f.is_separating && f.occludes).unwrap();
        assert_eq!(fold.posture, FoldPosture::HalfOpened);
        let b = fold.bounds;
        match fold.orientation {
            FoldOrientation::Vertical => row().size(w, h).gap(b.w)
                .child(el().key("first").size(b.x, h))
                .child(el().key("second").size(w - b.right(), h)),
            FoldOrientation::Horizontal => col().size(w, h).gap(b.h)
                .child(el().key("first").size(w, b.y))
                .child(el().key("second").size(w, h - b.bottom())),
        }
    }
    let book = TestApp::foldable_book((), panes);
    assert_eq!(book.key("first").rect, [0.0, 0.0, 400.0, 820.0]);
    assert_eq!(book.key("second").rect, [420.0, 0.0, 400.0, 820.0]);
    let tabletop = TestApp::foldable_tabletop((), panes);
    assert_eq!(tabletop.key("first").rect, [0.0, 0.0, 820.0, 400.0]);
    assert_eq!(tabletop.key("second").rect, [0.0, 420.0, 820.0, 400.0]);
}

#[test]
fn display_features_default_to_empty() {
    fn view(_: &(), cx: &mut Cx<()>) -> El {
        assert!(cx.display_features().is_empty());
        assert_eq!(cx.fold_posture(), None);
        el().key("single")
    }
    for app in [TestApp::new((800.0, 600.0), (), view), TestApp::phone((), view), TestApp::tablet((), view)] {
        app.key("single");
    }
}

#[test]
fn foldable_display_feature_changes_invalidate_memos_without_resizing() {
    use FoldPosture::{Flat, HalfOpened};
    let mut app = TestApp::tablet(RefCell::new(Vec::new()), |seen, cx| {
        memo("panes", (), || {
            seen.borrow_mut().push(cx.fold_posture());
            el()
        })
    });
    let flat = DisplayFeature {
        bounds: Rect::new(410.0, 0.0, 0.0, 1180.0),
        orientation: FoldOrientation::Vertical,
        posture: Flat,
        is_separating: false,
        occludes: false,
    };
    let bent = DisplayFeature { posture: HalfOpened, is_separating: true, ..flat };
    for features in [vec![flat], vec![bent], vec![bent], vec![flat], vec![flat, bent], vec![]] {
        app.set_display_features(features);
    }
    assert_eq!(*app.state().borrow(), [None, Some(Flat), Some(HalfOpened), Some(Flat), Some(HalfOpened), None]);
}
