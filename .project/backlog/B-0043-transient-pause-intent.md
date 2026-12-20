---
document:
  type: "backlog-item"
  id: "B-0043"
  title: "Preserve resume intent when acknowledging a transient audio interruption"
  description: "Publishing the requested pause currently cancels automatic resume."
  status: "open"
  revision: 1
  created_at: "2026-12-20T20:40:42+01:00"
  updated_at: "2026-12-20T20:40:42+01:00"
  created_by: "orchestrator"
  updated_by: "orchestrator"
  changelog:
    - revision: 1
      reason: "Publishing the requested pause currently cancels automatic resume."
      changes: ["Record evidence, reproduction steps and acceptance checks."]
  kind: "bug"
  priority: "P1"
  scope: ["crates/hobel-media/src/session.rs", "crates/hobel-media/src/session/**", ".agents/skills/hobel-mobile/**"]
---

# Preserve resume intent when acknowledging a transient audio interruption

## Reproduction at 4be707e05

Trace `crates/hobel-media/src/session/machine.rs:256–275,137–148,285–300`. Start Playing, send LostTransient and apply the emitted FocusLostTransient and Pause. Publish Paused back to the session as the player must do to keep system controls accurate. Send Gained. The Paused publication clears `resume_on_gain`; gain emits FocusGained without Play. Withholding the Paused publication leaves stale system state. This is a source trace, not a measured interruption.

## Required behavior

Distinguish an acknowledgement of the framework pause from an explicit user pause. Define the event or API that represents each and show both in the mobile skill. An already paused player stays paused. Preserve the original playing intent across duplicate transient events, position updates and delayed acknowledgements. Manual pause, stop, permanent loss, unplug, abandonment or a new session cancels the old intent. Do not resume a different book.

## Acceptance

Add table-driven cases in `session/machine_tests.rs` for the trace above, gain twice, pause from a headset during loss, app pause during loss, initially paused, loss while ducked, noisy route, stop and replacement. Assert exact Play count, not just final focus. Gain resumes once only for the uninterrupted intent. Restore attenuation once. On Android interrupt actual playback with a transient focus owner, check Paused and the stable timestamp in `dumpsys media_session`, release focus and verify audio resumes at that timestamp. Repeat with manual pause and unplug. Confirm ordinary pause and play still work on Linux and web.
