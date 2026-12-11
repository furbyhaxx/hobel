---
document:
  type: "backlog-item"
  id: "B-0027"
  title: "Resolve CPU and GPU image shading parity failure"
  description: "Diagnose the reproducible Windows image shading comparison that blocks the Hobel core test gate."
  status: "open"
  revision: 1
  created_at: "2026-12-11T13:17:33+01:00"
  updated_at: "2026-12-11T13:17:33+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 1
      reason: "Track the reproducible core regression exposed by the Fluent verification gate"
      changes: ["Recorded the failing comparison, investigation and acceptance"]
  kind: "bug"
  priority: "P2"
  scope: ["crates/hobel/src/render/cpu_boot/**"]
---

# Resolve CPU and GPU image shading parity failure

[PLAN-0006](../plans/0006-fluent-follow-up/plan.md#6-core-renderer-test-gate-b-0027) depends on a clean Hobel core test gate.

## Current behavior

On the Windows test host, `render::cpu_boot::shade::tests::valid_image_matches_gpu_byte_for_byte` in `crates/hobel/src/render/cpu_boot/shade_tests.rs` reproducibly reports a maximum channel difference of 2 against the test threshold of 1. The recorded run had 1,020 differing values out of 6,144. Other core failures from the earlier run were addressed or retested as described in the [verification log](../plans/0006-fluent-follow-up/evidence/verification.md). A CPU/GPU rounding or backend-specific cause is plausible but has not been established.

## Resolution

1. Run the failing test in isolation and capture adapter/backend, image format, expected and actual channel values, and the first mismatches. Verify the full-test failure remains reproducible without concurrent builds.
2. Compare the CPU shading math, texture sampling, color conversion and quantization with the relevant GPU shader and API contract. Isolate the first stage that diverges; compare another supported backend when available.
3. Correct the implementation or fixture where the evidence locates a defect. Change the numerical tolerance only if a documented, independently justified API precision bound establishes that both results are valid; preserve a test that would still catch an actual rendering regression.
4. Re-run the focused test and `cargo test -p hobel`, then run the Fluent and Kit tests if shared rendering behavior changed. Record the host and any unsupported backend coverage.

## Acceptance

- The focused comparison passes for a justified reason, without masking a real rendering mismatch.
- The complete Hobel core test suite passes on the supported test host, with ignored tests and any host restrictions explicitly reported.
