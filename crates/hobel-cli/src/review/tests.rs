use serde_json::{Value, json};

use super::report::Report;
use super::{View, capture, lints, source};

fn matrix(frames: &[(&'static str, &'static str, Value)]) -> Report {
    let mut report = Report::default();
    let mut summaries = Vec::new();
    let mut views = Vec::new();
    for (device, theme, frame) in frames {
        let view = View {
            device,
            theme,
            scene: "test",
        };
        let tree = serde_json::from_value(frame.clone()).unwrap();
        summaries.push(lints::inspect(view, &tree, &mut report));
        views.push(view);
    }
    lints::compare(&views, &summaries, &mut report);
    report
}

fn phone(elements: Value) -> Report {
    matrix(&[(
        "phone",
        "light",
        json!({"viewport":[390,844], "safeArea":[47,0,34,0], "elements":elements}),
    )])
}

fn desktop(elements: Value) -> Report {
    matrix(&[(
        "desktop",
        "light",
        json!({"viewport":[1280,800], "elements":elements}),
    )])
}

#[test]
fn scene_discovery_defaults_filtering_and_traversal() {
    assert_eq!(capture::select(&[], &[]).unwrap(), ["default"]);
    let names = ["inbox".into(), "settings".into()];
    assert_eq!(
        capture::select(&names, &[]).unwrap(),
        ["default", "inbox", "settings"]
    );
    assert_eq!(capture::select(&names, &names[1..]).unwrap(), ["settings"]);
    assert!(capture::select(&names, &["unknown".into()]).is_err());
    assert!(capture::select(&["../escape".into()], &[]).is_err());
}

#[test]
fn scroll_axes_and_visible_text_determine_overflow_and_safe_area() {
    let mut nodes = json!([
        {"path":"root", "rect":[0,0,390,844]},
        {"path":"overflow", "parent":0, "text":"Titles", "rect":[375,15,110,26], "visible":[375,15,15,26]}
    ]);
    let report = phone(nodes.clone());
    assert_eq!(report.count("off-screen"), 1);
    assert_eq!(report.count("system-bar"), 1);
    nodes[0]["accessibility"] = json!({"role":"scroll-view", "actions":["scroll-down"]});
    let vertical = phone(nodes.clone());
    assert_eq!(vertical.count("off-screen"), 1);
    assert_eq!(vertical.count("system-bar"), 0);
    nodes[0]["accessibility"]["actions"] = json!(["scroll-right"]);
    assert_eq!(phone(nodes.clone()).count("off-screen"), 0);
    nodes[0]["accessibility"] = json!({});
    nodes[1]["visible"] = json!([390, 15, 0, 26]);
    assert_eq!(phone(nodes).count("off-screen"), 0);
}

#[test]
fn overlapping_siblings_but_not_ancestors_layers_or_line_box_edges() {
    let mut nodes = json!([
        {"path":"a", "text":"Title", "rect":[20,60,140,22]},
        {"path":"b", "text":"Details", "rect":[30,70,120,22]}
    ]);
    assert_eq!(phone(nodes.clone()).count("text-overlap"), 1);
    nodes[1]["parent"] = json!(0);
    assert_eq!(phone(nodes.clone()).count("text-overlap"), 0);
    nodes[1]["parent"] = Value::Null;
    nodes[1]["box"] = json!({"position":"Absolute"});
    assert_eq!(phone(nodes.clone()).count("text-overlap"), 0);
    nodes[1]["box"] = json!({});
    nodes[1]["rect"] = json!([20, 81, 140, 22]);
    assert_eq!(phone(nodes).count("text-overlap"), 0);
}

#[test]
fn button_symbols_are_not_confused_with_words_or_variables() {
    let mut nodes = json!([
        {"path":"control", "role":"button", "rect":[0,50,44,44]},
        {"path":"caption", "parent":0, "rect":[0,50,32,22], "text":"x"}
    ]);
    assert_eq!(phone(nodes.clone()).count("glyph-icon"), 1);
    nodes[0]["role"] = json!("group");
    for (text, expected) in [("x", 0), ("+ Add", 0), ("⚙", 1), (">_", 1), ("←", 1)] {
        nodes[1]["text"] = json!(text);
        assert_eq!(phone(nodes.clone()).count("glyph-icon"), expected, "{text}");
    }
}

#[test]
fn contrast_composites_translucent_fills_and_respects_weight_and_unknown_backdrops() {
    let mut nodes = json!([
        {"path":"page", "rect":[0,0,390,844], "fill":"#fff"},
        {"path":"panel", "parent":0, "rect":[0,80,200,60], "fill":"#00000020"},
        {"path":"label", "parent":1, "rect":[0,80,140,22], "text":"Title", "color":"#7c7c7c", "textStyle":{"size":19}}
    ]);
    assert_eq!(phone(nodes.clone()).count("low-contrast"), 1);
    nodes[2]["textStyle"]["weight"] = json!(700);
    assert_eq!(phone(nodes.clone()).count("low-contrast"), 0);
    nodes[2]["color"] = json!("#eeeeee");
    assert_eq!(phone(nodes.clone()).count("low-contrast"), 1);
    nodes[1]["opacity"] = json!(0.5);
    assert_eq!(phone(nodes.clone()).count("low-contrast"), 0);
    nodes[1]["opacity"] = json!(1);
    nodes[1]["gradient"] = json!(true);
    assert_eq!(phone(nodes).count("low-contrast"), 0);
}

#[test]
fn contrast_blends_translucent_fills_as_windows_paint_them() {
    // Painted, this chip is (71, 205, 149) on (23, 54, 40), which is 6.5:1.
    let nodes = json!([
        {"path":"page", "rect":[0,0,390,844], "fill":"#0b100d"},
        {"path":"chip", "parent":0, "rect":[0,80,69,44], "fill":"#47cd9533"},
        {"path":"label", "parent":1, "rect":[0,80,40,22], "text":"All", "color":"#47cd95", "textStyle":{"size":14}}
    ]);
    assert_eq!(phone(nodes).count("low-contrast"), 0);
}

#[test]
fn access_uses_hit_bounds_not_visual_box_and_ignores_offscreen_children() {
    let mut frame = json!({"viewport":[390,844], "elements":[{"path":"button", "role":"button", "rect":[10,55,20,20]}],
        "accessibility":{"role":"window", "children":[{"role":"button", "bounds":[10,55,44,43], "actions":["click"]}]}});
    let report = matrix(&[("tablet", "light", frame.clone())]);
    assert_eq!(report.count("unlabelled"), 1);
    assert_eq!(report.count("touch-target"), 1);
    assert_eq!(
        matrix(&[("desktop", "light", frame.clone())]).count("touch-target"),
        0
    );
    frame["accessibility"]["children"][0]["name"] = json!("Close");
    frame["accessibility"]["children"][0]["bounds"] = json!([0, 44, 44, 44]);
    let report = matrix(&[("phone", "light", frame.clone())]);
    assert_eq!(report.count("touch-target") + report.count("unlabelled"), 0);
    frame["accessibility"]["children"][0]["bounds"] = json!([0, 860, 20, 20]);
    assert_eq!(
        matrix(&[("phone", "light", frame)]).count("touch-target"),
        0
    );
}

#[test]
fn ellipsized_headings_and_phone_labels_are_distinct_and_legacy_trees_skip() {
    let mut nodes = json!([{"path":"title", "rect":[16,80,96,24], "text":"Long title", "textStyle":{"size":17}}]);
    assert_eq!(phone(nodes.clone()).count("heading-truncated"), 0);
    nodes[0]["truncated"] = json!(true);
    let report = phone(nodes.clone());
    assert_eq!(report.count("heading-truncated"), 1);
    assert_eq!(report.count("truncated-text"), 0);
    nodes[0]["textStyle"]["size"] = json!(16);
    assert_eq!(phone(nodes.clone()).count("truncated-text"), 1);
    assert_eq!(desktop(nodes.clone()).count("truncated-text"), 0);
    nodes[0]["truncated"] = json!(false);
    nodes[0]["textStyle"]["size"] = json!(22);
    nodes[0]["rect"] = json!([20, 60, 0, 28]);
    assert_eq!(desktop(nodes).count("heading-truncated"), 1);
}

#[test]
fn distinct_font_sizes_and_tiny_thresholds_are_device_specific() {
    let mut labels: Vec<_> = (11..19).map(|size| json!({"path":size.to_string(),"rect":[12,size*28,100,22],"text":"Row", "textStyle":{"size":size}})).collect();
    let report = phone(json!(labels));
    assert_eq!(report.count("tiny-text"), 1);
    assert_eq!(report.count("type-soup"), 1);
    labels.pop();
    let report = desktop(json!(labels));
    assert_eq!(report.count("tiny-text") + report.count("type-soup"), 0);
}

#[test]
fn repeated_primary_controls_and_desktop_stretch_have_limits() {
    let mut nodes: Vec<_> = (0..3).map(|n| json!({"path":n.to_string(), "rect":[40,80+n*64,421,44], "role":"button", "fill":"#007aff"})).collect();
    let report = desktop(json!(nodes));
    assert_eq!(report.count("many-primary"), 1);
    assert_eq!(report.count("stretched-control"), 3);
    nodes[2]["fill"] = json!("#aaaaaa");
    for el in &mut nodes {
        el["rect"][2] = json!(420);
    }
    let report = desktop(json!(nodes));
    assert_eq!(
        report.count("many-primary") + report.count("stretched-control"),
        0
    );
}

#[test]
fn wrapped_paragraphs_and_empty_states() {
    let mut nodes = json!([{"path":"intro", "rect":[20,30,1000,44], "text":"word ".repeat(43), "textStyle":{"size":15,"lineHeight":22}}]);
    let report = desktop(nodes.clone());
    assert_eq!(report.count("long-lines"), 1);
    assert_eq!(report.count("empty-desktop"), 1);
    nodes[0]["key"] = json!("empty-state");
    nodes[0]["rect"] = json!([20, 30, 480, 110]);
    let report = desktop(nodes);
    assert_eq!(
        report.count("long-lines") + report.count("empty-desktop"),
        0
    );
}

#[test]
fn theme_pairs_and_full_width_columns_require_a_matching_peer() {
    let make = |width: i32, fill: &str, button_width: i32| {
        let mut nodes = vec![json!({"path":"root", "rect":[0,0,width,800], "fill":fill})];
        nodes.extend((0..3).map(|i| json!({"path":i.to_string(), "role":"button", "rect":[10,100+i*60,button_width,44]})));
        json!({"viewport":[width,800], "elements":nodes})
    };
    let wide = make(1280, "#fff", 1200);
    let report = matrix(&[
        ("desktop", "light", wide.clone()),
        ("desktop", "dark", wide),
        ("phone", "light", make(390, "#fff", 370)),
    ]);
    assert_eq!(report.count("theme-ignored"), 1);
    assert_eq!(report.count("phone-layout-on-desktop"), 1);
    let report = matrix(&[
        ("desktop", "light", make(1280, "#fff", 350)),
        ("desktop", "dark", make(1280, "#111", 350)),
        ("phone", "light", make(390, "#fff", 370)),
    ]);
    assert_eq!(
        report.count("theme-ignored") + report.count("phone-layout-on-desktop"),
        0
    );
}

#[test]
fn color_scan_ignores_comments_strings_and_non_color_literals() {
    assert_eq!(
        source::literal_count(
            r##"fn view() {
        let _ = Color::hex("#fff"); let _ = Color::rgb8(0, 0, 1);
        let _ = oklcha(0.1, 0.2, 110., 0.4); let _ = hex(0x12_34_56);
        let _ = button.fill(0x112233);
    }"##
        ),
        5
    );
    assert_eq!(
        source::literal_count(
            r#"fn view() {
        // Color::rgb8(0, 0, 0)
        let _ = "hex(0x123456)"; let _ = id(0xabcdef); let _ = Color::rgb(r,g,b);
    }"#
        ),
        0
    );
}

#[test]
fn legacy_scroll_actions_suppress_carousel_overflow_without_hiding_a_real_overflow() {
    let frame = json!({"viewport":[390,844], "elements":[
        {"path":"carousel","key":"shelf","rect":[10,50,370,90],"clips":true},
        {"path":"carousel/title","parent":0,"rect":[360,50,110,24],"visible":[360,50,20,24],"text":"Book title"},
        {"path":"outside","rect":[300,200,110,24],"text":"Outside"}
    ],"accessibility":{"role":"window","children":[{"key":"shelf","role":"scroll-view","actions":["scroll-left","scroll-right"]}]}});
    assert_eq!(matrix(&[("phone", "light", frame)]).count("off-screen"), 1);
}

#[test]
fn regenerated_ids_match_across_themes_without_merging_unrelated_text() {
    let make = |path: &str| {
        json!({"viewport":[390,844], "elements":[
            {"path":path,"rect":[16,60,32,20],"text":"⚙"}
        ]})
    };
    let a = make("row/0781f073-3912-44fa-8a41-b13aa84181c0/settings");
    let b = make("row/95a62107-db0c-4cda-9cdd-805aacb882ad/settings");
    assert_eq!(
        matrix(&[("phone", "dark", a), ("phone", "light", b)]).count("glyph-icon"),
        1
    );
}

#[test]
fn active_dialog_inside_an_inert_root_is_reviewed_instead_of_the_covered_page() {
    let report = desktop(json!([
        {"path":"root", "rect":[0,0,1280,800], "inert":true},
        {"path":"root/covered", "parent":0, "text":"★", "rect":[20,20,32,32], "inert":true},
        {"path":"root/dialog", "parent":0, "role":"dialog", "rect":[300,200,440,300]},
        {"path":"root/dialog/close", "parent":2, "role":"button", "text":"×", "rect":[680,220,30,30]}
    ]));
    assert_eq!(report.count("glyph-icon"), 1);
    assert_eq!(report.count("empty-desktop"), 0);
}

#[test]
fn transparent_and_multi_label_list_rows_are_not_stretched_buttons() {
    let report = desktop(json!([
        {"path":"row", "rect":[16,60,1080,28], "role":"button", "fill":"#00000000", "accessibility":{"name":"Directory"}},
        {"path":"chapter", "rect":[16,160,1080,54], "role":"button", "fill":"#102030"},
        {"path":"chapter/title", "parent":1, "rect":[32,176,840,22], "text":"The Last Ferry"},
        {"path":"chapter/time", "parent":1, "rect":[952,176,80,22], "text":"47:52"},
        {"path":"action", "rect":[16,100,1080,48], "role":"button", "fill":"#1263ed", "label":"Add"}
    ]));
    assert_eq!(report.count("stretched-control"), 1);
}
