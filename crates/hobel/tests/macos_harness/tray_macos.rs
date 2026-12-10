//! Main-thread macOS checks for `hobel::Tray`, without opening a window or touching the live
//! menu bar by default. Set `HOBEL_GUI_TESTS=1` in a logged-in macOS GUI session to also exercise
//! creating, updating and removing a real `NSStatusItem`.

pub fn main() {
    use hobel::{Tray, TrayError, TrayIcon, TrayItem, TraySpec};

    // Zero dimensions fail cleanly on the main thread before creating any NSStatusItem.
    for (w, h) in [(0, 0), (0, 16), (16, 0)] {
        let spec = TraySpec::new("dev.hobel.test", "Test", TrayIcon::rgba(w, h, Vec::new()));
        assert!(matches!(Tray::new(spec, |_| {}), Err(TrayError::Backend(_))));
    }

    // Mismatched pixel buffers fail before touching AppKit.
    let bad = TraySpec::new("dev.hobel.test", "Test", TrayIcon::rgba(4, 4, vec![0; 8]));
    assert!(matches!(Tray::new(bad, |_| {}), Err(TrayError::Backend(_))));

    // Creating a tray off the main thread returns TrayError::Backend.
    let off_main = std::thread::spawn(|| {
        let spec = TraySpec::new(
            "dev.hobel.test",
            "Test",
            TrayIcon::rgba(16, 16, vec![255; 16 * 16 * 4]).template(true),
        );
        Tray::new(spec, |_| {})
    })
    .join()
    .unwrap();
    assert!(matches!(off_main, Err(TrayError::Backend(_))));

    if std::env::var_os("HOBEL_GUI_TESTS").is_none() {
        println!("tray_macos: live NSStatusBar check skipped (set HOBEL_GUI_TESTS=1 in a GUI session)");
        return;
    }

    let spec = TraySpec::new(
        "dev.hobel.test",
        "Hobel Tray Test",
        TrayIcon::rgba(32, 32, vec![255; 32 * 32 * 4]).template(true),
    )
    .tooltip("Hobel Tray Test")
    .menu(vec![
        TrayItem::action("open", "Open"),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit"),
    ]);
    let tray = Tray::new(spec, |_| {}).expect("create macOS tray");
    tray.set_tooltip("Updated tooltip");
    tray.set_title("42%");
    tray.set_icon(TrayIcon::rgba(32, 32, [255, 64, 64, 255].repeat(32 * 32))).expect("update icon");
    let _ = tray.rect();
    tray.set_title("");
    tray.set_menu(vec![
        TrayItem::check("hud", "Show HUD", true),
        TrayItem::action("quit", "Quit").enabled(false),
    ]);
    drop(tray);
}
