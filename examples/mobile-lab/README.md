# Mobile Lab

Run `cargo run -p mobile-lab` from the repository root. The journal generates 100,000 sample sightings per site. Its horizontal site picker, variable-height records and footer share a single vertical scroll position.

- Swipe horizontally across the sites. The feed should stay put and the selected site should remain unchanged.
- Drag vertically starting on a site. The journal should scroll without selecting the site.
- Tap a site, then a sighting. Scroll until the expanded sighting leaves the mounted window and return to it. Its details should still be open. Selecting a different site closes the details.

The app stores selection and expansion in the journal state. Stable keys identify record slots across site changes. The row count doubles as a key-order version because the generated keys never reorder. Change that version if the example starts sorting or filtering records.

Use `cargo test -p mobile-lab --lib` to replay the interactions with the runtime clock. Set `HOBEL_PAINT_KEEP_STRICT=1` to fail on paint reuse mismatches. A headless replay checks routing and layout. It cannot measure device frame presentation or the platform's native touch settings.
