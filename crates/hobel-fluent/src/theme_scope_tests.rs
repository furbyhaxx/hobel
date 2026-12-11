use super::*;
use hobel::SystemContrast;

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

#[test]
fn system_contrast_keeps_foreground_and_background_pairs() {
    let colors = SystemContrast {
        window: Color::BLACK,
        text: Color::WHITE,
        highlight: Color::WHITE,
        highlight_text: Color::BLACK,
        disabled: Color::WHITE,
        button: Color::BLACK,
        button_text: Color::WHITE,
        link: Color::WHITE,
    };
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
