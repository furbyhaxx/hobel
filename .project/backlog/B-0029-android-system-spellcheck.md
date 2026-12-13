---
document:
  type: "backlog-item"
  id: "B-0029"
  title: "Wire Android system SpellCheckerSession in hobel-spell"
  description: "Back hobel-spell on Android with TextServicesManager/SpellCheckerSession so text fields get system spellcheck and suggestions without bundling Hunspell dictionaries"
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
  priority: "P2"
  scope: ["crates/hobel-spell/**", "crates/hobel/android/**", "crates/hobel/src/platform/android/**"]
---

## Current behavior

`crates/hobel-spell/src/android.rs` delegates exclusively to pure-Rust Hunspell (`registered::add_dictionary`), with `preferred()` returning an empty `Vec::new()`. Because Android ships no system Hunspell dictionaries, Android text fields receive no system spellchecking or correction suggestions unless an app bundles its own `.dic`/`.aff` files.

## Target behavior

- Bridge `android.view.textservice.TextServicesManager` and `SpellCheckerSession` (`getSentenceSuggestions` / `getSuggestionsMultiple`) from `crates/hobel/android/` into `crates/hobel-spell/src/android.rs` off the UI thread.
- Keep `registered::add_dictionary` Hunspell fallback working when a device has no active system spell checker or an app explicitly registers a custom dictionary.
- Surface misspelling spans and replacement suggestions in `TextEdit` and the Android floating text toolbar.

## Why it matters

Gives Android notes, chat, and form apps native multi-language spellchecking and user-dictionary awareness without bloating APK size with Hunspell dictionaries.
