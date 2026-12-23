//! Native Android gallery: a first page with what the platform reports and a button for each
//! demo page (the `kit-gallery` components, mobile shell, keyboard dialog, native message dialog,
//! media session, system bar icons, notifications and media), exercising touch, insets, links and
//! lifecycle through `HobelView` / `HobelActivity`.
//!
//! Run `hobel run -d android` here to include the gallery's home and alarm configuration.

#![forbid(unsafe_code)]

#[cfg(target_os = "android")]
mod alarm_scene;
mod dialog_scene;
mod home;
mod hub;
mod keyboard_dialog;
#[cfg(target_os = "android")]
mod media;
mod media_session;
mod mobile_shell;
#[cfg(target_os = "android")]
mod notify_scene;
mod platform_apis;
mod system_bars;

pub fn start() {
    #[cfg(target_os = "android")]
    {
        if let Err(error) = hobel::background::on_run(platform_apis::on_background_job) {
            eprintln!("Android gallery background jobs: {error}");
        }
        let dirs = hobel::dirs::AppDirs::new("dev.hobel.gallery");
        let languages = hobel_i18n::system_languages();
        eprintln!("Android gallery startup: dirs={dirs:?}, languages={languages:?}");
    }
    #[cfg(target_os = "android")]
    let app = notify_scene::install(hub::app());
    #[cfg(not(target_os = "android"))]
    let app = hub::app();
    app.run();
}

hobel::android_main!(start);

#[cfg(test)]
mod tests {
    use hobel::{Env, TouchPhase};

    #[test]
    fn android_gallery_runs_with_touch_controls_and_400ms_long_press() {
        let mut rt = kit_gallery::build_app().headless_runtime((390.0, 844.0), Env::new(true, 3.0));
        rt.set_touch_controls(true);
        rt.set_touch_long_press(0.4);
        rt.frame(0.0);
        assert!(rt.touch_controls());
        assert_eq!(rt.touch_long_press(), 0.4);

        // Touch drag across the gallery index scrolls smoothly without panicking.
        rt.touch(1, TouchPhase::Started, 195.0, 500.0, 0.0);
        for i in 1..=5 {
            rt.touch(
                1,
                TouchPhase::Moved,
                195.0,
                500.0 - 30.0 * i as f32,
                i as f64 * 0.01,
            );
        }
        rt.touch(1, TouchPhase::Ended, 195.0, 350.0, 0.055);
        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn android_gallery_manifest_hides_action_bar_and_hub_pads_safe_area() {
        let manifest = include_str!("../AndroidManifest.xml");
        assert!(
            manifest.contains(r#"android:theme="@android:style/Theme.DeviceDefault.NoActionBar""#),
            "android-gallery manifest must set a NoActionBar theme so no system title bar covers Hobel",
        );

        let mut rt = crate::hub::app().headless_runtime((390.0, 844.0), Env::new(true, 3.0));
        rt.set_safe_area([48.0, 0.0, 34.0, 0.0]);
        rt.frame(0.0);
        let elements = rt.elements();
        let scroll = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("hub-scroll"))
            .expect("hub-scroll present")
            .rect;
        assert_eq!(scroll, [0.0, 48.0, 390.0, 844.0 - 48.0 - 34.0]);
        for demo in [
            "Component gallery",
            "Keyboard dialog",
            "Native message dialog",
        ] {
            assert!(
                elements
                    .iter()
                    .any(|e| e.role == "button" && e.label.as_deref() == Some(demo)),
                "the first page offers the {demo} page",
            );
        }
    }
}
