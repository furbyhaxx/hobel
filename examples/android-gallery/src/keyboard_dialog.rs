//! A dialog with a real editable field and fixed actions for checking software-keyboard insets.

use hobel::{AppSpec, Cx, El, TextEdit, WindowSpec, col, row, text};
use hobel_kit::{Button, ButtonVariant, Dialog, Kit, TextInput, root};

#[derive(Default)]
pub(crate) struct State {
    open: bool,
    draft: TextEdit,
    saved: Option<String>,
}

pub(crate) fn open() {
    hobel::open_window(WindowSpec::new(
        "keyboard-dialog",
        AppSpec::new("Keyboard dialog", (390.0, 844.0), State::default, view),
    ));
}

pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let mut layer = Vec::new();
    if s.open {
        let actions = row().w_full().padding(16.0).gap(8.0).justify_end()
            .child(Button::new("Cancel").variant(ButtonVariant::Ghost)
                .on_press(|s: &mut State| s.open = false).build(&k).autofocus())
            .child(Button::new("Save note").on_press(|s: &mut State| {
                s.saved = Some(s.draft.text.clone());
                s.open = false;
            }).build(&k));
        Dialog::new("note", "Edit note")
            .open(true)
            .on_close(|s: &mut State| s.open = false)
            .child(col().w_full().padding(16.0).gap(12.0)
                .child(TextInput::new(&s.draft).label("Note").placeholder("Type a note")
                    .on_edit(|s: &mut State| &mut s.draft).build(&k).key("note-input").w_full())
                .child(text("Save or cancel without closing the keyboard first.")
                    .font(k.ty.ui).color(k.c.text_muted).wrap().w_full()))
            .footer(actions)
            .build(&k, &mut layer);
    }
    root(
        col().window_inset_padding([16.0; 4]).fill(k.c.page).center().gap(16.0)
            .child(Button::new("Open keyboard dialog").on_press(|s: &mut State| {
                s.draft = TextEdit::new(s.saved.as_deref().unwrap_or_default());
                s.open = true;
            }).build(&k))
            .children(s.saved.as_deref().map(|note| text(format!("Saved note: {note}"))
                .font(k.ty.ui).color(k.c.text_base).wrap())),
        layer,
    )
}
