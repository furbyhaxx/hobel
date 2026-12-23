# Hobel Core Architecture, Layout, State, and Async

Read this reference when designing app state `S`, writing Taffy layouts, handling input/keys, using `Live<T>`, `memo`, `virtual_rows`, `hobel::machine`, background tasks, or persistence.

## Constructing public types

These types support struct literals. Choose the shortest form that makes the values clear:

- `AppSpec`, `Env` and `OverlaySpec` have `new`. Override optional fields with `..AppSpec::new(..)` or `..Env::default()` as appropriate. `OverlaySpec::options` takes `OverlayOptions`.
- `TextStyle` and `Span` have `new` and chainable methods such as `.italic()`.
- `Elevation`, `RunOptions`, `LayerSpec` and `ScrollSpec` take `..Default::default()`. `ScrollSpec::stick_bottom()` follows the end of a log.
- Write the fields of `PaletteSeed`, `ByteFrame` and `SurfaceDraw` directly. `PaletteSeed::from_dynamic_palette` also derives colours from a dynamic palette.

## Element tree and Taffy layout rules

Hobel runs Taffy 0.15 (`hobel-taffy::LayoutStore`) supporting **Flexbox**, **CSS Grid**, and **Block** layout.

- **Constructors:** `el()`, `row()`, `col()`, `grid(columns)`, `spacer()`, `hairline(color)`, `rule()`, `text(s)`, `rich(s, spans)`, `icon(glyph, size)`, `text_input(&edit, style)`, `canvas(draw)`.
- **Defaults:** every element starts as `display: flex`, `position: relative`, `flex-shrink: 0`, `box-sizing: border-box` (`col()` is `column`; `row()`, `el()`, `text()` are `row`). Borders paint inside the box with zero layout thickness unless `.border_layout()` is called.
- **Scroll containers in flex columns:** `.grow(1.0)` sets `flex: 1 1 0`. Put a bounded height (`.h(..)` or `.h_full()`) on an ancestor and `.min_h(0.0)` on every flex column between that ancestor and `.scroll(ScrollSpec::vertical())`, or the scroll container collapses to `0 pt`.
- **Truncation:** `.shrink()`, `.truncate()`, `.truncate_middle()`, `.truncate_head()`, and `.truncate_fade()` enable `flex-shrink: 1` and lower `min-width` to `0` so text does not overflow rows.
- **Sticky & anchored elements:** `.sticky_top`, `.sticky_bottom`, `.sticky_left` pin headers at paint/hit-test time without re-laying out; `.anchored*` / `.anchored_fit` place popovers/menus against a leader key while flipping inside viewport bounds. Use .anchor_target("row") and .anchor_follower("row", AnchorSpec::new(Side::Bottom, Align::Start, 4.0).fit(true)) outside the scroll clip to hide the follower automatically when the target scrolls away.
- **Keys:** attach stable `.key("domain/id")` strings to every element that animates, scrolls, holds focus, or appears in a dynamic list. Never use list indices as keys when items reorder or delete.
- **Picking inside an embedded canvas:** attach a typed marker with `El::data`, then ask `Runtime::pick_local::<Marker>(key, [x, y])` or `Tx::pick_local::<Marker, State>(key, [x, y], callback)` for the nearest marked ancestor in local coordinates. For TSX use `PreviewSurface::pick` or `pick_in` (skill `hobel-preview`).

## State ownership, `Tx`, and `Cx`

- **Plain state `S`:** `Runtime<S>` owns one struct `S`. Event closures (`on_press`, `on_press_tx`, `on_drag`, `on_key`, `on_change`) run queued between frames with `&mut S` and `&mut Tx` — no re-entrant borrow panics.
- **Text fields:** `.on_edit(|s: &mut S| &mut s.field)` binds a field to a `TextEdit` in `S`. A state-free component that must work in any app (an embedded preview, a plugin surface) owns its `TextEdit` in an `Rc<RefCell<TextEdit>>` and binds it with `.on_edit_shared(cell)` (`hobel_kit::TextInput`/`TextArea::on_edit_shared` too); build the field from `&cell.borrow()` each view. The runtime borrows the cell only while it edits, never while it runs handlers, so `on_change`/`on_submit` may read and write the same cell.
- **`Cx<S>` (read during `view`):**
  - Window/environment: `cx.window_size()`, `cx.system_dark()`, `cx.system_text_scale()`, `cx.is_reduced_motion()`, `cx.system_increased_contrast()`, `cx.system_reduced_transparency()`, `cx.accent()`, `cx.touch_controls()`, `cx.safe_area()`, `cx.keyboard_inset()`, `cx.is_round_screen()`, `cx.locale()`, `cx.system_languages()`.
  - Layout reads: **prefer `cx.layout_size(key)` or `cx.layout_with(key, ..)`** over full rects (`.layout(key)` / `.window_layout(key)`), because size reads do not invalidate `view` on scroll.
- **`Tx` (mutate during handlers / `poll`):**
  - `tx.instant()` suppresses animation on the current commit (essential for post-launch data arriving in `on_ready`).
  - `tx.live_only()` tells the runtime only `Live<T>` values changed — skips `view` rebuild and Taffy layout completely.
  - `tx.wake_at(instant)` / `tx.wake_after(duration)` schedules the next `poll` deadline on the runtime clock.
  - `tx.focus(key)`, `tx.blur()`, `tx.announce(msg, LiveRegion::Polite | Assertive)`, `tx.haptic(Haptic::Selection | ...)`, `tx.copy(..)`, `tx.open_url(..)`, `tx.scroll_to(..)`.

## Zero-rebuild updates: `Live<T>`, `memo`, `Tracked<T>`, `virtual_rows`

- **`Live<T>` and `LiveText`:** bind continuous 120 Hz values (scroll-linked headers, pan/zoom offsets, drag transforms, audio levels, timers) directly to `El::live_offset`, `El::live_scale`, `El::live_opacity`, `El::live_fill`, `El::live_rect`, `El::live_text`. Call `live.snap(v)` during active drags and `live.set(v)` on release to spring smoothly, pairing handlers with `tx.live_only()`. Clip scaled children on an **unscaled** parent (`.clip_soft(0.0)` or `.clip_rounded(r)`).
- **`hobel::memo(key, version, || ...)`:** caches unchanged `El` subtrees and Taffy layout across commits. Always include theme/dark/accent/scale version bits in `version` when the subtree depends on them.
- **`El::virtual_rows`** (also `virtual_cols`, `virtual_grid`, `virtual_items`): constructs only mounted viewport rows + overscan inside its closure. Never materialize a `Vec<El>` of thousands of rows before passing to a scroll view.
- **`El::virtual_sections(estimate, sections)`** mixes `ScrollSection::block(key, |s| ...)` and `ScrollSection::rows(count, key, build)` on a vertical `.growth(GrowthSpec::default())` stack inside a scroll viewport. Use stable keys unique across sections. Row callbacks take local indices. `ScrollSection::sticky_header(key, build)` pins one block until the next header. Rows clip below its visible edge. For a persistent bottom strip use `ScrollSection::collapsing_header(key, min_height, build)`, or `floating_header` to expand immediately on reverse scroll. `ScrollSection::grid(name, count, columns, row_height, key, build)` mounts fixed-height rows of equal-width cells. Use cell item roles such as `listitem` for grid-wide set positions. To reveal a cell, scroll to `format!("{name}:row:{}", i / columns)` for positive column counts. Keys preserve cell identity within one row. Sticky header and set-position indices count the entire stack, including each block and each packed grid row. Accessible set positions span the row runs alone unless `virtual_row_set_pos` overrides them. After a frame, `Runtime::section_geometry(stack_key, section_index)` returns the logical extents, overlap and section-local mounted row range without running a builder.

- Use `El::coordinated_scroll()` on a bounded inner vertical scroll viewport to collapse the outer page first and unwind the list first in reverse. The pair clamps at the ends. Horizontal input and explicit scroll requests keep their own targets.

## Explicit state machines (`hobel::machine`)

Use `hobel::machine` for every modal, timed, or multi-step interaction (hover delays, drags, sheets, search debouncing, multi-stage requests):

- One `enum State` carrying **only** the fields valid in each phase (no clusters of booleans + `Option`s + timestamps).
- One pure `fn step(state: &mut State, event: Event) -> Effects<Effect>` returning effects instead of performing side effects.
- Fence timers and async replies with `hobel::machine::Attempt` from a `Seq`; ignore any reply whose `Attempt` no longer matches the active state.

## Background work and off-thread updates

- **`App::on_ready`:** start initial fetches, file loads, and subscriptions here (after frame 1). Keep a cloned `AppHandle<S>` to deliver results via `handle.update(|s, tx| ...)` or `handle.update_if(...)`.
- **`hobel::task::spawn` / `hobel::task::serve`:** run one-off tasks on the shared worker pool (and JSPI fibers on `wasm32`) and long-lived services on dedicated threads.
- **`hobel::Latest<T>`:** debounced latest-wins background queries (search, autocomplete, live previews) that drop stale results and wake `poll` once with the newest answer.

## Key routing order (summary)

Keys route in fixed priority order until consumed:
1. Active IME composition (`Return`/`Escape` stay in IME).
2. `App::on_key_capture` (window-wide capture). `tx.key_from_back()` is true when the `Escape` is Android's Back.
3. Topmost active `El::key_layer`.
4. `El::on_key_preview` (outermost-first capture to focused element).
5. `El::on_key` / `El::on_key_any` (innermost-first bubble, skipped while text input focused).
6. Default button (`Return`) -> focused field `on_input_key` -> topmost `El::on_escape` -> unfocused `App::on_key`.
7. Built-in focus navigation (`Escape` modal dismiss, `Tab`/`Shift+Tab`, arrows on sliders/`focus_group`, `Space` activate) -> focused `TextEdit` -> focused `App::on_key` fallback -> selectable text copy (`Cmd/Ctrl+A/C`) -> viewport paging (`PageUp`/`PageDown`/`Home`/`End`).

## Persistence, directories, and secrets

- **`hobel::dirs::AppDirs::new("ch.example.app")`:** cross-platform sandboxed `config()`, `data()`, `state()`, `cache()`, `logs()`, `home()`, `downloads()` (works automatically on desktop and Android sandbox).
- **`hobel::Prefs`:** lightweight app preferences backed by `AppDirs`. Keep persistence interfaces free of `std::fs`/`PathBuf` in code shared with `wasm32`.
- **`hobel::credentials::Credentials::system()`:** OS Keychain (macOS), Credential Manager (Windows), Secret Service (Linux), Android Keystore AES-256-GCM. Always call off the UI thread.

### Touch gesture priority

Use `.touch_gesture_priority(1)` on a scroll viewport to let it pan over a draggable row on the same axis. A row with `.touch_gesture_priority(2)` can keep that drag. Priority is an `i8` and defaults to zero. The arena compares eligible candidates when the contact passes its movement threshold. A direct drag wins a tie with the viewport. For pressable children, the innermost tied `.claims_drag_axis(...)` ancestor or viewport wins. Ancestor claims still leave direct drags alone. Check `Drag::cancelled()` on `Phase::Up` before committing a value. Mouse input, immediate drags, selection and multi-touch keep their existing rules.

For a canvas that pans in a child and zooms in a parent, give both handlers `.touch_gesture_team(7)`. The innermost two-finger handler at the initial midpoint selects the team for that contact pair. Only matching ancestors may receive the other channels or accept a declined channel. Leave the innermost handler untagged for ordinary bubbling. Trackpad events keep their existing routing.
