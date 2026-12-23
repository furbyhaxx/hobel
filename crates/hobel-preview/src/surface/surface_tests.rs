//! A host app with two surfaces of one bundle (390 × 844 phone, 1440 × 900 desktop) beside a
//! host text field, driven through rendered input.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use hobel::test::TestApp;
use hobel::{Cx, El, ElementInfo, Key, Mods, TextEdit, el, oklch, row, text_input};

use crate::{BundlePayload, HostReply, PreviewHost, PreviewSurface, SurfaceError, Viewport};

const SCREEN: &str = r#"
const preview = require("@hobel/preview");
export default {
  render() {
    return (
      <col pad={16} gap={8}>
        <button key="ping" label="Ping" onPress={() => preview.notify("ping")} />
        <textInput key="name" label="Name" onChange={() => {
          const v = preview.fieldValue("name");
          if (v.endsWith("!")) preview.setFieldValue("name", v.toUpperCase());
        }} />
        <text key="heading">Version 1</text>
      </col>
    );
  },
};
"#;

#[derive(Default)]
struct Notes(RefCell<Vec<String>>);

impl PreviewHost for Notes {
    fn submit(&self, _payload: serde_json::Value, reply: HostReply) {
        reply.ok(None);
    }
    fn draft(&self, _payload: serde_json::Value, reply: HostReply) {
        reply.ok(None);
    }
    fn notify(&self, message: &str) {
        self.0.borrow_mut().push(message.to_owned());
    }
    fn state(&self) -> Option<String> {
        None
    }
}

struct Host {
    phone: PreviewSurface<Host>,
    desktop: PreviewSurface<Host>,
    note: TextEdit,
    overlay: bool,
    overlay_presses: u32,
}

fn bundle(source: &str) -> BundlePayload {
    BundlePayload {
        rev: 1,
        entry: Some("init.tsx".to_owned()),
        files: BTreeMap::from([("init.tsx".to_owned(), source.to_owned())]),
        ..BundlePayload::default()
    }
}

fn view(s: &Host, cx: &mut Cx<Host>) -> El {
    let body = row()
        .key("host")
        .child(s.phone.view(cx))
        .child(s.desktop.view(cx))
        .child(
            text_input(&s.note, hobel::tok::type_::BODY)
                .key("host-note")
                .w(160.0)
                .on_edit(|s: &mut Host| &mut s.note),
        );
    let overlay = s.overlay.then(|| {
        el().key("host-overlay")
            .absolute(0.0, 0.0)
            .size(390.0, 400.0)
            .fill(oklch(0.3, 0.0, 0.0))
            .on_press(|s: &mut Host| s.overlay_presses += 1)
    });
    hobel_kit::root(body, overlay)
}

fn host_app(notes: &Rc<Notes>) -> TestApp<Host> {
    let options = || crate::SurfaceOptions::new().host(Rc::clone(notes) as Rc<dyn PreviewHost>);
    let host = Host {
        phone: PreviewSurface::with_options(bundle(SCREEN), None, Viewport::phone(), options()),
        desktop: PreviewSurface::with_options(bundle(SCREEN), None, Viewport::desktop(), options()),
        note: TextEdit::default(),
        overlay: false,
        overlay_presses: 0,
    };
    let mut app = TestApp::new((2000.0, 900.0), host, view);
    app.runtime_mut().poll = Some(|s: &mut Host, now: f64, tx: &mut hobel::Tx| {
        let a = s.phone.poll(now, tx);
        s.desktop.poll(now, tx) | a
    });
    app.settle();
    app
}

/// Whether `path` runs through `surface`. Keys come from a process-wide counter, so
/// `preview-surface-1` must not match `preview-surface-12` of a test running alongside.
fn within(path: &str, surface: &PreviewSurface<Host>) -> bool {
    path.split('/').any(|segment| segment == surface.key())
}

/// The element with leaf key `key` rendered inside `surface`.
fn inside(app: &TestApp<Host>, surface: &PreviewSurface<Host>, key: &str) -> ElementInfo {
    app.elements()
        .into_iter()
        .find(|e| !e.exiting && within(&e.path, surface) && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("{key} not found in {}", surface.key()))
}

/// The focusable text box inside `surface`.
fn name_box(app: &TestApp<Host>, surface: &PreviewSurface<Host>) -> ElementInfo {
    app.elements()
        .into_iter()
        .find(|e| !e.exiting && within(&e.path, surface) && e.role == "textbox" && e.focusable)
        .unwrap_or_else(|| panic!("no text box in {}", surface.key()))
}

fn tap(app: &mut TestApp<Host>, e: &ElementInfo) {
    let [x, y, w, h] = e.rect;
    app.tap_point(x + w / 2.0, y + h / 2.0);
}

fn focused_path(app: &TestApp<Host>) -> Option<String> {
    app.elements()
        .into_iter()
        .find(|e| e.focused)
        .map(|e| e.path)
}

const TOKENS: &str = r##"{
  "light": {"color": {"$type":"color","accent":{"$value":"{brand.main}"}}},
  "dark": {"color": {"accent":{"$type":"color","$value":{"colorSpace":"srgb","components":[0,1,0]}}}},
  "brand": {"main":{"$type":"color","$value":"#ff0000"}},
  "copy": {"tip":{"$type":"string","$value":"Ready"}},
  "radius": {"md":{"$type":"dimension","$value":{"value":8,"unit":"px"}}},
  "spacing": {"md":{"$type":"dimension","$value":"1rem"}},
  "font": {"family":{"ui":{"$type":"fontFamily","$value":"mono"}}},
  "type": {"size":{"ui":{"$type":"dimension","$value":17}}}
}"##;

fn themed(tokens: &str) -> BundlePayload {
    let mut payload = bundle(
        r#"
        const preview = require("@hobel/preview");
        export default { render() { return <col>
            <card key="card" title="Header"/>
            <button key="action" label="Go" variant="primary"/>
            <text key="tip" color="accent">{preview.token("copy.tip")}</text>
        </col>; } };
    "#,
    );
    payload.files.insert("tokens.json".into(), tokens.into());
    payload
}

#[test]
fn one_reload_restyles_presented_widgets_and_script_tokens() {
    let mut app = host_app(&Rc::default());
    let surface = app.state().desktop.clone();
    let check = |app: &TestApp<Host>, hex: &str| {
        let color = hobel::color::hex(hex).expect("test colour");
        assert_eq!(inside(app, &surface, "action").fill, color);
        assert_eq!(inside(app, &surface, "rule").fill, color);
        let tip = inside(app, &surface, "tip");
        assert_eq!(tip.text.as_deref(), Some("Ready"));
        assert_eq!(tip.text_color, Some(color));
    };
    surface.apply_bundle(themed(TOKENS)).expect("load tokens");
    app.settle();
    check(&app, "#ff0000");
    let theme = surface.resolved_theme(false);
    assert_eq!(theme.kit.ty.ui_medium.family, hobel::Family::Mono);
    assert_eq!(theme.kit.ty.ui_medium.size, 17.0);
    assert_eq!(theme.kit.radius.md, 8.0);
    assert_eq!(
        theme
            .kit
            .metrics
            .button
            .expect("button override")
            .regular
            .padding_x,
        16.0
    );
    surface
        .apply_bundle(themed(&TOKENS.replace("#ff0000", "#0000ff")))
        .expect("reload brand");
    app.settle();
    check(&app, "#0000ff");
    surface.set_viewport(Viewport::desktop().dark(true));
    app.settle();
    check(&app, "#00ff00");
}

#[test]
fn invalid_tokens_report_the_location_and_preserve_the_previous_theme() {
    let mut app = host_app(&Rc::default());
    let surface = app.state().desktop.clone();
    surface
        .apply_bundle(themed(TOKENS))
        .expect("load valid theme");
    app.settle();
    for (raw, key, reason) in [
        (r#""a":{"$value":"{b}"},"b":{"$value":"{a}"}"#, "a", "cycle"),
        (r#""a":{"$value":"{missing}"}"#, "a", "unknown alias"),
        (
            r#""color":{"accent":{"$type":"number","$value":4}}"#,
            "color.accent",
            "expected color",
        ),
    ] {
        let bad = themed(&format!("{{\n\n{raw}\n}}"));
        let err = surface.apply_bundle(bad).expect_err("invalid token");
        assert!(
            matches!(&err, SurfaceError::Tokens { line: 3, key: k, reason: r } if k == key && r.contains(reason)),
            "{err}"
        );
        app.settle();
        assert_eq!(
            inside(&app, &surface, "action").fill,
            hobel::color::hex("#ff0000").expect("red")
        );
    }
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn press_queries_a_precompiled_screen_in_local_points() {
    struct Probe {
        screen: PreviewSurface<Probe>,
        hit: Option<crate::Picked>,
    }
    let module = "views/page.tsx";
    let code = "export default {render() {return <col key=\"page\">\n  <box key=\"target\" w={60} h={40}/></col>}}";
    let bytes = hobel_script::precompile_module(module, code).expect("compile screen");
    let sources = crate::Sources::new().with_psbc(module, bytes).entry(module);
    let screen = PreviewSurface::from_sources(
        sources,
        Viewport::new(200.0, 100.0),
        crate::SurfaceOptions::new(),
    );
    let mut app = TestApp::new((300.0, 100.0), Probe { screen, hit: None }, |s, cx| {
        row()
            .child(
                el().key("inspect")
                    .size(80.0, 60.0)
                    .on_press_tx(|s: &mut Probe, tx| {
                        s.screen.pick_in(tx, [20.0, 10.0], |s, hit, _| s.hit = hit);
                    }),
            )
            .child(s.screen.view(cx).scale(0.5))
    });
    app.settle();
    app.tap_key("inspect");
    let hit = app.state().hit.as_ref().expect("handler picked target");
    assert_eq!(hit.key_path, ["page", "target"]);
    assert_eq!(hit.rect, [0.0, 0.0, 60.0, 40.0]);
    let source = hit.source.as_ref().expect("bytecode source");
    assert_eq!(
        (source.file.as_str(), source.line, source.column),
        (module, 2, 3)
    );
}

#[test]
fn pick_follows_the_presented_button_across_reload() {
    let mut app = host_app(&Rc::default());
    let surface = app.state().desktop.clone();
    let pick = |app: &TestApp<Host>| {
        let [x, y, w, h] = inside(app, &surface, "ping").rect;
        let [left, top, ..] = inside(app, &surface, surface.key()).rect;
        let point = [x + w / 2.0 - left, y + h / 2.0 - top];
        let hit = surface
            .pick(crate::PickPoint::new(app.runtime(), point))
            .expect("button hit");
        assert_eq!(hit.tag, "button");
        assert_eq!(hit.rect, [x - left, y - top, w, h]);
        assert_eq!(hit.key_path.last().expect("button path"), "ping");
        hit
    };
    let first = pick(&app);
    let source = first.source.expect("authored button");
    assert_eq!(source.file, "init.tsx");
    assert_eq!((source.line, source.column), (7, 9));
    let blank = surface
        .pick(crate::PickPoint::new(app.runtime(), [30.0, 800.0]))
        .expect("surface hit");
    assert_eq!(blank.tag, "container");
    assert_eq!(blank.source, None);
    assert!(
        surface
            .pick(crate::PickPoint::new(app.runtime(), [-1.0, 2.0]))
            .is_none()
    );
    surface
        .apply_bundle(bundle(&format!("\n\n{SCREEN}")))
        .expect("reload screen");
    app.settle();
    let moved = pick(&app);
    assert_eq!(first.key_path, moved.key_path);
    assert_eq!(moved.source.expect("moved button").line, 9);
}

#[test]
fn surfaces_of_one_bundle_render_at_their_viewports() {
    let app = host_app(&Rc::default());
    let s = app.state();
    let phone = inside(&app, &s.phone, s.phone.key());
    let desktop = inside(&app, &s.desktop, s.desktop.key());
    assert_eq!([phone.rect[2], phone.rect[3]], [390.0, 844.0]);
    assert_eq!([desktop.rect[2], desktop.rect[3]], [1440.0, 900.0]);
    assert!(
        inside(&app, &s.phone, "ping").rect[1] >= Viewport::phone().safe_area[0],
        "phone content starts below the status bar inset"
    );
}

#[test]
fn typing_in_one_surface_leaves_the_other_unchanged() {
    let mut app = host_app(&Rc::default());
    let field = name_box(&app, &app.state().phone);
    tap(&mut app, &field);
    app.type_text("ada");
    let s = app.state();
    assert_eq!(s.phone.store().text("name"), "ada");
    assert_eq!(s.desktop.store().text("name"), "");
    assert_eq!(name_box(&app, &s.desktop).text.unwrap_or_default(), "");
}

#[test]
fn change_handler_reads_and_rewrites_the_field_it_listens_to() {
    let mut app = host_app(&Rc::default());
    let field = name_box(&app, &app.state().desktop);
    tap(&mut app, &field);
    app.type_text("hey!");
    app.settle();
    assert_eq!(app.state().desktop.store().text("name"), "HEY!");
    assert_eq!(
        name_box(&app, &app.state().desktop).text.as_deref(),
        Some("HEY!")
    );
}

#[test]
fn tab_moves_focus_through_both_surfaces_and_back_to_the_host() {
    let mut app = host_app(&Rc::default());
    let note = app.key("host-note");
    tap(&mut app, &note);
    let mut visited = Vec::new();
    for _ in 0..12 {
        app.press_key(Key::Tab);
        let Some(path) = focused_path(&app) else {
            continue;
        };
        let owner = if within(&path, &app.state().phone) {
            "phone"
        } else if within(&path, &app.state().desktop) {
            "desktop"
        } else {
            "host"
        };
        if visited.last() != Some(&owner) {
            visited.push(owner);
        }
    }
    let first_phone = visited
        .iter()
        .position(|&o| o == "phone")
        .expect("Tab reaches the phone surface");
    let after = &visited[first_phone..];
    assert!(
        after.contains(&"desktop"),
        "Tab goes on into the desktop surface: {visited:?}"
    );
    assert!(
        after.contains(&"host"),
        "Tab comes back to the host field: {visited:?}"
    );

    app.press_key_with_mods(
        Key::Tab,
        Mods {
            shift: true,
            ..Mods::default()
        },
    );
    assert!(
        focused_path(&app).is_some(),
        "Shift+Tab keeps focus inside the app"
    );
}

#[test]
fn a_host_overlay_above_a_surface_takes_the_click() {
    let notes = Rc::new(Notes::default());
    let mut app = host_app(&notes);
    let ping = inside(&app, &app.state().phone, "ping");
    tap(&mut app, &ping);
    app.settle();
    assert_eq!(
        notes.0.borrow().as_slice(),
        ["ping"],
        "without the overlay the surface takes it"
    );

    app.runtime_mut().update(|s, _| s.overlay = true);
    app.settle();
    tap(&mut app, &ping);
    app.settle();
    assert_eq!(app.state().overlay_presses, 1);
    assert_eq!(
        notes.0.borrow().len(),
        1,
        "the surface underneath gets nothing"
    );
}

#[test]
fn apply_bundle_keeps_typed_text() {
    let mut app = host_app(&Rc::default());
    let field = name_box(&app, &app.state().phone);
    tap(&mut app, &field);
    app.type_text("kept");
    let phone = app.state().phone.clone();
    phone
        .apply_bundle(bundle(&SCREEN.replace("Version 1", "Version 2")))
        .expect("reload");
    app.settle();
    assert_eq!(
        inside(&app, &phone, "heading").text.as_deref(),
        Some("Version 2")
    );
    assert_eq!(name_box(&app, &phone).text.as_deref(), Some("kept"));
}

#[test]
fn a_bundle_of_another_format_shows_the_error() {
    let mut app = host_app(&Rc::default());
    let phone = app.state().phone.clone();
    let err = phone
        .apply_bundle(BundlePayload {
            format: 2,
            ..bundle(SCREEN)
        })
        .expect_err("format 2 is refused");
    assert_eq!(
        err,
        SurfaceError::Format {
            found: 2,
            expected: crate::BUNDLE_FORMAT
        }
    );
    app.settle();
    let banner = inside(&app, &phone, "error-banner");
    assert!(app.elements().iter().any(|e| {
        e.path.starts_with(&banner.path)
            && e.text
                .as_deref()
                .is_some_and(|t| t.contains("bundle format 2 is not supported"))
    }));

    let fresh: PreviewSurface<Host> = PreviewSurface::new(
        BundlePayload {
            format: 7,
            ..bundle(SCREEN)
        },
        None,
        Viewport::phone(),
    );
    assert_eq!(
        fresh.error(),
        Some(SurfaceError::Format {
            found: 7,
            expected: crate::BUNDLE_FORMAT
        })
    );
}

#[test]
fn scripts_cannot_require_other_host_modules() {
    for module in ["fs", "node:fs", "child_process", "@hobel/fs"] {
        let source = format!(
            "const m = require({module:?});\nexport default {{ render() {{ return <text>loaded</text>; }} }};"
        );
        let surface: PreviewSurface<Host> =
            PreviewSurface::new(bundle(&source), None, Viewport::phone());
        let err = surface.error().expect("require fails");
        assert!(
            err.to_string().contains("module not found"),
            "require({module:?}) gave {err}"
        );
    }
}
