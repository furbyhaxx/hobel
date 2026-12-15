//! UIKit `NSNotificationCenter` observers and system preference readers for `HobelView`:
//! foreground/background/active transitions, memory warnings, termination, Reduce Motion,
//! and Dynamic Type (`UIContentSizeCategory`).

#![allow(unsafe_code)]

use std::ffi::{CStr, c_char};
use std::ptr;
use std::sync::Arc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::NSString;

use crate::platform::main_queue;

use super::super::display_link::WakeSlot;
use super::super::lifecycle::{self, LifecycleNotification, OBSERVED_NOTIFICATIONS};
use super::super::machine::Event;
use super::step_view_retained;
use super::tint::read_view_accent;

#[link(name = "GameController", kind = "framework")]
unsafe extern "C" {
    static GCKeyboardDidConnectNotification: &'static NSString;
    static GCKeyboardDidDisconnectNotification: &'static NSString;
}

fn hardware_keyboard_present() -> bool {
    let Some(class) = AnyClass::get(c"GCKeyboard") else { return false; };
    // SAFETY: GCKeyboard.coalescedKeyboard returns a nullable object; only its presence matters.
    let keyboard: *mut AnyObject = unsafe { msg_send![class, coalescedKeyboard] };
    !keyboard.is_null()
}

/// Reads the live iOS Reduce Motion setting (`UIAccessibilityIsReduceMotionEnabled`).
pub(super) fn read_reduce_motion() -> bool {
    crate::platform::preferences::reduced_motion()
}

/// Reads the effective Dynamic Type text scale for `view`, checking the view's own
/// `traitCollection.preferredContentSizeCategory` first (so SwiftUI `.dynamicTypeSize(...)`
/// overrides apply) and falling back to the app-wide Dynamic Type body size.
pub(super) unsafe fn read_view_text_scale(view: &AnyObject) -> f32 {
    // SAFETY: `traitCollection` and `preferredContentSizeCategory` are standard main-thread
    // `UIView` / `UITraitCollection` properties on iOS 10+.
    unsafe {
        let traits: *mut AnyObject = msg_send![view, traitCollection];
        if !traits.is_null() {
            let category: *mut AnyObject = msg_send![traits, preferredContentSizeCategory];
            if !category.is_null() {
                let utf8: *const c_char = msg_send![category, UTF8String];
                if !utf8.is_null()
                    && let Ok(name) = CStr::from_ptr(utf8).to_str()
                    && let Some(scale) = lifecycle::content_size_category_to_text_scale(name)
                {
                    return scale;
                }
            }
        }
    }
    lifecycle::sanitize_text_scale(crate::platform::text_scale::current())
}

/// Re-samples Reduce Motion, Dynamic Type, and tint color for a strongly retained live `HobelView`
/// (called on attach, foreground, and become-active).
pub(super) unsafe fn sync_system_preferences(view: &Retained<AnyObject>) {
    // SAFETY: caller holds a strongly retained live `HobelView` on UIKit's main thread.
    unsafe {
        let reduced = read_reduce_motion();
        let text_scale = read_view_text_scale(&**view);
        let accent = read_view_accent(&**view);
        step_view_retained(view, Event::ReduceMotionChanged(reduced));
        step_view_retained(view, Event::HardwareKeyboardChanged(hardware_keyboard_present()));
        step_view_retained(view, Event::TextScaleChanged(text_scale));
        step_view_retained(view, Event::TintChanged(accent));
    }
}

unsafe fn deliver_notification(view: &Retained<AnyObject>, kind: LifecycleNotification) {
    // SAFETY: caller holds a strongly retained live `HobelView` on UIKit's main thread.
    unsafe {
        match kind {
            LifecycleNotification::WillResignActive => {
                step_view_retained(view, Event::ResignActive);
            }
            LifecycleNotification::DidBecomeActive => {
                sync_system_preferences(view);
                step_view_retained(view, Event::BecomeActive);
            }
            LifecycleNotification::DidEnterBackground => {
                step_view_retained(view, Event::Backgrounded);
            }
            LifecycleNotification::WillEnterForeground => {
                sync_system_preferences(view);
                step_view_retained(view, Event::Foregrounded);
            }
            LifecycleNotification::WillTerminate => {
                step_view_retained(view, Event::WillTerminate);
            }
            LifecycleNotification::DidReceiveMemoryWarning => {
                step_view_retained(view, Event::MemoryWarning);
            }
            LifecycleNotification::HardwareKeyboardChanged => {
                step_view_retained(view, Event::HardwareKeyboardChanged(hardware_keyboard_present()));
            }
            LifecycleNotification::ReduceMotionChanged => {
                step_view_retained(view, Event::ReduceMotionChanged(read_reduce_motion()));
            }
            LifecycleNotification::ContentSizeCategoryChanged => {
                let scale = read_view_text_scale(&**view);
                step_view_retained(view, Event::TextScaleChanged(scale));
            }
        }
    }
}

/// Registers UIKit lifecycle, memory-warning, Reduce Motion, and Dynamic Type observers on
/// `NSNotificationCenter.defaultCenter` forwarding into `HobelView`.
pub(super) unsafe fn register_observers(slot: Arc<WakeSlot>) -> Vec<Retained<AnyObject>> {
    let Some(center_cls) = AnyClass::get(c"NSNotificationCenter") else {
        return Vec::new();
    };
    // SAFETY: `NSNotificationCenter.defaultCenter` is a process-lifetime singleton.
    let center: Retained<AnyObject> = unsafe { msg_send![center_cls, defaultCenter] };
    let mut tokens = Vec::with_capacity(OBSERVED_NOTIFICATIONS.len() + 2);
    let mut observe = |name: &NSString, kind: LifecycleNotification| {
        let slot_cb = Arc::clone(&slot);
        let block = RcBlock::new(move |_: *mut AnyObject| {
            if MainThreadMarker::new().is_some() {
                if let Some(view) = slot_cb.upgrade() {
                    // SAFETY: main-thread notification delivery with a strongly retained live `HobelView`.
                    unsafe { deliver_notification(&view, kind) };
                }
            } else if slot_cb.is_alive() {
                let slot_main = Arc::clone(&slot_cb);
                main_queue::on_main(move || {
                    if let Some(view) = slot_main.upgrade() {
                        // SAFETY: main-queue dispatch with a strongly retained live `HobelView`.
                        unsafe { deliver_notification(&view, kind) };
                    }
                });
            }
        });
        // SAFETY: the notification center retains the block until the token is removed.
        let token: Option<Retained<AnyObject>> = unsafe {
            msg_send![
                &*center,
                addObserverForName: name,
                object: ptr::null::<AnyObject>(),
                queue: ptr::null::<AnyObject>(),
                usingBlock: &*block
            ]
        };
        if let Some(token) = token {
            tokens.push(token);
        }
    };
    for &(name, kind) in OBSERVED_NOTIFICATIONS {
        observe(&NSString::from_str(name), kind);
    }
    if AnyClass::get(c"GCKeyboard").is_some() {
        // SAFETY: GameController exports both notification constants on iOS 14 and later.
        unsafe {
            observe(GCKeyboardDidConnectNotification, LifecycleNotification::HardwareKeyboardChanged);
            observe(GCKeyboardDidDisconnectNotification, LifecycleNotification::HardwareKeyboardChanged);
        }
    }
    tokens
}

/// Removes all notification tokens previously returned by [`register_observers`].
pub(super) unsafe fn remove_observers(observers: &mut Vec<Retained<AnyObject>>) {
    if observers.is_empty() {
        return;
    }
    if let Some(center_cls) = AnyClass::get(c"NSNotificationCenter") {
        // SAFETY: `NSNotificationCenter.defaultCenter` is a process-lifetime singleton.
        let center: Retained<AnyObject> = unsafe { msg_send![center_cls, defaultCenter] };
        for token in observers.drain(..) {
            // SAFETY: each `token` was returned by `addObserverForName:object:queue:usingBlock:`.
            unsafe {
                let _: () = msg_send![&*center, removeObserver: &*token];
            }
        }
    } else {
        observers.clear();
    }
}