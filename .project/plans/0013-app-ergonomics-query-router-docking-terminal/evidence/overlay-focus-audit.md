# PLAN-0013 · Slice 2B — Nested overlay input and focus

Mount the parent dialog first, then append its child overlays in paint order. The child trigger belongs in the dialog body. The popup and its full-window dismissal target are siblings of the dialog, not children of its clipped content.

## Findings and resolution

Paths below are relative to `crates/hobel-kit/src/`.

| File | Finding and disposition |
| --- | --- |
| `headless/dismiss.rs` | A sibling scrim without an anchor was inert behind a modal. The anchored dismissal helper now assigns the scrim a logical owner without changing its rectangle. Escape-only dismissal still mounts no scrim. |
| `headless/popover.rs` | `build` and `mount_at` now use the same anchor for scrim membership, floating placement and optional focus return. Modal dismissal still uses the runtime trap; non-modal dismissal uses the surface Escape listener. |
| `headless/drawer.rs` | Inline panels use one Escape listener and return to the trigger. A modal drawer uses the runtime's outside dismissal, not a second callback on its decorative scrim. No change. |
| `headless/roving.rs` | Plain Escape reports `RovingOutcome::Escape`; the controller does not run a second close callback or claim focus. No change. |
| `overlays/dialog.rs` | The panel owns the modal trap and optional outside dismissal. Disabled dismissal uses a trap without a callback. The runtime saves pre-dialog focus and restores it on removal. No separate dialog keyboard handler needed. |
| `overlays/popover.rs` | `anchored` and `fit` position the surface, not the scrim. Layout, flipping and the fade on exit do not need another input stack. |
| `overlays/overlay.rs` | `Popover` previously omitted its Escape handler under the default theme, allowing the enclosing dialog to close first. The handler now applies within modals even when standalone Escape is off. The shared raised-overlay mount gives the scrim the surface's anchor as logical owner. `Tooltip` is caller-controlled help, not a focus trap or dismissal target. |
| `overlays/popup_list.rs` | The field keeps focus. After the field passes Escape on, a closable list now handles it before an enclosing modal. The shared scrim owner keeps outside presses within the correct scope. |
| `overlays/popup_menu.rs` | The fallback maps submenu paths to controlled menu rows. Closing one branch truncates that path; only a pick or whole-menu dismissal resolves the request. Keyed anchors supply the return target; point menus rely on modal focus history. No change. |
| `overlays/menu/mod.rs`, `menu/item.rs` | With keyboard focus inside a submenu, its surface consumes Escape or the closing arrow and focuses the parent row. Left closes in LTR, Right in RTL. A hover preview with focus still on the parent is **not** a keyboard-entered submenu: Escape there dismisses the tree, as does a press outside the menu tree. The existing integration contract is preserved. |

## Runtime boundary

In `crates/hobel/src/`, `el/anchor.rs` and `el/handler_set.rs` carry the ownership key and Escape policy; `runtime/commit/memo_reuse/same.rs` compares both. `runtime/input/focus/mod.rs` follows the same ownership link for modal and host masks and scoped host lookup. `runtime/input/focus/keys.rs` selects the last live, allowed Escape listener, skipping modal-only listeners outside a modal. The link changes neither layout nor paint order.

An additional regression exposed presses on unoccupied popover padding reaching the scrim. `El::press_barrier` registers the surface for hit testing without inventing a button action or Tab stop. Kit uses it on dismissible popovers and instead of an empty press callback on list surfaces. Memo reuse compares this flag too.

`runtime/input/focus/sync.rs` resolves a return key against the new tree rather than retaining a reference to an old control. A reparented trigger is reachable by key. If it has gone, `runtime/input/modal_focus.rs` rescues focus within the surviving modal; without an enclosing modal an invalid saved path cannot retain invisible focus. Kit does not issue a competing explicit focus request.

## Regression evidence

- `overlays/dialog_tests.rs`: open both layers by keyboard, press Escape twice without waiting for the exit fade, and check each restored control. Reparent or unmount the trigger while focus is inside the popup and check the surviving modal's focus. Press a child control, dialog content and the window corner independently. A field-driven popup list closes without moving field focus.
- `overlays/popup_menu_tests.rs`: open a point-anchored context menu, enter Share with Right, return from Mail with Escape and Left, then dismiss the parent separately.
- `tests/integration/menu_submenu_nav.rs` and `tests/integration/popover_escape.rs`: hover versus keyboard dismissal, RTL arrows, focused field precedence and standalone theme policy.

Open findings: **0**.
