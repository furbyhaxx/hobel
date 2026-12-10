use hobel::{AppSpec, Cx, El, TextEdit, WindowSpec, col, text_input};
use hobel_fluent::{FluentTheme, TextBox, TitleBar};

struct Scratchpad {
    edit: TextEdit,
    active: bool,
}

pub(super) fn open() {
    let spec = AppSpec {
        families: ("Segoe UI Variable Text, Segoe UI, Inter", "ui-monospace"),
        ..AppSpec::new(
            "Field Notes · Scratchpad",
            (480.0, 380.0),
            || Scratchpad {
                edit: TextEdit::new(""),
                active: false,
            },
            view,
        )
    };
    hobel::open_window(
        WindowSpec::new("field-notes-scratchpad", spec)
            .titlebar(TitleBar::chrome())
            .on_focus(|s, active, _| s.active = active),
    );
}

fn view(s: &Scratchpad, cx: &mut Cx<Scratchpad>) -> El {
    let theme = FluentTheme::for_window(cx);
    theme.apply_caption(cx, s.active);
    let input = text_input(&s.edit, FluentTheme::BODY)
        .w_full()
        .grow(1.0)
        .py(10.0)
        .key("scratch-text")
        .label("Scratchpad")
        .placeholder("Write a temporary note", theme.field_hint())
        .on_edit(|s: &mut Scratchpad| &mut s.edit)
        .on_submit(|s: &mut Scratchpad, _| s.edit.insert("\n"));
    col()
        .w_full()
        .h_full()
        .fill(theme.canvas())
        .child(TitleBar::new("header", "Scratchpad").build(cx, &theme))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .padding(16.0)
                .child(TextBox::style(input, &theme)),
        )
}
