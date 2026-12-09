//! Run with `cargo run -p rune-fluent --example gallery`.

use rune::{App, AppSpec, ColorScheme, Cx, El, TextStyle, col, text};
use rune_fluent::{Button, ButtonAppearance, FluentTheme, TitleBar};

#[derive(Default)]
struct State {
    notes: u32,
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let theme = FluentTheme::from_context(cx);
    let clear = Button::new("clear", "Clear")
        .appearance(ButtonAppearance::Subtle)
        .disabled(state.notes == 0)
        .build(&theme, |state: &mut State, _| state.notes = 0);
    let add = Button::new("add", "New note")
        .appearance(ButtonAppearance::Primary)
        .build(&theme, |state: &mut State, _| state.notes += 1);
    col()
        .w_full()
        .h_full()
        .fill(theme.canvas())
        .child(
            TitleBar::new("header", "Field Notes")
                .trailing(clear)
                .build(cx, &theme),
        )
        .child(
            col()
                .grow(1.0)
                .w_full()
                .padding(24.0)
                .gap(12.0)
                .items_start()
                .fill(theme.surface())
                .child(
                    text("Notes")
                        .role("heading")
                        .font(TextStyle::new(28.0, 600.0).lh(36.0))
                        .color(theme.text()),
                )
                .child(
                    text(format!("Notes created: {}", state.notes))
                        .role("status")
                        .font(FluentTheme::BODY)
                        .color(theme.secondary_text()),
                )
                .child(add),
        )
}

fn main() {
    App::new(AppSpec::new(
        "Field Notes",
        (520.0, 380.0),
        State::default,
        view,
    ))
    .color_scheme(ColorScheme::System)
    .titlebar(TitleBar::chrome())
    .run();
}
