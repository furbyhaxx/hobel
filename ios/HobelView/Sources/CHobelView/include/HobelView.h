#ifndef HOBEL_IOS_VIEW_H
#define HOBEL_IOS_VIEW_H

#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

// App-supplied factory callback returning a +1 retained HobelView* (UIView*).
// Must be called on the UIKit main thread.
typedef void *(*hobel_ios_view_factory_fn)(void);

// Built-in Hobel iOS lifecycle helpers exported by crate `hobel`.
//
// Ownership:
// - Swift wrappers transfer the +1 retained pointer into ARC via
//   `Unmanaged<UIView>.fromOpaque(ptr).takeRetainedValue()`, after which
//   UIKit's `dealloc` tears down the HobelView automatically.
// - Only call `hobel_ios_view_destroy` from unmanaged C/ObjC code that did NOT
//   hand the +1 reference to ARC.
void hobel_ios_view_wake(void *view);
void hobel_ios_view_pause(void *view);
void hobel_ios_view_resume(void *view);
void hobel_ios_view_set_keyboard_inset(void *view, float points);
void hobel_ios_view_memory_warning(void *view);
void hobel_ios_view_scroll_to_top(void *view);
void hobel_ios_view_destroy(void *view);
bool hobel_ios_open_url(const char *url_utf8);

#ifdef __cplusplus
}
#endif

#endif
