---
document:
  type: "backlog-item"
  id: "B-0028"
  title: "Wire Android AutofillManager to El::autofill"
  description: "Expose Hobel text field autofill hints and virtual view structure to Android's AutofillManager so password managers and OTP autofill work natively"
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
  priority: "P1"
  scope: ["crates/hobel/android/**", "crates/hobel/src/platform/android/**", "crates/hobel/src/el/input.rs"]
---

## Current behavior

`El::autofill(Autofill)` (`crates/hobel/src/el/input.rs`) is wired only to the web hidden `<form>` mirror (`crates/hobel/src/runtime/web/runtime.rs`). `HobelView` (`crates/hobel/android/src/main/java/dev/hobel/HobelView.kt`) does not implement `onProvideAutofillVirtualStructure`, `autofill(SparseArray<AutofillValue>)`, or `AutofillManager.notifyViewEntered`/`notifyViewExited`/`notifyValueChanged`/`commit`.

## Target behavior

- Map `Autofill` variants (`Username`, `Email`, `CurrentPassword`, `NewPassword`, `OneTimeCode`, etc.) to Android `View.AUTOFILL_HINT_*` (and `smsOTPCode`/`emailOTPCode` where supported) in `HobelView`.
- Report focused and sibling autofillable fields as virtual children in `onProvideAutofillVirtualStructure` with screen bounds and current text, and notify `AutofillManager` on focus enter/exit, edits, and submit/commit.
- Apply values delivered to `autofill(SparseArray<AutofillValue>)` into the matching `TextEdit` field on the UI thread without leaking secrets into logs.

## Why it matters

Password managers, passkey/credential fill, and SMS/email OTP autofill are baseline Android UX expectations for any login, checkout, or verification form.
