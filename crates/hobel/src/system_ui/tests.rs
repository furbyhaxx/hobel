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
#[test]
fn bars_appearance_defaults_to_auto_and_updates_independently_of_visibility() {
    let mut tx = crate::Tx::default();
    assert_eq!(system_bars_appearance(), SystemBarsAppearance::AUTO);
    assert_eq!(system_bars(), SystemBarsMode::Normal);

    let split = SystemBarsAppearance::new(SystemBarIcons::Dark, SystemBarIcons::Light);
    tx.set_system_bars_appearance(split);
    assert_eq!(system_bars_appearance(), split);
    assert_eq!(system_bars(), SystemBarsMode::Normal);

    tx.set_system_bars(SystemBarsMode::Immersive);
    assert_eq!(system_bars(), SystemBarsMode::Immersive);
    assert_eq!(system_bars_appearance(), split);

    let flip = split.with_status_bar(SystemBarIcons::Auto).with_navigation_bar(SystemBarIcons::Dark);
    tx.set_system_bars_appearance(flip);
    assert_eq!(system_bars_appearance(), flip);

    tx.set_system_bars_appearance(SystemBarsAppearance::both(SystemBarIcons::Light));
    assert_eq!(
        system_bars_appearance(),
        SystemBarsAppearance::new(SystemBarIcons::Light, SystemBarIcons::Light),
    );

    tx.set_system_bars(SystemBarsMode::Normal);
    tx.set_system_bars_appearance(SystemBarsAppearance::AUTO);
    assert_eq!(system_bars_appearance(), SystemBarsAppearance::AUTO);
}

#[test]
fn runtime_updates_and_restores_system_bars_appearance() {
    let mut rt = crate::Runtime::new(
        (),
        |_: &(), _: &mut crate::Cx<()>| crate::el(),
        (360.0, 800.0),
        crate::Env::default(),
    );
    rt.frame(0.0);
    assert_eq!(system_bars_appearance(), SystemBarsAppearance::AUTO);

    rt.update(|_, tx| {
        tx.set_system_bars_appearance(SystemBarsAppearance::new(
            SystemBarIcons::Dark,
            SystemBarIcons::Light,
        ));
        tx.set_system_bars(SystemBarsMode::Immersive);
    });
    assert_eq!(
        system_bars_appearance(),
        SystemBarsAppearance::new(SystemBarIcons::Dark, SystemBarIcons::Light),
    );
    assert_eq!(system_bars(), SystemBarsMode::Immersive);

    rt.update(|_, tx| tx.set_system_bars(SystemBarsMode::Normal));
    assert_eq!(
        system_bars_appearance(),
        SystemBarsAppearance::new(SystemBarIcons::Dark, SystemBarIcons::Light),
    );

    rt.update(|_, tx| tx.set_system_bars_appearance(SystemBarsAppearance::AUTO));
    assert_eq!(system_bars_appearance(), SystemBarsAppearance::AUTO);
}
