# AGENTS.md — rune-notify

Zero-Rune-dependency OS notification crate (excluded from default workspace members; test with `-p rune-notify`).

## Layout
- `src/lib.rs`: `Notification`, actions/replies, click dispatch, no-op fallback for unsupported targets.
- `src/android.rs`, `src/android_payload.rs`: Android JNI bridge to `RuneNotify.kt` and host-testable channel and click payloads.
- `src/mac.rs`: macOS `UNUserNotificationCenter` (requires bundled app).
- `src/windows.rs`: Windows toast notifications (`Windows.UI.Notifications`) under `AppUserModelID`.
- `src/linux.rs`, `src/linux_format.rs`: dedicated D-Bus thread using XDG Notification portal inside Flatpak and `org.freedesktop.Notifications` outside.

## Integration & invariants
- Users: `crates/rune-mac`, Rune's Android host (registers JNI at load), and downstream apps.
- Notifications are silent by default (`Notification::sound(true)` opts in).
- Never connect D-Bus or OS notification daemons before the first frame (`on_ready`).
- Unsupported targets (iOS, web) must compile cleanly with `available() == false` and no-op calls.
