use super::*;
use crate::{Button, ButtonAppearance};
use hobel::{Env, Runtime, SystemAccent, SystemContrast, col, memo};

#[test]
fn changed_child_tokens_leave_parent_siblings_and_captions_intact() {
    for dark in [false, true] {
        let root = FluentScope::new(FluentTheme::standard(dark, false), dark);
        let ink = Color::WHITE;
        let branded = root.accent(Color::BLACK, ink);
        let dense = branded.density(FluentDensity::Compact);
        assert_eq!(dense.theme().accent(), Color::BLACK);
        assert_eq!(dense.theme().control_height(), 28.0);
        assert_eq!(branded.theme().control_height(), 32.0);
        assert_ne!(root.theme().accent(), branded.theme().accent());
        assert_eq!(root.theme().caption_hover, dense.theme().caption_hover);
        assert_ne!(branded, dense);
    }
}

fn forced_colors() -> SystemContrast {
    SystemContrast {
        window: Color::BLACK,
        text: Color::WHITE,
        highlight: hobel::color::hex("#ffcc00").unwrap(),
        highlight_text: Color::BLACK,
        disabled: Color::WHITE,
        button: Color::BLACK,
        button_text: Color::WHITE,
        link: Color::WHITE,
    }
}

#[test]
fn system_contrast_keeps_foreground_and_background_pairs() {
    let colors = forced_colors();
    let root = FluentScope::new(FluentTheme::system_contrast(colors), true);
    let child = root
        .accent(Color::BLACK, Color::WHITE)
        .surface(Color::WHITE, Color::BLACK)
        .density(FluentDensity::Compact);
    assert_eq!(child.theme().surface(), colors.window);
    assert_eq!(child.theme().text(), colors.text);
    assert_eq!(child.theme().accent(), colors.highlight);
    assert_eq!(child.theme().selected_text(), colors.highlight_text);
    assert_eq!(child.theme().control_height(), 28.0);
}

#[test]
fn memoized_scope_updates_without_retheming_siblings_or_another_window() {
    fn view(local: &Option<Color>, cx: &mut Cx<Option<Color>>) -> hobel::El {
        let root = FluentScope::from_context(cx);
        let scoped = local.map_or(root, |accent| root.accent(accent, Color::WHITE));
        let action = |key, scope: FluentScope| {
            memo(key, scope, move || {
                Button::new(key, key)
                    .appearance(ButtonAppearance::Primary)
                    .build(scope.theme(), |_: &mut Option<Color>, _| {})
            })
        };
        col()
            .child(action("scoped", scoped))
            .child(action("sibling", root))
    }

    fn fill(app: &Runtime<Option<Color>>, key: &str) -> Color {
        app.elements()
            .iter()
            .find(|el| el.key.as_deref() == Some(key))
            .unwrap()
            .fill
    }

    let mut first = Runtime::new(
        Some(Color::BLACK),
        view,
        (240.0, 200.0),
        Env::new(true, 1.0),
    );
    let mut second = Runtime::new(None, view, (240.0, 200.0), Env::new(true, 1.0));
    first.frame(0.0);
    second.frame(0.0);
    let original = fill(&second, "scoped");
    assert_eq!(fill(&first, "scoped"), Color::BLACK);
    assert_eq!(fill(&first, "sibling"), original);

    first.update(|local, _| *local = Some(Color::WHITE));
    first.frame(1.0);
    assert_eq!(fill(&first, "scoped"), Color::WHITE);
    assert_eq!(fill(&first, "sibling"), original);
    assert_eq!(fill(&second, "scoped"), original);

    first.set_system_dark(false);
    first.set_system_accent(SystemAccent::new(Color::BLACK, Color::WHITE));
    first.frame(1.0);
    assert_eq!(fill(&first, "scoped"), Color::WHITE);
    assert_eq!(fill(&first, "sibling"), Color::BLACK);
    assert_eq!(fill(&second, "sibling"), original);

    let contrast = forced_colors();
    first.set_system_contrast(Some(contrast));
    first.frame(1.0);
    assert_eq!(fill(&first, "scoped"), contrast.highlight);
    assert_eq!(fill(&first, "sibling"), contrast.highlight);
    assert_eq!(fill(&second, "sibling"), original);
    first.set_system_contrast(None);
    first.frame(1.0);
    assert_eq!(fill(&first, "scoped"), Color::WHITE);
    assert_eq!(fill(&first, "sibling"), Color::BLACK);

    first.update(|local, _| *local = None);
    first.frame(1.0);
    assert_eq!(fill(&first, "scoped"), fill(&first, "sibling"));
}
