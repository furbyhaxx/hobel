# AGENTS.md — hobel-spell

Platform spellchecking for `El::spellcheck`: Windows `ISpellChecker`, macOS `NSSpellChecker`, and Hunspell on Android, Linux and web.

## Layout
- `src/lib.rs`: multilingual resolution, generation-keyed word cache (`MAX_WORDS`), suggestion API.
- `src/android.rs`, `src/linux.rs`, `src/macos.rs`, `src/web.rs`/`src/web.js`, `src/windows.rs`: backends.
- `src/hunspell.rs`: shared parsing, word filtering and suggestions. `src/registered.rs`: process-local `add_dictionary` registry, preferred over discovered or fetched dictionaries with the same tag.
- `src/pause.rs`: pause/resume gating during typing.

## Features
- `hunspell` (default; enables Android, Linux and `wasm32` Hunspell backends). Disabled or unsupported targets use the no-op backend.

## Integration & invariants
- Dependencies: `hobel-core`. Users: `crates/hobel` (re-exported as `hobel::spell`).
- Never parse registered dictionaries in the native frame loop: `add_dictionary` parses synchronously on its caller. Android uses only registered dictionaries; choose non-US-English tags with `set_languages`.
