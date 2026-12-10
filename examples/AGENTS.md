# AGENTS.md — examples

Runnable Hobel apps, labs, and verification showcases across desktop, web, iOS (`examples/ios-*`), and Android (`examples/android-*`).

## Conventions
- Follow the same launch/performance rules as real Hobel apps: slow work in `on_ready`, no steady-state frame allocations, `poll` returns true only on visible change.
- Android examples (`android-hello`, `android-gallery`): `crate-type = ["cdylib", "rlib"]`, `hobel::android_main!`, `AndroidManifest.xml` with `dev.hobel.lib_name`, verified via `scripts/android-run.sh` + `scripts/check_android_so.py`.
- iOS examples (`ios-*`): bundled via `scripts/ios-app` / `scripts/ios-lib`.
- Don't turn `examples/` into test-only stubs; keep them runnable interactively and with headless `--snap` / `--tree`.
- Verify paint reuse across examples with `HOBEL_PAINT_KEEP_STRICT=1`.
