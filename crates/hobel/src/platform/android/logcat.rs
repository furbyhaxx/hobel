//! Redirects Rust `stdout` and `stderr` to Android logcat under tag `Hobel`, and installs a
//! panic hook that logs panics at `ANDROID_LOG_ERROR` priority.

#![allow(unsafe_code)]

use std::ffi::CString;
use std::io::{BufRead, BufReader};
use std::os::fd::FromRawFd;
use std::sync::Once;

#[link(name = "log")]
unsafe extern "C" {}

fn write_log(priority: ndk_sys::android_LogPriority, text: &str) {
    let sanitized = if text.contains('\0') {
        text.replace('\0', " ")
    } else {
        text.to_owned()
    };
    if let Ok(msg) = CString::new(sanitized) {
        // SAFETY: both tag and message are valid NUL-terminated C strings.
        unsafe {
            ndk_sys::__android_log_write(priority.0 as std::os::raw::c_int, c"Hobel".as_ptr(), msg.as_ptr());
        }
    }
}

/// Installs stdout/stderr logcat forwarding and the panic log hook once per process.
pub(super) fn install() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            write_log(ndk_sys::android_LogPriority::ANDROID_LOG_ERROR, &format!("panic: {info}"));
            prev_hook(info);
        }));

        let mut fds: [libc::c_int; 2] = [0; 2];
        // SAFETY: `fds` is a valid 2-int buffer for `pipe`.
        if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
            return;
        }
        let read_fd = fds[0];
        let write_fd = fds[1];
        // SAFETY: `read_fd` is an open file descriptor from `pipe` that nothing else owns.
        let file = unsafe { std::fs::File::from_raw_fd(read_fd) };
        // Start the reader before redirecting, so stdout never points at a pipe nobody drains.
        let spawned = std::thread::Builder::new()
            .name("hobel-logcat".into())
            .spawn(move || {
                for line in BufReader::new(file).lines() {
                    match line {
                        Ok(line) if !line.is_empty() => {
                            write_log(ndk_sys::android_LogPriority::ANDROID_LOG_INFO, &line);
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
            });
        // SAFETY: `write_fd` is an open pipe end owned here; `dup2` onto stdout (1) and stderr
        // (2) is atomic, and the original is closed once, after its duplicates exist.
        unsafe {
            if spawned.is_ok() {
                libc::dup2(write_fd, libc::STDOUT_FILENO);
                libc::dup2(write_fd, libc::STDERR_FILENO);
            }
            libc::close(write_fd);
        }
    });
}
