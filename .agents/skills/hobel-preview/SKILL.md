---
name: "hobel-preview"
description: "Build and serve zero-recompile live GPU UI previews, clickable design rounds, visual questionnaires, and interactive prototypes from TSX/JSX/TS/JS with `hobel preview` and `crates/hobel-preview`. Covers all 42 built-in widgets across Kit, OpenCode, Fluent, Islands, Markdown, Mermaid, and Charts, host-owned stateful inputs (`WidgetStore`), custom TSX widgets (`@hobel/widgets` / `--widgets`), custom Rust players (`PreviewApp::with_widget` / `--player`), responsive Desktop/Phone/Split chrome, SSE hot reload, and `preview.submit(...)` -> `answers.jsonl`. Use whenever launching `hobel preview`, authoring preview TSX/JSX screens or custom preview widgets, running visual choice rounds with real Hobel GPU widgets, or wiring an app-specific custom Rust preview player."
license: "MIT"
compatibility: "OpenCode, Claude Code, Codex, Cursor, Antigravity, Pi, oh-my-pi, Gemini CLI, GitHub Copilot"
metadata:
  version: "1.1.0"
  created: "2026-12-21T16:45:00+01:00"
  updated: "2026-12-21T16:45:00+01:00"
  verified: "2026-12-21"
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
   - **Custom Rust widgets and themes (pixel-exact app parity):** build a thin crate depending on `hobel-preview`, register widgets with `PreviewApp::with_widget(meta, builder)` and themes with `PreviewApp::with_theme(...)`, and launch with `hobel preview <dir> --player <pkg> --player-manifest Cargo.toml`.
3. **Author `init.tsx` with the exact `hobel-script` JSX contract:**
   - Export `default { render() { ... } }` (no React import required).
   - Layout props follow `hobel-script`: use `align="center"` (not `centerY`), `pt={6}` / `px={12}` / `py={8}` / `pad={16}` (not `padTop`), boolean `shrink` / `wrap` (not `shrink={1}`), and `wrap` on headings/subtitles that render inside narrow Phone panes.
   - Give every stateful widget (`textInput`, `textArea`, `searchBox`, `select`, `accordion`, `slider`, `rating`) a **stable, non-empty `key` prop**. Their `TextEdit` and UI state live in Rust's `WidgetStore` outside the JS VM so saving `.tsx` files reloads layout in place without losing typed text.
   - Read live text values on submit via `preview.fieldValue("my-key")` so values typed before or after hot reloads are always captured.
4. **Wire `@hobel/preview` for submissions and live chrome metadata:**
   - `const preview = require("@hobel/preview");`
   - `await preview.submit(payload)` posts to `POST /api/answers` and atomically appends `{"seq": N, "ts_ms": ..., "payload": ...}` to `--answers` (default `<dir>/answers.jsonl`).
   - `await preview.draft(payload)` saves drafts to `POST /api/draft`; `preview.notify("Saved")` shows a dismissible banner; `preview.theme()`, `preview.viewport()`, and `preview.dark()` return the active toolbar state.
5. **Serve and verify live:**
   - Local desktop/browser: `hobel preview ./round1 --theme fluent --viewport split --answers answers.jsonl`
   - LAN share (no SSH tunnel): `hobel preview ./round1 --host 0.0.0.0 --port 4173 --answers answers.jsonl`
   - Native desktop window: `hobel preview ./round1 --desktop`
   - The CLI auto-provisions the exact matching `wasm-bindgen-cli` into its version-keyed cache if `PATH` has a different version, leaving `~/.cargo/bin` untouched.
   - Verify with headless Chrome (`window.__hobelPreview.catalog()`, edit `init.tsx` and check `window.__hobelPreview.reloads`, inspect PNG screenshot, and verify `answers.jsonl` or `GET /api/answers`).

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
