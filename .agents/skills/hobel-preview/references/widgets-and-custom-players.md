# Hobel Preview Widgets, Custom Players, and HTTP/SSE API

Reference for `hobel preview` (`crates/hobel-cli`) and `crates/hobel-preview`. Run `hobel preview --catalog` at any time to inspect the live JSON schema for the active player.

## Built-in themes (`--theme`)

| Name | Design system | Notes |
| --- | --- | --- |
| `kit` | Neutral `hobel-kit` | Default; respects `--dark` / `--light` |
| `opencode` | `hobel-theme-opencode` | Warm neutral workbench tokens |
| `fluent` | `hobel-fluent` (Fluent 2) | Adapts `button`, `card`, `textInput`, `textArea`, `searchBox`, `switch` to Fluent controls |
| `islands` | `hobel-islands` (`JetBrainsDark`) | Adapts cards and surfaces to Islands dark |
| `islands-navy` | `hobel-islands` (`DeepNavy`) | Deep navy Islands variant |
| `islands-slate` | `hobel-islands` (`CoolSlate`) | Cool slate Islands variant |

Custom Rust players can add any number of extra themes via `PreviewApp::with_theme(...)`.

## Built-in widgets (42 controls)

### Stateful inputs (require explicit `key`; state survives SSE hot reload)

| Tag | Key props |
| --- | --- |
| `textInput` | `key` (req), `label`, `placeholder`, `defaultValue`, `hint`, `error`, `secure`, `disabled`, `onChange`, `onSubmit` |
| `textArea` | `key` (req), `label`, `placeholder`, `defaultValue`, `rows` (2–24), `hint`, `error`, `disabled`, `onChange` |
| `searchBox` | `key` (req), `placeholder`, `defaultValue`, `disabled`, `onChange`, `onSubmit` |
| `select` | `key` (req), `label`, `value`, `placeholder`, `options` (`string[]` or `{value, label, description?}[]`), `disabled`, `onChange` |
| `accordion` | `key` (req), `title`, `defaultOpen`, children |
| `slider` | `key` (req), `label`, `min`, `max`, `step`, `value`, `disabled`, `onChange` |
| `rating` | `key` (req), `label`, `max`, `value`, `disabled`, `onChange` |

### Theme-adaptive form, display, layout, and data widgets

| Tag | Key props |
| --- | --- |
| `button` | `key`, `label` (or text child), `variant` (`primary\|secondary\|ghost\|danger`), `disabled`, `onPress` |
| `checkbox` | `key`, `label`, `checked`, `disabled`, `onChange` |
| `switch` | `key`, `label`, `checked`, `disabled`, `onChange` |
| `radioGroup` | `key`, `label`, `value`, `options`, `disabled`, `onChange` |
| `segmented` | `key`, `value`, `options`, `disabled`, `onChange` |
| `tabs` | `key`, `active`, `items`, `onChange` |
| `card` | `key`, `title`, `subtitle`, `accent`, children |
| `badge` | `key`, `label`, `variant` (`neutral\|accent\|success\|warning\|danger`) |
| `tag` | `key`, `label`, `removable`, `onRemove` |
| `divider` | `label` |
| `notice` | `key`, `title`, `message`, `severity` (`info\|success\|warning\|error`), children |
| `progress` | `value` (`0..=1`, omit for indeterminate), `label` |
| `skeleton` | `w`, `h`, `radius` |
| `avatar` | `name`, `size` |
| `listRow` | `key`, `label`, `subtitle`, `selected`, `onPress` |
| `settingsRow` | `key`, `title`, `description`, children (trailing control) |
| `table` | `key`, `columns` (`{key, label}[]`), `rows` (objects or arrays), `onRowPress` |
| `dialog` | `key`, `title`, `onClose`, children |
| `keybind` | `keys` (e.g. `"Cmd+K"`) |

### Rich widgets (Markdown, Mermaid, Charts)

| Tag | Key props |
| --- | --- |
| `markdown` | `key`, `source` (supports headings, lists, syntax-highlighted code blocks, and fenced `mermaid` blocks) |
| `mermaid` | `key`, `source` (renders any of Hobel's 17 Mermaid diagram types) |
| `codeBlock` | `key`, `language`, `code` |
| `barChart` | `key`, `label`, `h`, `horizontal`, `data` (`{label, value}[]`) |
| `lineChart` | `key`, `label`, `h`, `series`, `data` (`number[]` or `{label, value}[]`) |

### Explicit design-system widgets

- **Fluent (`hobel-fluent`):** `fluentButton`, `fluentCard`, `fluentSwitch`, `fluentInfoBar`, `fluentBadge`, `fluentSettingsRow`
- **Islands (`hobel-islands`):** `islandsHeader`, `islandsCard`, `islandsListRow`, `islandsPermissionDock`, `islandsStatusBar`

## `@hobel/preview` JS module

```ts
const preview = require("@hobel/preview");

const res = await preview.submit({ round: 1, choice: "b", notes: preview.fieldValue("notes") });
// res => { ok: true, seq: 1 }

await preview.draft({ choice: "b" });
const text: string = preview.fieldValue("notes");
preview.setFieldValue("notes", "Updated from script");
preview.notify("Saved decision #1");
const theme: string = preview.theme();       // "kit" | "fluent" | "islands" | ...
const vp: string = preview.viewport();       // "desktop" | "tablet" | "phone"
const dark: boolean = preview.dark();
const tip = preview.token("copy.tip");       // resolved tokens.json value, undefined if absent
const state: string | null = preview.state(); // named state the host asks for, or null
const device = preview.device();             // { width, height, scale, platform, dark, textScale, safeArea }
```

`@hobel/preview` is the only host module: `require("fs")`, `require("node:fs")`, and any other name fail with `module not found`. `submit`, `draft`, `notify`, and `state` go to the surface's `PreviewHost`; without one, `submit` and `draft` reject.

## Custom widgets

### 1. Zero-compile TSX widgets (`@hobel/widgets`)

Place `widgets.tsx` next to `init.tsx`, or pass `--widgets path/to/widgets.tsx` (repeatable; additional files import via `@hobel/widgets/<stem>`):

```tsx
// widgets.tsx
export function MetricPill(props: { label: string; value: string }) {
  return (
    <row pad={8} gap={6} align="center" fill="card" radius={6}>
      <text size={12} color="text-secondary">{props.label}</text>
      <badge label={props.value} variant="accent" />
    </row>
  );
}
```

### 2. Custom Rust player (`--player`)

Add a crate with `crate-type = ["cdylib", "rlib"]` depending on `hobel-preview = { ..., features = ["player"] }` (the `player` feature holds `PreviewApp`; the built-in player's own browser start entry stays off under the `player-entry` feature, so yours is the only one):

```rust
use hobel::{col, text};
use hobel_preview::{PreviewApp, PropMeta, WidgetMeta};
use hobel_kit::Kit;

pub fn preview_app() -> PreviewApp {
    let meta = WidgetMeta {
        name: "projectTile".into(),
        group: "custom".into(),
        stateful: false,
        description: "App-specific project card".into(),
        props: vec![PropMeta {
            name: "title".into(),
            kind: "string".into(),
            required: true,
            description: "Project title".into(),
        }],
    };
    PreviewApp::new()
        .with_theme("acme", "Acme brand theme", Kit::neutral, None)
        .with_widget(meta, |args, ctx| {
            let title = args.string("title").unwrap_or("Untitled");
            Ok(col()
                .key("project-tile")
                .padding(12.0)
                .fill(ctx.theme.card)
                .child(text(title).color(ctx.theme.text)))
        })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    preview_app().run();
}
```

Launch with:

```sh
hobel preview ./round1 --player my-preview-player --player-manifest Cargo.toml --theme acme
```

### 3. Custom widgets in an embedded surface

Register them on a `PreviewRegistry` (`registry.widget(meta, builder)`, `registry.theme(...)`) and pass it with `SurfaceOptions::new().registry(registry)` to `PreviewSurface::with_options` (see the skill's "Embed surfaces in an app" section).

## Dev server HTTP & SSE endpoints

| Endpoint | Behavior |
| --- | --- |
| `GET /` | HTML shell booting `app.js` + `app_bg.wasm`, subscribing to `EventSource("/api/events")`, exposing `window.__hobelPreview` |
| `GET /api/bundle` | Current JSON bundle (`{ format, rev, entry, files, bytecode, error, config }`, `format` = `hobel_preview::BUNDLE_FORMAT`) with host-precompiled `.psbc` bytecode |
| `GET /api/events` | SSE stream pushing `event: reload` on file saves (no page reload, preserves `WidgetStore`) |
| `POST /api/answers` | Appends `{"seq", "ts_ms", "payload"}` to `--answers` JSONL file and returns `{"ok": true, "seq": N}` |
| `GET /api/answers` | Returns all submitted JSONL records as a JSON array |
| `POST` / `GET /api/draft` | Stores or reads the latest draft JSON |
| `GET /api/health` | Returns `{"ok": true, "rev": N, "answers": "<path>"}` |

### Browser automation hook (`window.__hobelPreview`)

- `window.__hobelPreview.catalog()` returns the parsed widget and theme catalog.
- `window.__hobelPreview.reloads` / `lastRev` / `lastOk` track live SSE reloads.
- `window.__hobelPreview.reload(bundle)` injects a bundle directly during tests.
