---
document:
  type: "plan"
  id: "PLAN-0011"
  title: "Mixed-section virtual viewport (slivers) and leader/follower composited overlays"
  description: "Extend virtual_rows and virtual sticky headers into a unified mixed-section scroll viewport and add live-transform leader/follower anchoring so popovers and tooltips track scrolled targets without relayout."
  status: "draft"
  revision: 12
  created_at: "2026-12-10T14:52:18+01:00"
  updated_at: "2026-12-22T13:08:46+01:00"
  created_by: "nukii"
  updated_by: "agent"
  changelog:
    - revision: 12
      reason: "Record integrated geometry, motion and interaction results"
      changes: ["Separate headless timing, emulator interaction and physical cadence"]
---

# Mixed-section virtual viewport (slivers) and leader/follower composited overlays

## Outcome

Apps can compose heterogeneous lazy content inside **one scroll container** — a collapsing hero/header, pinned section headers, virtualized grids, variable-height virtual rows, and ordinary Taffy blocks — while building only mounted + overscan items, preserving scroll anchors as estimated extents settle, and clipping scrolling items cleanly beneath pinned headers. Popovers, tooltips, and menus can attach to scrolling anchors via **leader/follower live transforms** so scrolling never triggers a view rebuild or Taffy relayout for the overlay.

## Progress

- **Done** — `El::virtual_rows` (measured unequal heights, overscan), virtual sticky headers (`crates/hobel/src/runtime/scroll/sticky.rs`, `crates/hobel/tests/integration/virtual_sticky_headers.rs`), scroll anchoring (`crates/hobel/src/runtime/scroll/anchor.rs`), `Live<T>` (`crates/hobel-core/src/live.rs`).
- **Done** - `El::virtual_sections` maps global row indices to lazy blocks and measured row runs in `crates/hobel/src/el/virtual_rows/sections.rs`. The shared virtual list owns pixel offsets, anchoring and overscan. Section boundaries use binary search. Every item needs a stack-wide unique key.
- **Done** - Fixed-height grid sections pack rows lazily. Cell keys preserve identity within a row and item roles expose positions across the grid. Sticky headers use the existing virtual sticky header mechanism. The mixed fixture in `crates/hobel/src/el/virtual_rows/sections_tests.rs` jumps to the partial row of a 10,000-cell grid followed by 100,000 variable-height rows.
- **Done** - `runtime/scroll/sections.rs` resolves the visible edge for mixed sticky, collapsing and floating headers. The non-header paint and hit clips follow it. Test with `cargo test -p hobel --lib -- scroll::sections` and `scripts/motion-audit/run.sh target/motion-audit sections`.
- **Done** - Row runs share item ordinals, excluding blocks and packed grid rows. The mixed runtime regression changes an earlier block height and swaps the visible key with a later key without changing row count. Run `cargo test -p hobel --lib -- el::virtual_rows::sections`.
- **Done** - `El::coordinated_scroll` on a bounded inner list uses the nearest vertical scroll parent. `runtime/scroll/handoff.rs` consumes outer distance first when advancing, inner distance first on reversal, and keeps one coast owner. Test with `cargo test -p hobel --lib -- scroll::handoff`.
- **Done** - A Fenwick index updates affected extents as rows measure. Initial indexing, rekeys and global gap or estimate changes remain linear. The indexed sums use eight bytes per row, with logical coordinates converted back to f32. The oracle checks empty, fractional and repeated boundaries, and a million-row lookup checks the number of probes.
- **Done** - `Runtime::section_geometry` reads the mounted range and cache, scroll, overlap and visible extents for a requested section without mounting it. The viewport slice uses the current measured index and active header edge.
- **Done** — The mixed feed regression preserves the same reader pixel after a preceding measurement change and reorder. Set positions skip non-rows. Kit floating panels use AnchorSpec to follow the painted target and suppress clipped descendants.
- **Done** — All 484 Kit tests passed. The scrolling popover test drives 120 Hz steps without commits, rebuilds or relayouts. AccessKit, focus eligibility, unmount and keyboard avoidance regressions passed. The Android 16 emulator preserved the expanded row as its heading pinned.
- **Now** — The sections motion audit passed 216 virtual frames with zero findings. After startup, CPU p50 was 1.023 ms, p95 1.490 ms and p99 3.078 ms. The first frame took 37.03 ms. Seven alternating pairs of 240 frames in the perf profile measured median p95 times of 0.1391 ms for mixed rows and 0.3371 ms for grids versus 0.1728 and 0.3657 ms for flattened rows. Peak mounted nodes were 44 and 167 respectively. Both implementations committed 48 times per 240 frames.
- **Next** — Verify physical 120 Hz display cadence on supported hardware. The paired benchmark excludes setup, GPU upload and presentation.
- **Later** - Add a frozen two-dimensional grid only for a concrete table or spreadsheet consumer.

## Implementation order and verification

The viewport owns section geometry, range selection and clipping. It accepts a resolved scroll stream. Only coordinated handoff needs joint input testing. Coordinate shared exports and mobile-lab on the integration branch.

1. Run `cargo test -p hobel --lib -- virtual_ anchor sticky` and `cargo test -p hobel --test integration -- virtual_sticky_headers` with HOBEL_PAINT_KEEP_STRICT=1. Inspect `crates/hobel/src/el/virtual_rows.rs`, `runtime/virtual_list/window.rs` and `runtime/commit/measure/virtuals.rs` under the same source root. Start with an indexed section range calculation exercised by an actual mixed block and row viewport. Use half-open intervals, bounded overscan and stable keys. Compare boundary lookups with a linear test oracle, including empty sections, exact edges, large jumps and extent corrections.
2. Add grid row packing, incomplete final rows and pinned overlap. Use one content-coordinate system for mounting, hit testing and accessibility. Verify the large fixture below, including a correction above the visible anchor and a keyed reorder. Compare paired perf runs against a homogeneous list with the same visible work. Report mounted counts, commits, layout, median and p95 frame time. Verify 120 Hz presentation separately on hardware.
3. Trace existing keyed placement in `crates/hobel/src/runtime/anchor.rs` and `el/anchor.rs` before extending it. Reuse placement, clipping and flip rules. Test a moving target in mobile-lab with a menu open. Count transform-only frames separately from window remounts. Require zero overlay-induced layouts and consistent pointer, focus and AccessKit coordinates. Recycle the target and check dismissal.
4. Test nested handoff with the carousel and feed. Consume each delta once, transfer only residual distance and stop on cancellation. Defer frozen two-dimensional grids until a consumer needs them.

## Current behavior and entry points

| Area | Current files |
|---|---|
| Virtual rows & overscan | `crates/hobel/src/el/virtual_rows_overscan_tests.rs`, `crates/hobel/src/runtime/commit/` |
| Scroll & sticky headers | `crates/hobel/src/runtime/scroll/{sticky,anchor,offset,mode,drawn}.rs` |
| Overlays & popovers | `crates/hobel/src/overlay/`, `crates/hobel-kit/src/overlays/{popover,overlay,hover_card}.rs` |
| Live transforms | `crates/hobel-core/src/live.rs`, `crates/hobel/src/runtime/paint/` |

The mixed stack shares a single height estimate. First key collection visits every row, and state changes can recheck all keys without a row version. Pure window movement reuses the existing key index. Run `cargo test -p hobel --lib -- el::virtual_rows::sections` for the boundary oracle and a 100,000-row footer reveal. Followers use the existing painted anchor transform and suppress clipped subtrees during paint.

## Slice 1 — Mixed-section virtual viewport (`ScrollSection`)

**Goal:** define a clean section protocol inside Hobel's scroll/commit pipeline without replacing Taffy.

- [x] Define `ScrollSection` enum / builder API under `crates/hobel/src/el/`:
  - [x] `ScrollSection::block(key, build)` lazily builds an ordinary Taffy header, banner or footer.
  - [x] `ScrollSection::sticky_header(key, build)` pins a header until the next one pushes it away.
  - [x] Add collapsing and floating behavior with explicit overlap geometry.
  - [x] `ScrollSection::rows(count, key, build)` wraps variable-height rows in the shared window.
  - [x] `ScrollSection::grid(name, count, columns, row_height, key, build)` packs lazily mounted cells in equal-width tracks.
- [x] Compute `SectionGeometry { scroll_extent, visible_extent, cache_extent, overlap, mounted_range }` on demand from the current `ViewportSlice`, the shared row index and the mounted range.
- [x] Add header-safe clipping (Flutter 3.50 `SliverClipRect` lesson): scrolling content clips to `viewport.top + pinned_overlap` so items never bleed behind translucent pinned headers without clipping the header itself.
- [x] Preserve scroll anchoring (`runtime/scroll/anchor.rs`) when an earlier section's estimated extent is corrected by real measurement, and report AccessKit `size_of_set` / `position_in_set` without mounting unmounted rows.

**Tests:**
- Integration test mixing `StickyHeader` + `VirtualGrid` (10,000 cells) + `VirtualRows` (100,000 variable-height rows) + `Block` footer: verifies ≤ 200 mounted items, zero scroll jump when estimates refine, hit-test accuracy, header-safe clipping, and AccessKit set counts.
- Comparative edge-case tests (from Floem/Torin): same-length data update changing item heights, reordering keyed items, and empty sections.

**Done when:** a single scroll container smoothly runs mixed virtual sections at 120 Hz with bounded mounted nodes and passing `HOBEL_PAINT_KEEP_STRICT=1` + AccessKit tests.

## Slice 2 — Keyed leader/follower composited overlays

**Goal:** let overlays track moving or scrolling anchors at paint/compositing time via live transforms, with consistent hit testing, clipping, focus, and unmount handling.

- [x] Add `El::anchor_target(key: impl Into<Key>)` and `El::anchor_follower(target: impl Into<Key>, spec: AnchorSpec)` (placement, offset, viewport-flip bounds, hide-when-target-clipped).
- [x] Resolve follower screen position during paint/live-transform step from the leader's presented transform (after scroll + active springs) without triggering a view rebuild or Taffy relayout (`Tx::live_only()` path).
- [x] Apply the same resolved transform to `HitState` hit-test bounds, AccessKit bounds, and focus ring so pointer/keyboard interaction matches visual position frame-for-frame.
- [x] Cleanly hide or notify when the leader unmounts or scrolls outside its clip rect.

**Tests:**
- Scroll-while-popover-open test verifying 0 view rebuilds and 0 Taffy layouts during scroll frames, while hit-testing the popover button at its new scrolled coordinates succeeds.

**Done when:** `hobel-kit` `Popover`, `Tooltip`, `HoverCard`, and `Select` can track scrolling anchors at 120 Hz with 0 commits per scroll frame.

## Slice 3 — Coordinated nested scrolling and optional 2D virtual grid (sparse)

- [x] Add explicit outer/inner scroll handoff for collapsing-header + tabbed-list layouts (avoiding independent nested scroll fights).
- Add 2D virtualized viewport (`VirtualTable2D`) with frozen header rows/columns when table/spreadsheet consumers require it.

## What not to do

- Never replace Taffy with a custom global sliver layout engine; keep Taffy for box/flex/grid layout inside each section.
- Never allow follower overlays to drift out of sync with hit-testing or AccessKit rects.
- Never scan O(N) items from index 0 on every scroll frame (avoid Freya's naive dynamic-size scan); keep prefix-sum/Fenwick or measured-chunk indexing O(log N).
