//! What a modal focuses as it opens: a text field where typing is at hand, and none where focusing
//! one would raise the soft keyboard over the dialog.
use hobel::{Cx, El, Env, Runtime, TextEdit, TextStyle, col, el, text_input};

#[derive(Clone, Copy, PartialEq)]
enum Asks {
    Nothing,
    FirstField,
    Autofocus,
    AutofocusAround,
}

struct Form {
    open: bool,
    name: TextEdit,
    asks: Asks,
    save: bool,
    web: bool,
}

fn view(s: &Form, cx: &mut Cx<Form>) -> El {
    if s.web { cx.web_focus(); }
    let root = col().w_full().h_full();
    if !s.open { return root; }
    let field = text_input(&s.name, TextStyle::new(14.0, 400.0)).key("name").size(200.0, 44.0).on_edit(|s: &mut Form| &mut s.name);
    let field = match s.asks {
        Asks::Autofocus => field.autofocus(),
        Asks::AutofocusAround => el().key("box").child(field).autofocus(),
        _ => field,
    };
    let save = s.save.then(|| el().key("save").role("button").size(80.0, 44.0).focusable(true).on_press(|_: &mut Form| {}));
    root.child(
        col().key("dialog").role("dialog").size(240.0, 200.0)
            .modal(true, |s: &mut Form| s.open = false)
            .modal_focus_field(s.asks == Asks::FirstField)
            .child(field)
            .children(save),
    )
}

#[derive(Clone, Copy)]
struct Case {
    touch: bool,
    keyboard: bool,
    asks: Asks,
    save: bool,
    web: bool,
}

const PHONE: Case = Case { touch: true, keyboard: false, asks: Asks::Nothing, save: true, web: false };

fn focused(case: Case) -> Option<String> {
    let Case { asks, save, web, .. } = case;
    let mut rt = Runtime::new(
        Form { open: false, name: TextEdit::new(""), asks, save, web },
        view,
        (390.0, 844.0),
        Env::new(true, 1.0),
    );
    rt.set_touch_controls(case.touch);
    rt.set_has_hardware_keyboard(case.keyboard);
    rt.frame(0.0);
    rt.update(|s, _| s.open = true);
    rt.frame(1.0 / 60.0);
    rt.presented_focus_key().map(str::to_owned)
}

#[test]
fn a_modal_opened_by_touch_passes_over_its_text_fields() {
    assert_eq!(focused(PHONE).as_deref(), Some("save"), "the first control that raises no keyboard");
    assert_eq!(focused(Case { save: false, ..PHONE }).as_deref(), Some("dialog"), "only fields: the dialog itself");
    assert_eq!(focused(Case { web: true, ..PHONE }).as_deref(), Some("dialog"), "as a web dialog without a field");
}

#[test]
fn a_modal_focuses_its_field_where_typing_is_at_hand_or_the_app_asks() {
    for (case, why) in [
        (Case { touch: false, keyboard: true, ..PHONE }, "a mouse and a keyboard"),
        (Case { keyboard: true, ..PHONE }, "a tablet with a keyboard attached"),
        (Case { touch: false, keyboard: true, web: true, ..PHONE }, "a web dialog on a desktop"),
        (Case { asks: Asks::FirstField, ..PHONE }, "`modal_focus_field`"),
        (Case { asks: Asks::Autofocus, ..PHONE }, "`autofocus`"),
        (Case { asks: Asks::AutofocusAround, ..PHONE }, "`autofocus` on the box around it"),
    ] {
        assert_eq!(focused(case).as_deref(), Some("name"), "{why}");
    }
}
