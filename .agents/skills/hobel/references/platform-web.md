# Hobel WebAssembly (`wasm32`) Target

Read this reference when building, running, testing, or porting a Hobel app to the browser (`wasm32-unknown-unknown`).

## Toolchain and build commands

```sh
rustup target add wasm32-unknown-unknown
# Match wasm-bindgen-cli strictly to the wasm-bindgen version in Cargo.lock:
hobel doctor --web
hobel run -d web --open
# `opt = true` in Hobel.toml, which `hobel create` writes, needs wasm-opt from Binaryen:
hobel build web --release
```

Inside a Hobel checkout, `scripts/web-build.sh <package> --dev --watch` also builds and stages `target/web` with live reload.

## Crate entry point for web

Add a `cdylib` crate type and a `wasm32`-only `wasm-bindgen` entry point:

```toml
[lib]
crate-type = ["cdylib", "rlib"]

[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen = "0.2"
```

- Start the app with `#[wasm_bindgen(start)]` (or exported mount function) calling `App::new(..).run()`.
- Mount onto an existing page element with `App::canvas_id("my-canvas")` (Hobel marks its canvas `data-hobel-canvas`).
- Use `App::dev_state(save, restore)` to preserve opaque app state across `--dev --watch` page reloads via `sessionStorage` (no-op in release builds).

## Rendering, startup, and hosting

- **Single renderer, two backends:** WebGPU by default, with WebGL2 fallback when built with `hobel/webgl`.
- **Instant first paint (`CpuFirst`):** full-window web pages paint frame 1 immediately on a 2D CPU canvas while WebGPU/WebGL2 initializes asynchronously, then hand over seamlessly.
- **Static hosting:** serve the whole output folder including `snippets/`, with `.wasm` served as `application/wasm`. No `SharedArrayBuffer`, `COOP`, or `COEP` headers are required for standard Hobel web builds.
- **HTTPS:** WebGPU works over plain HTTP on `localhost`; remote hosts require HTTPS.
- **Static first-frame export:** `--html out.html` exports a static first-frame HTML snapshot.

## Cross-platform web constraints

- **No `std::fs` or `PathBuf` in shared persistence code:** gate native filesystem calls behind `#[cfg(not(target_arch = "wasm32"))]` and use browser storage or `AppHandle` + `web_sys::fetch` / `hobel::task::spawn` on `wasm32`.
- **Keep layout & markdown nesting shallow:** `wasm32` runs without Taffy stack continuation.
- **Accessibility & IME:** Hobel maintains a WAI-ARIA DOM mirror and a sliding-window hidden `<textarea>` IME bridge automatically; keep `.role(..)` and `.label(..)` accurate on all controls, and wire `El::autofill(..)` for browser password/form autofill.
- **Web pages in the canvas:** `web_frame(url)` / `El::web_frame(WebFrame::new(url).title(..).sandbox(..))` lays a sandboxed `<iframe>` (default `WebFrameSandbox::STRICT` = `allow-scripts allow-forms`) over the element's box; it follows scroll, resize and zoom, is clipped by scroll views, hides while an app overlay covers it (the element's own fill, border and children show instead), passes the pointer to the app while a modal elsewhere is open, stays loaded out of view, and is removed on unmount. A wheel over the page scrolls the page. Native: `web_frame_supported()` is `false` and only the placeholder draws, so offer "Open in browser". Inspect with `Runtime::web_frames()` (`WebFrameState`).
- **Platform API limits on web:**
  - Supported: clipboard, `Tx::open_url`, `Tx::pick_file`/`pick_photos` (browser file input), `Tx::capture_photo` (image input with camera hint), `Tx::request_location` (HTTPS geolocation), `Tx::share` (Web Share API when available), `Tx::open_auth_session` (same-origin popup `postMessage` or `localStorage`, avoid separating COOP headers), Web Push in `hobel-notify`.
  - Unsupported (`Unsupported` result): `pick_folder`, `app_shortcuts`, `home_widgets`, `alarms`, native OS trays/menus/overlays.

## Verification commands for web

- `cargo check-wasm` and `cargo check-webgl` (fast checks inside a Hobel workspace).
- `cargo lint-wasm` and `cargo lint-webgl` (strict warnings-denied checks for `hobel`), and `cargo lint-web` (Clippy over every workspace crate and example with web code).
- Always test an interactive browser run (`hobel run -d web --open`) for canvas resize, keyboard/IME input, and dark mode before shipping.

## Pen input

Canvas pen input follows winit mouse routing. `PointerEvent::touch` and `Drag::touch` receive the current browser pen sample, including eraser identity when reported. Coalesced positions share the enclosing event sample. The browser controls gesture timing and exposes no system tap or press interval.
