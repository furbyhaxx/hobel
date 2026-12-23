use hobel::test::{By, TestApp};

use crate::app::{Sheet, State, Tab};
use crate::model::Data;
use crate::ui;

fn state() -> State {
    let mut s = State::default();
    s.loaded(Data::sample(), None);
    s
}

#[test]
fn a_plan_is_added_opened_deleted_and_brought_back() {
    let mut app = TestApp::phone(state(), ui::view);
    let before = app.state().data.plans.len();
    app.click(By::role_and_name("button", "New plan"));
    app.settle();
    app.click(By::role_and_name("textbox", "Title"));
    app.type_text("Water the plants");
    app.click(By::role_and_name("button", "Add plan"));
    app.settle();
    assert_eq!(app.state().data.plans.len(), before + 1);
    assert_eq!(app.state().sheet, Sheet::None);

    app.click(By::role_and_name("button", "New plan"));
    app.settle();
    let title = &app.state().draft_title;
    assert!(title.text.is_empty() && !title.focused, "a new form is empty and leaves the keyboard down");
    app.press_back();
    app.settle();

    app.tap_text("Water the plants");
    app.settle();
    assert_eq!(app.state().tab, Tab::Plans);
    app.click(By::role_and_name("button", "Delete plan"));
    app.settle();
    assert_eq!(app.state().data.plans.len(), before);
    app.click(By::role_and_name("button", "Undo"));
    assert_eq!(app.state().data.plans[0].title, "Water the plants");
}

#[test]
fn back_leaves_a_plan_before_it_leaves_the_app() {
    let mut s = state();
    s.show_plan(1);
    let mut app = TestApp::from_app(hobel::App::new(crate::spec()));
    *app.state_mut() = s;
    app.press_back();
    assert_eq!(app.state().open_plan, None);
}

#[test]
fn every_scene_is_accessible_on_phone_tablet_and_desktop() {
    for (name, set) in ui::SCENES {
        let scene = || {
            let mut s = State::default();
            set(&mut s);
            s
        };
        for (device, mut app) in [
            ("phone", TestApp::phone(scene(), ui::view)),
            ("tablet", TestApp::tablet(scene(), ui::view)),
            ("desktop", TestApp::new((1180.0, 780.0), scene(), ui::view)),
        ] {
            app.settle();
            let issues = app.a11y_issues();
            assert!(issues.is_empty(), "{name} on {device}: {issues:#?}");
        }
    }
}
