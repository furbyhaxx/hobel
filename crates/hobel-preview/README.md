# hobel-preview

Reusable GPU preview player for `hobel-script` (JS/TS/JSX/TSX). Renders real Hobel widgets with sub-second hot reload on both browser (`wasm32`) and desktop without recompiling Rust per UI change.

## What is built in

- **All design systems**: `kit` (neutral), `opencode`, `fluent` (Fluent 2), `islands` (JetBrains Islands Dark), `islands-navy`, and `islands-slate` — switchable live in the toolbar or via `--theme`.
- **Host-owned stateful widgets**: `textInput`, `textArea`, `searchBox`, `select`, `accordion`, `slider`, and `rating` keep their `TextEdit` and UI state in Rust outside the JS VM, so saving a `.tsx` file updates layout in place without losing typed notes.
- **Rich & explicit widgets**: `markdown` (syntax highlighting + inline Mermaid), `mermaid`, `codeBlock`, `barChart`, `lineChart`, plus explicit `fluent*` and `islands*` controls.
- **`@hobel/preview` module**: `submit(payload)` (routes to `answers.jsonl` or a custom sink), `draft(payload)`, `fieldValue(key)`, `setFieldValue(key, value)`, `notify(msg)`, `theme()`, `viewport()`, `dark()`.
- **Responsive chrome**: live Desktop, Phone (`390×844`), and Split (side-by-side) viewport switcher, plus `--frameless`.

## Adding custom widgets (for app-specific parity)

1. **Zero-compile TSX widgets**: define components directly in `.tsx` files or pass `--widgets ./my-widgets.tsx` (imported as `@hobel/widgets`).
2. **Custom Rust widgets**: depend on `hobel-preview` in a thin player target and register your app's own Rust widgets and theme:

```rust,no_run
use hobel::{col, text};
use hobel_preview::{PreviewApp, WidgetMeta};

pub fn run_player() {
    let meta = WidgetMeta {
        name: "projectCard".into(),
        group: "custom".into(),
        stateful: false,
        description: "App-specific project card".into(),
        props: Vec::new(),
    };
    PreviewApp::new()
        .with_widget(meta, |args, ctx| {
            let title = args.string("title").unwrap_or("Project");
            Ok(col().p(12.0).fill(ctx.theme.card).child(text(title).color(ctx.theme.text)))
        })
        .run();
}
```

Launch with `hobel preview ./round1 --player my-preview-player --answers answers.jsonl`.
