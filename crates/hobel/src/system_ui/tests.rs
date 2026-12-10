use super::*;

#[test]
fn headless_requests_can_be_read_and_reset_without_a_window() {
    let mut tx = crate::Tx::default();
    assert_eq!(screen_orientation(), ScreenOrientation::Auto);
    assert_eq!(system_bars(), SystemBarsMode::Normal);
    tx.set_screen_orientation(ScreenOrientation::Landscape);
    tx.set_system_bars(SystemBarsMode::Immersive);
    assert_eq!(screen_orientation(), ScreenOrientation::Landscape);
    assert_eq!(system_bars(), SystemBarsMode::Immersive);
    tx.set_screen_orientation(ScreenOrientation::Auto);
    tx.set_system_bars(SystemBarsMode::Normal);
    assert_eq!(screen_orientation(), ScreenOrientation::Auto);
    assert_eq!(system_bars(), SystemBarsMode::Normal);
    assert!(!tx.open_app_settings());
    assert!(!open_app_settings());
}
