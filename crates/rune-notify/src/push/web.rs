use std::cell::RefCell;
use std::sync::PoisonError;

use js_sys::{ArrayBuffer, Function, Object, Promise, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Notification, ServiceWorkerContainer, ServiceWorkerRegistration};

use crate::Permission;
use crate::web::{
    attach_worker_listener, current_permission, info_pairs, property, secure_window,
    service_worker, set_property, string_property, worker_registration,
};

use super::machine::Attempt;
use super::{
    Event, PushError, PushMessage, PushSubscription, PushTransport, Registration, STATE,
    deliver_push_message, dispatch,
};

thread_local! {
    static MUTATION: RefCell<Option<Promise>> = const { RefCell::new(None) };
}

fn browser_error(error: JsValue) -> PushError {
    match string_property(&error, "name").as_deref() {
        Some("NotAllowedError") => PushError::PermissionDenied,
        Some("NotSupportedError") => PushError::Unsupported,
        _ => PushError::Failed(
            string_property(&error, "message")
                .or_else(|| error.as_string())
                .unwrap_or_else(|| "browser push operation failed".into()),
        ),
    }
}

fn subscribe_error(error: JsValue) -> PushError {
    if string_property(&error, "name").as_deref() == Some("InvalidAccessError") {
        PushError::InvalidVapidKey
    } else {
        browser_error(error)
    }
}

fn method(object: &JsValue, name: &str) -> Result<Function, PushError> {
    property(object, name)
        .and_then(|value| value.dyn_into().ok())
        .ok_or(PushError::Unsupported)
}

fn push_manager(registration: &ServiceWorkerRegistration) -> Result<JsValue, PushError> {
    property(registration, "pushManager")
        .filter(|value| !value.is_null() && !value.is_undefined())
        .ok_or(PushError::Unsupported)
}

async fn wait_for_mutation() {
    // Browser mutations cannot be canceled. Wait for them before reading or replacing a subscription.
    while let Some(pending) = MUTATION.with(|slot| slot.borrow().clone()) {
        drop(JsFuture::from(pending).await);
    }
}

async fn mutate(result: JsValue) -> Result<JsValue, JsValue> {
    let promise: Promise = result.dyn_into()?;
    MUTATION.with(|slot| slot.replace(Some(promise.clone())));
    let result = JsFuture::from(promise).await;
    MUTATION.with(|slot| slot.replace(None));
    result
}

pub(super) fn subscribe(attempt: Attempt, key: [u8; 65]) {
    if !STATE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .registering(attempt)
    {
        return;
    }
    let Some(worker) = secure_window().as_ref().and_then(service_worker) else {
        dispatch(Event::RegistrationFinished(
            attempt,
            Err(PushError::Unsupported),
        ));
        return;
    };
    attach_worker_listener(&worker);
    let permission = match current_permission() {
        // Some browsers require activation while requesting permission, before any await.
        Permission::NotDetermined => Notification::request_permission()
            .map(Some)
            .map_err(browser_error),
        Permission::Allowed => Ok(None),
        Permission::Denied => Err(PushError::PermissionDenied),
        _ => Err(PushError::Unsupported),
    };
    spawn_local(async move {
        let result = subscribe_ready(&worker, attempt, key, permission).await;
        dispatch(Event::RegistrationFinished(attempt, result));
    });
}

async fn subscribe_ready(
    worker: &ServiceWorkerContainer,
    attempt: Attempt,
    key: [u8; 65],
    permission: Result<Option<Promise>, PushError>,
) -> Registration {
    if let Some(permission) = permission?
        && JsFuture::from(permission)
            .await
            .map_err(browser_error)?
            .as_string()
            .as_deref()
            != Some("granted")
    {
        return Err(PushError::PermissionDenied);
    }
    if worker_registration(worker)
        .await
        .map_err(browser_error)?
        .is_none()
    {
        return Err(PushError::NoServiceWorker);
    }
    let registration = JsFuture::from(worker.ready().map_err(browser_error)?)
        .await
        .map_err(browser_error)?
        .dyn_into()
        .map_err(browser_error)?;
    let manager = push_manager(&registration)?;
    let subscribe = method(&manager, "subscribe")?;
    let options = Object::new();
    if !set_property(&options, "userVisibleOnly", &JsValue::TRUE)
        || !set_property(
            &options,
            "applicationServerKey",
            &Uint8Array::from(key.as_slice()),
        )
    {
        return Err(PushError::Failed(
            "could not set Web Push subscription options".into(),
        ));
    }
    wait_for_mutation().await;
    if !STATE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .registering(attempt)
    {
        return Err(PushError::Failed("push registration superseded".into()));
    }
    let subscription = mutate(
        subscribe
            .call1(&manager, &options)
            .map_err(subscribe_error)?,
    )
    .await
    .map_err(subscribe_error)?;
    read_subscription(&subscription)
}

fn read_subscription(subscription: &JsValue) -> Registration {
    let document = method(subscription, "toJSON")?
        .call0(subscription)
        .map_err(browser_error)?;
    if let Some(endpoint) =
        string_property(&document, "endpoint").filter(|endpoint| !endpoint.is_empty())
        && let Some(keys) = property(&document, "keys")
        && let Some(p256dh) = string_property(&keys, "p256dh").filter(|key| !key.is_empty())
        && let Some(auth) = string_property(&keys, "auth").filter(|key| !key.is_empty())
    {
        return Ok(PushSubscription::new(PushTransport::WebPush, endpoint).with_keys(p256dh, auth));
    }
    Err(PushError::Failed(
        "browser returned an incomplete Web Push subscription".into(),
    ))
}

pub(super) fn unsubscribe(attempt: Attempt) {
    spawn_local(async move {
        let ok = remove_subscription(attempt).await.unwrap_or(false);
        dispatch(Event::UnregistrationFinished(attempt, ok));
    });
}

async fn remove_subscription(attempt: Attempt) -> Result<bool, PushError> {
    let Some(window) = secure_window() else {
        return Ok(true);
    };
    let Some(worker) = service_worker(&window) else {
        return Ok(true);
    };
    let Some(registration) = worker_registration(&worker).await.map_err(browser_error)? else {
        return Ok(true);
    };
    let Ok(manager) = push_manager(&registration) else {
        return Ok(true);
    };
    wait_for_mutation().await;
    if !STATE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .unregistering(attempt)
    {
        return Ok(false);
    }
    let get = method(&manager, "getSubscription")?
        .call0(&manager)
        .map_err(browser_error)?;
    let subscription = JsFuture::from(get.dyn_into::<Promise>().map_err(browser_error)?)
        .await
        .map_err(browser_error)?;
    if subscription.is_null() {
        return Ok(true);
    }
    if !STATE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .unregistering(attempt)
    {
        return Ok(false);
    }
    let remove = method(&subscription, "unsubscribe")?
        .call0(&subscription)
        .map_err(browser_error)?;
    Ok(mutate(remove).await.map_err(browser_error)?.as_bool() == Some(true))
}

pub(crate) fn receive_web_message(data: &JsValue) {
    let payload = match property(data, "payload") {
        None => return,
        Some(value) if value.is_undefined() || value.is_null() => Vec::new(),
        Some(value) if value.is_instance_of::<Uint8Array>() => Uint8Array::from(value).to_vec(),
        Some(value) if value.is_instance_of::<ArrayBuffer>() => Uint8Array::new(&value).to_vec(),
        _ => return,
    };
    deliver_push_message(PushMessage {
        id: string_property(data, "id"),
        title: string_property(data, "title"),
        body: string_property(data, "body"),
        payload,
        info: property(data, "info")
            .and_then(info_pairs)
            .into_iter()
            .flatten()
            .collect(),
    });
}
