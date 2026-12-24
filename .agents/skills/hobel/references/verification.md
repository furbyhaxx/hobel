# Hobel Verification, Headless Tooling, and Testing

Read this reference when writing widget tests, capturing screenshots or motion strips, inspecting a running window, or verifying a Hobel app before shipping.

## Verification ladder (cheapest first)

1. **Pins & `Hobel.toml`:** `hobel check --pins-only` (or `hobel check --audit`).
2. **Static performance audit:** `hobel audit --strict` scans `.rs` files (skipping tests/benches) for blocking UI-thread calls, pre-built `.virtualize`, unconditional `<= 33 ms` `wake_after`, whole-rect `.layout()` / `.window_layout()`, missing `live_only()`, hover styling stored in state, and unbounded static map caches. A chart readout or a menu's active row needs a state update. Never add `live_only()` to suppress a finding when the view needs to change.
3. **In-process headless tests (`TestApp`):** `hobel test --headless` (enforces `HOBEL_PAINT_KEEP_STRICT=1` and `HOBEL_ALLOW_NO_GPU=1` on GPU-less hosts).
4. **Headless PNG + tree verification:** `hobel screenshot -o preview.png --tree` or running the binary with `--snap`/`--tree`/`--script`/`--strip`, then **visually inspecting the rendered PNG**.
5. **Live surface verification:** `hobel run`, `hobel run --mobile phone`, `HOBEL_INSPECT=1` + `hobel inspect`, `hobel run -d web`, or `hobel run -d android`.

## Semantic widget tests (`hobel::test::{By, TestApp}`)

Use `hobel preview --snapshot --json` for text contrast. Don't reconstruct colours from `ElementInfo.fill` and `opacity`: sibling layers, system materials and group opacity can change both colours. `ElementInfo.disabled` includes disabled ancestors. Check `complex_ink` before attributing a single colour to a label.

Debug builds and tests drive the real layout, spring, hit-test, and AccessKit pipeline on a deterministic virtual clock:

```rust,hobel-skill-check
use hobel::{Cx, El, col, text};
use hobel::test::{By, TestApp};
use hobel_kit::{Button, Kit};

#[derive(Default)]
struct Counter {
    clicks: u32,
}

fn view(s: &Counter, cx: &mut Cx<Counter>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    col()
        .w_full()
        .h_full()
        .padding(16.0)
        .gap(12.0)
        .child(text(format!("Count: {}", s.clicks)).key("count").color(k.c.text_strong))
        .child(
            Button::new("Add")
                .on_press(|s: &mut Counter| s.clicks += 1)
                .build(&k),
        )
}

pub fn verify_counter() {
    let mut app = TestApp::phone(Counter::default(), view);
    app.click(By::role_and_name("button", "Add"));
    app.pump_and_settle(std::time::Duration::from_secs(1)).unwrap();
    assert_eq!(app.state().clicks, 1);
    let _ = app.query(By::text("Count: 1")).one();
    assert!(app.a11y_issues().is_empty());
}
```

- **Device presets:** `TestApp::phone(..)` (`390x844`, touch + safe area), `TestApp::tablet(..)` (`820x1180`), `TestApp::watch(..)` (`227x227`, round screen), or `TestApp::new(..)` for desktop.
- **Queries:** `By::key`, `By::role`, `By::role_and_name`, `By::text`, `By::predicate`, scoped with `.within(&parent)` and `.include_hidden()`. Check uniqueness with `.one()`.
- **A missed tap:** `.one()` and `app.click()` report candidate names and keys. A row's accessible name can include its subtitle. If the control is hidden or offscreen, scroll it into view or open its panel first. Use `.include_hidden()` to inspect the tree, not to tap through it.
- **Settling & a11y:** `app.pump_and_settle(max)` fails with active spring keys and pending timers if motion never settles (catching idle-drain bugs); `app.a11y_issues()` flags unnamed interactive controls and undersized touch targets (<44 pt, measured on the bounds assistive technology gets, so an `El::hit_outset` counts) and `El::hit_outset` areas that overlap another control (`A11yIssueKind::HitAreasOverlap`).

## Headless CLI flags (debug builds, or release with feature `tooling`)

```sh
APP=target/debug/my-app
$APP --list-scenes
$APP --snap light.png --theme light --size 1280x800 --scale 2 --settle
$APP --snap mobile.png --mobile phone --theme dark --safe-area 59,0,34,0 --keyboard 300 --settle
$APP --tree tree.json --settle
$APP --script demo.json --frames 24 --every 3 --cols 6 --strip strip.png
$APP --script demo.json --video demo.mp4 --keys --pointer
$APP --trace run.jsonl
```

- Always pass `--settle` when capturing scenes with layout callbacks (`on_layout`, `on_visible`).
- Use `--chrome-overlay` on macOS scenes to check for collisions with traffic lights.
- Register named scenes via `AppSpec::scenes` (`&[("empty", ...), ("loaded", ...), ("error", ...)]`) so every UI state is one command away from a golden PNG.

## Desktop mobile preview & live inspector

- **Desktop mobile preview:** `hobel run --mobile phone` (or `tablet`) opens a mobile-sized window with touch controls, safe areas, and `F8` to toggle a 300 pt soft keyboard.
- **Live desktop inspector:** launch a debug/tooling desktop app with `HOBEL_INSPECT=1`, then query, drive, and capture from another terminal:
  ```sh
  hobel inspect --ui
  hobel inspect --snapshot
  hobel inspect --pick 120,64
  hobel inspect --highlight save-btn --duration-ms 3000
  hobel inspect --record 60 --duration-ms 2000
  hobel inspect --gestures --swipe 240,160,40,160 --duration-ms 250
  hobel inspect --tap key:save-btn --settle --screenshot saved.png
  hobel inspect --tap key:menu --burst menu-frames --frames 12 --duration-ms 500
  ```
- In `--ui`, pick a captured element to inspect its `source` (`file:line` in debug/tooling trees). Refresh with Capture after changes. Style previews one temporary fill. Reset or disconnect to clear it. Record and stop around a target interaction, then click a frame bar to inspect the cause, timings and optional `hobel-perf` sequence.
- **Live mobile inspector:** launch a debug app with a port and session token, then attach with `hobel inspect -d <device-id>`. See “Attach the live inspector” in the CLI reference. Snapshots and picks do not redraw an idle app.
- **Live visual evidence:** open the PNG to check the rendered state, not just the success JSON. Check `manifest.json` for timing and dropped-frame counts on directory bursts. Use a script to keep a tap, text entry, settling, and capture on one connection. Use logical points for coordinate fallbacks.
- **Motion audit (inside a Hobel checkout):** `scripts/motion-audit` checks frame traces for smoothness, snapping, and hitches.
