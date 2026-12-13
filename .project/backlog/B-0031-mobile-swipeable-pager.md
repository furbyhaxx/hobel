---
document:
  type: "backlog-item"
  id: "B-0031"
  title: "Add finger-tracked horizontal Pager and swipeable TabView in hobel-kit"
  description: "Provide a physics-driven horizontal Pager / swipeable TabView widget with live drag tracking, spring page snapping, and GestureArena integration"
  status: "open"
  revision: 1
  created_at: "2026-12-13T17:54:34+01:00"
  updated_at: "2026-12-13T17:54:34+01:00"
  created_by: "nukii"
  updated_by: "nukii"
  changelog:
    - revision: 1
      reason: "Created from RES-hobel-vs-flutter-mobile-android gap analysis"
      changes: ["Created"]
  kind: "feature"
  priority: "P2"
  scope: ["crates/hobel-kit/src/mobile/**", "crates/hobel-kit/src/nav/**", "crates/hobel-kit/src/headless/carousel.rs"]
---

## Current behavior

`CarouselState` (`crates/hobel-kit/src/headless/carousel.rs`), `TabNav` (`crates/hobel-kit/src/nav/`), and `TabBar` switch pages via taps, keys, or timers. There is no built-in finger-tracked horizontal `Pager` / swipeable `TabView` that follows touch drag at 120 Hz via `Live<T>`, snaps to projected pages on release, and coordinates with vertical inner scroll views and text selection via `GestureArena`.

## Target behavior

- Add a `Pager` / `PagerState` (explicit `hobel::machine` state machine) in `crates/hobel-kit/src/mobile/` with `Live<f32>` zero-commit drag tracking, velocity-projected spring snap (`hobel_motion::gesture::project`), lazy/bounded offscreen page mounting, RTL direction support, and reduced-motion fade fallback.
- Wire horizontal axis claiming with `GestureArena` so vertical inner lists and active text selection never fight page swipes.
- Expose a swipeable tab-view integration with `TabNav` / `NavigationBar`.

## Why it matters

Horizontal swipe paging (onboarding flows, media galleries, swipeable tabs) is a core mobile navigation pattern that currently has to be hand-wired per app.
