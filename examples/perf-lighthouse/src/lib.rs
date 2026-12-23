//! Cross-platform Hobel Performance Lighthouse.
//!
//! Runs the same heavy, out-of-the-box Hobel + `hobel-kit` workloads across desktop (macOS, Linux,
//! Windows), Android, and web (`wasm32`) with a live on-screen FPS / frame-time / jank HUD and
//! deterministic auto-drive so before/after comparisons are directly apples-to-apples.
//!
//! - Desktop: `cargo run --release -p perf-lighthouse`
//! - Android: `scripts/android-run.sh examples/perf-lighthouse` (add `--release` for release APK)
//! - Headless smoke / perf check: `cargo test -p perf-lighthouse`

#![forbid(unsafe_code)]

mod metrics;
mod scenes;

use std::cell::RefCell;

use hobel::{App, AppSpec, Tx};

pub use scenes::{DemoRoute, State, Workload};

thread_local! {
    static PENDING_METRICS: RefCell<Option<metrics::Metrics>> = const { RefCell::new(None) };
}

fn init_state() -> State {
    let metrics = PENDING_METRICS
        .with(|slot| slot.borrow_mut().take())
        .unwrap_or_else(metrics::Metrics::new);
    State::new(metrics)
}

pub fn build_app() -> App<State> {
    let metrics = metrics::Metrics::new();
    let encoded_metrics = metrics.clone();
    PENDING_METRICS.with(|slot| *slot.borrow_mut() = Some(metrics));
    let mut spec = AppSpec::new(
        "Hobel Performance Lighthouse",
        (390.0, 844.0),
        init_state,
        scenes::render_view,
    );
    spec.poll = Some(poll);

    App::new(spec).on_frame_encoded(move |frame| {
        encoded_metrics.record_encoded(frame);
    })
}

fn poll(s: &mut State, dt: f64, tx: &mut Tx) -> bool {
    let t0 = hobel::time::now();
    s.tick += 1;
    let mut changed = false;

    if s.auto_drive {
        s.phase_secs += dt.clamp(0.0, 0.1);
        match s.workload {
            Workload::DenseFeed | Workload::VirtualFeed | Workload::EffectsStress => {
                // Smooth oscillatory scroll across the viewport using instant jumps so every frame
                // exercises real scroll + paint reuse without hiding behind momentum settle.
                let travel = match s.workload {
                    Workload::VirtualFeed => 12_000.0_f32,
                    Workload::EffectsStress => 1_800.0_f32,
                    _ => 4_800.0_f32,
                };
                let wave = ((s.phase_secs * 0.55).sin() * 0.5 + 0.5) as f32;
                s.scroll_y = wave * travel;
                tx.scroll_to_instant("bench-scroll", 0.0, s.scroll_y);
                tx.live_only();
            }
            Workload::HeavyCommit => {
                // Trigger a real state commit every 4th frame (~15 commits/sec at 60 Hz) as if
                // typing or receiving streaming updates into a dense unmemoized screen.
                if s.tick.is_multiple_of(4) {
                    let probes = ["", "1", "12", "0", "2", "3", ""];
                    let next = probes[((s.tick / 4) as usize) % probes.len()];
                    s.search.replace_text(next);
                    changed = true;
                }
            }
            Workload::RouteTransitions => {
                // Push and pop routes every 0.8s to stress route transitions and offscreen layers.
                let step = (s.phase_secs / 0.8) as u64;
                if step != s.last_hud_tick {
                    s.last_hud_tick = step;
                    if step % 2 == 1 {
                        s.nav_depth += 1;
                        s.nav.push(DemoRoute::Detail(s.nav_depth));
                    } else if s.nav.can_pop() {
                        let _ = s.nav.pop();
                    }
                    changed = true;
                }
            }
        }
        tx.wake_at(tx.clock() + (1.0 / 60.0));
    }

    // Fallback frame timing when running on a host that does not yet forward `on_frame_encoded`
    // (such as Android before Slice 1/4 wires FrameReports there).
    if s.metrics.summary().frames == 0 && s.tick > 1 {
        s.step_seen_encoded = false;
    } else if s.metrics.summary().frames > 0 && !s.step_seen_encoded {
        s.step_seen_encoded = true;
    }
    if !s.step_seen_encoded && dt > 0.0 {
        let cpu_ms = t0.elapsed().as_secs_f64() * 1000.0;
        s.metrics.record_step(dt, cpu_ms);
    }

    if s.tick.is_multiple_of(10) {
        s.refresh_hud();
    }

    changed
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    build_app().run();
}

hobel::android_main!(start);

#[cfg(test)]
mod tests {
    use hobel::Env;

    use super::*;

    #[test]
    fn lighthouse_all_workloads_render_and_tick_at_android_scale() {
        let mut rt = build_app().headless_runtime((390.0, 844.0), Env::new(true, 2.75));
        rt.set_touch_controls(true);
        rt.set_safe_area([48.0, 0.0, 34.0, 0.0]);
        for workload in Workload::ALL {
            rt.state.select_workload(workload);
            rt.invalidate();
            rt.frame(0.0);
            for _ in 0..8 {
                rt.frame(1.0 / 60.0);
            }
            assert!(
                !rt.elements().is_empty(),
                "workload {} must produce elements",
                workload.id()
            );
        }
    }

    #[test]
    fn lighthouse_manifest_targets_perf_lighthouse_lib() {
        let manifest = include_str!("../AndroidManifest.xml");
        assert!(manifest.contains(r#"android:value="perf_lighthouse""#));
        assert!(manifest.contains(r#"Theme.DeviceDefault.NoActionBar"#));
    }
}
