# AGENTS.md — hobel-i18n

Zero-Hobel-dependency compile-time-checked message catalogs, JSON codegen, CLDR plurals/numbers/lists, and system locale discovery (excluded from default workspace members; test with `-p hobel-i18n`).

## Layout
- `src/catalog.rs`, `src/i18n.rs`, `src/template.rs`: index-based catalog lookup and message interpolation.
- `src/codegen.rs`: build-time JSON -> Rust catalog generator (`codegen` feature).
- `src/locale.rs`, `src/format.rs`: BCP-47 locale matching and CLDR plural/number/list formatting.
- `src/system.rs`: OS preferred language discovery (Windows registry/UI languages, Apple `NSLocale`, web `navigator.languages`, POSIX env fallback).

## Features
- `codegen` (default).

## Integration & invariants
- Users: downstream apps (build script with `codegen`, runtime lookups without allocations).
- Windows `system.rs` reads `HKCU\Control Panel\International\User Profile\Languages` directly; don't introduce synchronous WinRT activation on startup.
- Keep `normalize_tags` and pure parsers host-testable across all OSes.
