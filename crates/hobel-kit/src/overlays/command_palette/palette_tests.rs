use hobel::{Chord, Cx, El, Key, col, test::TestApp};

use crate::{Button, Command, CommandSet, CommandState, Kit, root};

use super::{CommandPalette, CommandPaletteItem, CommandPalettePhase, CommandPaletteState};

#[derive(Default)]
struct App {
    palette: CommandPaletteState,
    invoked: Option<u32>,
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let kit = Kit::for_cx(cx.system_dark(), cx);
    let commands = CommandSet::new([
        Command::new("open", "Open file", |s: &mut App, _| s.invoked = Some(1))
            .shortcut(Chord::parse("Ctrl+O").unwrap()),
        Command::new("format", "Format document", |s: &mut App, _| s.invoked = Some(2)),
        Command::new("disabled", "Save file", |s: &mut App, _| s.invoked = Some(3))
            .state(|_| CommandState::action().disabled(true)),
        Command::new("history", "Café history", |s: &mut App, _| s.invoked = Some(4)),
    ]);
    let items = [
        CommandPaletteItem::new("open").category("Files"),
        CommandPaletteItem::new("format").category("Editing"),
        CommandPaletteItem::new("disabled").category("Files").disabled_reason("No document is open"),
        CommandPaletteItem::new("history").category("Files"),
    ];
    let mut layer = Vec::new();
    CommandPalette::new("palette", &commands, items, |s: &mut App| &mut s.palette)
        .build(s, &s.palette, &kit, &mut layer);
    root(
        col().child(Button::new("Commands").build(&kit).key("trigger")).child(
            Button::new("Open here")
                .on_press(|s: &mut App| s.palette.open(Some("trigger".into())))
                .build(&kit)
                .key("launcher"),
        ),
        layer,
    )
}

#[test]
fn fuzzy_and_accent_folded_queries_find_registered_commands() {
    let mut app = TestApp::new((640.0, 480.0), App::default(), view);
    app.tap_key("launcher");
    app.type_text("fmt doc");
    assert!(app.find_key("palette-option-format").is_some());
    assert!(app.find_key("palette-option-open").is_none());
    app.press_key(Key::Enter);
    assert_eq!(app.state().invoked, Some(2));
    assert!(app.key("trigger").focused);

    app.tap_key("launcher");
    app.type_text("cafe");
    app.press_key(Key::Enter);
    assert_eq!(app.state().invoked, Some(4));
}

#[test]
fn category_chips_narrow_results_and_arrows_skip_disabled_commands() {
    let mut app = TestApp::phone(App::default(), view);
    app.tap_key("launcher");
    assert!(app.find_key("palette-option-format").is_some());
    app.tap_key("palette-category-Files");
    assert!(app.find_key("palette-option-format").is_none());
    assert!(app.find_key("palette-option-disabled").is_some());
    assert!(app.find_text("No document is open").is_some());
    app.tap_key("palette-search");
    app.press_key(Key::Up);
    app.press_key(Key::Down);
    app.press_key(Key::Down);
    app.press_key(Key::Enter);
    assert_eq!(app.state().invoked, Some(4));
    assert!(app.key("trigger").focused);
}

#[test]
fn escape_and_backdrop_restore_explicit_trigger_focus_without_activating() {
    let mut app = TestApp::new((640.0, 480.0), App::default(), view);
    app.tap_key("launcher");
    for _ in 0..8 {
        app.press_key(Key::Tab);
        assert!(!app.key("launcher").focused);
        assert!(!app.key("trigger").focused);
    }
    app.press_key(Key::Escape);
    assert!(matches!(app.state().palette.phase(), CommandPalettePhase::Closed));
    assert!(app.key("trigger").focused);
    app.tap_key("launcher");
    app.tap_point(4.0, 4.0);
    assert!(app.find_key("palette-dialog").is_none());
    assert!(app.key("trigger").focused);
    assert_eq!(app.state().invoked, None);
}
