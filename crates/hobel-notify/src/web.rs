//! Page and service worker notifications in a secure browser context.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;

use js_sys::{Array, Function, Object, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Event, MessageEvent, Notification as BrowserNotification, NotificationOptions,
    ServiceWorkerContainer, ServiceWorkerRegistration, VisibilityState, Window,
};

use crate::{ACTION, Click, Notification, Permission, deliver, permission_from_web_status};

const NOTIFICATION: &str = "Notification";
const PERMISSION: &str = "permission";
const SERVICE_WORKER: &str = "serviceWorker";
const MESSAGE: &str = "message";
const START_MESSAGES: &str = "startMessages";
const GET_NOTIFICATIONS: &str = "getNotifications";
const TYPE: &str = "type";
const CLICK_TYPE: &str = "hobel-notify-click";
const ID: &str = "id";
const INFO: &str = "info";
const CLICK_ACTION: &str = "action";
const TAG: &str = "tag";

thread_local! {
    static WORKER_LISTENER: OnceCell<Closure<dyn FnMut(MessageEvent)>> = const { OnceCell::new() };
    static PAGE_NOTIFICATIONS: PageNotifications = PageNotifications::new();
}

struct PageNotifications {
    handles: RefCell<HashMap<String, BrowserNotification>>,
    click: Closure<dyn FnMut(Event)>,
    dismiss: Closure<dyn FnMut(Event)>,
}

impl PageNotifications {
    fn new() -> Self {
        Self {
            handles: RefCell::new(HashMap::new()),
            click: Closure::new(on_page_click),
            dismiss: Closure::new(on_page_dismiss),
        }
    }
}

pub(super) fn property(object: &JsValue, key: &str) -> Option<JsValue> {
    Reflect::get(object, &key.into()).ok()
}

pub(super) fn string_property(object: &JsValue, key: &str) -> Option<String> {
    property(object, key)?.as_string()
}

pub(super) fn info_pairs(value: JsValue) -> Option<impl Iterator<Item = (String, String)>> {
    let pairs = value.dyn_into::<Array>().ok()?;
    Some(pairs.into_iter().filter_map(|pair| {
        let pair = pair.dyn_into::<Array>().ok()?;
        Some((pair.get(0).as_string()?, pair.get(1).as_string()?))
    }))
}

pub(super) fn secure_window() -> Option<Window> {
    web_sys::window().filter(Window::is_secure_context)
}

fn notification_window() -> Option<Window> {
    let window = secure_window()?;
    Reflect::has(&js_sys::global(), &NOTIFICATION.into())
        .ok()?
        .then_some(window)
}

pub(super) fn available() -> bool {
    notification_window().is_some()
}

pub(super) fn current_permission() -> Permission {
    let status =
        property(&js_sys::global(), NOTIFICATION).and_then(|api| string_property(&api, PERMISSION));
    permission_from_web_status(status.as_deref())
}

pub(super) fn permission(cb: impl FnOnce(Permission) + Send + 'static) {
    cb(if available() {
        current_permission()
    } else {
        Permission::Unavailable
    });
}

pub(super) fn request_permission(cb: impl FnOnce(Permission) + Send + 'static) {
    // Call before spawning so the request still has the browser's user activation.
    if available()
        && let Ok(promise) = BrowserNotification::request_permission()
    {
        spawn_local(async move {
            let status = JsFuture::from(promise)
                .await
                .ok()
                .and_then(|value| value.as_string());
            cb(permission_from_web_status(status.as_deref()));
        });
    } else {
        cb(Permission::Unavailable);
    }
}

pub(super) fn service_worker(window: &Window) -> Option<ServiceWorkerContainer> {
    property(&window.navigator(), SERVICE_WORKER)?
        .dyn_into()
        .ok()
}

pub(super) async fn worker_registration(
    worker: &ServiceWorkerContainer,
) -> Result<Option<ServiceWorkerRegistration>, JsValue> {
    // `ready` can stay pending forever on a page without an active worker.
    let registration = JsFuture::from(worker.get_registration()).await?;
    if registration.is_undefined() {
        Ok(None)
    } else {
        registration.dyn_into().map(Some)
    }
}

fn read_click(data: &JsValue) -> Option<Click> {
    let id = string_property(data, ID)?;
    let info = info_pairs(property(data, INFO)?)?
        .filter(|(key, _)| key != ACTION)
        .collect();
    Some(Click { id, info })
}

fn on_worker_message(event: MessageEvent) {
    let data = event.data();
    match string_property(&data, TYPE).as_deref() {
        Some("hobel-push") => return crate::push::receive_web_message(&data),
        Some(CLICK_TYPE) => (),
        _ => return,
    }
    let Some(mut click) = read_click(&data) else {
        return;
    };
    if let Some(action) = string_property(&data, CLICK_ACTION).filter(|action| !action.is_empty()) {
        click.info.push((ACTION.into(), action));
    }
    deliver(click);
}

pub(super) fn attach_worker_listener(worker: &ServiceWorkerContainer) {
    WORKER_LISTENER.with(|listener| {
        if listener.get().is_some() {
            return;
        }
        let callback = Closure::new(on_worker_message);
        if worker
            .add_event_listener_with_callback(MESSAGE, callback.as_js_value().unchecked_ref())
            .is_ok()
        {
            drop(listener.set(callback));
            if let Some(start) = property(worker, START_MESSAGES)
                .and_then(|method| method.dyn_into::<Function>().ok())
            {
                drop(start.call0(worker));
            }
        }
    });
}

pub(super) fn listen_for_worker_messages() {
    if let Some(worker) = secure_window().as_ref().and_then(service_worker) {
        attach_worker_listener(&worker);
    }
}

fn options(n: &Notification) -> Option<NotificationOptions> {
    let options = NotificationOptions::new();
    options.set_body(&n.body);
    options.set_tag(&n.id);
    options.set_silent(Some(!n.sound));
    let data = Object::new();
    let pairs = Array::new();
    for (key, value) in &n.info {
        pairs.push(&Array::of2(&key.into(), &value.into()).into());
    }
    if !set_property(&data, ID, &n.id.as_str().into()) || !set_property(&data, INFO, &pairs) {
        return None;
    }
    options.set_data(&data);
    Some(options)
}

pub(super) fn set_property(object: &Object, key: &str, value: &JsValue) -> bool {
    Reflect::set(object, &key.into(), value).unwrap_or(false)
}

pub(super) fn post(n: &Notification) -> bool {
    let Some(window) = notification_window() else {
        return false;
    };
    if current_permission() != Permission::Allowed {
        return false;
    }
    let Some(options) = options(n) else {
        return false;
    };
    let Some(worker) = service_worker(&window) else {
        return post_from_page(&n.id, &n.title, &options);
    };
    attach_worker_listener(&worker);
    let id = n.id.clone();
    let title = n.title.clone();
    spawn_local(async move {
        if let Ok(Some(registration)) = worker_registration(&worker).await
            && registration.active().is_some()
        {
            if let Ok(promise) = registration.show_notification_with_options(&title, &options) {
                drop(JsFuture::from(promise).await);
            }
        } else {
            post_from_page(&id, &title, &options);
        }
    });
    true
}

fn post_from_page(id: &str, title: &str, options: &NotificationOptions) -> bool {
    let Ok(notification) = BrowserNotification::new_with_options(title, options) else {
        return false;
    };
    let previous = PAGE_NOTIFICATIONS.with(|page| {
        notification.set_onclick(Some(page.click.as_js_value().unchecked_ref()));
        notification.set_onclose(Some(page.dismiss.as_js_value().unchecked_ref()));
        notification.set_onerror(Some(page.dismiss.as_js_value().unchecked_ref()));
        page.handles
            .borrow_mut()
            .insert(id.to_owned(), notification)
    });
    if let Some(previous) = previous {
        close_page_notification(previous);
    }
    true
}

fn event_notification(event: &Event) -> Option<BrowserNotification> {
    event.current_target()?.dyn_into().ok()
}

fn on_page_click(event: Event) {
    if let Some(click) = event_notification(&event).and_then(|n| read_click(&n.data())) {
        bring_to_front();
        deliver(click);
    }
}

fn on_page_dismiss(event: Event) {
    let Some(notification) = event_notification(&event) else {
        return;
    };
    if let Some(id) = string_property(&notification.data(), ID) {
        PAGE_NOTIFICATIONS.with(|page| {
            let mut handles = page.handles.borrow_mut();
            if handles
                .get(&id)
                .is_some_and(|current| Object::is(current, &notification))
            {
                handles.remove(&id);
            }
        });
    }
}

fn close_page_notification(notification: BrowserNotification) {
    notification.set_onclick(None);
    notification.set_onclose(None);
    notification.set_onerror(None);
    notification.close();
}

pub(super) fn remove(ids: &[&str]) {
    for id in ids {
        if let Some(notification) =
            PAGE_NOTIFICATIONS.with(|page| page.handles.borrow_mut().remove(*id))
        {
            close_page_notification(notification);
        }
    }
    let Some(worker) = secure_window().as_ref().and_then(service_worker) else {
        return;
    };
    let ids: Vec<_> = ids.iter().map(|id| (*id).to_owned()).collect();
    spawn_local(async move {
        if let Ok(Some(registration)) = worker_registration(&worker).await {
            remove_from_worker(&registration, &ids).await;
        }
    });
}

async fn remove_from_worker(registration: &ServiceWorkerRegistration, ids: &[String]) {
    // web-sys only binds the no-argument overload of `getNotifications`.
    let Some(get) = property(registration, GET_NOTIFICATIONS)
        .and_then(|method| method.dyn_into::<Function>().ok())
    else {
        return;
    };
    for id in ids {
        let options = Object::new();
        if !set_property(&options, TAG, &id.as_str().into()) {
            continue;
        }
        if let Ok(promise) = get
            .call1(registration, &options)
            .and_then(JsCast::dyn_into::<Promise>)
            && let Ok(result) = JsFuture::from(promise).await
            && let Ok(notifications) = result.dyn_into::<Array>()
        {
            for notification in notifications
                .iter()
                .filter_map(|n| n.dyn_into::<BrowserNotification>().ok())
            {
                // An empty tag filter also returns notifications with nonempty tags.
                if !id.is_empty() || notification.tag().as_deref() == Some("") {
                    notification.close();
                }
            }
        }
    }
}

pub(super) fn app_focused() -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .is_some_and(|document| {
            document.visibility_state() == VisibilityState::Visible
                && document.has_focus().unwrap_or(false)
        })
}

pub(super) fn bring_to_front() {
    if let Some(window) = web_sys::window() {
        drop(window.focus());
    }
}
