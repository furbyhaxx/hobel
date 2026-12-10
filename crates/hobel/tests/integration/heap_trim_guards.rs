//! End-to-end runtime guard tests for Hobel's Linux/glibc rest-time heap trim:
//! - Linux/glibc with Rust's default system allocator: detects glibc, trims once off the UI
//!   thread, coalesces concurrent rests, respects the 30 s cooldown, and honors both
//!   `App::trim_heap_at_rest(false)` and `HOBEL_MALLOC_TRIM=0`.
//! - Non-glibc targets (Windows, macOS, musl): compiles to a no-op (`uses_glibc_allocator() == false`,
//!   `trim_calls() == 0`).
//! - `LD_PRELOAD` allocator override: when `HOBEL_EXPECT_FOREIGN_ALLOC=1` is set alongside a
//!   preloaded non-glibc allocator, verifies the runtime probe returns `false` and skips trimming.

use std::sync::Mutex;

static SERIAL: Mutex<()> = Mutex::new(());

#[test]
fn glibc_detection_coalescing_cooldown_and_app_opt_out() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());

    if hobel::env::var("HOBEL_EXPECT_FOREIGN_ALLOC").as_deref() == Some("1") {
        assert!(
            !hobel::__heap_trim::uses_glibc_allocator(),
            "LD_PRELOAD / foreign allocator must cause glibc probe to return false"
        );
        hobel::__heap_trim::on_rest();
        hobel::__heap_trim::wait_idle();
        assert_eq!(hobel::__heap_trim::trim_calls(), 0);
        return;
    }

    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        assert!(!hobel::__heap_trim::uses_glibc_allocator());
        hobel::__heap_trim::on_rest();
        hobel::__heap_trim::wait_idle();
        assert_eq!(hobel::__heap_trim::trim_calls(), 0);
    }

    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // Re-enable in case an earlier test disabled it.
        let spec = hobel::AppSpec::new("Guards", (320.0, 200.0), || (), |_, _| hobel::el());
        let _app = hobel::App::new(spec).trim_heap_at_rest(true);

        assert!(
            hobel::__heap_trim::uses_glibc_allocator(),
            "default Linux/glibc binary must detect glibc allocator"
        );

        hobel::__heap_trim::wait_idle();
        hobel::__heap_trim::reset_cooldown();
        let before = hobel::__heap_trim::trim_calls();

        // Burst of concurrent window/overlay rests must coalesce into a single trim.
        for _ in 0..4 {
            hobel::__heap_trim::on_rest();
        }
        hobel::__heap_trim::wait_idle();
        let after_first = hobel::__heap_trim::trim_calls();
        assert_eq!(after_first, before + 1, "concurrent rests must coalesce to one trim");

        // Immediate repeat inside the 30 s cooldown must skip.
        hobel::__heap_trim::on_rest();
        hobel::__heap_trim::wait_idle();
        assert_eq!(hobel::__heap_trim::trim_calls(), after_first, "30 s cooldown must skip repeat");

        // Builder opt-out: App::trim_heap_at_rest(false) disables trimming even after cooldown.
        let spec_off = hobel::AppSpec::new("NoTrim", (320.0, 200.0), || (), |_, _| hobel::el());
        let _app_off = hobel::App::new(spec_off).trim_heap_at_rest(false);
        hobel::__heap_trim::reset_cooldown();
        hobel::__heap_trim::on_rest();
        hobel::__heap_trim::wait_idle();
        assert_eq!(
            hobel::__heap_trim::trim_calls(),
            after_first,
            "App::trim_heap_at_rest(false) must suppress trimming"
        );

        // Restore default for any subsequent test in the process.
        let spec_on = hobel::AppSpec::new("Restore", (320.0, 200.0), || (), |_, _| hobel::el());
        let _app_on = hobel::App::new(spec_on).trim_heap_at_rest(true);
    }
}

#[test]
fn env_var_opt_out_suppresses_trim_in_subprocess() {
    if hobel::env::var("HOBEL_MALLOC_TRIM").as_deref() == Some("0") {
        hobel::__heap_trim::on_rest();
        hobel::__heap_trim::wait_idle();
        assert_eq!(
            hobel::__heap_trim::trim_calls(),
            0,
            "HOBEL_MALLOC_TRIM=0 must suppress all malloc_trim calls"
        );
        return;
    }
    let exe = std::env::current_exe().expect("current test executable");
    let out = std::process::Command::new(exe)
        .arg("--exact")
        .arg("heap_trim_guards::env_var_opt_out_suppresses_trim_in_subprocess")
        .env("HOBEL_MALLOC_TRIM", "0")
        .output()
        .expect("spawn subprocess with HOBEL_MALLOC_TRIM=0");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && stdout.contains("1 passed"),
        "HOBEL_MALLOC_TRIM=0 subprocess failed (status={:?}):\nstdout: {stdout}\nstderr: {stderr}",
        out.status,
    );
}
