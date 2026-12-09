use super::*;

#[test]
fn drag_tracks_then_a_fling_snaps_or_dismisses() {
    let mut sheet = BottomSheetState::new(SheetDetent::Half);
    sheet.step(SheetEvent::DragStart);
    assert_eq!(
        sheet.step(SheetEvent::DragMove { dy: -120.0, viewport_h: 800.0 }),
        Effects::one(SheetEffect::Track(0.65))
    );
    assert_eq!(sheet.detent(), SheetDetent::Half);
    assert_eq!(
        sheet.step(SheetEvent::DragEnd { velocity_y: -800.0, viewport_h: 800.0 }),
        Effects::one(SheetEffect::Snap(SheetDetent::Full))
    );
    sheet.open(SheetDetent::Half);
    sheet.step(SheetEvent::DragStart);
    sheet.step(SheetEvent::DragMove { dy: 40.0, viewport_h: 800.0 });
    assert_eq!(
        sheet.step(SheetEvent::DragEnd { velocity_y: 1800.0, viewport_h: 800.0 }),
        Effects::one(SheetEffect::Dismiss)
    );
    assert_eq!(sheet.fraction(), 0.0);
    assert!(sheet.step(SheetEvent::Close).is_empty());
}

#[test]
fn cancelled_drag_restores_custom_detent() {
    let mut sheet = BottomSheetState::new(SheetDetent::Fraction(0.4));
    let stops = [0.4, 0.7, f32::NAN];
    sheet.step_with(SheetEvent::DragStart, &stops);
    sheet.step_with(SheetEvent::DragMove { dy: -250.0, viewport_h: 500.0 }, &stops);
    assert_eq!(sheet.fraction(), 0.7);
    assert_eq!(
        sheet.step_with(SheetEvent::DragCancel, &stops),
        Effects::one(SheetEffect::Snap(SheetDetent::Fraction(0.4)))
    );
    sheet.step_with(SheetEvent::Step(1), &stops);
    assert_eq!(sheet.detent(), SheetDetent::Fraction(0.7));
}

#[test]
fn single_detent_sheet_dismisses_on_downward_drag_or_fling() {
    let mut sheet = BottomSheetState::new(SheetDetent::Closed);
    let stops = [0.68];
    sheet.open_with(SheetDetent::Fraction(0.68), &stops);
    assert_eq!(sheet.detent(), SheetDetent::Fraction(0.68));
    sheet.step_with(SheetEvent::DragStart, &stops);
    sheet.step_with(SheetEvent::DragMove { dy: 140.0, viewport_h: 800.0 }, &stops);
    assert_eq!(
        sheet.step_with(SheetEvent::DragEnd { velocity_y: 800.0, viewport_h: 800.0 }, &stops),
        Effects::one(SheetEffect::Dismiss)
    );
    assert_eq!(sheet.detent(), SheetDetent::Closed);

    // A deliberate downward pull past 28% of the sheet's height dismisses even at zero release velocity
    // (such as a scroll-pull release).
    sheet.open_with(SheetDetent::Full, &[1.0]);
    sheet.step_with(SheetEvent::DragStart, &[1.0]);
    sheet.step_with(SheetEvent::DragMove { dy: 240.0, viewport_h: 800.0 }, &[1.0]);
    assert_eq!(
        sheet.step_with(SheetEvent::DragEnd { velocity_y: 0.0, viewport_h: 800.0 }, &[1.0]),
        Effects::one(SheetEffect::Dismiss)
    );
    assert_eq!(sheet.detent(), SheetDetent::Closed);
}
