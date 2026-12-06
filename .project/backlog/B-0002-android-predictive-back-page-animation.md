---
document:
  type: "backlog-item"
  id: "B-0002"
  title: "Predictive Back draws no in-app page preview"
  description: "Rune tracks the predictive Back gesture but draws nothing that follows the finger between pages"
  status: "open"
  revision: 1
  created_at: "2026-12-06T20:25:41+01:00"
  updated_at: "2026-12-06T20:25:41+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "open point left after the Android parity plan closed"
      changes: ["created"]
  kind: "feature"
  priority: "P3"
  scope: ["crates/rune/src/platform/android/**"]
---

## Current behavior

`crates/rune/src/platform/android/back.rs` tracks the gesture (`State::Tracking { progress }`) and
dispatches Back only on commit. A cancelled swipe leaves the page untouched and a committed one pops
it, but while the finger moves, the current page does not move. At the root, Android plays its own
back-to-home animation.

## Target behavior

While a stacked page tracks a Back swipe, the top page follows `progress` (scale and shift, as in
Android's predictive back-to-previous-screen motion) with the page below visible, and springs back
on cancel. Flutter makes this opt-in (`PredictiveBackPageTransitionsBuilder`); Rune could do the
same per `PageStack` or app.

Needs: progress delivered from the host into the page stack as a live value (no rebuild per frame),
the swipe edge, and a `scripts/motion-audit` scenario.

## Why it matters

Without it, a stacked Rune page feels static under the gesture compared with native and Flutter apps
that opt in.
