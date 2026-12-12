use super::*;

#[test]
fn applied_palette_uses_the_light_and_dark_window_tones() {
    let mut palette = [0; 32];
    palette[4..7].copy_from_slice(&[0xff, 0xd5, 0x2a]);
    palette[16..19].copy_from_slice(&[0xe1, 0x9d, 0x00]);
    let accent = decode_palette(&palette).unwrap();
    assert_eq!(accent.accent(false), rgb(0xe1, 0x9d, 0x00));
    assert_eq!(accent.accent(true), rgb(0xff, 0xd5, 0x2a));
    assert!(decode_palette(&palette[..31]).is_none());
}
