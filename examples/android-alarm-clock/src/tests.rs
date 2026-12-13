use hobel::TextEdit;
use hobel::alarms::When;
use hobel::test::{By, TestApp};

use crate::model::{Draft, Sound};
use crate::{Clock, Page, result_message, save, show_route};

#[test]
fn editing_rejects_invalid_times_and_silent_output_without_losing_the_draft() {
    let mut state = Clock {
        page: Page::Editor(Draft::new("alarm".into())),
        ..Clock::default()
    };
    let Page::Editor(d) = &mut state.page else {
        unreachable!()
    };
    d.hour = TextEdit::new("24");
    save(&mut state);
    assert_eq!(state.status, "Hour must be 0–23.");
    let Page::Editor(d) = &mut state.page else {
        panic!("draft lost")
    };
    d.hour = TextEdit::new("23");
    d.minute = TextEdit::new("60");
    save(&mut state);
    assert_eq!(state.status, "Minute must be 0–59.");
    let Page::Editor(d) = &mut state.page else {
        panic!("draft lost")
    };
    d.minute = TextEdit::new("59");
    d.sound = Sound::Silent;
    d.vibrate = false;
    save(&mut state);
    assert_eq!(state.status, "Choose a sound or turn on vibration.");
    let Page::Editor(d) = &mut state.page else {
        panic!("draft lost")
    };
    d.vibrate = true;
    assert!(d.alarm().is_ok());
    d.snooze = TextEdit::new("0");
    assert_eq!(d.alarm().err(), Some("Snooze must be 1–60 minutes."));
    d.snooze = TextEdit::new("60");
    d.ring = TextEdit::new("61");
    assert_eq!(d.alarm().err(), Some("Auto-silence must be 1–60 minutes."));
}

#[test]
fn add_and_repeat_days_are_user_operable() {
    let mut app = TestApp::new((390.0, 844.0), Clock::default(), crate::view::view);
    app.click(By::role_and_name("button", "+ Add alarm"));
    app.settle();
    assert!(matches!(app.state().page, Page::Editor(_)));
    app.click(By::role_and_name("button", "Monday: not selected"));
    app.settle();
    let Page::Editor(d) = &app.state().page else {
        panic!("editor closed")
    };
    assert_eq!(d.days, 1);
    assert_eq!(d.when().unwrap(), When::weekly_local(7, 0, 1));
    assert!(d.alarm().is_ok());
    app.click(By::role_and_name("button", "Monday: selected"));
    let Page::Editor(d) = &app.state().page else {
        panic!("editor closed")
    };
    assert_eq!(d.days, 0);
    assert_eq!(d.when().unwrap(), When::once_local(7, 0));
    assert!(d.alarm().is_ok());
}

#[test]
fn show_intent_accepts_only_one_opaque_key() {
    assert_eq!(
        show_route("hobel-alarm://show/abc_123-def"),
        Some("abc_123-def")
    );
    for url in [
        "hobel-alarm://show/",
        "hobel-alarm://show/a/b",
        "hobel-alarm://show/a%2fb",
        "hobel-alarm://show/a?x=1",
        "hobel-alarm://show/a#x",
        "https://show/a",
    ] {
        assert_eq!(show_route(url), None);
    }
}

#[test]
fn delivery_commands_report_snooze_and_dismiss_failures() {
    use hobel::alarms::Error;
    assert_eq!(result_message("Snoozed.", Ok::<_, Error>(())), "Snoozed.");
    assert_eq!(
        result_message("Snoozed.", Err::<(), _>(Error::ExactAccessRequired)),
        "Not changed: Allow Alarms & reminders in Settings"
    );
    assert_eq!(
        result_message("Dismissed.", Err::<(), _>(Error::Stale)),
        "Not changed: This alarm is no longer ringing"
    );
}
