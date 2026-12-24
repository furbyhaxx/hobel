---
name: "hobel-preview"
description: "Build and serve zero-recompile live GPU UI previews, clickable design rounds, visual questionnaires, and interactive prototypes from TSX/JSX/TS/JS with `hobel preview` and `crates/hobel-preview`. Covers all 42 built-in widgets across Kit, OpenCode, Fluent, Islands, Markdown, Mermaid, and Charts, host-owned stateful inputs (`WidgetStore`), custom TSX widgets (`@hobel/widgets` / `--widgets`), custom Rust players (`PreviewApp::with_widget` / `--player`), embeddable `PreviewSurface`s inside any Hobel app (several at once, native and wasm, with a `PreviewHost` for `@hobel/preview`), responsive Desktop/Phone/Split chrome, SSE hot reload, and `preview.submit(...)` -> `answers.jsonl`. Use whenever launching `hobel preview`, authoring preview TSX/JSX screens or custom preview widgets, running visual choice rounds with real Hobel GPU widgets, embedding live previews in an app, or wiring an app-specific custom Rust preview player."
license: "MIT"
compatibility: "OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot"
metadata:
  version: "1.3.0"
  created: "2026-12-21T16:45:00+01:00"
  updated: "2026-12-24T12:00:00+01:00"
  verified: "2026-12-24"
  owner: "hobel"
  delete-when: "hobel-preview APIs or CLI flags materially change without refreshing this skill."
  keywords: "hobel,tsx-player,hobel-preview,preview,tsx,jsx,hot-reload,sse,wasm,widgets,custom-widgets,design-round,questionnaire,answers.jsonl,fluent,islands"
---

# Hobel Preview (Zero-Recompile Live GPU UI Previews)

`hobel preview` renders real Hobel GPU widgets from TSX/JSX/TS/JS files in a browser (cached `wasm32` player + SSE hot reload) or native desktop window (`--desktop`) without recompiling Rust per UI edit. The CLI precompiles scripts to `.psbc` bytecode on the host and pushes updates to the running player in milliseconds while keeping user input alive in Rust.

Use this skill on top of `hobel` whenever building clickable UI prototypes, visual choice rounds, questionnaires, or app-specific custom preview players.

For Rust app edits using `Hobel.toml`, `watch_dev_reload` or `dev_literal!`, use the `hobel` skill and `hobel run`. The preview player watches TSX and JavaScript over SSE and has its own state and reload behavior.

## Workflow

1. **Inspect the live widget and theme catalog before writing TSX.**
   Run `hobel preview --catalog` (or `hobel preview --player <pkg> --catalog` for a custom Rust player) to get the exact JSON list of available widget tag names, prop names/types, stateful flags, and theme names. Never invent widget tags or prop names.
2. **Choose how custom widgets are supplied:**
   - **Built-in widgets (42 controls, 6 themes):** ready immediately across `kit`, `opencode`, `fluent`, `islands`, `islands-navy`, and `islands-slate`.
   - **Zero-compile custom TSX widgets:** place `widgets.tsx` in the preview directory or pass `--widgets ./my-widgets.tsx` (repeatable). Scripts import them with `import { MyCard } from "@hobel/widgets"` (or `@hobel/widgets/<stem>` for extra files).
   - **Custom Rust widgets and themes (pixel-exact app parity):** build a thin crate depending on `hobel-preview` with `features = ["player"]`, register widgets with `PreviewApp::with_widget(meta, builder)` and themes with `PreviewApp::with_theme(...)`, and launch with `hobel preview <dir> --player <pkg> --player-manifest Cargo.toml`.
3. **Author `init.tsx` with the exact `hobel-script` JSX contract:**
   - Export `default { render() { ... } }` (no React import required).
   - Layout props follow `hobel-script`: use `align="center"` (not `centerY`), `pt={6}` / `px={12}` / `py={8}` / `pad={16}` (not `padTop`), boolean `shrink` / `wrap` (not `shrink={1}`), and `wrap` on headings/subtitles that render inside narrow Phone panes.
   - Give every stateful widget (`textInput`, `textArea`, `searchBox`, `select`, `accordion`, `slider`, `rating`) a **stable, non-empty `key` prop**. Their `TextEdit` and UI state live in Rust's `WidgetStore` outside the JS VM so saving `.tsx` files reloads layout in place without losing typed text.
   - Read live text values on submit via `preview.fieldValue("my-key")` so values typed before or after hot reloads are always captured.
4. **Wire `@hobel/preview` for submissions and live chrome metadata:**
   - `const preview = require("@hobel/preview");`
   - `await preview.submit(payload)` posts to `POST /api/answers` and atomically appends `{"seq": N, "ts_ms": ..., "payload": ...}` to `--answers` (default `<dir>/answers.jsonl`).
   - `await preview.draft(payload)` saves drafts to `POST /api/draft`; `preview.notify("Saved")` shows a dismissible banner; `preview.theme()`, `preview.viewport()` (`desktop`/`tablet`/`phone`), `preview.dark()`, and `preview.device()` return the active surface state; `preview.state()` returns the named state the host asks for (or `null`). `@hobel/preview` is the only host module; `require("fs")` fails with `module not found`.
5. **Serve and verify live:**
   - Local desktop/browser: `hobel preview ./round1 --theme fluent --viewport split --answers answers.jsonl`
   - LAN share (no SSH tunnel): `hobel preview ./round1 --host 0.0.0.0 --port 4173 --answers answers.jsonl`
   - Native desktop window: `hobel preview ./round1 --desktop`
   - The CLI auto-provisions the exact matching `wasm-bindgen-cli` into its version-keyed cache if `PATH` has a different version, leaving `~/.cargo/bin` untouched.
   - Verify with headless Chrome (`window.__hobelPreview.catalog()`, edit `init.tsx` and check `window.__hobelPreview.reloads`, inspect PNG screenshot, and verify `answers.jsonl` or `GET /api/answers`).

## Serve bundles to an embedded player

- `hobel preview ./round1 --bundles-only --host 127.0.0.1 --port 0 --json` starts no Cargo child or browser. Read `{"event":"listening","port":N}` then `{"event":"bundle","rev":N,"errors":N}` on stdout at startup and on each rebuild. Stop with Ctrl+C or SIGTERM.
- Connect to `GET /api/events`. On `connected`, fetch `GET /api/bundle` if the revision is new. Each SSE `reload` carries a full bundle. No other endpoints are available.
- Inspect `errors[path]` (`line`, `column`, `message`) before applying a bundle. Healthy scripts still have `bytecode`, and `.toml`, `.json`, `.md` are text in `files`. Headless `error` stays null even when `errors` is nonempty. The browser player gets the first error in `error`.
- `hobel preview ./round1 --emit-bundle preview.bundle --no-watch` writes one headless bundle and exits. `hobel --version --json` returns `version`, the full build `rev` (null if unknown), and the bundle `format`.
- `hobel preview ./round1 --snapshot pictures --entry init.tsx --size 390x844@3 --size 1440x900 --dark --state empty --tree --json` writes native PNGs without a server or browser. Read the single JSON object: `pictures[].tree` has JSX keys, bounds in points, text and source locations; `findings` reports script errors, unknown tags or props, missing list keys, overflow, labels, phone target sizes and contrast. Fix findings even on exit 0; exit 1 means no picture. On Ubuntu without a GPU install `mesa-vulkan-drivers` and `libvulkan1`.
- Check `kind: "contrast"` even without `--tree`. Follow `file`, `line`, `key_path` and `size` to the text or widget. The colours include gradients, group opacity and overlays, not just the JSX `fill`. Adjust the ink, button theme or background and rerun at the same size. Aim for at least 4.5:1. For “text cannot be seen”, change the ink or the matching area of its background. `unknown` is not a pass: split multicolour runs or remove glyph effects and recheck. Disabled controls and fully covered labels are skipped. Check blurred or rotated text by eye. With `--tree`, inspect `contrast.{foreground,background,ratio}` on passing labels too.

## Pick a rendered JSX element

- With a runtime use `surface.pick(PickPoint::new(runtime, [x, y]))` for a synchronous query of the presented frame.
- In pointer handlers use `surface.pick_in(tx, [x, y], |state, hit, tx| { ... })`. Both the point and `Picked.rect` are local to the surface, before host zoom and offset.
- `Picked` gives `key_path`, `tag` and `source` (`file`, one-based `line` and UTF-16 `column`). Give authored elements stable keys. A button's internal label picks the button. Empty space picks `container` without a source and a point outside returns `None`.

## Override a preview theme

Put DTCG `tokens.json` next to `init.tsx`. Use `$type` on a group or leaf, `$value` on a leaf, and `{brand.blue}` aliases. `light` and `dark` groups override shared keys. A broken reload reports `tokens.json:line`, key and reason and keeps the previous theme.

`color.accent` styles primary/default buttons and card rules. Use `color.card`, `color.text`, `color.onAccent`, `radius.md`, `spacing.md`, `type.size.ui` and `font.family.body` to override Kit values. Read custom keys with `preview.token("copy.tip")`. See `examples/preview-surfaces` for both tokens and picking.

## Embed surfaces in an app

`crates/hobel-preview` is also a library: a `PreviewSurface<S>` is one live screen inside any Hobel app whose state is `S` (no trait on `S`). Depend on `hobel-preview` without features (the `player` feature is only for the `hobel preview` player and custom player crates).

```rust,no_run
use std::rc::Rc;
use hobel::{App, AppSpec, Cx, El, Tx, Waker, row};
use hobel_preview::{BundlePayload, HostReply, PreviewHost, PreviewSurface, SurfaceOptions, Viewport};

struct Answers;
impl PreviewHost for Answers {
    fn submit(&self, payload: serde_json::Value, reply: HostReply) { println!("{payload}"); reply.ok(None); }
    fn draft(&self, _payload: serde_json::Value, reply: HostReply) { reply.ok(None); }
    fn notify(&self, message: &str) { println!("{message}"); }
    fn state(&self) -> Option<String> { None }
}

struct Studio { phone: PreviewSurface<Studio>, desktop: PreviewSurface<Studio> }

fn init() -> Studio {
    let bundle = BundlePayload::from_json(include_str!("bundle.json")).unwrap_or_default();
    let options = SurfaceOptions::new().host(Rc::new(Answers));
    Studio {
        phone: PreviewSurface::with_options(bundle.clone(), None, Viewport::phone(), options.clone()),
        desktop: PreviewSurface::with_options(bundle, None, Viewport::desktop().dark(true), options),
    }
}

fn view(s: &Studio, cx: &mut Cx<Studio>) -> El {
    row().gap(16.0).child(s.phone.view(cx)).child(s.desktop.view(cx))
}

fn main() {
    let mut spec = AppSpec::new("Studio", (1900.0, 1000.0), init, view);
    spec.setup = Some(|s: &mut Studio, waker: Waker| {
        s.phone.set_waker(waker.clone());
        s.desktop.set_waker(waker);
    });
    spec.poll = Some(|s: &mut Studio, now: f64, tx: &mut Tx| {
        let phone = s.phone.poll(now, tx);
        s.desktop.poll(now, tx) | phone
    });
    App::new(spec).run();
}
```

- Call `set_waker` from `setup` and `poll` from `poll` for every surface, or script timers and promises never settle.
- Each surface owns its VM and `WidgetStore` and renders under `surface.key()`: typing in one never touches another, identical TSX keys never collide, Tab walks through surfaces and host widgets in tree order, and host overlays above a surface take its clicks.
- `apply_bundle(bundle)` hot-reloads and keeps typed text; `set_entry(path)`, `set_viewport(Viewport)`, `set_theme(PreviewTheme)` change what it shows. Errors (`SurfaceError`, including `Format` for a bundle whose `format` isn't `BUNDLE_FORMAT`) show inside the surface.
- `Viewport` = size in points, pixel ratio, platform (`desktop`/`tablet`/`phone`), dark, text scale (built-in widgets' type), safe-area insets. Scripts read it through `preview.viewport()`, `preview.dark()`, `preview.device()`.
- Text fields bind with `El::on_edit_shared(Rc<RefCell<TextEdit>>)`, so a widget's change handler may read and write its own field.

### Read on demand

| Need | Read |
| --- | --- |
| Complete 42-widget catalog, `@hobel/preview` API, custom TSX & Rust player recipes, HTTP/SSE endpoints, Playwright proof pattern | [references/widgets-and-custom-players.md](./references/widgets-and-custom-players.md) |
| General Hobel CLI, `Hobel.toml`, and web builds | skill `hobel` |
| Fluent 2 component details for custom Rust widgets | skill `hobel-fluent` |
| JetBrains Islands component details for custom Rust widgets | skill `hobel-islands` |

## Minimal runnable starter (`init.tsx`)

```tsx
import { OptionCard } from "@hobel/widgets";
const preview = require("@hobel/preview");

let choice = "a";

export default {
  render() {
    const isPhone = preview.viewport() === "phone";
    return (
      <col w="full" pad={isPhone ? 12 : 24} gap={14}>
        <text size={isPhone ? 18 : 22} weight="semibold" wrap>
          Round 1 — Pick a Direction
        </text>
        <OptionCard
          id="a"
          title="Option A — Dense Fluent"
          selected={choice === "a"}
          onPick={() => { choice = "a"; }}
        />
        <textArea
          key="feedback-notes"
          label="Notes (preserved across reloads)"
          placeholder="What should change?"
          rows={4}
        />
        <row w="full" justify="end">
          <button
            key="submit-btn"
            label="Submit"
            variant="primary"
            onPress={async () => {
              const res = await preview.submit({
                choice,
                notes: preview.fieldValue("feedback-notes"),
                theme: preview.theme(),
              });
              preview.notify(`Saved decision #${res.seq}`);
            }}
          />
        </row>
      </col>
    );
  },
};
```

## Common traps

- **Missing `key` on stateful widgets:** `textInput`, `textArea`, `searchBox`, `select`, `accordion`, `slider`, and `rating` reject missing/empty keys because `WidgetStore` indexes persistent state by `key`.
- **Non-existent JSX props:** `hobel-script` validates props strictly in debug. Use `align="center"` (not `centerY`), `pt`/`pb`/`pl`/`pr`/`px`/`py`/`pad` (not `padTop`), and boolean `shrink` / `wrap` (not numbers).
- **Unwrapped text in Phone / Split mode:** always add `wrap` to titles, descriptions, and multi-word labels that appear inside the `390 pt` Phone frame.
- **Playwright typing into Hobel web canvas:** Hobel's web a11y mirror places the hidden IME `<textarea>` at `(0, 0)` until focused. Click inside the rendered input coordinates on the `<canvas>` (or button bounding box from `getByRole('button', ...)`) rather than calling `.fill()` on the hidden textbox.
- **Never commit `answers.jsonl` or throwaway preview scratch:** point `--answers` at an untracked or designated artifact path, and stop background `hobel preview` servers when finished.
