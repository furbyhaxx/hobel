use super::*;

#[test]
fn native_buttons_keep_original_indices() {
    let plan = ButtonPlan::new(&[
        MessageButton::cancel("Cancel"),
        MessageButton::new("Later"),
        MessageButton::default_action("Save"),
        MessageButton::new("Discard"),
    ]);
    assert_eq!(plan.slots, [Some(2), Some(0), Some(1)]);
    assert_eq!(plan.default, Some(2));
    assert_eq!(plan.result(Some(3)), MessageResult::Clicked(3));
    assert_eq!(plan.result(Some(4)), MessageResult::Unsupported);
}

#[test]
fn cancel_can_be_the_keyboard_default_without_displacing_the_action() {
    let plan = ButtonPlan::new(&[MessageButton::destructive("Delete"), MessageButton::cancel("Keep")]);
    assert_eq!(plan.slots, [None, Some(1), Some(0)]);
    assert_eq!(plan.default, Some(1));
    assert_eq!(plan.result(Some(-1)), MessageResult::Clicked(1));
}

#[test]
fn dismiss_without_a_cancel_button_is_not_a_click() {
    let plan = ButtonPlan::new(&[MessageButton::default_action("OK")]);
    assert_eq!(plan.result(Some(-1)), MessageResult::Dismissed);
    assert_eq!(plan.result(None), MessageResult::Unsupported);
}
