# AGENTS.md — rune-spell

Platform spellchecking for `El::spellcheck`: Windows `ISpellChecker`, macOS `NSSpellChecker`, Linux system Hunspell, web Hunspell (`web.rs`/`web.js`), and safe no-op fallback elsewhere.

## Layout
- `src/lib.rs`: multilingual resolution, generation-keyed word cache (`MAX_WORDS`), suggestion API.
- `src/windows.rs`, `src/macos.rs`, `src/linux.rs`, `src/web.rs`, `src/web.js`, `src/hunspell.rs`: per-platform backends.
- `src/pause.rs`: pause/resume gating during typing.

## Features
- `hunspell` (default; enables Linux and `wasm32` Hunspell backends).

## Integration & invariants
- Dependencies: `rune-core`. Users: `crates/rune` (re-exported as `rune::spell`).
- Keep `OFF_THREAD` semantics respected: never block the UI thread loading dictionaries.
- Platforms without a checker (iOS, Android) must compile cleanly into the no-op `platform` module without feature breakage.
