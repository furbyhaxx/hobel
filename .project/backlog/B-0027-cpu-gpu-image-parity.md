---
document:
  type: "backlog-item"
  id: "B-0027"
  title: "Resolve CPU and GPU image shading parity failure"
  description: "Diagnose the reproducible Windows image shading comparison that blocks the Hobel core test gate."
  status: "open"
  revision: 2
  created_at: "2026-12-11T13:17:33+01:00"
  updated_at: "2026-12-11T14:00:15+01:00"
  created_by: "codex"
  updated_by: "codex"
  changelog:
    - revision: 2
      reason: "Record the adapter comparison and independent image oracle"
      changes: ["Updated the cause, remaining test gate and reference verification"]
  kind: "bug"
  priority: "P2"
  scope: ["crates/hobel/src/render/cpu_boot/**"]
---

# Resolve CPU and GPU image shading parity failure

[PLAN-0006](../plans/0006-fluent-follow-up/plan.md#6-core-renderer-test-gate-b-0027) depends on a clean Hobel core test gate.

## Current behavior and resolution

The former CPU/GPU comparison required both renderers to be within one byte of each other. On the Windows Intel DX12 adapter it reported 1,020 of 6,144 pixels different, with a maximum channel difference of 2; software WARP reported 40 different, maximum 1. The same Intel result occurred with and without the precompiled shader. The two-level differences were confined to the translucent image; changing it to opaque or using black and white texels removed them.

The new `valid_image_matches_independent_reference` test compares each of the 6,144 CPU and GPU pixels separately to an f64 fixture oracle, including rounded edges, alpha and the fractional crop. Each channel must be within one byte of the ideal value. Consequently the two results can differ by two only when they lie on opposite sides of that ideal. The fixture also keeps the whole-frame maximum of two. A separate mutation check showed that the oracle rejects the same incorrect channel in both outputs, which the old cross-comparison alone would not catch. Direct3D permits precision variation for sRGB conversion and blending: [conversion](https://microsoft.github.io/DirectX-Specs/d3d/archive/D3D11_3_FunctionalSpec.htm) §§3.2.3.7 and 17.5.

The independent oracle passed on captured results from Intel DX12 and WARP. The actual focused Cargo test and complete Hobel core suite remain the required integration gates. See the [verification log](../plans/0006-fluent-follow-up/evidence/verification.md).

## Remaining work

1. Run the focused Cargo test on the Intel adapter and WARP with the current source and record the outcomes. Do not claim the standalone oracle probe as the Cargo test.
2. Run `cargo test -p hobel`, investigate any remaining failures, and rerun the affected checks. If the shared renderer changes again, also run the Fluent and Kit suites.
3. Close this item only after the full core suite passes on the supported test host, with ignored tests and host limits recorded.

## Acceptance

- Every pixel in the image fixture meets the independent per-renderer reference bound; the test retains a cross-renderer maximum of two bytes and catches a shared incorrect image.
- The focused test passes on the tested hardware and software adapters, and the complete Hobel core test suite passes on the supported host.
