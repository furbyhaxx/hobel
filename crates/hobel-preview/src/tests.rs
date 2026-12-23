//! Headless verification for `hobel-preview`: all built-in widgets across Kit, OpenCode,
//! Fluent, and Islands, host-owned `TextEdit` persistence across live reloads, custom Rust
//! widgets & themes, `@hobel/preview` `submit`/`fieldValue`, and catalog JSON.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use hobel::{Env, Runtime, col, text};
use hobel_kit::Kit;

use crate::{
    BundlePayload, PreviewApp, PreviewConfig, PreviewState, PreviewTheme, PropMeta, Sources,
    ViewportMode, WidgetMeta,
};

fn build_runtime(app: PreviewApp) -> Runtime<PreviewState> {
    let state = app.build_state();
    let mut rt = Runtime::new(
        state,
        |s: &PreviewState, cx: &mut hobel::Cx<PreviewState>| s.view(cx),
        (1120.0, 760.0),
        Env::new(true, 1.0),
    );
    rt.poll = Some(|s: &mut PreviewState, now: f64, tx: &mut hobel::Tx| s.poll(now, tx));
    rt.frame(0.0);
    rt
}

#[test]
fn built_in_widgets_render_across_all_design_systems_without_errors() {
    let src = r##"
export default {
  render() {
    return (
      <col w="full" pad={16} gap={12}>
        <card key="c1" title="Design Round 1" subtitle="Real Hobel widgets">
          <badge label="Live" variant="accent" />
          <tag label="GPU" />
          <divider label="Inputs" />
          <textInput key="name" label="Project Name" placeholder="Enter name" defaultValue="Hobel" />
          <textArea key="notes" label="Notes" placeholder="Type notes" defaultValue="Initial note" rows={3} />
          <searchBox key="q" placeholder="Filter..." />
          <checkbox key="cb" label="Enable fast mode" checked={true} />
          <switch key="sw" label="Dark theme" checked={true} />
          <radioGroup key="rg" label="Layout" value="a" options={[
            { value: "a", label: "Option A", description: "Compact sidebar" },
            { value: "b", label: "Option B", description: "Wide grid" },
          ]} />
          <select key="sel" label="Target" value="web" options={["web", "desktop", "mobile"]} />
          <segmented key="seg" value="one" options={["one", "two", "three"]} />
          <slider key="sl" label="Density" min={0} max={100} value={40} />
          <rating key="rt" max={5} value={4} />
          <accordion key="acc" title="More details" defaultOpen={true}>
            <text>Inside accordion</text>
          </accordion>
          <tabs key="tb" active="overview" items={["overview", "tokens"]} />
          <progress value={0.65} label="Build progress" />
          <skeleton w={120} h={14} />
          <avatar name="Ada Lovelace" />
          <listRow key="lr" label="Row 1" subtitle="Detail" selected={true} />
          <settingsRow key="sr" title="Auto-save" description="Keep drafts locally">
            <switch key="sr-sw" checked={true} />
          </settingsRow>
          <table key="tbl" columns={[{ key: "k", label: "Key" }, { key: "v", label: "Val" }]} rows={[{ k: "FPS", v: "120" }]} />
          <keybind keys="Cmd+K" />
          <notice title="Ready" message="Zero Rust recompile" severity="success" />
          <markdown source={"# Heading\n\n- item one\n- item two"} />
          <mermaid source={"graph LR\n  A[Edit] --> B[Reload]"} />
          <codeBlock language="rust" code={"fn main() {}"} />
          <barChart key="bc" data={[{ label: "A", value: 10 }, { label: "B", value: 25 }]} />
          <lineChart key="lc" data={[{ label: "1", value: 4 }, { label: "2", value: 9 }]} />
          <fluentButton key="fb" label="Fluent Action" appearance="primary" />
          <fluentCard key="fc" title="Fluent Surface"><text>Hi</text></fluentCard>
          <fluentSwitch key="fsw" label="Fluent Toggle" checked={true} />
          <fluentInfoBar key="fib" title="Info" body="Fluent notice" />
          <fluentBadge key="fbg" label="3" />
          <fluentSettingsRow key="fsr" title="Fluent Row" description="Sub" />
          <islandsHeader key="ih" title="Explorer" />
          <islandsCard key="ic"><text>Island body</text></islandsCard>
          <islandsListRow key="ilr" label="main.rs" selected={true} />
          <islandsPermissionDock key="ipd" command="cargo test" reason="Run suite" actions={[{ label: "Allow", shortcut: "Y" }]} />
          <islandsStatusBar key="isb" left="main" right="UTF-8" />
          <button key="submit" label="Submit" variant="primary" />
        </card>
      </col>
    );
  },
};
"##;
    let sources = Sources::new().with("init.tsx", src);
    let mut rt = build_runtime(PreviewApp::new().sources(sources));
    assert!(
        rt.state.surface.script().error().is_none(),
        "script error: {:?}",
        rt.state.surface.script().error()
    );
    assert!(
        rt.state.surface.script().log().is_empty(),
        "unexpected logs: {:?}",
        rt.state.surface.script().log()
    );

    for theme in PreviewTheme::builtins() {
        rt.state.set_theme(theme.clone());
        rt.frame(0.016);
        assert!(
            rt.state.surface.script().log().is_empty(),
            "theme {:?} logged errors: {:?}",
            theme,
            rt.state.surface.script().log()
        );
    }

    for vp in [
        ViewportMode::Desktop,
        ViewportMode::Phone,
        ViewportMode::Split,
    ] {
        rt.state.set_viewport(vp);
        rt.frame(0.016);
        assert!(rt.state.surface.script().log().is_empty());
    }
}

#[test]
fn reload_preserves_host_owned_text_input_and_submits_answers() {
    let submitted: Rc<RefCell<Vec<serde_json::Value>>> = Rc::default();
    let submitted_in = Rc::clone(&submitted);

    let v1 = r#"
const preview = require("@hobel/preview");
export default {
  render() {
    return (
      <col pad={16} gap={8}>
        <text key="heading">Version 1</text>
        <textArea key="notes" defaultValue="seed" />
        <button key="send" label="Send" variant="primary" onPress={async () => {
          const notes = preview.fieldValue("notes");
          await preview.submit({ version: 1, notes });
          preview.notify("Saved");
        }} />
      </col>
    );
  },
  async triggerSubmit() {
    const notes = preview.fieldValue("notes");
    return await preview.submit({ version: 2, notes });
  },
};
"#;

    let app = PreviewApp::new()
        .sources(Sources::new().with("init.tsx", v1))
        .with_submit_sink(Rc::new(move |payload| {
            submitted_in.borrow_mut().push(payload);
            Ok(submitted_in.borrow().len() as u64)
        }));

    let mut rt = build_runtime(app);
    // Simulate the user typing into the host-owned TextEdit outside the VM.
    rt.state
        .surface
        .store()
        .set_text("notes", "User typed important feedback");
    rt.frame(0.016);

    // Push a live reload changing the heading text while keeping the same key="notes".
    let mut files = BTreeMap::new();
    files.insert("init.tsx".to_owned(), v1.replace("Version 1", "Version 2"));
    let bundle = BundlePayload {
        rev: 2,
        entry: Some("init.tsx".to_owned()),
        files,
        bytecode: BTreeMap::new(),
        ..BundlePayload::default()
    };
    rt.state.apply_bundle(bundle).expect("reload succeeds");
    rt.frame(0.032);

    assert_eq!(
        rt.state.surface.store().text("notes"),
        "User typed important feedback"
    );
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Version 2")),
        "reloaded heading must appear"
    );

    // Trigger submit from JS and verify `preview.fieldValue("notes")` saw the preserved text.
    rt.state
        .surface
        .script()
        .call("triggerSubmit", [])
        .expect("call triggerSubmit");
    rt.frame(0.048);

    let got = submitted.borrow();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0]["version"], 2);
    assert_eq!(got[0]["notes"], "User typed important feedback");
}

#[test]
fn custom_rust_widget_and_custom_theme_work_and_appear_in_catalog() {
    let custom_meta = WidgetMeta {
        name: "projectTile".into(),
        group: "custom".into(),
        stateful: false,
        description: "App-specific custom project card".into(),
        props: vec![PropMeta {
            name: "title".into(),
            kind: "string".into(),
            required: true,
            description: "Project title".into(),
        }],
    };

    let src = r#"
export default {
  render() {
    return <projectTile key="pt" title="Hobel Preview" />;
  },
};
"#;

    let app = PreviewApp::new()
        .config(PreviewConfig {
            theme: PreviewTheme::Custom("acme".into()),
            ..PreviewConfig::default()
        })
        .sources(Sources::new().with("init.tsx", src))
        .with_theme("acme", "Acme custom app theme", Kit::neutral, None)
        .with_widget(custom_meta, |args, ctx| {
            let title = args.string("title").unwrap_or("Untitled");
            Ok(col()
                .key("custom-tile")
                .padding(12.0)
                .fill(ctx.theme.card)
                .child(text(format!("CUSTOM:{title}")).color(ctx.theme.text)))
        });

    let catalog = app.catalog_json();
    assert!(catalog.contains("\"projectTile\""));
    assert!(catalog.contains("\"acme\""));

    let rt = build_runtime(app);
    assert!(rt.state.surface.script().error().is_none());
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("CUSTOM:Hobel Preview")),
        "custom Rust widget output must render"
    );
}

#[test]
fn example_preview_wizard_renders_with_custom_tsx_widgets() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let wizard_dir = manifest_dir.join("../../examples/preview-wizard");
    let init = std::fs::read_to_string(wizard_dir.join("init.tsx")).expect("read init.tsx");
    let widgets =
        std::fs::read_to_string(wizard_dir.join("widgets.tsx")).expect("read widgets.tsx");

    let sources = Sources::new()
        .with("init.tsx", init)
        .with("widgets.tsx", widgets.clone())
        .with("__hobel_widgets/index.tsx", widgets);
    let rt = build_runtime(PreviewApp::new().sources(sources));
    assert!(
        rt.state.surface.script().error().is_none(),
        "wizard error: {:?}",
        rt.state.surface.script().error()
    );
    assert!(
        rt.state.surface.script().log().is_empty(),
        "wizard logs: {:?}",
        rt.state.surface.script().log()
    );
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Direction A — Fluent Workbench")),
        "custom TSX widget from @hobel/widgets must render"
    );
}
