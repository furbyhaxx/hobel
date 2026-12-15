# AGENTS.md — hobel-spell

Platform spellchecking for `El::spellcheck`: Windows `ISpellChecker`, macOS `NSSpellChecker`, Android `SpellCheckerSession`, and Hunspell on Android, Linux and web.

## Layout
- `src/lib.rs`: multilingual resolution, generation-keyed word cache (`MAX_WORDS`), suggestion API.
- `src/android.rs`, `src/linux.rs`, `src/macos.rs`, `src/web.rs`/`src/web.js`, `src/windows.rs`: backends.
- `src/hunspell.rs`: shared parsing, word filtering and suggestions. `src/registered.rs`: process-local `add_dictionary` registry, preferred over discovered or fetched dictionaries with the same tag.
- `src/pause.rs`: pause/resume gating during typing.

## Features
- `hunspell` (default) enables registered Android dictionaries and the Linux and `wasm32` backends. Android system checking works without it.

## Integration & invariants
- Dependencies: `hobel-core`. Users: `crates/hobel` (re-exported as `hobel::spell`).
- Never parse registered dictionaries in the native frame loop: `add_dictionary` parses synchronously on its caller. Android checks on the spell worker and reads cached replacements in the floating toolbar. Keep the JNI provider in `hobel` and the dispatch in `hobel-spell`.
