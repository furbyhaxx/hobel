use super::{Event, State, hints};
use crate::{Autofill, Cx, El, Env, Key, KeyEvent, Runtime, TextEdit, TextStyle, col, el, text_input};
use zeroize::Zeroizing;

#[test]
fn android_hints_match_the_provider_vocabulary() {
    use Autofill::*;
    let cases: [(Autofill, &[&str]); 14] = [
        (Off, &[]),
        (Username, &["username"]),
        (Email, &["emailAddress"]),
        (CurrentPassword, &["password"]),
        (NewPassword, &["newPassword"]),
        (OneTimeCode, &["smsOTPCode", "emailOTPCode"]),
        (Name, &["personName"]),
        (GivenName, &["personGivenName"]),
        (FamilyName, &["personFamilyName"]),
        (Organization, &["organizationName"]),
        (Tel, &["phoneNumber"]),
        (Url, &["url"]),
        (StreetAddress, &["postalAddress"]),
        (PostalCode, &["postalCode"]),
    ];
    for (hint, expected) in cases {
        assert_eq!(hints(hint), expected);
    }
}

struct Form {
    username: TextEdit,
    password: TextEdit,
    other: TextEdit,
    changes: [usize; 2],
}

fn view(form: &Form, _: &mut Cx<Form>) -> El {
    let style = TextStyle::new(14.0, 400.0);
    col().size(200.0, 160.0).child(
        col().key("login").role("form")
            .child(text_input(&form.username, style).key("user").size(100.0, 20.0)
                .single_line().autofill(Autofill::Username)
                .on_edit(|f: &mut Form| &mut f.username)
                .on_input_change(|f: &mut Form, _| f.changes[0] += 1))
            .child(text_input(&form.password, style).key("password").size(100.0, 20.0)
                .single_line().autofill(Autofill::CurrentPassword)
                .on_edit(|f: &mut Form| &mut f.password)
                .on_input_change(|f: &mut Form, _| f.changes[1] += 1)
                .on_submit(|f: &mut Form, _| f.password.text.clear()))
            .child(text_input(&form.other, style).key("off").size(100.0, 20.0)
                .autofill(Autofill::Off).on_edit(|f: &mut Form| &mut f.other))
            .child(text_input(&form.other, style).key("read-only").size(100.0, 20.0)
                .autofill(Autofill::Name).read_only(true).on_edit(|f: &mut Form| &mut f.other))
            .child(el().key("submit").size(100.0, 20.0).role("button").default_button()
                .on_press(|f: &mut Form| f.password.text.clear())),
    ).child(
        col().key("other-form").role("form")
            .child(text_input(&form.other, style).key("email").size(100.0, 20.0)
                .autofill(Autofill::Email).on_edit(|f: &mut Form| &mut f.other))
            .child(el().key("other-button").role("button").focusable(true).size(100.0, 20.0)),
    )
}

fn runtime() -> Runtime<Form> {
    let form = Form {
        username: TextEdit::new(""),
        password: TextEdit::new("").secure(),
        other: TextEdit::new(""),
        changes: [0; 2],
    };
    let mut rt = Runtime::new(form, view, (200.0, 160.0), Env::new(true, 2.0));
    rt.frame(0.0);
    rt
}

fn focus(rt: &mut Runtime<Form>, key: &str) {
    rt.update(|_, tx| tx.focus(key, false));
    rt.frame(0.016);
}

#[test]
fn snapshot_scopes_fields_and_tracks_focus_values_and_scaled_bounds() {
    let mut rt = runtime();
    let mut state = State::default();
    let mut events = Vec::new();
    focus(&mut rt, "user");
    state.sync(1, rt.core(), &mut events);
    let [user, pass] = state.snapshot.fields.as_slice() else {
        panic!("only the two opted-in editable fields in this form should appear");
    };
    let (user_id, pass_id) = (user.id, pass.id);
    assert_eq!(user.target.hint, Autofill::Username);
    assert_eq!(user.bounds, [0, 0, 200, 40]);
    assert_eq!(pass.target.hint, Autofill::CurrentPassword);
    assert!(pass.target.secure);
    assert_eq!(pass.bounds, [0, 40, 200, 80]);
    assert_eq!(pass.visible_bounds, Some(pass.bounds));
    assert_eq!(pass.input_type, 0x81);
    assert!(matches!(events.as_slice(), [Event::Enter(id, [0, 0, 200, 40])] if *id == user_id));

    events.clear();
    rt.key(KeyEvent::from(Key::Text("sample".into())));
    rt.frame(0.016);
    state.sync(1, rt.core(), &mut events);
    assert!(matches!(events.as_slice(), [Event::ValueChanged(id, value)] if *id == user_id && value.as_str() == "sample"));

    events.clear();
    rt.set_viewport((200.0, 160.0), 3.0);
    rt.frame(0.016);
    state.sync(1, rt.core(), &mut events);
    assert!(matches!(events.as_slice(), [Event::Enter(id, [0, 0, 300, 60])] if *id == user_id));

    events.clear();
    focus(&mut rt, "password");
    state.sync(1, rt.core(), &mut events);
    assert!(matches!(events.as_slice(), [Event::Exit(old), Event::Enter(new, [0, 60, 300, 120])] if (*old, *new) == (user_id, pass_id)));

    events.clear();
    focus(&mut rt, "other-button");
    state.sync(1, rt.core(), &mut events);
    assert!(state.snapshot.fields.is_empty());
    assert!(state.target(1, pass_id).is_none());
    assert!(matches!(events.as_slice(), [Event::Exit(old)] if *old == pass_id));

    events.clear();
    focus(&mut rt, "email");
    state.sync(1, rt.core(), &mut events);
    assert!(matches!(state.snapshot.fields.as_slice(), [field] if field.target.hint == Autofill::Email));
    assert!(matches!(events.as_slice(), [Event::Enter(new, _)] if *new != pass_id));
}

#[test]
fn batch_updates_unfocused_sibling_and_submit_keeps_pre_callback_value() {
    let mut rt = runtime();
    let mut state = State::default();
    let mut events = Vec::new();
    focus(&mut rt, "password");
    state.sync(1, rt.core(), &mut events);
    let [user, pass] = state.snapshot.fields.as_slice() else { panic!("expected a credential pair"); };
    let pass_id = pass.id;
    let fills = [(user.target, "demo"), (pass.target, "test-value")]
        .map(|(target, text)| (target, Zeroizing::new(text.to_owned())));
    let (core, mut app) = rt.split_mut();
    assert!(core.apply_android_autofill(&mut app, fills));
    rt.frame(0.016);
    assert_eq!(rt.state.username.text, "demo");
    assert_eq!(rt.state.password.text, "test-value");
    assert_eq!(rt.state.changes, [1, 1]);
    assert!(rt.state.password.focused && !rt.state.username.focused);

    events.clear();
    rt.key(KeyEvent::from(Key::Enter));
    rt.frame(0.016);
    assert!(rt.state.password.text.is_empty());
    let submitted = rt.core_mut().take_android_autofill_submission().expect("Return submits the form");
    state.submit(1, submitted, &mut events);
    assert!(matches!(events.as_slice(), [Event::ValueChanged(_, _), Event::ValueChanged(id, value), Event::Commit] if *id == pass_id && value.as_str() == "test-value"));
}

#[test]
fn tapping_the_default_button_records_the_form_even_after_field_blur() {
    let mut rt = runtime();
    let mut state = State::default();
    let mut events = Vec::new();
    focus(&mut rt, "password");
    state.sync(1, rt.core(), &mut events);
    let (x, y) = rt.find("submit").unwrap();
    rt.touch(1, crate::TouchPhase::Started, x, y, 0.05);
    rt.frame(0.016);
    rt.touch(1, crate::TouchPhase::Ended, x, y, 0.09);
    rt.frame(0.016);
    events.clear();
    let submitted = rt.core_mut().take_android_autofill_submission().expect("button submits the form");
    state.submit(1, submitted, &mut events);
    assert!(matches!(events.as_slice(), [Event::Commit]));
}
