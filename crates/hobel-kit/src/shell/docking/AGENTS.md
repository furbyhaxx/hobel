# Docking workspace

- `model.rs`, `ops.rs`, `maximise.rs` and `stripe.rs` own document topology, tool regions, and app-owned layout operations. Do not store views, window handles or timers in the model.
- `codec.rs` owns the versioned text layout format. Keep reads bounded by the input and tree depth, and preserve split ratio bits. The app owns storage and detached-tab hosts.
- `view.rs` composes the existing split and tab widgets; `stripe_view.rs` handles the two separate stripe rails. Keep gestures outside the persisted model.
- Public API changes also update the framework skill and changelog in the integrating change.
