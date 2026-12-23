use super::*;

#[test]
fn a_closed_output_pipe_ends_inspection_cleanly() {
    let (writer, reader) = UnixStream::pair().unwrap();
    drop(reader);
    write_result(writer, &json!({"tree": {}})).unwrap();
    assert!(write_result(&mut [0u8; 1][..], &json!({})).is_err());
}

#[test]
fn parse_inspector_options() {
    let args = |words: &[&str]| {
        words
            .iter()
            .map(|word| (*word).to_owned())
            .collect::<Vec<_>>()
    };
    assert!(matches!(
        crate::args::parse(&args(&["hobel", "inspect", "--pick", "1.5,-2"])),
        Ok(crate::args::Command::Inspect(InspectArgs {
            query: InspectQuery::Pick { .. },
            ..
        }))
    ));
    assert!(crate::args::parse(&args(&["hobel", "inspect", "--pick", "NaN,1"])).is_err());
    assert!(crate::args::parse(&args(&["hobel", "inspect", "--snapshot", "--frames"])).is_err());
    for options in [
        vec!["--ui", "--tap", "target"],
        vec!["--gestures", "--gestures"],
        vec!["--gestures=true"],
        vec!["--record", "0"],
        vec!["--record", "241"],
        vec!["--duration-ms", "59001", "--record", "1"],
        vec!["--duration-ms", "1"],
        vec!["--motion-scale", "NaN"],
        vec!["--motion-scale", "0.09"],
        vec!["--motion-scale", "1.1"],
        vec!["--highlight", ""],
    ] {
        let mut words = vec!["hobel", "inspect"];
        words.extend(options);
        assert!(crate::args::parse(&args(&words)).is_err(), "{words:?}");
    }
    for options in [
        vec!["--gestures", "--duration-ms", "0"],
        vec!["--record", "240", "--duration-ms", "59000"],
        vec!["--motion-scale", "0.1"],
        vec!["--motion-scale", "1"],
    ] {
        let mut words = vec!["hobel", "inspect"];
        words.extend(options);
        assert!(crate::args::parse(&args(&words)).is_ok(), "{words:?}");
    }
}

#[test]
fn records_frames_and_holds_controls_on_one_connection() {
    let (mut client, mut server) = UnixStream::pair().unwrap();
    let mut reader = BufReader::new(client.try_clone().unwrap());
    let thread = std::thread::spawn(move || {
        let mut reader = BufReader::new(server.try_clone().unwrap());
        let exchanges = [
            (
                json!({"version":1,"type":"Highlight","key":"button"}),
                json!({"version":1,"type":"Ack"}),
            ),
            (
                json!({"version":1,"type":"Hover","key":"button"}),
                json!({"version":1,"type":"Ack"}),
            ),
            (
                json!({"version":1,"type":"SetMotionScale","scale":0.5}),
                json!({"version":1,"type":"Ack"}),
            ),
            (
                json!({"version":1,"type":"RecordFrames","enabled":true,"max_frames":2}),
                json!({"version":1,"type":"Ack"}),
            ),
            (
                json!({"version":1,"type":"RecordFrames","enabled":false,"max_frames":2}),
                json!({"version":1,"type":"Ack"}),
            ),
            (
                json!({"version":1,"type":"GetFrame","index":0}),
                json!({"version":1,"type":"FrameRecord","frame":{"id":1}}),
            ),
            (
                json!({"version":1,"type":"GetFrame","index":1}),
                json!({"version":1,"type":"Error","message":"frame index out of range"}),
            ),
        ];
        let mut started = None;
        for (expected, response) in exchanges {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&line).unwrap(), expected);
            if expected["type"] == "RecordFrames" {
                if expected["enabled"] == true {
                    started = Some(crate::monotonic_now());
                } else {
                    assert!(started.unwrap().elapsed() >= Duration::from_millis(20));
                }
            }
            writeln!(server, "{response}").unwrap();
        }
    });
    let args = parse(&[
        "hobel",
        "inspect",
        "--record",
        "2",
        "--duration-ms",
        "20",
        "--highlight",
        "button",
        "--hover",
        "button",
        "--motion-scale",
        "0.5",
    ]);
    assert_eq!(
        session(&args, &mut Client::new(&mut client, &mut reader)).unwrap(),
        json!([{"id":1}])
    );
    thread.join().unwrap();
}

#[test]
fn gesture_recording_wraps_actions_and_combines_with_a_query() {
    let args = parse(&[
        "hobel",
        "inspect",
        "--gestures",
        "--tap",
        "10,20",
        "--snapshot",
        "--duration-ms",
        "0",
    ]);
    let log = json!({"version":1,"type":"GestureLog","events":[{"reason":"Accepted","recognizer":"Tap"}],"dropped":2});
    let responses = [
        json!({"version":1,"type":"Ack"}),
        json!({"version":1,"type":"InputResult"}),
        log.clone(),
        json!({"version":1,"type":"TreeSnapshot","tree":{"elements":[]}}),
    ];
    let mut input = Vec::new();
    for response in responses {
        writeln!(input, "{response}").unwrap();
    }
    let mut output = Vec::new();
    let result = session(&args, &mut Client::new(&mut output, &mut input.as_slice())).unwrap();
    let requests: Vec<Value> = serde_json::Deserializer::from_slice(&output)
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        requests[0],
        json!({"version":1,"type":"RecordGestures","enabled":true})
    );
    assert_eq!(requests[1]["action"], "tap");
    assert_eq!(
        requests[2],
        json!({"version":1,"type":"RecordGestures","enabled":false})
    );
    assert_eq!(requests[3]["type"], "Snapshot");
    assert_eq!(result["gestures"], log);
    assert_eq!(result["query"]["tree"]["elements"], json!([]));
}

#[test]
fn inspector_token_precedes_the_first_json_request() {
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = std::num::NonZeroU16::new(listener.local_addr().unwrap().port()).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line, "example-token\n");
        line.clear();
        reader.read_line(&mut line).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap(),
            json!({"version":1,"type":"Snapshot"})
        );
        writeln!(
            stream,
            "{}",
            json!({"version":1,"type":"TreeSnapshot","tree":{}})
        )
        .unwrap();
    });
    let args = parse(&[
        "hobel",
        "inspect",
        "--socket",
        &port.to_string(),
        "--token",
        "example-token",
    ]);
    assert_eq!(
        connect(&args, |c| session(&args, c)).unwrap()["tree"],
        json!({})
    );
    server.join().unwrap();
}

fn parse(words: &[&str]) -> InspectArgs {
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    let crate::args::Command::Inspect(args) = crate::args::parse(&words).unwrap() else {
        panic!("expected inspector arguments");
    };
    args
}

#[test]
fn mobile_options_select_a_remote_and_do_not_echo_the_token() {
    let args = parse(&[
        "hobel",
        "inspect",
        "-d",
        "android:device",
        "--port",
        "39049",
        "--token",
        "example-token",
    ]);
    assert_eq!(
        Target::resolve(&args).unwrap(),
        Target::Mobile {
            device: "android:device",
            port: 39049.try_into().unwrap(),
        }
    );
    assert!(!format!("{args:?}").contains("example-token"));
    for options in [
        &["--device", "phone", "--socket", "19847"][..],
        &["--port", "19847"],
        &["--device", "phone", "--port", "0"],
        &["--token", "bad\ntoken"],
    ] {
        let words: Vec<_> = ["hobel", "inspect"]
            .into_iter()
            .chain(options.iter().copied())
            .map(str::to_owned)
            .collect();
        assert!(crate::args::parse(&words).is_err());
    }
}

#[test]
fn exchanges_versioned_json_over_a_local_socket() {
    let (mut client, server) = UnixStream::pair().unwrap();
    let mut reader = BufReader::new(client.try_clone().unwrap());
    let thread = std::thread::spawn(move || {
        let mut reader = BufReader::new(server.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap(),
            json!({"version": 1, "type": "Snapshot"})
        );
        let mut server = server;
        server
            .write_all(b"{\"version\":1,\"type\":\"TreeSnapshot\",\"tree\":{}}\n")
            .unwrap();
    });
    let response = session(
        &parse(&["hobel", "inspect"]),
        &mut Client::new(&mut client, &mut reader),
    )
    .unwrap();
    assert_eq!(response["tree"], json!({}));
    thread.join().unwrap();
}

const PNG_BASE64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYGD4DwABBAEAX+XDSwAAAABJRU5ErkJggg==";
const PNG_HEX: &str = "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c63606060f80f00010401005fe5c34b0000000049454e44ae426082";

struct OutputDir(PathBuf);

impl OutputDir {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let index = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("hobel-inspect-test-{}-{index}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for OutputDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0).ok();
    }
}

fn check_png(path: &std::path::Path) {
    let actual = std::fs::read(path).unwrap();
    let expected: Vec<u8> = PNG_HEX
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    assert_eq!(actual, expected);
}

fn flow(words: &[&str], exchanges: &[(Value, Value)]) -> Result<Value, CliError> {
    let args = parse(&[&["hobel", "inspect"], words].concat());
    let mut input = Vec::new();
    for (_, response) in exchanges {
        writeln!(input, "{response}").unwrap();
    }
    let mut output = Vec::new();
    let result = session(
        &args,
        &mut Client::new(&mut output, &mut std::io::Cursor::new(input)),
    );
    let output: Vec<Value> = output
        .lines()
        .map(|line| serde_json::from_str(&line.unwrap()).unwrap())
        .collect();
    let expected: Vec<&Value> = exchanges.iter().map(|(request, _)| request).collect();
    assert_eq!(output.iter().collect::<Vec<_>>(), expected);
    result
}

fn ok_input() -> Value {
    json!({"version":1,"type":"InputResult"})
}

fn image() -> Value {
    json!({"version":1,"type":"Screenshot","width":1,"height":1,"scale":2.0,"png_base64":PNG_BASE64})
}

#[test]
fn live_screenshot_alias_routes_to_the_inspector_and_headless_options_still_parse() {
    use crate::args::Command;
    let parse_screenshot = |flags: &[&str]| {
        let words: Vec<_> = ["hobel", "screenshot"]
            .into_iter()
            .chain(flags.iter().copied())
            .map(str::to_owned)
            .collect();
        crate::args::parse(&words)
    };
    let Command::Screenshot(live) = parse_screenshot(&[
        "-d",
        "phone",
        "--port",
        "39049",
        "--token",
        "fake-token",
        "-o",
        "live.png",
    ])
    .unwrap() else {
        panic!("expected screenshot");
    };
    let args = live.live.unwrap();
    assert_eq!(args.screenshot, Some("live.png".into()));
    assert_eq!(
        Target::resolve(&args).unwrap(),
        Target::Mobile {
            device: "phone",
            port: 39049.try_into().unwrap()
        }
    );
    assert!(!format!("{args:?}").contains("fake-token"));
    let Command::Screenshot(local) =
        parse_screenshot(&["--socket", "39050", "--token", "fake-token"]).unwrap()
    else {
        panic!("expected screenshot");
    };
    assert_eq!(
        local.live.unwrap().screenshot,
        Some("screenshot.png".into())
    );
    let Command::Screenshot(headless) =
        parse_screenshot(&["--size", "10x20", "--tree", "--", "--settle"]).unwrap()
    else {
        panic!("expected headless screenshot");
    };
    assert!(headless.live.is_none());
    assert!(headless.tree);
    assert_eq!(headless.size, Some((10, 20)));
    assert_eq!(headless.app_args, ["--settle"]);
    assert!(parse_screenshot(&["--socket", "39050", "--device", "phone"]).is_err());
}

#[test]
fn rejects_invalid_live_options_before_connecting() {
    for flags in [
        &["--screenshot"][..],
        &["--burst", "out", "--frames", "61"],
        &["--burst", "out", "--cols", "0"],
        &["--burst", "out", "--gap", "65"],
        &["--snap", "after.png", "--crop", "0,0,-1,1"],
        &["--crop", "0,0,1,1"],
        &["--query", "role:"],
        &["--query", "1,2"],
        &["--tap", "NaN,1"],
        &["--swipe", "0,1,2,3", "--steps", "121"],
        &["--steps", "2"],
        &["--key", "ctrl+"],
        &["--action", "click"],
        &["--action", "set_value", "--target", "entry"],
        &["--settle", "not-an-integer"],
        &["--script"],
    ] {
        let words = ["hobel", "inspect"]
            .into_iter()
            .chain(flags.iter().copied())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        assert!(crate::args::parse(&words).is_err(), "{flags:?}");
    }
}

#[test]
fn screenshot_runs_after_tap_and_settle_and_writes_exact_png() {
    let dir = OutputDir::new();
    let out = dir.0.join("after.png");
    let result = flow(&["--snap", out.to_str().unwrap(), "--crop", "0,1,20,30", "--tap", "menu", "--settle"], &[
        (json!({"version":1,"type":"Input","action":"tap","target":{"selector":{"key":"menu"}}}), ok_input()),
        (json!({"version":1,"type":"Status"}), json!({"version":1,"type":"Status","animating":true,"needs_frame":false,"reasons":["motion"]})),
        (json!({"version":1,"type":"Status"}), json!({"version":1,"type":"Status","animating":false,"needs_frame":false,"reasons":[]})),
        (json!({"version":1,"type":"Screenshot","crop":[0.0,1.0,20.0,30.0]}), image()),
    ]).unwrap();
    check_png(&out);
    assert_eq!(
        result,
        json!({"path":out,"width":1,"height":1,"scale":2.0,"bytes":70})
    );
}

#[test]
fn invalid_png_does_not_replace_an_existing_screenshot() {
    let dir = OutputDir::new();
    let out = dir.0.join("after.png");
    std::fs::write(&out, b"existing image").unwrap();
    let mut response = image();
    response["png_base64"] = json!("Zm9v");
    let err = flow(
        &["--screenshot", out.to_str().unwrap()],
        &[(
            json!({"version":1,"type":"Screenshot","crop":null}),
            response,
        )],
    )
    .unwrap_err();
    assert!(err.message.contains("PNG signature"));
    assert_eq!(std::fs::read(&out).unwrap(), b"existing image");
    assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn burst_strip_records_before_the_action_and_fetches_the_strip_once() {
    let dir = OutputDir::new();
    let out = dir.0.join("motion.PNG");
    let mut strip = image();
    strip["count"] = json!(1);
    let result = flow(&[
        "--tap-role", "switch:Sync", "--burst", out.to_str().unwrap(), "--frames", "60",
        "--cols", "7", "--gap", "0", "--duration-ms", "0", "--highlight", "sync",
    ], &[
        (json!({"version":1,"type":"Highlight","key":"sync"}), json!({"version":1,"type":"Ack"})),
        (json!({"version":1,"type":"RecordBurst","enabled":true,"max_frames":60,"crop":null}), json!({"version":1,"type":"Ack"})),
        (json!({"version":1,"type":"Input","action":"tap","target":{"selector":{"role":"switch","name":"Sync"}}}), ok_input()),
        (json!({"version":1,"type":"RecordBurst","enabled":false}), json!({"version":1,"type":"BurstStatus","count":1,"dropped":3})),
        (json!({"version":1,"type":"GetBurstStrip","cols":7,"gap":0}), strip),
    ]).unwrap();
    check_png(&out);
    assert_eq!(
        result,
        json!({"path":out,"count":1,"dropped":3,"width":1,"height":1,"scale":2.0,"bytes":70})
    );
}

#[test]
fn burst_directory_includes_frame_timing_and_filenames() {
    let dir = OutputDir::new();
    let out = dir.0.join("burst");
    let frame = json!({"t":33.0,"cause":"input","stages_ms":{"paint":0.2},"repainted":true});
    let mut captured = image();
    captured["index"] = json!(0);
    captured["type"] = json!("BurstFrame");
    captured["frame"] = frame.clone();
    let result = flow(&["--burst", out.to_str().unwrap(), "--crop", "2,3,4,5", "--duration-ms", "0"], &[
        (json!({"version":1,"type":"RecordBurst","enabled":true,"max_frames":12,"crop":[2.0,3.0,4.0,5.0]}), json!({"version":1,"type":"Ack"})),
        (json!({"version":1,"type":"RecordBurst","enabled":false}), json!({"version":1,"type":"BurstStatus","count":1,"dropped":0})),
        (json!({"version":1,"type":"GetBurstFrame","index":0}), captured),
    ]).unwrap();
    check_png(&out.join("frame_0000.png"));
    let manifest: Value =
        serde_json::from_reader(std::fs::File::open(out.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest, result);
    assert_eq!(
        manifest,
        json!({"path":out,"count":1,"dropped":0,"frames":[
            {"file":"frame_0000.png","index":0,"width":1,"height":1,"scale":2.0,"bytes":70,"frame":frame}
        ]})
    );
}

#[test]
fn inline_actions_preserve_argument_order_before_the_query() {
    let query = json!({"version":1,"type":"QueryResult","matches":[]});
    let start = crate::monotonic_now();
    let result = flow(&[
        "--query", "role:button:Save",
        "--tap", "10,20", "--action", "click", "--double-tap", "key:entry", "--target", "role:button:Save",
        "--swipe", "10,20,30,40", "--steps", "2", "--duration-ms", "30",
        "--scroll", "30,40,0,-12", "--tap-text", "New, note", "--type", "Text ✓",
        "--key", "ctrl+a", "--key", "cmd+shift+k", "--key", "alt+left",
        "--key", "enter", "--key", "escape", "--key", "backspace",
        "--action", "set_value", "--target", "entry", "--value", "replacement",
    ], &[
        (json!({"version":1,"type":"Input","action":"tap","target":{"x":10.0,"y":20.0}}), ok_input()),
        (json!({"version":1,"type":"InvokeAction","action":"click","selector":{"role":"button","name":"Save"}}), ok_input()),
        (json!({"version":1,"type":"Input","action":"double_tap","target":{"selector":{"key":"entry"}}}), ok_input()),
        (json!({"version":1,"type":"Input","action":"pointer","phase":"down","x":10.0,"y":20.0}), ok_input()),
        (json!({"version":1,"type":"Input","action":"pointer","phase":"move","x":20.0,"y":30.0}), ok_input()),
        (json!({"version":1,"type":"Input","action":"pointer","phase":"move","x":30.0,"y":40.0}), ok_input()),
        (json!({"version":1,"type":"Input","action":"pointer","phase":"up","x":30.0,"y":40.0}), ok_input()),
        (json!({"version":1,"type":"Input","action":"scroll","target":{"x":30.0,"y":40.0},"dx":0.0,"dy":-12.0}), ok_input()),
        (json!({"version":1,"type":"Input","action":"tap","target":{"selector":{"text":"New, note"}}}), ok_input()),
        (json!({"version":1,"type":"Input","action":"type","text":"Text ✓"}), ok_input()),
        (json!({"version":1,"type":"Input","action":"key","name":"a","ctrl":true}), ok_input()),
        (json!({"version":1,"type":"Input","action":"key","name":"k","cmd":true,"shift":true}), ok_input()),
        (json!({"version":1,"type":"Input","action":"key","name":"left","alt":true}), ok_input()),
        (json!({"version":1,"type":"Input","action":"key","name":"enter"}), ok_input()),
        (json!({"version":1,"type":"Input","action":"key","name":"escape"}), ok_input()),
        (json!({"version":1,"type":"Input","action":"key","name":"backspace"}), ok_input()),
        (json!({"version":1,"type":"InvokeAction","action":"set_value","selector":{"key":"entry"},"value":"replacement"}), ok_input()),
        (json!({"version":1,"type":"Query","selector":{"role":"button","name":"Save"}}), query.clone()),
    ]).unwrap();
    assert_eq!(result, query);
    assert!(start.elapsed() >= Duration::from_millis(30));
}

#[test]
fn settle_timeout_reports_reasons() {
    let error = flow(&["--settle-ms", "0"], &[
        (json!({"version":1,"type":"Status"}), json!({"version":1,"type":"Status","animating":false,"needs_frame":true,"reasons":["timer"]})),
    ]).unwrap_err();
    let status: Value = serde_json::from_str(&error.message).unwrap();
    assert_eq!(status["type"], "Error");
    assert_eq!(status["reasons"], json!(["timer"]));
}

#[test]
fn failed_input_stops_a_burst_without_echoing_sensitive_text() {
    let error = flow(&["--burst", "not-written.png", "--duration-ms", "0", "--type", "sensitive"], &[
        (json!({"version":1,"type":"RecordBurst","enabled":true,"max_frames":12,"crop":null}), json!({"version":1,"type":"Ack"})),
        (json!({"version":1,"type":"Input","action":"type","text":"sensitive"}), json!({"version":1,"type":"Error","message":"sensitive"})),
        (json!({"version":1,"type":"RecordBurst","enabled":false}), json!({"version":1,"type":"BurstStatus","count":0,"dropped":0})),
    ]).unwrap_err();
    assert!(!error.message.contains("sensitive"));
    assert!(
        !format!("{:?}", parse(&["hobel", "inspect", "--type", "sensitive"])).contains("sensitive")
    );
}

#[test]
fn script_drives_a_flow_and_captures_on_one_connection() {
    let dir = OutputDir::new();
    let script = dir.0.join("flow.json");
    let snap = dir.0.join("tree.json");
    let png = dir.0.join("after.png");
    let burst = dir.0.join("details.png");
    std::fs::write(&script, json!([
        {"type":"tap","key":"body"},
        {"type":"type","text":"hello"},
        {"type":"highlight","key":null},
        {"type":"hover","key":"save"},
        {"type":"motion_scale","scale":0.5},
        {"type":"key","name":"enter","shift":true},
        {"type":"scroll","target":{"selector":{"role":"list","name":"Notes"}},"dx":0,"dy":6},
        {"type":"wait","ms":0},
        {"type":"settle","timeout_ms":0},
        {"type":"action","selector":{"key":"save"},"action":"focus"},
        {"type":"snapshot","out":snap},
        {"type":"screenshot","out":png},
        {"type":"burst","out":burst,"duration_ms":0,"action":{"type":"double_tap","target":{"x":10,"y":20}}},
        {"type":"swipe","from":[1,2],"to":[3,4],"steps":1,"duration_ms":0}
    ]).to_string()).unwrap();
    let ack = json!({"version":1,"type":"Ack"});
    let tree = json!({"version":1,"type":"TreeSnapshot","tree":{"key":"save"}});
    let mut strip = image();
    strip["count"] = json!(1);
    let result = flow(&["--script", script.to_str().unwrap()], &[
        (json!({"version":1,"type":"Input","action":"tap","target":{"selector":{"key":"body"}}}), ok_input()),
        (json!({"version":1,"type":"Input","action":"type","text":"hello"}), ok_input()),
        (json!({"version":1,"type":"Highlight","key":null}), ack.clone()),
        (json!({"version":1,"type":"Hover","key":"save"}), ack.clone()),
        (json!({"version":1,"type":"SetMotionScale","scale":0.5}), ack.clone()),
        (json!({"version":1,"type":"Input","action":"key","name":"enter","shift":true}), ok_input()),
        (json!({"version":1,"type":"Input","action":"scroll","target":{"selector":{"role":"list","name":"Notes"}},"dx":0.0,"dy":6.0}), ok_input()),
        (json!({"version":1,"type":"Status"}), json!({"version":1,"type":"Status","animating":false,"needs_frame":false,"reasons":[]})),
        (json!({"version":1,"type":"InvokeAction","selector":{"key":"save"},"action":"focus"}), ok_input()),
        (json!({"version":1,"type":"Snapshot"}), tree.clone()),
        (json!({"version":1,"type":"Screenshot","crop":null}), image()),
        (json!({"version":1,"type":"RecordBurst","enabled":true,"max_frames":12,"crop":null}), ack),
        (json!({"version":1,"type":"Input","action":"double_tap","target":{"x":10.0,"y":20.0}}), ok_input()),
        (json!({"version":1,"type":"RecordBurst","enabled":false}), json!({"version":1,"type":"BurstStatus","count":1,"dropped":0})),
        (json!({"version":1,"type":"GetBurstStrip","cols":4,"gap":4}), strip),
        (json!({"version":1,"type":"Input","action":"pointer","phase":"down","x":1.0,"y":2.0}), ok_input()),
        (json!({"version":1,"type":"Input","action":"pointer","phase":"move","x":3.0,"y":4.0}), ok_input()),
        (json!({"version":1,"type":"Input","action":"pointer","phase":"up","x":3.0,"y":4.0}), ok_input()),
    ]).unwrap();
    check_png(&png);
    check_png(&burst);
    assert_eq!(
        serde_json::from_reader::<_, Value>(std::fs::File::open(snap).unwrap()).unwrap(),
        tree
    );
    assert_eq!(result[10], tree);
    assert_eq!(result[11]["path"], json!(png));
    assert_eq!(result[12]["count"], 1);
}

#[test]
fn base64_requires_standard_alphabet_and_canonical_padding() {
    for (encoded, expected) in [
        ("", &b""[..]),
        ("Zg==", b"f"),
        ("Zm8=", b"fo"),
        ("Zm9v", b"foo"),
        ("+///", &[251, 255, 255]),
    ] {
        assert_eq!(base64::decode(encoded).unwrap(), expected);
    }
    for encoded in [
        "Zg", "Zm8", "Zg=Z", "Zb==", "Zm9=", "Zg==Zm9v", "====", "Zm9_", "Zm9v\n", "é8=",
    ] {
        assert!(base64::decode(encoded).is_err(), "{encoded:?}");
    }
}
