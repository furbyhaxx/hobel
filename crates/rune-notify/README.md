# rune-notify

System notifications for Rune apps: `UNUserNotificationCenter` on macOS, toast notifications on
Windows, Android `NotificationManager`, and `org.freedesktop.Notifications` or the XDG Notification
portal on Linux. Elsewhere `available()` is false and every call does nothing. Notifications are
silent by default; call `Notification::sound(true)` to opt into the system sound.

On Linux the first `available()`, `post` or `remove` connects to the session bus and waits up to
about 2.5 s for a notification backend, so make it after the first frame (`on_ready`). Inside a
Flatpak sandbox (`FLATPAK_ID` or `/.flatpak-info`), `rune-notify` uses
`org.freedesktop.portal.Notification` (gating v2 keys such as `sound` on `version >= 2`) and
falls back to `org.freedesktop.Notifications` if the portal is unavailable; outside a sandbox it
talks directly to `org.freedesktop.Notifications`. Buttons post where supported; text boxes
(`Notification::reply`) are left out.

| Call | What it does |
| --- | --- |
| `register(&Identity::new(id, name).icon(path))` | Windows: registers the process's `AppUserModelID` and toast name and icon. Call it before opening any window. Linux: notifications carry the name and the id as their desktop entry (`<id>.desktop`). Android: names the notification channels; otherwise they use the app's label. macOS reads the identity from the bundle. |
| `adopt(&Identity)` | Windows: the same identity in the process, written nowhere, for an app whose installer registered the `AppUserModelId\<id>` key and the activation scheme: toasts post under that id and open that scheme. A second call with the same id only changes the scheme, so an app can add it once it knows its install. |
| `available()` | Whether the platform backend is present. On Android this requires a Rune Android host, not permission to post. |
| `permission(cb)`, `request_permission(cb)` | Reads the system `Permission` or asks the user on macOS and Android without posting. The callback may run synchronously or on another thread. |
| `post(&Notification)`, `remove(ids)` | Posts a notification with an id, title, body and string user info, or takes it out of the system's list. Posting the same id replaces the notification. On macOS the first post asks for permission. |
| `on_click(f)` | Calls `f` with the clicked notification's id and user info, from any thread. Install it at launch. Android taps launch the app if needed; Windows clicks also can if the app registers an activation scheme. Linux delivers clicks to the posting process while it runs and carries the server's XDG activation token, when supplied, in `Click::activation_token()`. |
| `Identity::activation(scheme)`, `click_from_url(url)` | Windows: toasts open `<scheme>://notification/<id>?<user info>` when clicked, so a toast left in the notification center starts the app after it quit. `register` points the scheme at the running executable for the user. Hand the links the app receives (`rune::App::on_open_url`, with `rune::single_instance` so a click while it runs reaches the running process) to `click_from_url`, which returns the click for the app's own links. |
| `app_focused()`, `bring_to_front()` | Whether one of the app's windows is in front (skip notifying then), and bringing the frontmost window forward and focusing it, restoring it if minimized, for a click. |

```rust
fn main() {
    let _ = rune_notify::register(&rune_notify::Identity::new("com.example.app", "Example").icon(icon_png));
    rune_notify::on_click(|click| open(click.get("session")));
    // Later, while the window isn't focused:
    rune_notify::post(&rune_notify::Notification::new("n-1", "Response ready").body("Fix the build").info("session", "ses_1"));
}
```

On Android, declare `POST_NOTIFICATIONS` and target Android API 33 or higher
to show the runtime prompt. The system can show up to three buttons; tapping one opens
the app and reports its id in `Click::action()`. Inline text replies are not shown.
See [Rune's Android guide](../../ANDROID.md#notifications) for the manifest and sample code.

`rune_mac::notify` re-exports this crate.
