use super::*;
use std::sync::mpsc;

fn pixel(rgba: [u8; 4]) -> FramePixels {
    FramePixels {
        width: 1,
        height: 1,
        scale: 2.0,
        rgba: Arc::new(rgba),
    }
}

#[test]
fn burst_stop_waits_for_in_flight_frames_and_keeps_render_order() {
    let mut burst = BurstRecorder::default();
    assert_eq!(burst.start(4, 2, None), Response::Ack);
    let (first, _, reply_first) = burst.on_render().unwrap();
    let (second, _, reply_second) = burst.on_render().unwrap();
    burst.attach(first, serde_json::json!({"t": 1}));
    burst.attach(second, serde_json::json!({"t": 2}));
    assert!(burst.on_render().is_none());
    let (reply, rx) = mpsc::channel();
    burst.stop(4, reply);
    assert!(rx.try_recv().is_err());
    reply_second(Ok(pixel([0, 0, 255, 255])));
    reply_first(Ok(pixel([255, 0, 0, 255])));
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(2)).unwrap(),
        Response::BurstStatus {
            count: 2,
            dropped: 1
        }
    );
    let (reply, rx) = mpsc::channel();
    burst.frame(4, 0, reply);
    let Response::BurstFrame { image, frame, .. } =
        rx.recv_timeout(Duration::from_secs(2)).unwrap()
    else {
        panic!("no burst frame")
    };
    assert_eq!(frame["t"], 1);
    assert_eq!((image.width, image.height, image.scale), (1, 1, 2.0));
    assert!(image.png_base64.starts_with("iVBORw0KGgo"));
    let (reply, rx) = mpsc::channel();
    burst.strip(4, 2, 4, reply);
    let Response::Screenshot { image, count } = rx.recv_timeout(Duration::from_secs(2)).unwrap()
    else {
        panic!("no burst strip")
    };
    assert_eq!((image.width, image.height, count), (6, 1, Some(2)));
    burst.disconnect(4);
    let (reply, rx) = mpsc::channel();
    burst.frame(4, 0, reply);
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(2)).unwrap(),
        Response::Error("burst frame index out of range".into())
    );
}

#[test]
fn burst_rejects_pngs_that_exceed_its_remaining_byte_capacity() {
    let mut burst = BurstRecorder::default();
    burst.start(1, 4, None);
    let shared = burst.shared(1).unwrap();
    lock_unpoisoned(&shared.0).bytes = BYTE_LIMIT - 1;
    let (seq, _, reply) = burst.on_render().unwrap();
    burst.attach(seq, serde_json::json!({"t": 1}));
    reply(Ok(pixel([255, 0, 0, 255])));
    let (reply, rx) = mpsc::channel();
    burst.stop(1, reply);
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(2)).unwrap(),
        Response::BurstStatus {
            count: 0,
            dropped: 1
        }
    );
}

#[test]
fn strip_keeps_frame_order_and_neutral_gutters() {
    let red = [255, 0, 0, 255];
    let blue = [0, 0, 255, 255];
    let green = [0, 255, 0, 255];
    let gray = [128, 128, 128, 255];
    let frames = [red, blue, green].map(|rgba| Arc::new(Png::encode(pixel(rgba)).unwrap()));
    let png = strip(&frames, 2, 1).unwrap();
    let mut reader = png::Decoder::new(Cursor::new(&png.bytes)).read_info().unwrap();
    let mut output = [0; 36];
    let info = reader.next_frame(&mut output).unwrap();
    assert_eq!((info.width, info.height), (3, 3));
    assert_eq!(output.as_chunks::<4>().0, &[red, gray, blue, gray, gray, gray, green, gray, gray]);
}
