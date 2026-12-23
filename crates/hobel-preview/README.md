# hobel-preview

Live `hobel-script` (JS/TS/JSX/TSX) screens with real Hobel widgets, hot-reloaded without recompiling Rust. Embed them in your own Hobel app as `PreviewSurface`s, or run the `hobel preview` player in a browser (`wasm32`) or a desktop window.

## Embed a preview in your app

A `PreviewSurface` is one live screen: a preview bundle's scripts, its typed text and other widget values, a theme, and a viewport. Put as many as you like into any Hobel app, native or `wasm32`:

```rust,no_run
use hobel::{App, AppSpec, Cx, El, Tx, Waker, row};
use hobel_preview::{BundlePayload, PreviewSurface, Viewport};

struct Studio {
    phone: PreviewSurface<Studio>,
    desktop: PreviewSurface<Studio>,
}

fn init() -> Studio {
    // The JSON `hobel preview` serves at `/api/bundle`.
    let bundle = BundlePayload::from_json(include_str!("bundle.json")).unwrap_or_default();
    Studio {
        phone: PreviewSurface::new(bundle.clone(), None, Viewport::phone()),
        desktop: PreviewSurface::new(bundle, None, Viewport::desktop()),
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

- Each surface has its own script VM and widget values: typing in one never touches another, and its elements sit under its own key (`surface.key()`), so two surfaces of the same screen don't collide.
- `apply_bundle(bundle)` hot-swaps the scripts and keeps typed text. `set_entry(path)` shows another screen of the bundle, `set_viewport(..)` resizes it, `set_theme(..)` restyles it.
- A bundle whose `format` isn't `BUNDLE_FORMAT`, a compile error, or a failing script shows its error in the surface (above the last good view once one loaded) and comes back from `apply_bundle` as a `SurfaceError`.
- Scripts reach your app only through `@hobel/preview`: implement `PreviewHost` (`submit`, `draft`, `notify`, `state`) and pass it in `SurfaceOptions::host`. `require("fs")` and any other module fail with "module not found".
- `Viewport` sets the size in points, pixel ratio, platform (`preview.viewport()`), dark appearance, text size (scales the built-in widgets' type), and safe-area insets.

### Pick a JSX element

With a runtime, call `surface.pick(PickPoint::new(runtime, [x, y]))` to query the last presented frame synchronously.
In a pointer or press handler use `surface.pick_in(tx, [x, y], |state, hit, tx| { ... })` before the next view commit.
Both take surface-local points and return `Option<Picked>` with a local `[left, top, width, height]` rect, tag, key path and optional source (`file`, one-based `line` and UTF-16 `column`).
Native details such as a button's label resolve to their authored parent. Blank surface space returns `container` with an empty path and no source; outside returns `None`.
Use explicit `key`s for stable paths: unkeyed siblings use positional `#N` segments. A source edit that only moves lines does not change paths.

## The player

`hobel preview <dir>` builds and serves the player (`player` feature, off by default): one surface in preview chrome with a Desktop / Phone (`390×844`) / Split switcher, theme and dark toggles, and `--frameless`.

## What is built in

- **All design systems**: `kit` (neutral), `opencode`, `fluent` (Fluent 2), `islands` (JetBrains Islands Dark), `islands-navy`, and `islands-slate`.
- **Stateful widgets**: `textInput`, `textArea`, `searchBox`, `select`, `accordion`, `slider`, and `rating` keep their text and state in Rust outside the JS VM (`WidgetStore`), so a reload never loses what was typed.
- **Rich & explicit widgets**: `markdown` (syntax highlighting + inline Mermaid), `mermaid`, `codeBlock`, `barChart`, `lineChart`, plus explicit `fluent*` and `islands*` controls.
- **`@hobel/preview` module**: `submit(payload)`, `draft(payload)`, `notify(msg)`, `state()`, `fieldValue(key)`, `setFieldValue(key, value)`, `theme()`, `viewport()`, `dark()`, `device()`.

## Custom widgets

1. **Zero-compile TSX widgets**: define components in `.tsx` files or pass `--widgets ./my-widgets.tsx` (imported as `@hobel/widgets`).
2. **Custom Rust widgets and themes**: register them on a `PreviewRegistry` and pass it in `SurfaceOptions::registry`, or build your own player crate with `hobel-preview = { features = ["player"] }`:

```rust,ignore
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
            Ok(col().padding(12.0).fill(ctx.theme.card).child(text(title).color(ctx.theme.text)))
        })
        .run();
}
```

Launch it with `hobel preview ./round1 --player my-preview-player --answers answers.jsonl`.
