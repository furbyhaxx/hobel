//! Native message dialog demo, opened from the gallery with F9.

use rune::{AppSpec, Color, Cx, El, Key, KeyEvent, LiveText, MessageButton, MessageDialog, MessageResult, Tx, WindowSpec, col, el, text};

pub(super) fn open_shortcut(_: &mut kit_gallery::G, event: &KeyEvent, _: &mut Tx) -> bool {
    if event.key != Key::Function(9) {
        return false;
    }
    rune::open_window(WindowSpec::new(
        "native-dialog",
        AppSpec::new("Native Message Dialog", (390.0, 844.0), || LiveText::new("No result yet"), view),
    ));
    true
}

fn view(result: &LiveText, cx: &mut Cx<LiveText>) -> El {
    let dark = cx.system_dark();
    let (background, ink) = if dark { (Color::BLACK, Color::WHITE) } else { (Color::WHITE, Color::BLACK) };
    let [top, right, bottom, left] = cx.safe_area();
    col().w_full().h_full().pt(top).pr(right).pb(bottom).pl(left).center().gap(16.0).fill(background)
        .child(text("Native Message Dialog").color(ink))
        .child(el().key("native-dialog-open").role("button").label("Show MessageDialog").focusable(true)
            .size(216.0, 48.0).center().radius(10.0).fill(Color::from_oklab([0.45, -0.02, -0.13, 1.0]))
            .child(text("Show MessageDialog").color(Color::WHITE))
            .on_press(show))
        .child(text("No result yet").w(216.0).h(32.0).color(ink).live_text(result))
}

fn show(result: &mut LiveText) {
    let result = result.clone();
    MessageDialog::warning("Pick an action to return its original index.")
        .title("Native Android alert")
        .detail("Back and outside taps choose Cancel.")
        .buttons([
            MessageButton::cancel("Cancel"),
            MessageButton::new("Later"),
            MessageButton::default_action("Confirm"),
        ])
        .show_then(move |answer| {
            let label = match answer {
                MessageResult::Clicked(0) => "Cancel: index 0",
                MessageResult::Clicked(1) => "Later: index 1",
                MessageResult::Clicked(2) => "Confirm: index 2",
                MessageResult::Clicked(_) => "Unexpected index",
                MessageResult::Dismissed => "Dismissed",
                MessageResult::Unsupported => "Unsupported",
            };
            println!("MessageDialog: {label}");
            result.set(label);
        });
}
