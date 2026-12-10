use super::{AudioRouteDevice, AudioRouteKind};

pub(super) fn normalize(mut routes: Vec<AudioRouteDevice>) -> Vec<AudioRouteDevice> {
    let mut unique: Vec<AudioRouteDevice> = Vec::with_capacity(routes.len());
    for mut route in routes.drain(..) {
        if route.id.is_empty() || route.id.contains('\0') {
            continue;
        }
        route.name = route.name.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(old) = unique.iter_mut().find(|d| d.id == route.id) {
            if old.name.is_empty() {
                old.name = route.name;
            }
            if old.kind == AudioRouteKind::Other {
                old.kind = route.kind;
            }
            old.is_default |= route.is_default;
            old.is_active |= route.is_active;
        } else {
            unique.push(route);
        }
    }
    for route in &mut unique {
        if route.name.is_empty() {
            route.name.clone_from(&route.id);
        }
    }
    unique.sort_by(|a, b| {
        b.is_default
            .cmp(&a.is_default)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
    unique
}

#[cfg(any(test, target_os = "android"))]
pub(super) fn android_type(code: i32) -> AudioRouteKind {
    use AudioRouteKind::*;
    match code {
        1 => Earpiece,                          // TYPE_BUILTIN_EARPIECE
        2 | 24 => Speaker,                      // TYPE_BUILTIN_SPEAKER[_SAFE]
        3 | 4 => WiredHeadset,                  // TYPE_WIRED_HEADSET / TYPE_WIRED_HEADPHONES
        7 | 8 | 23 | 26 | 27 | 30 => Bluetooth, // SCO, A2DP, hearing aid and BLE
        9 | 10 | 29 => Hdmi,                    // TYPE_HDMI / ARC / EARC
        11 | 12 | 22 => Usb,                    // TYPE_USB_DEVICE / ACCESSORY / HEADSET
        _ => Other,
    }
}

#[cfg(any(test, target_os = "linux"))]
pub(super) fn pulse_kind(sink: &str, port: &str) -> AudioRouteKind {
    use AudioRouteKind::*;
    let value = format!("{sink} {port}").to_ascii_lowercase();
    if ["bluez", "bluetooth", "a2dp", "handsfree"]
        .iter()
        .any(|part| value.contains(part))
    {
        Bluetooth
    } else if value.contains("usb") {
        Usb
    } else if value.contains("hdmi") || value.contains("displayport") {
        Hdmi
    } else if value.contains("headphone") || value.contains("headset") {
        WiredHeadset
    } else if value.contains("earpiece") || value.contains("handset") {
        Earpiece
    } else if value.contains("speaker") {
        Speaker
    } else {
        Other
    }
}
