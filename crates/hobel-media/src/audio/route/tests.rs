use super::AudioRouteKind::*;
use super::device::{android_type, normalize, pulse_kind};
use super::{AudioRouteDevice, AudioRouteError, unsupported};

#[test]
fn classifies_output_ports_and_android_device_types() {
    for (code, kind) in [
        (1, Earpiece),
        (2, Speaker),
        (4, WiredHeadset),
        (22, Usb),
        (29, Hdmi),
        (30, Bluetooth),
        (999, Other),
    ] {
        assert_eq!(android_type(code), kind);
    }
    for (sink, port, kind) in [
        ("alsa_output.pci", "analog-output-speaker", Speaker),
        ("alsa_output.pci", "analog-output-headphones", WiredHeadset),
        ("bluez_output.00", "headset", Bluetooth),
        ("alsa_output.usb-Example", "analog-output-speaker", Usb),
        ("alsa_output.pci", "hdmi-output-0", Hdmi),
        ("virtual", "", Other),
    ] {
        assert_eq!(pulse_kind(sink, port), kind);
    }
}

#[test]
fn normalizes_labels_and_combines_duplicate_ids() {
    let route = |id: &str, name: &str, kind, is_default, is_active| AudioRouteDevice {
        id: id.into(),
        name: name.into(),
        kind,
        is_default,
        is_active,
    };
    let actual = normalize(vec![
        route("usb-1", "", Other, false, true),
        route("usb-2", "\t", Usb, false, false),
        route("usb-1", " USB\tAudio  ", Usb, true, false),
        route("", "Unknown", Other, true, true),
    ]);
    assert_eq!(
        actual,
        [
            route("usb-1", "USB Audio", Usb, true, true),
            route("usb-2", "usb-2", Usb, false, false),
        ]
    );
}

#[test]
fn unsupported_backend_exposes_no_routes() {
    assert!(unsupported::list().is_empty());
    assert_eq!(
        unsupported::select("any"),
        Err(AudioRouteError::Unsupported)
    );
}

#[cfg(target_os = "linux")]
#[test]
fn linux_without_a_server_returns_no_routes() {
    const CHILD: &str = "HOBEL_TEST_NO_PULSE_SERVER";
    if std::env::var_os(CHILD).is_some() {
        assert!(super::list_audio_output_devices().is_empty());
        assert_eq!(super::current_audio_route(), None);
        assert_eq!(
            super::select_audio_route("any"),
            Err(AudioRouteError::Unsupported)
        );
        return;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "audio::route::tests::linux_without_a_server_returns_no_routes",
        ])
        .env(CHILD, "1")
        .env("PULSE_SERVER", "unix:/dev/null")
        .status()
        .unwrap();
    assert!(status.success());
}
