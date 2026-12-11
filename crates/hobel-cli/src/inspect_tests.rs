use super::*;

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
