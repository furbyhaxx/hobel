//! Exercise the installed command boundary, including stdout, HTTP, SSE and process shutdown.

use std::error::Error;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use hobel::time::now;

use hobel_cli::args::PreviewArgs;
use serde_json::{Value, json};

type Result<T, E = Box<dyn Error>> = std::result::Result<T, E>;
const HOBEL: &str = env!("CARGO_BIN_EXE_hobel");
const TIMEOUT: Duration = Duration::from_secs(10);
const BROKEN: &str = "screens/a.tsx";
const GOOD: &str = "screens/z.tsx";

struct Preview {
    dir: PathBuf,
    child: Child,
}

impl Drop for Preview {
    fn drop(&mut self) {
        drop(self.child.kill());
        drop(self.child.wait());
        drop(fs::remove_dir_all(&self.dir));
    }
}

fn request(addr: SocketAddr, method: &str, path: &str) -> Result<BufReader<TcpStream>> {
    let mut stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n\r\n"
    )?;
    Ok(BufReader::new(stream))
}

fn get(addr: SocketAddr, path: &str) -> Result<BufReader<TcpStream>> {
    let mut response = request(addr, "GET", path)?;
    assert_eq!(line(&mut response)?, "HTTP/1.1 200 OK");
    while !line(&mut response)?.is_empty() {}
    Ok(response)
}

fn line(reader: &mut impl BufRead) -> Result<String> {
    let mut text = String::new();
    if reader.read_line(&mut text)? == 0 {
        return Err("unexpected EOF".into());
    }
    Ok(text.trim_end().to_owned())
}

fn preview(dir: &Path) -> Command {
    let mut command = Command::new(HOBEL);
    command
        .arg("preview")
        .arg(dir)
        .current_dir(dir)
        .env("PATH", "")
        .stdin(Stdio::null());
    command
}

#[test]
fn headless_bundles_reload_and_match_one_shot_output() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("hobel-preview-{}", std::process::id()));
    fs::create_dir(&dir)?;
    fs::create_dir(dir.join("screens"))?;
    fs::write(dir.join(BROKEN), "// error below\nconst broken = ;")?;
    fs::write(
        dir.join(GOOD),
        "export default { render() { return <text>OK</text>; } };",
    )?;
    fs::write(dir.join("studio.toml"), "name = 'Studio'\n")?;
    let child = preview(&dir)
        .args([
            "--bundles-only",
            "--port",
            "0",
            "--json",
            "--player-dir",
            "absent",
        ])
        .stdout(Stdio::piped())
        .spawn()?;
    let mut run = Preview { dir, child };
    let mut stdout = BufReader::new(run.child.stdout.take().ok_or("missing stdout")?);
    let (tx, rx) = mpsc::sync_channel(1);
    let reader = thread::spawn(move || {
        for _ in 0..4 {
            let Ok(event) = line(&mut stdout) else { break };
            if tx.send(event).is_err() {
                break;
            }
        }
    });
    let event = || -> Result<Value> { Ok(serde_json::from_str(&rx.recv_timeout(TIMEOUT)?)?) };
    let listening = event()?;
    let port = u16::try_from(listening["port"].as_u64().ok_or("missing port")?)?;
    assert_ne!(port, 0);
    assert_eq!(listening, json!({"event":"listening", "port":port}));
    assert_eq!(event()?, json!({"event":"bundle", "rev":1, "errors":1}));
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut sse = get(addr, "/api/events")?;
    assert_eq!(line(&mut sse)?, "event: connected");
    assert_eq!(line(&mut sse)?, "data: {\"rev\":1}");
    assert_eq!(line(&mut sse)?, "");
    for (method, path) in [
        ("GET", "/"),
        ("GET", "/app.js"),
        ("POST", "/api/answers"),
        ("GET", "/api/health"),
    ] {
        assert_eq!(
            line(&mut request(addr, method, path)?)?,
            "HTTP/1.1 404 Not Found"
        );
    }
    let bundle: Value = serde_json::from_reader(get(addr, "/api/bundle")?)?;
    assert_eq!(bundle["files"]["studio.toml"], "name = 'Studio'\n");
    assert_eq!(bundle["errors"][BROKEN]["line"], 2);
    assert_eq!(bundle["errors"][BROKEN]["column"], 16);
    assert!(
        bundle["errors"][BROKEN]["message"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    assert_eq!(bundle.get("error"), Some(&Value::Null));
    assert!(bundle["bytecode"][GOOD].is_string());
    assert!(bundle["bytecode"].get(BROKEN).is_none());
    check_player_and_emit(&run, &bundle)?;
    fs::write(
        run.dir.join(GOOD),
        "export default { render() { return <text>Updated</text>; } };",
    )?;
    assert_eq!(event()?, json!({"event":"bundle", "rev":2, "errors":1}));
    assert_eq!(line(&mut sse)?, "event: reload");
    assert_eq!(line(&mut sse)?, "id: 2");
    let data = line(&mut sse)?;
    let updated: Value =
        serde_json::from_str(data.strip_prefix("data: ").ok_or("missing SSE bundle")?)?;
    assert_eq!(updated["errors"], bundle["errors"]);
    assert_ne!(updated["bytecode"][GOOD], bundle["bytecode"][GOOD]);
    fs::write(run.dir.join(BROKEN), "export default {};")?;
    assert_eq!(event()?, json!({"event":"bundle", "rev":3, "errors":0}));
    reader.join().map_err(|_| "stdout reader failed")?;
    fs::write(run.dir.join("studio.toml"), "name = 'New studio'\n")?;
    let deadline = now() + TIMEOUT;
    while run.child.try_wait()?.is_none() {
        assert!(now() < deadline, "closed stdout did not stop preview");
        thread::sleep(Duration::from_millis(25));
    }
    assert!(run.child.wait()?.success());
    assert!(TcpStream::connect_timeout(&addr, TIMEOUT).is_err());
    Ok(())
}

fn check_player_and_emit(run: &Preview, bundle: &Value) -> Result<()> {
    let output = preview(&run.dir)
        .args(["--emit-bundle", "preview.bundle", "--no-watch"])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let emitted: Value = serde_json::from_slice(&fs::read(run.dir.join("preview.bundle"))?)?;
    assert_eq!(&emitted, bundle);
    let json = hobel_cli::preview::collect_bundle(&run.dir, None, &[], &PreviewArgs::default(), 1)
        .map_err(|e| e.message)?;
    let player: Value = serde_json::from_str(&json)?;
    assert_eq!(player["errors"], bundle["errors"]);
    assert!(
        player["error"]
            .as_str()
            .is_some_and(|e| e.starts_with(BROKEN))
    );
    Ok(())
}

#[test]
fn version_json_reports_build_and_bundle_revisions() -> Result<()> {
    let output = Command::new(HOBEL).args(["--version", "--json"]).output()?;
    assert!(output.status.success());
    let version: Value = serde_json::from_slice(&output.stdout)?;
    let rev = version["rev"].as_str().ok_or("missing build revision")?;
    assert_eq!(rev.len(), 40);
    assert!(rev.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(version["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(version["format"], 1);
    Ok(())
}

#[cfg(feature = "snapshot")]
mod snapshots {
    use super::*;
    #[cfg(debug_assertions)]
    use hobel::{App, AppSpec, Cx, El};
    #[cfg(debug_assertions)]
    use hobel_preview::{PreviewSurface, Sources, SurfaceOptions, Viewport};

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str, source: &str) -> Result<Self> {
            let dir = std::env::temp_dir().join(format!("hobel-{name}-{}", std::process::id()));
            fs::create_dir(&dir)?;
            let folder = Self(dir);
            fs::write(folder.0.join("init.tsx"), source)?;
            Ok(folder)
        }

        fn command(&self) -> Command {
            let mut command = preview(&self.0);
            command.args(["--snapshot", "out", "--entry", "init.tsx", "--json"]);
            command
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.0));
        }
    }

    #[test]
    fn snapshot_checks_generated_labels_gradients_and_unknown_ink_without_a_tree() -> Result<()> {
        let folder = Folder::new(
            "snapshot-contrast",
            r##"export default {render(){return (
<col key="page" fill="#ffffff" gap={12}>
  <text key="low" color="#eeeeee">Sample</text>
  <button key="submit" variant="primary" fill="#2563eb" label="Sign in" />
  <text key="pass" color="#000000">Readable</text>
  <text key="gradient" gradient={["#000000","#ffffff","#000000"]} color="#ffffff">Gradient</text>
  <rich key="mixed">Plain { { text: "red", color: "#ff0000" } }</rich>
  <col key="dim" opacity={0.25}><text key="faded" color="#000000">Faded</text></col>
  <button key="muted" variant="primary" disabled={true} label="Cancel" />
</col>);}};"##,
        )?;
        let mut expected = None;
        for tree in [true, false] {
            let mut command = folder.command();
            if tree {
                command.arg("--tree");
            }
            let output = command.args(["--size", "1440x900"]).output()?;
            let report: Value = serde_json::from_slice(&output.stdout)?;
            assert!(output.status.success(), "{report}");
            let findings = report["findings"].as_array().ok_or("missing findings")?;
            let issue = |line: u64| {
                findings
                    .iter()
                    .find(|f| f["kind"] == "contrast" && f["line"] == line)
            };
            let low = issue(3).ok_or_else(|| format!("missing low contrast: {report}"))?;
            assert_eq!(low["key_path"], json!(["page", "low"]));
            assert_eq!(low["size"], "1440x900@1");
            assert_eq!(low["file"], "init.tsx");
            assert_eq!(
                low["message"],
                "text contrast 1.16:1 is below 4.5:1 (text #eeeeee, background #ffffff): \"Sample\""
            );
            assert!(issue(5).is_none(), "{report}");
            assert!(
                issue(6).is_some_and(|f| f["message"]
                    .as_str()
                    .is_some_and(|m| m.starts_with("text contrast 1.")
                        && m.contains("text #ffffff, background #"))),
                "{report}"
            );
            assert!(
                issue(7).is_some_and(|f| f["message"].as_str().is_some_and(
                    |m| m.starts_with("text contrast unknown (text unknown, background unknown): ")
                )),
                "{report}"
            );
            assert!(
                issue(8).is_some_and(|f| f["message"]
                    .as_str()
                    .is_some_and(|m| m.contains("text #bfbfbf"))),
                "{report}"
            );
            assert!(issue(9).is_none(), "{report}");
            let nodes = &report["pictures"][0]["tree"];
            if tree {
                let button = &nodes[2];
                assert_eq!(button["text"], "Sign in");
                assert_eq!(button["key_path"], json!(["page", "submit"]));
                let pair = &button["contrast"];
                let ratio = pair["ratio"]
                    .as_f64()
                    .ok_or_else(|| format!("missing button paint: {report}"))?;
                assert_eq!(pair["foreground"], "#ffffff");
                let bg =
                    hobel::color::hex(pair["background"].as_str().ok_or("missing ink backdrop")?)
                        .ok_or("invalid background colour")?;
                let expected_ratio = 1.05 / (0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b + 0.05);
                assert!(
                    (ratio - f64::from(expected_ratio)).abs() < 0.0001,
                    "{report}"
                );
                assert!((3.65..3.9).contains(&ratio), "{report}");
                assert_eq!(
                    issue(4).ok_or("missing button finding")?["key_path"],
                    button["key_path"]
                );
                let pass = &nodes[3]["contrast"];
                assert_eq!(pass["foreground"], "#000000");
                assert_eq!(pass["background"], "#ffffff");
                assert!(
                    pass["ratio"]
                        .as_f64()
                        .is_some_and(|r| (21.0 - r).abs() < 0.00001)
                );
                expected = Some(findings.clone());
            } else {
                assert!(nodes.is_null());
                assert_eq!(expected.as_ref(), Some(findings));
            }
        }
        Ok(())
    }

    #[test]
    fn snapshot_links_geometry_and_accessibility_findings_to_authored_nodes() -> Result<()> {
        let folder = Folder::new(
            "snapshot-findings",
            r##"export default {render(){return (
          <col key="panel" w={80} h={40} fill="#ffffff">
            <text key="caption" w={200} h={80} color="#c0c0c0">Low contrast</text>
            <button key="empty" />
            {[1,2].map(n => <text>{n}</text>)}
          </col>);}};"##,
        )?;
        fs::write(folder.0.join("other.tsx"), "export default <buton />;")?;
        let output = folder.command().args(["--size", "390x844"]).output()?;
        let report: Value = serde_json::from_slice(&output.stdout)?;
        assert!(output.status.success(), "{report}");
        let issues = report["findings"].as_array().ok_or("missing findings")?;
        for (kind, line) in [
            ("overflow", 2),
            ("contrast", 3),
            ("missing_label", 4),
            ("touch_target", 4),
            ("missing_key", 5),
        ] {
            assert!(
                issues
                    .iter()
                    .any(|i| i["kind"] == kind && i["line"] == line),
                "{report}"
            );
        }
        assert!(issues.iter().any(|i| {
            i["key_path"] == json!(["panel"])
                && i["message"]
                    .as_str()
                    .is_some_and(|s| s.contains("120.0 pt"))
        }));
        assert!(!issues.iter().any(|i| i["file"] == "other.tsx"));
        assert!(report["pictures"][0].get("tree").is_none());
        Ok(())
    }

    #[test]
    fn snapshot_reports_script_error_with_line_and_no_picture() -> Result<()> {
        let folder = Folder::new(
            "snapshot-error",
            "export default { render() {\n throw new Error('bad screen');\n} };",
        )?;
        let output = folder.command().output()?;
        let report: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(output.status.code(), Some(1), "{report}");
        assert_eq!(report["pictures"], json!([]));
        assert_eq!(report["findings"][0]["line"], 2, "{report}");
        assert!(
            report["findings"][0]["message"]
                .as_str()
                .is_some_and(|s| s.contains("bad screen"))
        );
        Ok(())
    }

    #[test]
    fn snapshot_preserves_state_and_suggests_the_catalog_prop() -> Result<()> {
        let folder = Folder::new(
            "snapshot-prop",
            r#"const preview = require("@hobel/preview");
export default { render() { return <col key="page">
  <button key="send" label={preview.state()} lable="typo" />
</col>; } };"#,
        )?;
        let output = folder
            .command()
            .args([
                "--size",
                "390x844@3",
                "--size",
                "900x700",
                "--tree",
                "--state",
                "Ready",
            ])
            .output()?;
        let report: Value = serde_json::from_slice(&output.stdout)?;
        assert!(output.status.success(), "{report}");
        let pictures = report["pictures"].as_array().ok_or("missing pictures")?;
        assert_eq!(pictures.len(), 2);
        for (picture, expected) in pictures.iter().zip([(1170, 2532), (900, 700)]) {
            let path = folder
                .0
                .join(picture["path"].as_str().ok_or("missing path")?);
            assert_eq!(image::image_dimensions(path)?, expected);
            let button = &picture["tree"][1];
            assert_eq!(button["key_path"], json!(["page", "send"]), "{report}");
            assert_eq!(button["source"]["line"], 3);
            assert_eq!(button["text"], "Ready");
        }
        assert!(
            report["findings"]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| {
                    item["kind"] == "unknown_prop"
                        && item["line"] == 3
                        && item["message"]
                            .as_str()
                            .is_some_and(|s| s.contains("lable") && s.contains("label"))
                })),
            "{report}"
        );
        Ok(())
    }

    #[test]
    #[cfg(debug_assertions)]
    fn snapshot_matches_the_app_screenshot_at_phone_scale() -> Result<()> {
        const SOURCE: &str = r#"export default { render() { return <col pad={16} gap={10}>
          <text>Project setup</text><button key="save" label="Save" />
        </col>; } };"#;
        struct Screen(PreviewSurface<Screen>);
        fn init() -> Screen {
            Screen(PreviewSurface::from_sources(
                Sources::new().with("init.tsx", SOURCE).entry("init.tsx"),
                Viewport::phone(),
                SurfaceOptions::new(),
            ))
        }
        fn view(s: &Screen, cx: &mut Cx<Screen>) -> El {
            s.0.view(cx)
        }
        let folder = Folder::new("snapshot-pixels", SOURCE)?;
        let reference = folder.0.join("reference.png");
        App::new(AppSpec::new("Reference", (390.0, 844.0), init, view))
            .args([
                "--snap".into(),
                reference.to_string_lossy().into_owned(),
                "--scale".into(),
                "3".into(),
                "--theme".into(),
                "light".into(),
                "--settle".into(),
            ])
            .try_run()?;
        let output = folder
            .command()
            .args(["--size", "390x844@3", "--light"])
            .output()?;
        let report: Value = serde_json::from_slice(&output.stdout)?;
        assert!(output.status.success(), "{report}");
        let pixels = image::open(
            folder.0.join(
                report["pictures"][0]["path"]
                    .as_str()
                    .ok_or("missing PNG")?,
            ),
        )?
        .into_rgba8();
        let expected = image::open(reference)?.into_rgba8();
        assert_eq!(pixels.dimensions(), (1170, 2532));
        assert_eq!(pixels.dimensions(), expected.dimensions());
        let max_delta = pixels
            .as_raw()
            .iter()
            .zip(expected.as_raw())
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert_eq!(max_delta, Some(0));
        Ok(())
    }
}
