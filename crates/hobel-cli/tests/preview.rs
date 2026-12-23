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
