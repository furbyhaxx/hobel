---
document:
  type: "backlog-item"
  id: "B-0042"
  title: "Wait for an Android audio focus grant before reporting success"
  description: "A refused request can leave the session focused and suppress retries."
  status: "open"
  revision: 1
  created_at: "2026-12-20T20:40:42+01:00"
  updated_at: "2026-12-20T20:40:42+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "A refused request can leave the session focused and suppress retries."
      changes: ["Record evidence, reproduction steps and acceptance checks."]
  kind: "bug"
  priority: "P1"
  scope: ["crates/hobel-media/src/session.rs", "crates/hobel-media/src/session/**", "crates/hobel/android/src/main/java/dev/hobel/HobelMediaService.kt", ".agents/skills/hobel-mobile/**"]
---

# Wait for an Android audio focus grant before reporting success

## Evidence at 4be707e05

Source finding. Actual denial on a handset still needs verification. `crates/hobel-media/src/session.rs:371` dispatches a request without exposing its outcome. In `session/machine.rs:148–151,177–183` both implicit and explicit requests move to Focused before the platform replies. `session/android.rs:129` binds a void method. `HobelMediaService.kt:448–467` posts to the main thread, returns silently for missing context or manager, saves the request before checking the result, discards the result and catches exceptions. A caller draining actions immediately cannot distinguish a pending request from success.

## Reproduce

1. Use a session with a fake Android focus manager. Hold the reply, request focus twice and inspect the state and effects. Deliver `AUDIOFOCUS_REQUEST_FAILED` without a loss callback. Request again. The current state suppresses a new request.
2. Repeat through publication of Playing without an explicit request. On a device use a competing focus owner that actually denies the request. Record the returned code, first audio frame and media session state. A loss callback after a grant exercises a different path.

## Required behavior and checks

- Provide an observable pending, granted or denied outcome. A client must be able to wait before starting output without blocking either event loop. Document how to use it in the mobile skill. Keep non-Android behavior explicit.
- Tie the reply to its request. Coalesce duplicates. A stop, abandon, replacement session or newer attempt must invalidate a late grant and release any acquired OS resource. Keep the old request from abandoning a newer one.
- Treat exceptions, missing services and a failed post as terminal failures. Delayed gain is disabled today. If enabled, remain pending until gain. Never infer success from silence.
- Cover denial → retry → grant, abandon before reply, stale gain and repeated Playing in machine and bridge tests. Verify no output or Playing notification before grant, one start after grant and no automatic start on denial. Record API level and foreground service state.
