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
            .child(crate::el().key("target").size(80.0, 80.0))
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
    runtime.core_mut().finish_inspector_frame(now, now, 0.0);
    assert_eq!(runtime.instances.len(), count + 2);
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
        let _ = client.shutdown(Shutdown::Write);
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
