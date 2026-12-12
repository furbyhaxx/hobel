use super::{CLOSE_RED, CaptionButton, CaptionHighlight, CaptionState, Color, SystemContrast, windows_colors};

#[test]
fn caption_highlight_colors_only_the_active_minimize_or_maximize_button() {
    let hover = Color { r: 0.0, g: 0.15, b: 0.45, a: 1.0 };
    let press = hover.mix(Color::BLACK, 0.18);
    let ink = Color::WHITE;
    let highlight = Some(CaptionHighlight { hover, pressed: press, foreground: ink });
    let colors = |button, state, enabled| windows_colors(button, state, enabled, Color::BLACK, highlight, None);
    for button in [CaptionButton::Minimize, CaptionButton::Maximize] {
        assert_eq!(colors(button, CaptionState::Idle, true), (Color::TRANSPARENT, Color::BLACK));
        assert_eq!(colors(button, CaptionState::Hovered(button), true), (hover, ink));
        assert_eq!(colors(button, CaptionState::Pressed { button, over: true }, true), (press, ink));
        assert_eq!(colors(button, CaptionState::Pressed { button, over: false }, true), (Color::TRANSPARENT, Color::BLACK));
        assert_eq!(colors(button, CaptionState::Hovered(button), false).0, Color::TRANSPARENT);
    }
    let close = CaptionButton::Close;
    assert_eq!(colors(close, CaptionState::Hovered(close), true), (CLOSE_RED, Color::WHITE));
}

#[test]
fn system_contrast_replaces_the_regular_caption_palette_for_every_state() {
    let colors = SystemContrast {
        window: Color::BLACK,
        text: Color::WHITE,
        button: Color::BLACK,
        button_text: Color::WHITE,
        disabled: Color::WHITE.alpha(0.7),
        highlight: Color::WHITE,
        highlight_text: Color::BLACK,
        link: Color::WHITE,
    };
    let close = CaptionButton::Close;
    let hover = CaptionState::Hovered(close);
    let press = CaptionState::Pressed {
        button: close,
        over: true,
    };
    let highlight = Some(CaptionHighlight { hover: CLOSE_RED, pressed: CLOSE_RED, foreground: Color::WHITE });
    let palette = |state, enabled| windows_colors(close, state, enabled, CLOSE_RED, highlight, Some(colors));
    assert_eq!(
        palette(CaptionState::Idle, true),
        (colors.button, colors.button_text)
    );
    assert_eq!(
        palette(hover, true),
        (colors.highlight, colors.highlight_text)
    );
    assert_eq!(
        palette(press, true),
        (colors.highlight, colors.highlight_text)
    );
    assert_eq!(palette(hover, false), (colors.button, colors.disabled));
    assert_eq!(
        windows_colors(close, hover, true, Color::BLACK, None, None),
        (CLOSE_RED, Color::WHITE)
    );
}
