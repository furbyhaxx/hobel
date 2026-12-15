# Annotation overlay

`machine.rs` owns the frozen-frame identity, pointer ownership, marks, and reversible edits. `geometry.rs` uses normalized source coordinates; keep its anchors, ink bounds, and painted geometry consistent. `view.rs` consumes a caller-frozen frame and mounts at the Kit root.
