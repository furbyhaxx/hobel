#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
pub(super) fn open() -> bool {
    use objc2::{
        class, msg_send,
        rc::autoreleasepool,
        runtime::{AnyObject, Bool},
    };
    use objc2_foundation::{NSString, NSURL};

    autoreleasepool(|_| {
        let Some(url) = NSURL::URLWithString(&NSString::from_str(
            "x-apple.systempreferences:com.apple.preference.security?Privacy",
        )) else {
            return false;
        };
        // SAFETY: NSWorkspace is a live singleton; openURL: accepts an NSURL and returns BOOL.
        unsafe {
            let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            if workspace.is_null() {
                return false;
            }
            let submitted: Bool = msg_send![workspace, openURL: &*url];
            submitted.as_bool()
        }
    })
}

#[cfg(target_os = "windows")]
pub(super) fn open() -> bool {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

    let verb: Vec<u16> = "open".encode_utf16().chain([0]).collect();
    let target: Vec<u16> = "ms-settings:appsfeatures"
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: The two strings are nul-terminated and alive; the other pointers are optional.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    result as usize > 32
}
