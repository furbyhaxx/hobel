# AGENTS.md — hobel

Main UI framework crate and public facade re-exporting all core crates (`hobel-core`, `hobel-motion`, `hobel-taffy`, `hobel-gpu`, `hobel-image`, `hobel-text`, `hobel-edit`, `hobel-spell`, `hobel-media`, `hobel-staging`) so apps depend on `hobel` only.

## Layout
- `src/el.rs`, `src/el/`: keyed element builder (`El`), handlers, `Tx`, `Cx`.
- `src/runtime/`: `Runtime<S>` + `#[repr(C)]` type-erased `RuntimeCore` (`commit/`, `frame/`, `input/`, `paint/`, `scroll/`, `selection/`, `web/`).
- `src/render/`, `src/shaders/`: 128-byte uber-quad renderer (`Classic`, `Windfoil`, `Lcd`), isolated layers, backdrop blur, prewarm, shader bytecode.
- `src/window/`, `src/overlay/`, `src/platform/`: native desktop (`winit`), overlays/layer-shell, `platform/macos/`, `platform/ios/`, `platform/android/`, `platform/web.rs`, `platform/embed.rs`.
- `src/a11y/`: AccessKit adapters (macOS, Windows, Linux AT-SPI, iOS, Android) + web DOM mirror.
- `src/clipboard/`, `src/drag_out/`, `src/file_dialog/`, `src/message_dialog/`, `src/native_menu/`, `src/popup_menu/`, `src/open_url/`, `src/tray/`, `src/shortcuts/`, `src/system_material/`: OS shell bridges.
- `src/tooling/`: headless `--snap`, `--tree`, `--script`, `--trace`, `--strip`, `--video`, `--html`, `--desktop` (debug always; release via `tooling`).
- `android/`: Kotlin host (`dev.hobel.*`); own `AGENTS.md`.

## Features
- Default desktop stack: `accessibility`, `embedded-fonts`, `png`, `metal-backend`, etc.
- Platform/optional gates: `webgl`, `tooling`, `hot`, `frame-profile`, `alloc-sites`, `svg`, `avif`, `hunspell`, `ogg-audio`, `web-video`, `dbus`, `x11`, `wayland-csd-title`, `macos-background-cursor`, `windows-system-material`, `test-gpu-counters`, `test-gpu-noop`.

## Invariants & cross-updates
- `Runtime<S>` and `RuntimeCore` share prefix layout via `runtime_core_fields!` + `offset_of!` checks; add runtime state to the owning capability struct (`tree`, `hit`, `paint`, `motion`, `scroll`, `frame`, `commit`, `pointer`, `kbd`, `edit`, `host`), not flat `Runtime` fields.
- Keep `src/lib.rs` `mod` and `pub use` lists sorted, one item per line.
- Change `Instance` layout or `src/shaders/*.wgsl` -> update `crates/hobel-ref` scalar oracle and precompiled `.metallib`/DXBC bytecode.
- Change platform host APIs or lifecycle hooks -> mirror across desktop, `platform/ios/`, `platform/android/`, `platform/web.rs`, update `IOS.md` / `ANDROID.md` / `WEB.md`, and update `.agents/skills/hobel/` or `.agents/skills/hobel-mobile/`.
- Don't call `std::fs` in persistence/web-shared paths; keep `wasm32` (`cargo check-wasm`, `cargo check-webgl`) clean.
- Test paint-reuse changes with `HOBEL_PAINT_KEEP_STRICT=1`.
