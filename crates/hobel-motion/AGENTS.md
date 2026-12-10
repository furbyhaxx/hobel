# AGENTS.md — hobel-motion

Zero-Hobel-dependency animation runtime: analytic springs, tweens, decay, keyframes, choreography, presence, and `Scene`.

## Layout
- `src/spring.rs`, `src/easing.rs`, `src/curve.rs`, `src/keyframes.rs`, `src/gesture.rs`: analytic spring/tween/decay math and retargeting.
- `src/scene.rs`, `src/scene/`, `src/animated.rs`, `src/props.rs`, `src/layer.rs`: retained `Scene`, tracks, properties, presence/exit lifecycles.
- `src/choreo.rs`, `src/sequence.rs`, `src/cycle.rs`, `src/looping.rs`, `src/playback.rs`, `src/rate.rs`, `src/snap.rs`, `src/clock.rs`: sequencing, looping, playback rate, pixel snapping, virtual clock.

## Features
- `serde` (optional).

## Integration & invariants
- Dependencies: none in workspace (bottom layer). Users: `hobel-core`, `hobel-gpu`, `hobel-text`, `hobel`, `hobel-kit`, `hobel-fx`.
- Pure math and retained tracks only; never depend on GPU, windowing, or wall-clock I/O.
- Springs must preserve velocity on retargeting and settle cleanly without pops; motion changes must pass `scripts/motion-audit`.
