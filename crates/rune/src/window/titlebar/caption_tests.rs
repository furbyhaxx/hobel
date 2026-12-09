use super::{CLOSE_RED, CaptionButton, CaptionState, Color, SystemContrast, windows_colors};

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
    let palette = |state, enabled| windows_colors(close, state, enabled, CLOSE_RED, Some(colors));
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
        windows_colors(close, hover, true, Color::BLACK, None),
        (CLOSE_RED, Color::WHITE)
    );
}
