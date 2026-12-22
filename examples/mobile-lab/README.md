# Mobile Lab

Run `cargo run -p mobile-lab` from the repository root. The journal generates 100,000 sample sightings per site. Its horizontal site picker, pinned headings, variable-height records, three-column grid and footer share a single vertical scroll position.

- Swipe horizontally across the sites. The feed should stay put and the selected site should remain unchanged.
- Drag vertically starting on a site. The journal should scroll without selecting the site.
- Tap a site, then a sighting. Scroll until the expanded sighting leaves the mounted window and return to it. Its details should still be open. Selecting a different site closes the details.
- Choose **Daily totals** to jump to 10,000 daily counts, each summing ten records. Choose **Back to top** to return.

## Live theme edits

Use a CLI and runtime built from the same checkout. From the repository root run
`cargo run -p hobel-cli --bin hobel -- run --manifest-path examples/mobile-lab/Cargo.toml --mode restart`.
Select a site, expand a sighting and scroll. Change `accent` in [tokens.json](tokens.json)
to `"#713073"` and save. The selected site, section action and journal label change color
without restarting. Invalid colors keep the last valid accent. A plain `cargo run -p mobile-lab`
uses the built-in theme and starts no token receiver.

In a desktop debug run, edit the short site label in [region.txt](region.txt).
Change the title or the `30.0f32` size inside `hobel::dev_literal!` in [src/lib.rs](src/lib.rs).
The journal should refresh without losing selection or starting Cargo. Introduce a Rust syntax
error in that file to check the inline diagnostic, then undo it to recover. Change `DAYS`
to a boolean to exercise compiler type diagnostics and restore its numeric value. The last
good app stays open during a failed check. Valid structural changes still rebuild.

## Viewport comparison

Run `cargo run --profile perf -p mobile-lab --example viewport_bench --features hobel/tooling`.
The comparison uses equivalent manually indexed and mixed feeds with 100,000
variable-height items and 10,000 grid cells. It warms both approaches, alternates
seven pairs and reports every sample. Each 240-frame run records wheel dispatch
and frame elapsed time, commits, mounted nodes and layout nodes. Setup, GPU
upload and presentation are excluded. Use a native high-refresh window to
check actual presentation cadence.

## State and verification

The app stores selection and expansion in the journal state. Stable keys identify record slots across site changes. The record and day counts double as a key-order version because the generated keys never reorder. Change that version if the example starts sorting or filtering records.

Use `cargo test -p mobile-lab --lib` to replay the interactions with the runtime clock. Set `HOBEL_PAINT_KEEP_STRICT=1` to fail on paint reuse mismatches. A headless replay checks routing and layout. It cannot measure device frame presentation or the platform's native touch settings.

Replay the expanded row or the grid from the repository root. Output paths are relative to the app process.

```sh
cargo run -p mobile-lab -- --script examples/mobile-lab/expanded.json --at 2 --snap expanded.png
cargo run -p mobile-lab -- --script examples/mobile-lab/totals.json --at 1 --snap totals.png
```

For a live file edit, append `-- --realtime --script expanded.json --at 10 --snap live.png` to the CLI command above. The CLI starts the app in this example directory. Edit the accent after the first two seconds and before the final capture. Check that the new color appears and record 4 still shows Headland with seven birds.

For Android, run `hobel run -d android` from this directory. On macOS with a booted
iOS Simulator use `hobel run -d simulator`. Expand a record, then change the accent
in `tokens.json`, the text in `region.txt`, or the title at the `journal.title` site in
`src/lib.rs`. The record should remain expanded. Relaunch for structural Rust edits.
