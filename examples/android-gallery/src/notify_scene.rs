//! Demonstrates Android notification permission, posting, removal, and tap results.

use std::sync::{Arc, Mutex, PoisonError};

use hobel::tok::{self, radius, space, type_, Theme};
use hobel::{col, el, text, App, AppSpec, Cx, El, Waker, WindowHandle, WindowOptions, WindowSpec};
use hobel_notify::{Notification, Permission};

const ID: &str = "hobel.gallery.demo";
const ACTION: &str = "open-demo";

#[derive(Default)]
pub(crate) struct Scene {
    reply: Arc<Mutex<Option<Permission>>>,
    wake: Option<Waker>,
    permission: Option<Permission>,
    status: Option<&'static str>,
    click: Option<String>,
    posts: u32,
}
thread_local! {
    static WINDOW: std::cell::RefCell<Option<WindowHandle>> = const { std::cell::RefCell::new(None) };
}

/// Registers the notifications page hidden, so a notification tap can show it on a cold start.
pub(crate) fn install<S: 'static>(mut root: App<S>) -> App<S> {
    let app = App::new(AppSpec::<Scene> {
        setup: Some(|s, wake| s.wake = Some(wake)),
        poll: Some(|s, _, tx| {
            let Some(permission) = s
                .reply
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()
            else {
                return false;
            };
            tx.instant();
            s.permission.replace(permission) != Some(permission)
        }),
        ..AppSpec::new("Notifications", (400.0, 800.0), Scene::default, view)
    });
    let handle = app.handle();
    let app = app.on_ready(move |_| {
        let handle = handle.clone();
        hobel_notify::permission(move |permission| {
            handle.update(move |s, _| s.permission = Some(permission));
        });
    });
    let page = WindowSpec::from_app("android-notifications", app).options(WindowOptions {
        visible: false,
        ..WindowOptions::default()
    });
    let (handle, window) = root.window(page);
    WINDOW.with(|w| *w.borrow_mut() = Some(window.clone()));
    hobel_notify::on_click(move |click| {
        if click.id == "hobel.reminder.review" && click.get("alarm_id") == Some("review") {
            handle.update(|s, _| s.click = Some("Review notes · scheduled reminder".into()));
            window.show();
            return;
        }
        if click.id != ID {
            return;
        }
        let action = click.action().unwrap_or("notification body");
        let source = click.get("source").unwrap_or("unknown");
        let result = format!("Clicked: {action} ({source})");
        println!("{result}");
        handle.update(move |s, _| s.click = Some(result));
        window.show();
    });
    root
}

pub(crate) fn open() {
    WINDOW.with(|w| {
        if let Some(window) = &*w.borrow() {
            window.show()
        }
    });
}

fn request(s: &mut Scene) {
    let reply = Arc::clone(&s.reply);
    let wake = s.wake.clone();
    hobel_notify::request_permission(move |permission| {
        *reply.lock().unwrap_or_else(PoisonError::into_inner) = Some(permission);
        if let Some(wake) = wake {
            wake();
        }
    });
}

fn post(s: &mut Scene, sound: bool) {
    s.posts += 1;
    let notification = Notification::new(ID, "Hobel notification demo")
        .body(format!(
            "Post #{}. Tap this notification or Open demo.",
            s.posts
        ))
        .info("source", "android-gallery")
        .action(ACTION, "Open demo")
        .sound(sound);
    s.status = Some(if hobel_notify::post(&notification) {
        "Posted. Open the notification shade."
    } else {
        "Not posted. Check your notification settings."
    });
}

fn button(label: &'static str, theme: Theme) -> El {
    el().key(label)
        .role("button")
        .label(label)
        .focusable(true)
        .w_full()
        .min_h(48.0)
        .center()
        .padding(space::S2)
        .radius(radius::MD)
        .fill(theme.card)
        .child(text(label).font(type_::BODY).color(theme.text))
}

pub(crate) fn view(s: &Scene, cx: &mut Cx<Scene>) -> El {
    let theme = tok::theme(cx.system_dark());
    let [top, right, bottom, left] = cx.safe_area();
    let permission = match s.permission {
        Some(Permission::Allowed | Permission::Provisional) => "Permission: allowed",
        Some(Permission::Denied) => "Permission: not granted",
        Some(Permission::NotDetermined) => "Permission: not yet requested",
        Some(_) => "Permission: unavailable",
        None => "Checking permission…",
    };
    col()
        .w_full()
        .h_full()
        .pt(top + space::S6)
        .pr(right + space::S6)
        .pb(bottom + space::S6)
        .pl(left + space::S6)
        .gap(space::S3)
        .fill(theme.bg)
        .child(
            text("Android notifications")
                .font(type_::TITLE)
                .color(theme.text),
        )
        .child(
            text(permission)
                .font(type_::BODY)
                .color(theme.text_secondary),
        )
        .child(button("Request permission", theme).on_press(request))
        .child(button("Post notification", theme).on_press(|s: &mut Scene| post(s, false)))
        .child(button("Post with sound", theme).on_press(|s: &mut Scene| post(s, true)))
        .child(
            button("Remove notification", theme).on_press(|s: &mut Scene| {
                hobel_notify::remove(&[ID]);
                s.status = Some("Removed the demo notification.");
            }),
        )
        .child(
            button("Return to component gallery", theme)
                .on_press_tx(|_: &mut Scene, tx| tx.close_window()),
        )
        .child(
            text(s.status.unwrap_or("No notification posted yet."))
                .font(type_::BODY)
                .color(theme.text_secondary),
        )
        .child(
            text(s.click.as_deref().unwrap_or("No tap received yet."))
                .font(type_::BODY)
                .color(theme.text),
        )
}
