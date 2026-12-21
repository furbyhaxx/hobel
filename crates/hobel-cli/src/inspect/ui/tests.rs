use super::*;
use hobel::test::{By, TestApp};

#[test]
fn ui_accepts_only_endpoint_options() {
    let parse = |options: &[&str]| {
        let words = ["hobel", "inspect", "--ui"]
            .into_iter()
            .chain(options.iter().copied())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        crate::args::parse(&words)
    };
    assert!(matches!(
        parse(&["--socket", "1234"]),
        Ok(crate::args::Command::Inspect(InspectArgs {
            query: super::super::InspectQuery::Ui,
            ..
        }))
    ));
    for bad in ["--ui", "--snapshot", "--frames", "--gestures", "--settle"] {
        assert!(parse(&[bad]).is_err());
    }
}

#[test]
fn pick_preview_and_reset_use_one_connection_and_exact_paths() {
    let mut output = vec![];
    let mut input = std::io::Cursor::new(concat!(
        "{\"version\":1,\"type\":\"PickedNode\",\"node\":{\"path\":\"left/button\"}}\n",
        "{\"version\":1,\"type\":\"Ack\"}\n",
        "{\"version\":1,\"type\":\"Ack\"}\n",
        "{\"version\":1,\"type\":\"Ack\"}\n",
        "{\"version\":1,\"type\":\"Ack\"}\n"
    ));
    let mut client = Client::new(&mut output, &mut input);
    assert!(
        matches!(execute(&mut client,Command::Pick(5.,10.)).unwrap(),Reply::Selected(p) if p=="left/button")
    );
    execute(
        &mut client,
        Command::Fill(Some(("left/button".into(), "#ffee99".into()))),
    )
    .unwrap();
    execute(&mut client, Command::Fill(None)).unwrap();
    execute(
        &mut client,
        Command::Flash(Flash {
            layout: true,
            repaint: false,
        }),
    )
    .unwrap();
    let wire = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(wire[1]["key"], "left/button");
    assert_eq!(
        wire[2],
        json!({"version":1,"type":"PreviewFill","path":"left/button","fill":"#ffee99"})
    );
    assert_eq!(
        wire[3],
        json!({"version":1,"type":"PreviewFill","fill":null})
    );
    assert_eq!(
        wire[4],
        json!({"version":1,"type":"Flash","layout":true,"repaint":false})
    );
}

#[test]
fn native_view_maps_scaled_pixels_to_points_and_scrubs_recorded_frames() {
    let (send, rx) = mpsc::sync_channel(4);
    let mut state = State::new(send);
    assert!(matches!(rx.try_recv(), Ok(Command::Capture)));
    state.capture = Some(Capture {
        tree: json!({"elements":[{"path":"root","rect":[0,0,100,50],"key":"root","fill":"#ffee99"}]}),
        pixels: Pixels::from_rgba(200, 100, vec![255; 200 * 100 * 4]),
        scale: 2.,
    });
    state.timeline = Timeline::Stopped {
        index: 0,
        frames: vec![json!({"cause":"input"}), json!({"cause":"spring"})],
    };
    let mut app = TestApp::new((1240., 800.), state, view::workspace);
    app.tap_key("capture");
    assert!(
        matches!(rx.try_recv(),Ok(Command::Pick(x,y)) if (x-50.).abs()<0.1 && (y-25.).abs()<0.1)
    );
    app.click(By::role_and_name("button", "Style"));
    assert!(app.find_text("Preview fill in target").is_some());
    app.tap_key("fill-hex");
    app.type_text("63f");
    app.tap_text("Apply hex");
    assert!(
        matches!(rx.try_recv(), Ok(Command::Fill(Some((p, c)))) if p=="root" && c=="#6633ffff")
    );
    app.tap_key("frame-1");
    assert!(matches!(
        app.state().timeline,
        Timeline::Stopped { index: 1, .. }
    ));
    app.tap_text("+");
    assert_eq!(app.state().zoom, 2);
    assert!(rx.try_recv().is_err());
}
