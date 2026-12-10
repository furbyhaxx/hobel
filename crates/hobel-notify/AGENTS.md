# AGENTS.md — hobel-notify

Zero-Hobel-dependency OS notification crate (excluded from default workspace members; test with `-p hobel-notify`).

## Layout
- `src/lib.rs`: `Notification`, actions/replies, click dispatch, no-op fallback for unsupported targets.
- `src/android.rs`, `src/android_payload.rs`: Android JNI bridge to `HobelNotify.kt` and host-testable channel and click payloads.
- `src/mac.rs`: macOS `UNUserNotificationCenter` (requires bundled app).
- `src/windows.rs`: Windows toast notifications (`Windows.UI.Notifications`) under `AppUserModelID`.
- `src/linux.rs`, `src/linux_format.rs`: dedicated D-Bus thread using XDG Notification portal inside Flatpak and `org.freedesktop.Notifications` outside.
- `src/web.rs`: browser Notifications API and service worker bridge (`wasm32`).

## Integration & invariants
- Users: `crates/hobel-mac`, Hobel's Android host (registers JNI at load), and downstream apps.
- Notifications are silent by default (`Notification::sound(true)` opts in).
- Never connect D-Bus or OS notification daemons before the first frame (`on_ready`).
- Web requires a secure context and notification permission. Request it from a user gesture. Use an active service worker on mobile; the desktop fallback uses `new Notification`.
- Service workers receive `{ id, info }` in `notification.data` and post `{ type: "hobel-notify-click", id, action?, info }` to the app client; `info` is an array of `[key, value]` pairs. Install `on_click` at launch to receive these messages.
- Unsupported targets (such as iOS native) must compile cleanly with `available() == false` and no-op calls.
