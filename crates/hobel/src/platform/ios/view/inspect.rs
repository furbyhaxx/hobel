use std::sync::Arc;

use objc2::rc::Retained;

use super::{Event, IosApp, WakeSlot, main_queue, step_view_retained, with_inner_mut};

pub(super) fn start(app: &mut dyn IosApp, slot: Arc<WakeSlot>) {
    app.start_inspector(Box::new(move || {
        if !slot.is_alive() {
            return false;
        }
        let slot = Arc::clone(&slot);
        main_queue::on_main(move || {
            if let Some(view) = slot.upgrade() {
                // SAFETY: the retained view is live on the main queue.
                let redraw = unsafe {
                    with_inner_mut(Retained::as_ptr(&view).cast_mut(), |_, _, inner| {
                        inner.app.inspect_request()
                    })
                };
                if redraw == Some(true) {
                    // SAFETY: the view is still retained, and its inner borrow has ended.
                    unsafe { step_view_retained(&view, Event::Wake) };
                }
            }
        });
        true
    }));
}
