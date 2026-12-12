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
                    started = Some(std::time::Instant::now());
                } else {
                    assert!(started.unwrap().elapsed() >= Duration::from_millis(20));
                }
            }
            writeln!(server, "{response}").unwrap();
        }
    });
    let args = InspectArgs {
        socket: None,
        query: InspectQuery::Record(2),
        duration_ms: 20,
        highlight: Some("button".into()),
        hover: Some("button".into()),
        motion_scale: Some("0.5".into()),
    };
    assert_eq!(
        session(&args, &mut client, &mut reader).unwrap(),
        json!([{"id":1}])
    );
    thread.join().unwrap();
}

#[test]
fn inspector_token_precedes_the_first_json_request() {
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line, "example-token\n");
        line.clear();
        reader.read_line(&mut line).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap(),
            json!({"version":1,"type":"Snapshot"})
        );
    });
    assert!(authenticate(&mut Vec::new(), "bad\ntoken").is_err());
    authenticate(&mut client, "example-token").unwrap();
    writeln!(client, "{}", json!({"version":1,"type":"Snapshot"})).unwrap();
    server.join().unwrap();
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
    let response = request(
        &mut client,
        &mut reader,
        json!({"version": 1, "type": "Snapshot"}),
        "TreeSnapshot",
    )
    .unwrap();
    assert_eq!(response["tree"], json!({}));
    thread.join().unwrap();
}
