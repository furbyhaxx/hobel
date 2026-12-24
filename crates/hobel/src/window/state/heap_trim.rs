//! Guarded Linux/glibc heap trimming after a window or overlay finishes resting.
//!
//! When a window or overlay settles at rest (after [`REST_AFTER`](super::rest::REST_AFTER) or
//! going out of sight), Hobel frees off-screen text layouts, glyph runs, unused images, dormant
//! scene slots, and GPU caches. On macOS (`libmalloc`), Windows (`HeapAlloc`), and Firefox's
//! `mozjemalloc`, freed pages return to the OS automatically. On Linux with glibc, fragmented
//! free chunks in arenas stay resident in `VmRSS` until `malloc_trim(0)` runs.
//!
//! This module calls `malloc_trim(0)` once off the UI thread on Hobel's shared task pool after
//! rest releases finish, guarded by:
//! - target gate: `#[cfg(all(target_os = "linux", target_env = "gnu"))]` (compiles to nothing
//!   on macOS, Windows, musl, Android, iOS, and `wasm32`);
//! - runtime allocator probe (`OnceLock`): frees a block through Rust's global allocator, then asks
//!   glibc's own `malloc` for one of the same size. It is the same block only if Rust allocates
//!   from glibc, whatever other threads do meanwhile. Custom `#[global_allocator]`s (mimalloc,
//!   jemalloc) and `LD_PRELOAD` allocators are skipped unless opted in via
//!   [`App::trim_c_heap_at_rest(true)`](crate::App::trim_c_heap_at_rest), which trims glibc's
//!   C-library arenas without asking the probe;
//! - explicit state machine (`TrimState`): coalesces concurrent multi-window/overlay rests and
//!   enforces a 30 s cooldown (`TRIM_MIN_GAP`), running once per rest and never on a periodic idle
//!   timer;
//! - opt-outs: [`App::trim_heap_at_rest(false)`](crate::App::trim_heap_at_rest) and
//!   `HOBEL_MALLOC_TRIM=0`.

#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
use std::alloc::Layout;
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
use std::hint::black_box;
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
use std::time::Duration;

#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
use crate::machine::Effects;
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
use crate::time::Instant;

/// Minimum cooldown between completed `malloc_trim(0)` runs across all windows and overlays.
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
pub(crate) const TRIM_MIN_GAP: Duration = Duration::from_secs(30);

/// Blocks the allocator probe asks for. glibc keeps a freed small block for the calling thread
/// alone; the large one decides when that thread cache is switched off.
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
const PROBE_BLOCKS: [Layout; 2] = [Layout::new::<[u64; 8]>(), Layout::new::<[u64; 4096]>()];
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
const PROBE_ATTEMPTS: usize = 16;

/// Process-wide enable flag (default `true`; cleared by `App::trim_heap_at_rest(false)`).
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
static TRIM_ENABLED: AtomicBool = AtomicBool::new(true);

/// Process-wide opt-in (default `false`; set by `App::trim_c_heap_at_rest(true)`) to trim
/// glibc's C-library arenas (Mesa/Vulkan, GLib/GIO, fontconfig) even when Rust's global
/// allocator is not glibc (e.g. mimalloc or jemalloc).
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
static TRIM_C_HEAP: AtomicBool = AtomicBool::new(false);

/// Explicit state machine for the process-wide background heap trim.
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrimState {
    /// No trim in flight; `last_done` records when the most recent trim completed.
    Idle { last_done: Option<Instant> },
    /// A `malloc-trim` task is currently scheduled or executing on the shared task pool.
    Running,
}

#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
impl Default for TrimState {
    fn default() -> Self {
        Self::Idle { last_done: None }
    }
}

/// Inputs to [`step`].
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrimEvent {
    /// A window or overlay finished its rest releases at `now`.
    Rested { now: Instant },
    /// The background `malloc_trim(0)` task finished at `now`.
    Finished { now: Instant },
}

/// Side effect requested by [`step`].
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrimEffect {
    /// Spawn one background `malloc_trim(0)` task on the shared task pool.
    Trim,
}

/// Pure transition for [`TrimState`]:
/// - first rest trims immediately;
/// - concurrent rests while `Running` coalesce into the in-flight trim;
/// - subsequent rests within [`TRIM_MIN_GAP`] (30 s) of `last_done` skip;
/// - once `TRIM_MIN_GAP` has elapsed, the next rest trims once.
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
pub(crate) fn step(state: &mut TrimState, event: TrimEvent) -> Effects<TrimEffect> {
    match (*state, event) {
        (TrimState::Idle { last_done: None }, TrimEvent::Rested { .. }) => {
            *state = TrimState::Running;
            Effects::one(TrimEffect::Trim)
        }
        (TrimState::Idle { last_done: Some(prev) }, TrimEvent::Rested { now })
            if now.saturating_duration_since(prev) >= TRIM_MIN_GAP =>
        {
            *state = TrimState::Running;
            Effects::one(TrimEffect::Trim)
        }
        (TrimState::Running, TrimEvent::Finished { now }) => {
            *state = TrimState::Idle { last_done: Some(now) };
            Effects::none()
        }
        (TrimState::Idle { .. }, TrimEvent::Rested { .. })
        | (TrimState::Running, TrimEvent::Rested { .. })
        | (TrimState::Idle { .. }, TrimEvent::Finished { .. }) => Effects::none(),
    }
}

/// Sets the process-wide opt-out flag behind [`App::trim_heap_at_rest`](crate::App::trim_heap_at_rest).
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
pub(crate) fn set_trim_enabled(enabled: bool) {
    TRIM_ENABLED.store(enabled, Ordering::Relaxed);
}

/// No-op off Linux/glibc in non-test builds.
#[cfg(not(any(test, all(target_os = "linux", target_env = "gnu"))))]
#[inline]
pub(crate) fn set_trim_enabled(_enabled: bool) {}

/// Sets the process-wide opt-in flag behind [`App::trim_c_heap_at_rest`](crate::App::trim_c_heap_at_rest).
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
pub(crate) fn set_trim_c_heap(enabled: bool) {
    TRIM_C_HEAP.store(enabled, Ordering::Relaxed);
}

/// No-op off Linux/glibc in non-test builds.
#[cfg(not(any(test, all(target_os = "linux", target_env = "gnu"))))]
#[inline]
pub(crate) fn set_trim_c_heap(_enabled: bool) {}

/// Whether trimming glibc's C-library arenas is opted in even under a custom Rust global allocator.
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
pub(crate) fn trim_c_heap_enabled() -> bool {
    TRIM_C_HEAP.load(Ordering::Relaxed)
}

/// Parses `HOBEL_MALLOC_TRIM`: `"0"`, `"false"`, `"off"`, or `"no"` (case-insensitive)
/// disables trimming; unset, empty, or other values leave it allowed.
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
pub(super) fn env_allows_trim(value: Option<&str>) -> bool {
    let Some(raw) = value else { return true };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return true;
    }
    !matches!(trimmed.to_ascii_lowercase().as_str(), "0" | "false" | "off" | "no")
}

/// Whether trimming is currently allowed by both the builder flag and `HOBEL_MALLOC_TRIM`.
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
pub(crate) fn trim_enabled() -> bool {
    TRIM_ENABLED.load(Ordering::Relaxed)
        && env_allows_trim(crate::env::var("HOBEL_MALLOC_TRIM").as_deref())
}

/// Whether `alloc` and `dealloc` take their blocks from the heap behind `malloc` and `free`: a heap
/// hands the block this thread just freed out again, and another heap never has it.
///
/// The heap's own counters can't tell, because every thread moves them. An attempt can still miss,
/// when glibc has just filled the thread's cache with other blocks of that size; the next one finds
/// room there.
#[cfg(any(test, all(target_os = "linux", target_env = "gnu")))]
pub(super) fn same_heap(
    alloc: impl Fn(Layout) -> *mut u8,
    dealloc: impl Fn(*mut u8, Layout),
    malloc: impl Fn(usize) -> *mut u8,
    free: impl Fn(*mut u8),
) -> bool {
    for layout in PROBE_BLOCKS.into_iter().cycle().take(PROBE_ATTEMPTS) {
        let block = alloc(layout);
        if block.is_null() {
            continue;
        }
        // The compiler may assume that two allocations never share an address.
        let freed = black_box(block).addr();
        dealloc(block, layout);
        let next = malloc(layout.size());
        let reused = black_box(next).addr() == freed;
        free(next);
        if reused {
            return true;
        }
    }
    false
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[allow(unsafe_code)]
mod glibc {
    use super::{TrimEffect, TrimEvent, TrimState, same_heap, step, trim_c_heap_enabled, trim_enabled};
    use std::ffi::{CStr, c_int};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Condvar, Mutex, OnceLock, PoisonError};
    use std::time::Duration;

    type MallocFn = unsafe extern "C" fn(size: libc::size_t) -> *mut libc::c_void;
    type FreeFn = unsafe extern "C" fn(block: *mut libc::c_void);
    type MallocTrimFn = unsafe extern "C" fn(pad: libc::size_t) -> c_int;

    /// glibc's own allocator, also when `LD_PRELOAD` or a linked allocator replaces `malloc` for the
    /// rest of the process.
    struct Glibc {
        malloc: MallocFn,
        free: FreeFn,
        trim: MallocTrimFn,
    }

    impl Glibc {
        /// `None` in a static binary, which loads no `libc.so.6`.
        fn loaded() -> Option<Self> {
            // SAFETY: the name is NUL-terminated, and `RTLD_NOLOAD` only finds a library that is
            // already there.
            let library = unsafe { libc::dlopen(c"libc.so.6".as_ptr(), libc::RTLD_LAZY | libc::RTLD_NOLOAD) };
            if library.is_null() {
                return None;
            }
            // SAFETY: the types are those of glibc's `<stdlib.h>` and `<malloc.h>`.
            unsafe {
                Some(Self {
                    malloc: symbol(library, c"malloc")?,
                    free: symbol(library, c"free")?,
                    trim: symbol(library, c"malloc_trim")?,
                })
            }
        }

        /// Whether Rust's global allocator takes its blocks from here.
        fn serves_rust(&self) -> bool {
            same_heap(
                // SAFETY: the probe asks for blocks of non-zero size.
                |layout| unsafe { std::alloc::alloc(layout) },
                // SAFETY: the probe frees each block once, with the layout it asked for.
                |block, layout| unsafe { std::alloc::dealloc(block, layout) },
                // SAFETY: `malloc` takes any size.
                |size| unsafe { (self.malloc)(size) }.cast(),
                // SAFETY: `block` is null or came from this `malloc`, and the probe frees it once.
                |block| unsafe { (self.free)(block.cast()) },
            )
        }
    }

    struct Coordinator {
        state: Mutex<TrimState>,
        done: Condvar,
    }

    static GLIBC_TRIM: OnceLock<Option<MallocTrimFn>> = OnceLock::new();
    static GLIBC_C_TRIM: OnceLock<Option<MallocTrimFn>> = OnceLock::new();
    static COORD: OnceLock<Coordinator> = OnceLock::new();
    static TRIM_CALLS: AtomicU64 = AtomicU64::new(0);
    static LAST_TRIM_NANOS: AtomicU64 = AtomicU64::new(0);

    fn coord() -> &'static Coordinator {
        COORD.get_or_init(|| Coordinator {
            state: Mutex::new(TrimState::default()),
            done: Condvar::new(),
        })
    }

    /// SAFETY: `F` must be the C function type of `name`.
    unsafe fn symbol<F: Copy>(library: *mut libc::c_void, name: &CStr) -> Option<F> {
        debug_assert_eq!(size_of::<F>(), size_of::<*mut libc::c_void>());
        // SAFETY: `library` is an open handle, and `name` is NUL-terminated.
        let ptr = unsafe { libc::dlsym(library, name.as_ptr()) };
        if ptr.is_null() {
            return None;
        }
        // SAFETY: caller guarantees `F` matches the C ABI of `name` and `ptr` is non-null.
        Some(unsafe { std::mem::transmute_copy(&ptr) })
    }

    fn resolve_glibc_trim() -> Option<MallocTrimFn> {
        Glibc::loaded().filter(Glibc::serves_rust).map(|glibc| glibc.trim)
    }

    fn resolve_raw_glibc_trim() -> Option<MallocTrimFn> {
        Glibc::loaded().map(|glibc| glibc.trim)
    }

    pub(super) fn uses_glibc_allocator() -> bool {
        GLIBC_TRIM.get_or_init(resolve_glibc_trim).is_some()
    }

    /// Asks the probe again instead of returning its kept answer.
    #[cfg(test)]
    pub(super) fn probe_again() -> bool {
        resolve_glibc_trim().is_some()
    }

    pub(super) fn maybe_trim_heap() {
        if !trim_enabled() {
            return;
        }
        let trim_fn = if trim_c_heap_enabled() {
            *GLIBC_C_TRIM.get_or_init(resolve_raw_glibc_trim)
        } else {
            *GLIBC_TRIM.get_or_init(resolve_glibc_trim)
        };
        let Some(trim_fn) = trim_fn else {
            return;
        };
        let c = coord();
        let should_spawn = {
            let mut g = c.state.lock().unwrap_or_else(PoisonError::into_inner);
            step(&mut g, TrimEvent::Rested { now: crate::time::now() })
                .into_iter()
                .any(|e| matches!(e, TrimEffect::Trim))
        };
        if !should_spawn {
            return;
        }
        let spawned = hobel_core::task::spawn("malloc-trim", move || {
            let t0 = crate::time::now();
            // SAFETY: glibc `malloc_trim(0)` takes no pointers and returns free arena pages to
            // the OS without invalidating any live allocations.
            let _ = unsafe { trim_fn(0) };
            let elapsed_ns = t0.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
            LAST_TRIM_NANOS.store(elapsed_ns, Ordering::Relaxed);
            TRIM_CALLS.fetch_add(1, Ordering::Relaxed);
            let c = coord();
            {
                let mut g = c.state.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = step(&mut g, TrimEvent::Finished { now: crate::time::now() });
            }
            c.done.notify_all();
        });
        if spawned.is_err() {
            let mut g = c.state.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = step(&mut g, TrimEvent::Finished { now: crate::time::now() });
            c.done.notify_all();
        }
    }

    pub(super) fn wait_idle() {
        let c = coord();
        let mut g = c.state.lock().unwrap_or_else(PoisonError::into_inner);
        while matches!(*g, TrimState::Running) {
            g = c.done.wait(g).unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub(super) fn trim_calls() -> u64 {
        TRIM_CALLS.load(Ordering::Relaxed)
    }

    pub(super) fn last_trim_duration() -> Duration {
        Duration::from_nanos(LAST_TRIM_NANOS.load(Ordering::Relaxed))
    }

    pub(super) fn reset_cooldown_for_test() {
        let c = coord();
        let mut g = c.state.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*g, TrimState::Idle { .. }) {
            *g = TrimState::Idle { last_done: None };
        }
    }
}

/// Triggers the guarded background glibc `malloc_trim(0)` once after a window or overlay rests.
/// Compiles to nothing on every target other than Linux with glibc.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(crate) fn maybe_trim_heap() {
    glibc::maybe_trim_heap();
}

/// No-op off Linux/glibc (macOS, Windows, musl, Android, iOS).
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
#[inline]
pub(crate) fn maybe_trim_heap() {}

/// Returns `true` only on Linux/glibc when the process-wide Rust global allocator is backed by
/// glibc `malloc`.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(crate) fn uses_glibc_allocator() -> bool {
    glibc::uses_glibc_allocator()
}

/// The allocator probe's answer right now, not the one kept since the first call.
#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
pub(super) fn probe_again() -> bool {
    glibc::probe_again()
}

/// Always `false` off Linux/glibc.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
#[inline]
pub(crate) fn uses_glibc_allocator() -> bool {
    false
}

/// Hidden test hooks so integration tests in `hobel` and `hobel-kit` can exercise Hobel's own
/// rest-trim path and verify guards without calling `malloc_trim` directly.
#[doc(hidden)]
pub mod test_support {
    use std::time::Duration;

    /// Invokes Hobel's guarded rest-time heap trim entrypoint (same call as `Host::give_back`).
    pub fn on_rest() {
        super::maybe_trim_heap();
    }

    /// Blocks until any in-flight background `malloc-trim` task finishes.
    pub fn wait_idle() {
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        super::glibc::wait_idle();
    }

    /// Returns whether the runtime allocator probe detected glibc's allocator.
    pub fn uses_glibc_allocator() -> bool {
        super::uses_glibc_allocator()
    }

    /// Number of completed `malloc_trim(0)` calls made by Hobel in this process.
    pub fn trim_calls() -> u64 {
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        {
            super::glibc::trim_calls()
        }
        #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
        {
            0
        }
    }

    /// Duration of the most recent completed `malloc_trim(0)` call.
    pub fn last_trim_duration() -> Duration {
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        {
            super::glibc::last_trim_duration()
        }
        #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
        {
            Duration::ZERO
        }
    }

    /// Clears the 30 s cooldown when idle so multi-scenario tests can measure back-to-back trims.
    pub fn reset_cooldown() {
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        super::glibc::reset_cooldown_for_test();
    }
}
