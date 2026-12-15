# hobel-notify

Post local notifications and receive remote push messages in Hobel apps. Local notifications use
the system backend on Android, Linux, macOS and Windows, or the Notifications API in a secure
browser context. Notifications are silent by default; call `Notification::sound(true)` to opt into
the system sound.

On Linux the first `available()`, `post` or `remove` connects to the session bus and waits up to
about 2.5 s for a notification backend, so make it after the first frame (`on_ready`). Inside a
Flatpak sandbox (`FLATPAK_ID` or `/.flatpak-info`), `hobel-notify` uses
`org.freedesktop.portal.Notification` (gating v2 keys such as `sound` on `version >= 2`) and
falls back to `org.freedesktop.Notifications` if the portal is unavailable; outside a sandbox it
talks directly to `org.freedesktop.Notifications`. Buttons post where supported; text boxes
(`Notification::reply`) are left out.

| Call | What it does |
| --- | --- |
| `register(&Identity::new(id, name).icon(path))` | Windows: registers the process's `AppUserModelID` and toast name and icon. Call it before opening any window. Linux: notifications carry the name and the id as their desktop entry (`<id>.desktop`). Android: names the notification channels; otherwise they use the app's label. macOS reads the identity from the bundle. |
| `adopt(&Identity)` | Windows: the same identity in the process, written nowhere, for an app whose installer registered the `AppUserModelId\<id>` key and the activation scheme: toasts post under that id and open that scheme. A second call with the same id only changes the scheme, so an app can add it once it knows its install. |
| `available()` | Whether the platform backend is present. On Android this requires a Hobel Android host, not permission to post. |
| `permission(cb)`, `request_permission(cb)` | Reads the system `Permission` or asks the user on macOS and Android without posting. The callback may run synchronously or on another thread. |
| `post(&Notification)`, `remove(ids)` | Posts a notification with an id, title, body and string user info, or takes it out of the system's list. Posting the same id replaces the notification. On macOS the first post asks for permission. |
| `on_click(f)` | Calls `f` with the clicked notification's id and user info, from any thread. Install it at launch. Android taps launch the app if needed; Windows clicks also can if the app registers an activation scheme. Linux delivers clicks to the posting process while it runs and carries the server's XDG activation token, when supplied, in `Click::activation_token()`. |
| `Identity::activation(scheme)`, `click_from_url(url)` | Windows: toasts open `<scheme>://notification/<id>?<user info>` when clicked, so a toast left in the notification center starts the app after it quit. `register` points the scheme at the running executable for the user. Hand the links the app receives (`hobel::App::on_open_url`, with `hobel::single_instance` so a click while it runs reaches the running process) to `click_from_url`, which returns the click for the app's own links. |
| `app_focused()`, `bring_to_front()` | Whether one of the app's windows is in front (skip notifying then), and bringing the frontmost window forward and focusing it, restoring it if minimized, for a click. |

```rust
fn main() {
    let _ = hobel_notify::register(&hobel_notify::Identity::new("com.example.app", "Example").icon(icon_png));
    hobel_notify::on_click(|click| open(click.get("session")));
    // Later, while the window isn't focused:
    hobel_notify::post(&hobel_notify::Notification::new("n-1", "Response ready").body("Fix the build").info("session", "ses_1"));
}
```

On Android, declare `POST_NOTIFICATIONS` and target Android API 33 or higher
to show the runtime prompt. The system can show up to three buttons; tapping one opens
the app and reports its id in `Click::action()`. Inline text replies are not shown.
See [Hobel's Android guide](../../ANDROID.md#notifications) for the manifest and sample code.
Android [scheduled reminders](../../ANDROID.md#schedule-a-reminder) also arrive through `on_click`,
with `click.get("alarm_id")` and a `hobel.reminder.` ID prefix. Wake-up clocks have separate controls.

## Receive remote push messages

Install `on_push_message` at launch and use `on_push_token` to observe registration status. Send
the endpoint (or token) and any Web Push keys from `PushStatus::Registered` to your app's server.
Messages go to your handler, not to the notification center. Call `post` if you want to show one.

**Web:** In a secure context, register your service worker, then call
`register_web_push(vapid_public_key_b64url, reply)` from a user gesture. The worker handles the
browser's `push` event and forwards the message to the page with `client.postMessage`:

```js
client.postMessage({ type: "hobel-push", title: "Update ready", payload: new Uint8Array([1, 2]) });
```

`id`, `title`, and `body` are optional strings. `payload` is an optional `Uint8Array` or
`ArrayBuffer`, and `info` is an optional array of `[key, value]` string pairs. Your worker is
responsible for showing a notification when the browser requires one.

**Android:** Follow [Remote push](../../ANDROID.md#remote-push) to enable the UnifiedPush
receiver or copy the optional Firebase service into your Gradle app. Neither Hobel nor this
crate requires Google Play Services. Call `register_unified_push(distributor, None)` after
the host attaches and `unregister_unified_push()` to remove that registration. These calls
return `PushError::Unsupported` on other platforms.

**Custom native connectors:** Call `deliver_push_registration` with a
`PushSubscription::new(PushTransport::UnifiedPush, endpoint)`, `deliver_push_message` with the
incoming `PushMessage`, or `deliver_push_failure` on registration failure.

`unregister_push` clears local push state and unsubscribes in the browser. On native platforms,
the connector must also unregister with its distributor. `hobel_mac::notify` re-exports this crate.
