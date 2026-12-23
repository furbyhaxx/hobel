#![allow(clippy::expect_used)]

use std::io::{BufRead, BufReader};
use std::sync::atomic::AtomicUsize;

use super::*;

struct Fixture(PathBuf);

impl Fixture {
    fn sources(&self) -> Sources {
        Sources::new(
            self.0.parent().expect("parent"),
            Some(Path::new("tokens.json")),
            &[],
        )
        .expect("sources")
    }

    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "hobel-token-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("temp directory");
        let file = path.join("tokens.json");
        fs::write(&file, "{\n  \"title\": \"one\"\n}").expect("initial tokens");
        Self(file)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_file(&self.0).ok();
        if let Some(dir) = self.0.parent() {
            fs::remove_dir(dir).ok();
        }
    }
}

fn connect(server: &TokenServer, secret: &str) -> BufReader<TcpStream> {
    let mut peer =
        TcpStream::connect_timeout(&server.addr, Duration::from_secs(3)).expect("connect");
    peer.set_read_timeout(Some(Duration::from_secs(4)))
        .expect("timeout");
    writeln!(peer, "{secret}").expect("send launch secret");
    BufReader::new(peer)
}

#[test]
fn stale_launch_is_rejected_then_current_launch_receives_updates() {
    let fixture = Fixture::new();
    let first = TokenServer::start(fixture.sources()).expect("first server");
    let server = TokenServer::start(fixture.sources()).expect("second server");
    assert_ne!(first.secret, server.secret);
    assert!(server.addr.ip().is_loopback());
    assert_eq!(server.secret.len(), 64);
    let mut rejected = connect(&server, &first.secret);
    let mut line = String::new();
    assert!(matches!(rejected.read_line(&mut line), Ok(0) | Err(_)));
    assert!(line.is_empty());
    let mut session = connect(&server, &server.secret);
    session.read_line(&mut line).expect("initial frame");
    assert_eq!(line, "{\"title\":\"one\"}\n");
    let temp = fixture.0.with_extension("tmp");
    fs::write(&temp, r#"{"title":"two"}"#).expect("edit");
    fs::rename(&temp, &fixture.0).expect("replace");
    line.clear();
    session.read_line(&mut line).expect("new frame");
    assert_eq!(line, "{\"title\":\"two\"}\n");
    drop(server);
    line.clear();
    assert_eq!(session.read_line(&mut line).expect("server exit"), 0);
}

#[test]
fn only_configured_file_is_excluded_from_restart() {
    let fixture = Fixture::new();
    let server = TokenServer::start(fixture.sources()).expect("server");
    let mut files = vec![
        (
            "tokens.json".into(),
            server.excluded_paths().next().expect("file").clone(),
        ),
        ("source".into(), PathBuf::from("src/main.rs")),
    ];
    server.exclude(&mut files);
    assert_eq!(
        files,
        vec![("source".to_string(), PathBuf::from("src/main.rs"))]
    );
    let mut cmd = Command::new("cargo");
    server.apply_env(&mut cmd);
    let env: BTreeMap<_, _> = cmd.get_envs().collect();
    assert_eq!(
        env[std::ffi::OsStr::new(SECRET)].and_then(|v| v.to_str()),
        Some(server.secret.as_str())
    );
    assert_eq!(
        env[std::ffi::OsStr::new(ADDR)].and_then(|v| v.to_str()),
        Some(server.addr.to_string().as_str())
    );
}

#[test]
fn invalid_edits_do_not_produce_a_frame_and_newlines_remain_escaped() {
    let fixture = Fixture::new();
    for text in ["{", "[]", r#"{"n":123}"#, r#"{"name":{"x":"a"}}"#] {
        fs::write(&fixture.0, text).expect("edit");
        assert!(snapshot(&fixture.0).is_err());
    }
    let full = format!("{{\"key\":\"{}\"}}", "a".repeat(MAX_BYTES - 10));
    fs::write(&fixture.0, &full).expect("exact limit");
    assert_eq!(
        snapshot(&fixture.0).expect("valid limit").len(),
        MAX_BYTES + 1
    );
    fs::write(&fixture.0, full + " ").expect("oversized");
    assert!(snapshot(&fixture.0).is_err());
    fs::write(&fixture.0, r#"{"x":"a\nb"}"#).expect("escaped newline");
    assert_eq!(
        snapshot(&fixture.0).expect("recovery"),
        b"{\"x\":\"a\\nb\"}\n"
    );
}

#[test]
fn toml_tokens_are_flat_string_maps() {
    let fixture = Fixture::new();
    let file = fixture.0.with_extension("toml");
    fs::write(&file, "accent = '#207060'").expect("theme");
    assert_eq!(
        snapshot(&file).expect("flat theme"),
        b"{\"accent\":\"#207060\"}\n"
    );
    for invalid in ["[nested]\naccent = 'red'", "accent = 7", "accent = "] {
        fs::write(&file, invalid).expect("edit");
        assert!(snapshot(&file).is_err());
    }
    fs::remove_file(&file).expect("remove");
}

#[test]
fn asset_frames_are_bounded_and_content_addressed() {
    let fixture = Fixture::new();
    let base = fixture.0.parent().expect("parent");
    let asset = base.join("mark.bin");
    fs::write(&asset, [0, 255]).expect("asset");
    let sources = Sources::new(base, None, &["mark.bin".into()]).expect("sources");
    let frame = sources
        .content()
        .expect("snapshot")
        .frame(None, &BTreeMap::new())
        .expect("frame");
    assert_eq!(frame.first(), Some(&b'@'));
    let parsed: serde_json::Value = serde_json::from_slice(&frame[1..]).expect("envelope");
    assert_eq!(
        parsed["assets"]["mark.bin"],
        format!("{}00ff", blake3::hash(&[0, 255]).to_hex())
    );
    fs::write(&asset, vec![0; 768 * 1024 + 1]).expect("oversized");
    assert!(sources.content().is_err());
    fs::remove_file(&asset).expect("cleanup");
}

#[test]
fn literal_only_edits_round_trip_with_syntax_recovery_and_revert() {
    let fixture = Fixture::new();
    let mut files = fixture.sources();
    let path = fixture.0.with_extension("rs");
    files.literals.push(path.clone());
    let server = TokenServer::start(files).expect("server");
    let registered = vec![("lib.rs".to_string(), path)];
    let src =
        |code: &str| crate::watch::Snapshot::from([("lib.rs".into(), code.as_bytes().to_vec())]);
    let original = r#"fn body() { let a = hobel::dev_literal!(s.dev, "label", "hello"); }"#;
    let baseline = src(original);
    let change = src(&original.replace("hello", "world"));
    assert!(!server.try_literals(&registered, &baseline, &change));
    let mut session = connect(&server, &server.secret);
    session.get_mut().write_all(b"L").expect("capability");
    let mut line = String::new();
    session.read_line(&mut line).expect("initial");
    for (next, expected) in [
        (&change, "\"label\":\"world\""),
        (&src("fn body() {"), "Rust syntax"),
        (&baseline, "\"title\":\"one\""),
    ] {
        assert!(server.try_literals(&registered, &baseline, next));
        line.clear();
        session.read_line(&mut line).expect("snapshot");
        assert!(line.contains(expected), "{line}");
    }
    assert!(!line.contains("world"));
    assert!(!server.try_literals(&registered, &baseline, &src("fn other() {}")));
}

#[test]
fn mobile_watcher_keeps_last_good_values_across_structural_changes() {
    let fixture = Fixture::new();
    let mut files = fixture.sources();
    let path = fixture.0.with_extension("rs");
    let original = r#"fn body() { let a = hobel::dev_literal!(s.dev, "label", "hello"); }"#;
    fs::write(&path, original).expect("source");
    files.literals.push(path.clone());
    files.mobile_baseline = Some(files.literal_snapshot().expect("baseline"));
    let server = TokenServer::start(files).expect("server");
    let mut session = connect(&server, &server.secret);
    session.get_mut().write_all(b"L").expect("capability");
    let mut line = String::new();
    session.read_line(&mut line).expect("initial");
    for (source, expected) in [
        (original.replace("hello", "world"), "world"),
        ("fn changed() {}".into(), "Structural edit"),
        (original.into(), "one"),
    ] {
        fs::write(&path, source).expect("edit");
        line.clear();
        session.read_line(&mut line).expect("frame");
        assert!(line.contains(expected), "{line}");
        if expected == "Structural edit" {
            assert!(line.contains("world"));
        }
    }
    assert!(!line.contains("world"));
    drop(server);
    fs::remove_file(path).expect("cleanup");
}

#[test]
fn stale_mobile_build_gets_only_a_diagnostic_then_disconnects() {
    let fixture = Fixture::new();
    let mut files = fixture.sources();
    let path = fixture.0.with_extension("rs");
    fs::write(&path, "fn before() {}").expect("source");
    files.literals.push(path.clone());
    files.mobile_baseline = Some(files.literal_snapshot().expect("baseline"));
    let server = TokenServer::start(files).expect("start before packaging");
    fs::write(&path, "fn during() {}").expect("edit during packaging");
    let mut session = connect(&server, &server.secret);
    session.get_mut().write_all(b"L").expect("capability");
    let mut line = String::new();
    session.read_line(&mut line).expect("diagnostic");
    assert!(line.contains("Restart hobel run"), "{line}");
    assert!(!line.contains("one"));
    fs::write(&path, "fn before() {}").expect("revert after packaging");
    assert_eq!(session.read_line(&mut line).expect("disconnected"), 0);
    drop(server);
    fs::remove_file(path).expect("cleanup");
}

#[test]
fn reverted_source_with_new_timestamp_invalidates_mobile_build() {
    let fixture = Fixture::new();
    let mut files = fixture.sources();
    let path = fixture.0.with_extension("rs");
    fs::write(&path, "fn original() {}").expect("source");
    files.literals.push(path.clone());
    files.mobile_baseline = Some(files.literal_snapshot().expect("baseline"));
    files.verify_mobile_build().expect("unchanged");
    fs::write(&path, "fn modified() {}").expect("edit");
    fs::write(&path, "fn original() {}").expect("revert");
    fs::File::options()
        .write(true)
        .open(&path)
        .expect("open")
        .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_600_000_000))
        .expect("stamp");
    assert!(files.verify_mobile_build().is_err());
    fs::remove_file(path).expect("cleanup");
}

#[test]
fn mobile_sources_must_stay_beneath_the_config_directory() {
    let fixture = Fixture::new();
    let outside = Fixture::new();
    let mut files = fixture.sources();
    let path = outside.0.with_extension("rs");
    fs::write(&path, "fn outside() {}").expect("source");
    files.literals.push(path.clone());
    assert!(files.literal_snapshot().is_err());
    fs::remove_file(path).expect("cleanup");
}

#[cfg(unix)]
#[test]
fn mobile_sources_recheck_replaced_parent_symlinks() {
    let fixture = Fixture::new();
    let outside = Fixture::new();
    let mut files = fixture.sources();
    let dir = fixture.0.with_extension("src");
    fs::create_dir(&dir).expect("directory");
    let path = dir.join("lib.rs");
    fs::write(&path, "fn original() {}").expect("source");
    files.literals.push(path.clone());
    files.mobile_baseline = Some(files.literal_snapshot().expect("baseline"));
    fs::remove_file(&path).expect("remove file");
    fs::remove_dir(&dir).expect("remove directory");
    let parent = outside.0.parent().expect("outside");
    fs::write(parent.join("lib.rs"), "fn outside() {}").expect("source");
    std::os::unix::fs::symlink(parent, &dir).expect("linked parent");
    assert!(files.literal_snapshot().is_err());
    fs::remove_file(&dir).expect("cleanup");
    fs::remove_file(parent.join("lib.rs")).expect("cleanup");
}
