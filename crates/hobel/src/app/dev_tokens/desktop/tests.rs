use super::*;
use std::net::{SocketAddr, TcpListener};

#[test]
fn accepts_only_the_launchers_loopback_format() {
    let secret = "a".repeat(64);
    assert!(endpoint("127.0.0.1:1234", &secret).is_some());
    for addr in ["192.0.2.1:1234", "localhost:1234", "127.0.0.1:0", ""] {
        assert!(endpoint(addr, &secret).is_none());
    }
    assert!(endpoint("127.0.0.1:1234", &secret[..63]).is_none());
    assert!(endpoint("127.0.0.1:1234", &"a\n".repeat(32)).is_none());
}

#[derive(Default)]
struct State {
    accent: String,
    selection: usize,
}

fn run(bytes: &[u8]) -> (Arc<Shared<State>>, io::Result<()>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let SocketAddr::V4(addr) = listener.local_addr().unwrap() else {
        unreachable!()
    };
    let shared = Arc::<Shared<State>>::default();
    assert!(shared.dev_tokens.set(Session::default()).is_ok());
    let weak = Arc::downgrade(&shared);
    let worker = std::thread::spawn(move || {
        receive(weak, addr, &"b".repeat(64), false, |state, tokens| {
            let Some(accent) = tokens.tokens().get("accent") else {
                return false;
            };
            if *accent == state.accent {
                return false;
            }
            state.accent.clone_from(accent);
            true
        })
    });
    let (mut peer, _) = listener.accept().unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let mut hello = [0; 65];
    peer.read_exact(&mut hello).unwrap();
    assert_eq!(&hello[..64], "b".repeat(64).as_bytes());
    assert_eq!(hello[64], b'\n');
    peer.write_all(bytes).unwrap();
    peer.shutdown(Shutdown::Write).unwrap();
    (shared, worker.join().unwrap())
}

#[test]
fn coalesces_complete_snapshots_on_the_next_app_drain() {
    let (shared, result) = run(br#"{"accent":"first"}
{"accent":"second"}
{"accent":42}
not-json
"#);
    result.unwrap();
    let mut updates = shared.take().updates;
    assert_eq!(updates.len(), 1);
    let mut state = State {
        accent: "initial".into(),
        selection: 37,
    };
    assert!(updates.pop().unwrap()(
        &mut state,
        &mut crate::Tx::default()
    ));
    assert_eq!(state.accent, "second");
    assert_eq!(state.selection, 37);
    assert!(shared.take().updates.is_empty());
}

#[test]
fn oversized_and_incomplete_lines_do_not_queue_updates() {
    for bytes in [
        vec![b' '; MAX_BYTES as usize + 1],
        br#"{"accent":"red"}"#.to_vec(),
    ] {
        let (shared, result) = run(&bytes);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert!(shared.take().updates.is_empty());
    }
}

#[test]
fn binary_snapshots_validate_hashes_and_preserve_error_context() {
    let hash = blake3::hash(&[0, 255]).to_hex();
    let frame = format!(
        r#"@{{"tokens":{{"accent":"red"}},"assets":{{"mark.bin":"{hash}00ff"}},"error":"invalid edit"}}"#
    );
    let result = DevReload::parse(frame.as_bytes()).unwrap();
    assert_eq!(result.tokens()["accent"], "red");
    assert_eq!(result.asset("mark.bin"), Some(&[0, 255][..]));
    assert_eq!(result.error(), Some("invalid edit"));
    assert!(result.overlay().is_some());
    assert!(DevReload::default().overlay().is_none());
    assert!(DevReload::parse(frame.replace("00ff", "00fe").as_bytes()).is_none());
}

#[test]
fn literal_snapshots_apply_typed_values_and_keep_unregistered_defaults() {
    let result = DevReload::parse(
        br#"@{"tokens":{},"assets":{},"error":null,"literals":{"gap":"24.0","title":"Estuary"}}"#,
    )
    .unwrap();
    assert_eq!(crate::dev_literal!(result, "gap", 12.0f32), 24.0);
    assert_eq!(crate::dev_literal!(result, "title", "Title"), "Estuary");
    assert_eq!(crate::dev_literal!(result, "missing", 1u32), 1);
}
