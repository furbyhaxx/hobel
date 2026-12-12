use super::probe::Probe;
use super::protocol::{Request, Response};
use serde_json::json;

#[test]
fn requests_round_trip_and_reject_invalid_messages() {
    let requests = [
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
        assert_eq!(Response::parse(&response.json()).unwrap(), response);
    }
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

#[cfg(unix)]
#[test]
fn unix_socket_queries_runtime_without_committing_a_frame() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc;
    use std::time::Duration;

    fn view(_: &(), _: &mut crate::Cx<()>) -> crate::El {
        crate::el()
            .size(100.0, 100.0)
            .child(crate::el().key("target").size(80.0, 80.0))
    }
    let mut runtime = crate::Runtime::new((), view, (100.0, 100.0), crate::Env::new(true, 1.0));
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
        .ready
        .recv_timeout(Duration::from_secs(2))
        .unwrap();
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    runtime.frame(0.0);
    let commits = runtime.stats.commits;
    let mut client = UnixStream::connect(&path).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut reader = BufReader::new(client.try_clone().unwrap());
    let mut exchange = |runtime: &mut crate::Runtime<()>, request: Request, redraw: bool| {
        writeln!(client, "{}", request.json()).unwrap();
        events.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(runtime.core_mut().inspect_request(), redraw);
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
                key: Some("target".into())
            },
            true
        ),
        Response::Ack
    );
    assert_eq!(
        exchange(&mut runtime, Request::SetMotionScale { scale: 0.4 }, false),
        Response::Ack
    );
    runtime.invalidate();
    runtime.core_mut().begin_inspector_frame(false, false);
    runtime.frame(0.01);
    let now = crate::time::now();
    runtime.core_mut().finish_inspector_frame(now, now, 0.0);
    assert_eq!(runtime.instances.len(), count + 1);
    assert_eq!(runtime.time_scale, 0.4);
    assert!(
        matches!(exchange(&mut runtime, Request::GetFrame {index: 0}, false), Response::FrameRecord(v) if v["rebuilds"] == 1)
    );
    drop(reader);
    drop(client);
    events.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(runtime.core_mut().inspect_request());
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
    drop(runtime);
    assert!(!path.exists());
}

#[cfg(unix)]
#[test]
fn token_is_checked_before_dispatch() {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    for (token, allowed) in [("wrong", false), ("secret", true)] {
        let (mut client, peer) = UnixStream::pair().unwrap();
        writeln!(client, "{token}\n{}", Request::Snapshot.json()).unwrap();
        client.shutdown(std::net::Shutdown::Write).unwrap();
        let mut seen = false;
        super::server::serve(peer, Some("secret"), |_| {
            seen = true;
            Some(Response::Ack)
        })
        .unwrap();
        assert_eq!(seen, allowed);
    }
}
