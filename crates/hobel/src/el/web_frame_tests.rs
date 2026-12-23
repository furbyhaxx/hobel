use std::sync::Arc;

use hobel_motion::NodeId;

use super::{
    WebFrameDraw, WebFramePermission, WebFrameSandbox, WebFrameState, to_json, web_frame_supported,
};

#[test]
fn native_builds_report_web_frames_unsupported() {
    assert_eq!(web_frame_supported(), cfg!(target_arch = "wasm32"));
    #[cfg(not(target_arch = "wasm32"))]
    assert!(!web_frame_supported());
}

#[test]
fn the_default_sandbox_runs_scripts_and_forms_in_an_opaque_origin_only() {
    assert_eq!(WebFrameSandbox::default(), WebFrameSandbox::STRICT);
    assert_eq!(
        WebFrameSandbox::STRICT.attribute(),
        "allow-scripts allow-forms"
    );
    assert!(!WebFrameSandbox::STRICT.allows(WebFramePermission::SameOrigin));
    assert!(!WebFrameSandbox::STRICT.allows(WebFramePermission::TopNavigationByUserActivation));
    assert_eq!(WebFrameSandbox::LOCKED.attribute(), "");
    let custom = WebFrameSandbox::STRICT
        .deny(WebFramePermission::Forms)
        .allow(WebFramePermission::Popups);
    assert_eq!(custom.attribute(), "allow-scripts allow-popups");
}

fn draw(state: WebFrameState, clip: Option<[f32; 4]>, clip_radii: [f32; 4]) -> WebFrameDraw {
    WebFrameDraw {
        id: NodeId(7),
        url: Arc::from("https://preview.example.com/p/a.html"),
        sandbox: WebFrameSandbox::STRICT,
        title: Some(Arc::from("Home")),
        state,
        rect: [10.0, 20.0, 100.0, 50.0],
        radii: [0.0; 4],
        clip,
        clip_radii,
        opacity: 1.0,
        transform: None,
    }
}

#[test]
fn bridge_json_carries_sandbox_state_and_clip_path_in_the_frames_own_box() {
    let shown = to_json(&[draw(WebFrameState::Shown, None, [0.0; 4])]);
    assert_eq!(
        shown,
        r#"[{"id":"7","r":[10.0,20.0,100.0,50.0],"sb":"allow-scripts allow-forms","t":"Home","u":"https://preview.example.com/p/a.html"}]"#,
    );

    let cut = to_json(&[draw(
        WebFrameState::Covered,
        Some([10.0, 30.0, 100.0, 40.0]),
        [0.0; 4],
    )]);
    assert!(cut.contains(r#""cp":"inset(10px 0px 0px 0px)""#), "{cut}");
    assert!(cut.contains(r#""s":"covered""#), "{cut}");

    let inert = to_json(&[draw(WebFrameState::Inert, None, [0.0; 4])]);
    assert!(inert.contains(r#""s":"inert""#), "{inert}");

    // A rounded card cutting the frame's foot rounds the corners whose clip edges lie on or
    // inside the frame's box; a card wider than the frame leaves the frame's corners square.
    let rounded = to_json(&[draw(
        WebFrameState::Shown,
        Some([10.0, 20.0, 100.0, 40.0]),
        [8.0; 4],
    )]);
    assert!(
        rounded.contains(r#""cp":"inset(0px 0px 10px 0px round 8px 8px 8px 8px)""#),
        "{rounded}"
    );
    let wider = to_json(&[draw(
        WebFrameState::Shown,
        Some([0.0, 20.0, 120.0, 40.0]),
        [8.0; 4],
    )]);
    assert!(
        wider.contains(r#""cp":"inset(0px 0px 10px 0px)""#),
        "{wider}"
    );
}
