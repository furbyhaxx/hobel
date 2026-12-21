use super::probe::Probe;
use super::protocol::{Request, Response};
use serde_json::json;

#[test]
fn requests_round_trip_and_reject_invalid_messages() {
    let requests = [
        Request::PreviewFill(Some(("target".into(), "#ff0033".into()))),
        Request::PreviewFill(None),
        Request::Flash {layout:true,repaint:false},
        Request::Snapshot,
        Request::PickAt { x: 12.0, y: 3.0 },
        Request::Highlight {
            key: Some("a".into()),
        },
        Request::Hover { key: None },
        Request::SetMotionScale { scale: 0.5 },
        Request::RecordFrames {
            enabled: true,
            max_frames: 20,
        },
        Request::RecordGestures { enabled: true },
        Request::GetFrame { index: 3 },
    ];
    for request in requests {
        assert_eq!(Request::parse(&request.json()).unwrap(), request);
    }
    assert!(Request::parse(&json!({"version": 2, "type": "Snapshot"})).is_err());
    assert!(Request::parse(&json!({"version": 1, "type": "SetMotionScale", "scale": -1})).is_err());
    let responses = [
        Response::Ack,
        Response::Error("bad request".into()),
        Response::TreeSnapshot(json!({"elements": []})),
        Response::PickedNode(None),
        Response::PickedNode(Some(json!({"key": "a"}))),
        Response::FrameRecord(json!({"frame": 1})),
    ];
    for response in responses {
        assert_eq!(Response::parse(&response.clone().json()).unwrap(), response);
    }
}

#[test]
fn capture_and_input_validate_the_wire_contract() {
    assert_eq!(
        Request::parse(&json!({"version": 1, "type": "RecordBurst", "enabled": true})).unwrap(),
        Request::RecordBurst { enabled: true, max_frames: 24, crop: None }
    );
    assert_eq!(
        Request::parse(&json!({"version": 1, "type": "GetBurstStrip"})).unwrap(),
        Request::GetBurstStrip { cols: 4, gap: 4 }
    );
    for value in [
        json!({"type":"PreviewFill","path":"target","fill":"#é1"}),
        json!({"type":"PreviewFill","fill":"#fff"}),
        json!({"type":"Flash","layout":1,"repaint":true}),
        json!({"type": "RecordGestures", "enabled": 1}),
        json!({"type": "Screenshot", "crop": [0, 0, 10, 0]}),
        json!({"type": "Screenshot", "crop": [1e40, 0, 10, 10]}),
        json!({"type": "RecordBurst", "enabled": true, "max_frames": 61}),
        json!({"type": "GetBurstStrip", "cols": 0}),
        json!({"type": "GetBurstStrip", "gap": 65}),
        json!({"type": "Query", "selector": {"include_hidden": true}}),
        json!({"type": "Input", "action": "tap", "target": {"selector": {"key": "field"}, "x": 8, "y": 3}}),
        json!({"type": "Input", "action": "pointer", "phase": "move", "x": 1e40, "y": 3}),
        json!({"type": "Input", "action": "key", "name": "Not A Key"}),
        json!({"type": "InvokeAction", "action": "set_value", "selector": {"key": "field"}}),
    ] {
        let mut value = value;
        value["version"] = 1.into();
        assert!(Request::parse(&value).is_err(), "{value}");
    }
}

fn request<S: 'static>(
    runtime: &mut crate::Runtime<S>,
    mut wire: serde_json::Value,
    redraw: bool,
) -> std::sync::mpsc::Receiver<Response> {
    wire["version"] = 1.into();
    let (reply, rx) = std::sync::mpsc::channel();
    let (rt, mut app) = runtime.split_mut();
    assert_eq!(rt.inspect_message(&mut app, super::Message::Query(7, Request::parse(&wire).unwrap(), reply)), redraw);
    rx
}

#[test]
fn inspector_drives_focused_edits_and_reports_ambiguity() {
    #[derive(Default)]
    struct Form {
        edit: crate::TextEdit,
        submits: usize,
    }
    fn view(form: &Form, _: &mut crate::Cx<Form>) -> crate::El {
        crate::col()
            .size(200.0, 120.0)
            .child(crate::text_input(&form.edit, crate::TextStyle::new(14.0, 400.0))
                .key("field").label("Name").role("textbox").size(180.0, 40.0).single_line()
                .on_edit(|form: &mut Form| &mut form.edit))
            .child(crate::el().key("submit").label("Submit").role("button").size(80.0, 40.0)
                .on_press(|form: &mut Form| form.submits += 1))
            .child(crate::el().key("other").role("button").size(80.0, 40.0))
    }
    let mut rt = crate::Runtime::new(Form::default(), view, (200.0, 120.0), crate::Env::new(true, 1.0));
    rt.set_live_visible(true);
    rt.window_focus(true);
    rt.frame(0.0);
    let selector = json!({"role": "textbox", "name": "Name"});
    let query = request(&mut rt, json!({"type": "Query", "selector": selector}), false).try_recv().unwrap().json();
    assert_eq!(query["matches"][0]["key"], "field");
    assert_eq!(query["matches"][0]["center"], json!([90.0, 20.0]));
    let result = request(&mut rt, json!({"type": "Input", "action": "tap", "target": {"selector": {"role": "button"}}}), false).try_recv().unwrap();
    assert!(matches!(result, Response::Error(err) if err.contains("submit") && err.contains("other")));
    let result = request(&mut rt, json!({"type": "InvokeAction", "action": "focus", "selector": selector}), true).try_recv().unwrap().json();
    assert_eq!(result["accepted"], true);
    rt.frame(0.0);
    request(&mut rt, json!({"type": "Input", "action": "type", "text": "café"}), true);
    request(&mut rt, json!({"type": "Input", "action": "key", "name": "Backspace"}), true);
    request(&mut rt, json!({"type": "Input", "action": "key", "name": "backspace"}), true);
    request(&mut rt, json!({"type": "Input", "action": "type", "text": "f"}), true);
    rt.frame(0.0);
    assert_eq!(rt.state.edit.text, "caf");
    assert!(rt.wake_deadline().is_some(), "focused input arms a caret blink wake");
    let status = request(&mut rt, json!({"type": "Status"}), false).try_recv().unwrap().json();
    assert_eq!(status["animating"], false);
    assert_eq!(status["needs_frame"], false);
    request(&mut rt, json!({"type": "InvokeAction", "action": "set_value", "selector": selector, "value": "tea"}), true);
    request(&mut rt, json!({"type": "InvokeAction", "action": "blur", "selector": selector}), true);
    rt.frame(0.0);
    assert_eq!(rt.state.edit.text, "tea");
    assert!(!rt.has_focus());
    request(&mut rt, json!({"type": "Input", "action": "double_tap", "target": {"selector": {"key": "submit"}}}), true);
    rt.frame(0.0);
    assert_eq!(rt.state.submits, 2);
}

fn record_gestures(rt: &mut crate::Runtime<()>, enabled: bool) -> Response {
    request(rt, json!({"type": "RecordGestures", "enabled": enabled}), false)
        .try_recv()
        .unwrap()
}

#[test]
fn gesture_log_reports_hold_expiry_before_the_long_press_wins() {
    let mut rt = crate::Runtime::new(
        (),
        |_, _| crate::el().key("hold").size(100.0, 100.0)
            .on_press(|_: &mut ()| {})
            .on_secondary_press(|_: &mut (), _, _| {}),
        (100.0, 100.0),
        crate::Env::default(),
    );
    rt.core_mut().frame.set_test_clock(crate::ManualClock::new(60.0));
    rt.core_mut().frame.set_record_events(false);
    rt.frame(0.0);
    assert_eq!(record_gestures(&mut rt, true), Response::Ack);
    rt.core_mut().frame.test_clock_mut().unwrap().seek(0.025);
    rt.touch(3, crate::TouchPhase::Started, 50.0, 50.0, 0.025);
    rt.core_mut().frame.test_clock_mut().unwrap().seek(0.6);
    rt.frame(0.0);
    let log = record_gestures(&mut rt, false).json();
    assert_eq!(log["events"][0]["t"], 25.0);
    let reasons: Vec<_> = log["events"].as_array().unwrap().iter()
        .filter(|e| e["recognizer"] == "LongPress" && e["pointer"] == 3)
        .map(|e| e["reason"].as_str().unwrap())
        .collect();
    assert_eq!(reasons, ["Candidate", "TimerHeld", "TimerReleased", "Accepted"]);
}

#[test]
fn gesture_recording_observes_touch_and_mouse_without_consuming_trace_markers() {
    use crate::TouchPhase;
    let mut rt = crate::Runtime::new(
        (),
        |_, _| {
            crate::row()
                .key("pager")
                .size(200.0, 100.0)
                .on_drag(|_: &mut (), _, _| {})
                .claims_drag_axis(true)
                .child(crate::el().key("button").size(200.0, 100.0).on_press(|_: &mut ()| {}))
        },
        (200.0, 100.0),
        crate::Env::default(),
    );
    rt.core_mut().frame.set_record_events(false);
    rt.frame(0.0);
    assert_eq!(record_gestures(&mut rt, true), Response::Ack);
    rt.touch(0, TouchPhase::Started, 40.0, 50.0, 0.0);
    rt.touch(0, TouchPhase::Moved, 90.0, 50.0, 0.02);
    rt.touch(0, TouchPhase::Ended, 90.0, 50.0, 0.04);
    assert!(rt.core().events.is_empty());
    rt.frame(0.0);
    rt.core_mut().frame.enable_trace_channels(true);
    rt.pointer_move(40.0, 50.0);
    rt.pointer_down(40.0, 50.0);
    rt.pointer_move(90.0, 50.0);
    rt.pointer_up(90.0, 50.0);
    let log = record_gestures(&mut rt, false).json();
    assert_eq!(log["dropped"], 0);
    for source in ["touch", "mouse"] {
        let events: Vec<_> = log["events"].as_array().unwrap().iter()
            .filter(|e| e["source"] == source && e["pointer"] == 0).collect();
        let winner = events.iter().position(|e| e["reason"] == "Accepted").unwrap();
        assert_eq!(events[winner]["recognizer"], "Drag(Horizontal)");
        assert!(events[winner]["path"].as_str().unwrap().ends_with("pager"));
        assert!(events[..winner].iter().any(|e| e["reason"] == "Candidate" && e["id"] == events[winner]["id"]));
        assert!(events[..winner].iter().any(|e| e["reason"] == "Slop" && e["axis"] == "Horizontal"));
        assert!(events.iter().any(|e| e["reason"] == "Lost" && e["recognizer"] == "Tap"));
    }
    assert!(rt.core().events.iter().any(|e| e.contains("source=mouse") && e.contains("reason=Accepted")));
}

#[test]
fn gesture_log_is_bounded_and_only_the_recording_client_can_read_or_clear_it() {
    use crate::TouchPhase;
    let mut rt = crate::Runtime::new(
        (),
        |_, _| crate::el().key("button").size(100.0, 100.0).on_press(|_: &mut ()| {}),
        (100.0, 100.0),
        crate::Env::default(),
    );
    rt.frame(0.0);
    assert_eq!(record_gestures(&mut rt, true), Response::Ack);
    for id in 1..=100 {
        rt.touch(id, TouchPhase::Started, 20.0, 20.0, 0.0);
        rt.touch(id, TouchPhase::Cancelled, 20.0, 20.0, 0.01);
    }
    for enabled in [true, false] {
        let (reply, rx) = std::sync::mpsc::channel();
        let (core, mut app) = rt.split_mut();
        let query = super::Message::Query(8, Request::RecordGestures { enabled }, reply);
        assert!(!core.inspect_message(&mut app, query));
        assert!(matches!(rx.try_recv().unwrap(), Response::Error(_)));
    }
    assert!(!rt.core_mut().inspect_disconnect(8));
    let log = record_gestures(&mut rt, false).json();
    assert!(log["dropped"].as_u64().unwrap() > 0);
    let events = log["events"].as_array().unwrap();
    assert_eq!(events.len(), crate::runtime::event_log::CAP);
    assert!(events.iter().any(|e| e["pointer"] == 100 && e["reason"] == "PointerCancel"));
    assert_eq!(record_gestures(&mut rt, true), Response::Ack);
    rt.touch(101, TouchPhase::Started, 20.0, 20.0, 0.0);
    assert!(!rt.core_mut().inspect_disconnect(7));
    assert!(matches!(record_gestures(&mut rt, false), Response::Error(_)));
    rt.touch(101, TouchPhase::Cancelled, 20.0, 20.0, 0.01);
    assert_eq!(record_gestures(&mut rt, true), Response::Ack);
    let empty = record_gestures(&mut rt, false).json();
    assert_eq!(empty["events"], json!([]));
    assert_eq!(empty["dropped"], 0);
}

#[test]
fn an_idle_burst_never_enqueues_a_frame_and_screenshot_crop_uses_device_pixels() {
    use std::time::Duration;
    let mut rt = crate::Runtime::new((), |_, _| crate::el(), (4.0, 4.0), crate::Env::new(true, 2.0));
    rt.frame(0.0);
    assert_eq!(request(&mut rt, json!({"type": "RecordBurst", "enabled": true}), false).try_recv().unwrap(), Response::Ack);
    rt.core_mut().begin_inspector_frame(false, false);
    assert!(!rt.core().has_pending_frame_captures());
    let now = crate::time::now();
    rt.core_mut().finish_inspector_frame(now, now, 0.0, None);
    assert_eq!(request(&mut rt, json!({"type": "RecordBurst", "enabled": false}), false)
        .recv_timeout(Duration::from_secs(2)).unwrap(), Response::BurstStatus { count: 0, dropped: 0 });

    let reply = request(&mut rt, json!({"type": "Screenshot", "crop": [1, 1, 2, 1]}), true);
    let captures = rt.core_mut().take_frame_captures();
    crate::frame::capture::capture_cpu_buffer(&[255; 256], (8, 8), 32, 2.0, captures, &mut |_, _| {
        panic!("inspector capture used the app's wake channel")
    });
    let image = reply.recv_timeout(Duration::from_secs(2)).unwrap().json();
    assert_eq!(image["type"], "Screenshot");
    assert_eq!(image["width"], 4);
    assert_eq!(image["height"], 2);
    assert_eq!(image["scale"].as_f64(), Some(2.0));
    assert!(image["png_base64"].as_str().unwrap().starts_with("iVBORw0KGgo"));
}

#[test]
fn idle_snapshots_ignore_clock_and_presentation_counters() {
    let mut previous = None;
    let mut tree = json!({"t": 0, "anim_t": 0, "elements": []});
    assert!(super::probe::changed(&mut previous, &mut tree));
    tree["t"] = 1.into();
    tree["surface"] = json!({"presents": 2});
    assert!(!super::probe::changed(&mut previous, &mut tree));
    assert_eq!(tree["t"], 1);
    tree["elements"] = json!([{"key": "added"}]);
    assert!(super::probe::changed(&mut previous, &mut tree));
}

#[test]
fn frame_ring_obeys_count_and_byte_limits() {
    let mut probe = Probe::default();
    probe.record_frames(7, true, 2).unwrap();
    assert!(probe.record_frames(8, false, 2).is_err());
    for i in 0..3 {
        probe.record(&json!({"frame": i})).unwrap();
    }
    assert_eq!(probe.frame(0), Some(json!({"frame": 1})));
    assert_eq!(probe.frame(1), Some(json!({"frame": 2})));
    assert_eq!(probe.frame(2), None);
    probe.limits(12);
    assert_eq!(probe.frame(0), Some(json!({"frame": 2})));
    probe.record(&json!({"frame": "too large"})).unwrap();
    assert_eq!(probe.frame(0), Some(json!({"frame": 2})));
    probe.disconnect(7);
    probe.record(&json!({"frame": 3})).unwrap();
    assert_eq!(probe.frame(0), Some(json!({"frame": 2})));
    probe.record_frames(8, true, 2).unwrap();
    assert_eq!(probe.frame(0), None);
}

#[test]
fn pick_uses_runtime_paint_order() {
    fn view(_: &(), _: &mut crate::Cx<()>) -> crate::El {
        crate::el()
            .size(100.0, 100.0)
            .child(crate::el().key("bottom").size(80.0, 80.0))
            .child(crate::el().key("top").absolute(0.0, 0.0).size(80.0, 80.0))
    }
    let mut rt = crate::Runtime::new((), view, (100.0, 100.0), crate::Env::new(true, 1.0));
    rt.frame(0.0);
    assert_eq!(
        super::probe::pick(rt.core(), 20.0, 20.0).unwrap()["key"],
        "top"
    );
}

#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
#[test]
fn unix_socket_queries_runtime_without_committing_a_frame() {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc;
    use std::time::Duration;

    let mut runtime = sample_runtime();
    let (wake, events) = mpsc::channel();
    runtime
        .core_mut()
        .start_inspector(731, move || wake.send(()).is_ok());
    let path = runtime
        .core()
        .host
        .inspector
        .as_ref()
        .unwrap()
        .server
        .as_ref()
        .unwrap()
        .ready
        .as_ref()
        .unwrap()
        .recv_timeout(Duration::from_secs(2))
        .unwrap();
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let client = UnixStream::connect(&path).unwrap();
    let reader = std::io::BufReader::new(client.try_clone().unwrap());
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    check_inspector(&mut runtime, client, reader, &events);
    drop(runtime);
    assert!(!path.exists());
}

#[cfg(not(target_os = "android"))]
#[test]
fn loopback_queries_runtime_without_committing_a_frame() {
    use std::io::{BufReader, Write};
    use std::net::{Ipv4Addr, TcpStream};
    use std::sync::mpsc;
    use std::time::Duration;

    let mut runtime = sample_runtime();
    let (wake, events) = mpsc::channel();
    let token = "my single-line development token longer than 32 bytes";
    runtime
        .core_mut()
        .start_inspector_tcp(0, token.into(), move || wake.send(()).is_ok());
    let inspector = runtime.core().host.inspector.as_ref().unwrap();
    let port = inspector.server.as_ref().unwrap().tcp_port.unwrap();
    let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    writeln!(client, "{token}").unwrap();
    let reader = BufReader::new(client.try_clone().unwrap());
    check_inspector(&mut runtime, client, reader, &events);
}

#[cfg(not(target_os = "android"))]
fn sample_runtime() -> crate::Runtime<()> {
    fn view(_: &(), _: &mut crate::Cx<()>) -> crate::El {
        crate::el()
            .size(100.0, 100.0)
            .child(crate::el().key("target").role("switch").label("Lights").checked(true).size(80.0, 80.0))
    }
    crate::Runtime::new((), view, (100.0, 100.0), crate::Env::new(true, 1.0))
}

#[cfg(not(target_os = "android"))]
#[test]
fn inspector_snapshot_includes_viewport_insets() {
    let mut runtime = sample_runtime();
    runtime.set_safe_area([4.0, 8.0, 12.0, 16.0]);
    runtime.set_keyboard_inset(64.0);
    runtime.frame(0.0);

    let tree = crate::tooling::tree_json_core(runtime.core(), runtime.core().clock);
    assert_eq!(tree["safeArea"], json!([4.0, 8.0, 12.0, 16.0]));
    assert_eq!(tree["keyboardInset"], json!(64.0));
}

#[cfg(not(target_os = "android"))]
fn check_inspector(
    mut runtime: &mut crate::Runtime<()>,
    mut client: impl std::io::Write,
    mut reader: impl std::io::BufRead,
    events: &std::sync::mpsc::Receiver<()>,
) {
    use std::time::Duration;

    runtime.frame(0.0);
    let commits = runtime.stats.commits;
    let mut exchange = |runtime: &mut crate::Runtime<()>, request: Request, redraw: bool| {
        writeln!(client, "{}", request.json()).unwrap();
        events.recv_timeout(Duration::from_secs(2)).unwrap();
        let (rt, mut app) = runtime.split_mut();
        assert_eq!(rt.inspect_request(&mut app), redraw);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        Response::parse(&serde_json::from_str(&line).unwrap()).unwrap()
    };
    let Response::TreeSnapshot(tree) = exchange(&mut runtime, Request::Snapshot, false) else {
        panic!()
    };
    assert_eq!(
        tree["elements"][1]["box"]["content"],
        json!([0.0, 0.0, 80.0, 80.0])
    );
    assert_eq!(tree["elements"][0]["children"], json!([1]));
    let semantics = &tree["elements"][1]["accessibility"];
    assert_eq!(semantics["name"], "Lights");
    assert!(semantics["states"].as_array().unwrap().contains(&json!("checked")));
    let picked = exchange(&mut runtime, Request::PickAt { x: 20.0, y: 20.0 }, false);
    assert!(matches!(picked, Response::PickedNode(Some(node)) if node["key"] == "target"));
    assert_eq!(
        exchange(
            &mut runtime,
            Request::RecordFrames {
                enabled: true,
                max_frames: 2
            },
            false
        ),
        Response::Ack
    );
    assert!(matches!(
        exchange(&mut runtime, Request::GetFrame { index: 0 }, false),
        Response::Error(_)
    ));
    assert_eq!(runtime.stats.commits, commits);
    let count = runtime.instances.len();
    assert_eq!(
        exchange(
            &mut runtime,
            Request::Highlight {
                key: Some(tree["elements"][1]["path"].as_str().unwrap().into())
            },
            true
        ),
        Response::Ack
    );
    assert_eq!(
        exchange(&mut runtime, Request::SetMotionScale { scale: 0.4 }, false),
        Response::Ack
    );
    assert_eq!(
        exchange(
            &mut runtime,
            Request::Hover {
                key: Some("target".into())
            },
            true,
        ),
        Response::Ack
    );
    runtime.invalidate();
    runtime.core_mut().begin_inspector_frame(false, false);
    runtime.frame(0.01);
    let now = crate::time::now();
    runtime.core_mut().finish_inspector_frame(now, now, 0.0, Some((42, Some(now))));
    assert_eq!(runtime.instances.len(), count + 2);
    assert_eq!(runtime.time_scale, 0.4);
    assert!(
        matches!(exchange(&mut runtime, Request::GetFrame {index: 0}, false), Response::FrameRecord(v) if v["rebuilds"] == 1 && v["perf"]["seq"] == 42)
    );
    drop(reader);
    drop(client);
    events.recv_timeout(Duration::from_secs(2)).unwrap();
    let (rt, mut app) = runtime.split_mut();
    assert!(rt.inspect_request(&mut app));
    runtime.frame(0.01);
    assert_eq!(runtime.instances.len(), count);
    assert_eq!(runtime.time_scale, 1.0);
    assert!(
        !runtime
            .core()
            .host
            .inspector
            .as_ref()
            .unwrap()
            .probe
            .recording()
    );
}

#[test]
fn invalid_loopback_credentials_never_reach_the_runtime() {
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, Shutdown, TcpStream};
    use std::time::Duration;

    use super::server::Server;

    for token in ["", "line\nbreak", "line\rbreak"] {
        assert_eq!(
            Server::start_tcp(0, token.into(), || unreachable!())
                .err()
                .unwrap()
                .kind(),
            std::io::ErrorKind::InvalidInput
        );
    }
    let server = Server::start_tcp(0, "expected token".into(), || {
        panic!("an unauthenticated peer woke the runtime")
    })
    .unwrap();
    let port = server.tcp_port.unwrap();
    for prefix in [
        "",
        "\n",
        "wrong token\n",
        "expected token\r\n",
        "expected token",
    ] {
        let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let request = format!("{prefix}{}\n", Request::Snapshot.json());
        client.write_all(request.as_bytes()).unwrap();
        let _ = client.shutdown(Shutdown::Write).ok();
        let mut bytes = Vec::new();
        match client.read_to_end(&mut bytes) {
            Ok(_) => {}
            // TCP may reset rather than send EOF if the peer still has unread request bytes.
            Err(err) if err.kind() == std::io::ErrorKind::ConnectionReset => {}
            Err(err) => panic!("invalid credentials did not close the connection: {err}"),
        }
        assert!(bytes.is_empty());
        assert!(matches!(
            server.inbox.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Empty)
        ));
    }
}

#[cfg(not(target_os = "android"))]
#[test]
fn fill_preview_survives_commits_and_disconnect_restores_authored_paint() {
    let mut rt = sample_runtime();
    rt.frame(0.0);
    let tree = crate::tooling::tree_json_core(rt.core(), 0.);
    let target = &tree["elements"][1];
    for i in 0..2 {
        assert!(tree["elements"][i]["source"].as_str().unwrap().contains("tests.rs:"));
    }
    let preview = json!({"type":"PreviewFill","path":target["path"],"fill":"#cc33ee"});
    assert_eq!(request(&mut rt, preview.clone(), true).recv().unwrap(), Response::Ack);
    assert_eq!(request(&mut rt, preview, false).recv().unwrap(), Response::Ack);
    assert!(rt.core_mut().preview_fill(8,None).is_err());
    rt.invalidate();
    rt.frame(0.01);
    assert_eq!(rt.elements()[1].fill.hex(), "#cc33eeff");
    let count = rt.instances.len();
    let flash = json!({"type":"Flash","layout":true,"repaint":true});
    assert_eq!(request(&mut rt,flash,true).recv().unwrap(), Response::Ack);
    rt.invalidate();
    rt.frame(0.01);
    assert!(rt.instances.len() > count);
    assert!(!rt.core_mut().inspect_disconnect(8));
    assert!(rt.core_mut().inspect_disconnect(7));
    rt.invalidate();
    rt.frame(0.01);
    assert_eq!(rt.elements()[1].fill.hex(),target["fill"]);
    assert!(!rt.core_mut().inspect_disconnect(7));
}
