//! Fields bound with `El::on_edit_shared`: typing, a change handler that reads and rewrites the
//! same cell, IME composition, paste, and undo all go through the shared cell.

use std::cell::RefCell;
use std::rc::Rc;

use crate::test::TestApp;
use crate::{Cx, El, Ime, Key, Mods, TextEdit, col, text_input};

struct Form {
    cell: Rc<RefCell<TextEdit>>,
    seen: Vec<String>,
}

fn view(s: &Form, _cx: &mut Cx<Form>) -> El {
    let cell = Rc::clone(&s.cell);
    let field = text_input(&s.cell.borrow(), crate::tok::type_::BODY)
        .key("shared")
        .w(300.0)
        .on_edit_shared(Rc::clone(&s.cell))
        .on_input_change(move |s: &mut Form, _tx| {
            let text = cell.borrow().text.clone();
            if text.ends_with('!') {
                cell.borrow_mut().replace_text(text.to_uppercase());
            }
            s.seen.push(text);
        });
    col().padding(20.0).child(field)
}

fn form() -> TestApp<Form> {
    let mut app = TestApp::new((400.0, 200.0), Form { cell: Rc::default(), seen: Vec::new() }, view);
    app.tap_key("shared");
    app
}

#[test]
fn change_handler_reads_and_rewrites_the_shared_field() {
    let mut app = form();
    app.type_text("hi!");
    let s = app.state();
    assert_eq!(s.seen, ["h", "hi", "hi!"], "the handler reads the cell after each edit");
    assert_eq!(s.cell.borrow().text, "HI!", "the handler's own write to the cell sticks");
}

#[test]
fn ime_composition_paste_and_undo_edit_the_shared_field() {
    let mut app = form();
    app.runtime_mut().ime(Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    app.tick();
    assert!(app.state().cell.borrow().preedit().is_some(), "composition lives in the cell");
    app.runtime_mut().ime(Ime::Commit("かな".into()));
    app.tick();
    assert_eq!(app.state().cell.borrow().text, "かな");

    app.runtime_mut().paste(" ok");
    app.tick();
    assert_eq!(app.state().cell.borrow().text, "かな ok");

    app.press_key_with_mods(Key::Command('z'), Mods { cmd: true, ..Mods::default() });
    app.tick();
    assert_eq!(app.state().cell.borrow().text, "かな", "undo takes the paste back");
}
