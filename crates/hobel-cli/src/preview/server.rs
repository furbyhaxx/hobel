//! HTTP + Server-Sent Events (SSE) dev server for `hobel preview`.
//!
//! Endpoints:
//! - `GET /` — HTML shell that boots the cached Hobel WASM player and opens `EventSource("/api/events")`
//! - `GET /api/bundle` — current JSON `BundlePayload`
//! - `GET /api/events` — SSE stream emitting `event: reload` on every watched file change
//! - `POST /api/answers` — appends `{ seq, ts_ms, payload }` to `answers.jsonl` and returns `{ ok, seq }`
//! - `GET /api/answers` — returns all submitted records as JSON
//! - `POST /api/draft` & `GET /api/draft` — saves/loads the latest draft JSON
//! - `GET /api/health` — returns `{ ok, rev, answers }`
//! - `GET /<asset>` — serves `app.js`, `app_bg.wasm`, and font assets from the cached player directory

#![allow(clippy::disallowed_methods)]

use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::CliError;

/// Shared state across the preview HTTP threads, SSE subscribers, and file watcher.
pub struct PreviewShared {
    bundle: Mutex<BundleState>,
    bundle_cv: Condvar,
    answers_lock: Mutex<()>,
    answer_seq: AtomicU64,
    answers_path: PathBuf,
    draft: Mutex<Value>,
    player_dir: Option<PathBuf>,
    title: String,
    active_sse: AtomicU64,
}

struct BundleState {
    rev: u64,
    json: String,
}

impl PreviewShared {
    /// Create a preview with the browser player and answer endpoints enabled.
    pub fn new(
        initial_json: String,
        answers_path: PathBuf,
        player_dir: PathBuf,
        title: String,
    ) -> Self {
        Self {
            answer_seq: AtomicU64::new(count_existing_lines(&answers_path)),
            answers_path,
            player_dir: Some(player_dir),
            title,
            ..Self::bundles_only(initial_json)
        }
    }

    pub(super) fn bundles_only(initial_json: String) -> Self {
        Self {
            bundle: Mutex::new(BundleState {
                rev: 1,
                json: initial_json,
            }),
            bundle_cv: Condvar::new(),
            answers_lock: Mutex::new(()),
            answer_seq: AtomicU64::new(0),
            answers_path: PathBuf::new(),
            draft: Mutex::new(Value::Null),
            player_dir: None,
            title: String::new(),
            active_sse: AtomicU64::new(0),
        }
    }

    pub(super) fn player_paths(&self) -> Option<(&Path, &Path)> {
        Some((self.player_dir.as_deref()?, &self.answers_path))
    }

    /// Publishes a refreshed bundle JSON string and wakes all connected SSE browser clients.
    pub fn publish_bundle(&self, rev: u64, json: String) -> u64 {
        if let Ok(mut guard) = self.bundle.lock() {
            guard.rev = rev;
            guard.json = json;
            self.bundle_cv.notify_all();
        }
        self.active_sse.load(Ordering::Relaxed)
    }

    pub fn current_bundle(&self) -> (u64, String) {
        self.bundle
            .lock()
            .map(|g| (g.rev, g.json.clone()))
            .unwrap_or_else(|_| (0, "{}".to_owned()))
    }

    /// Appends one JSONL answer record to `answers_path` and returns its 1-based sequence number.
    pub fn append_answer(&self, payload: Value) -> Result<u64, String> {
        let _guard = self.answers_lock.lock().map_err(|e| e.to_string())?;
        let seq = self.answer_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let ts_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let record = json!({
            "seq": seq,
            "ts_ms": ts_ms,
            "payload": payload,
        });
        let line = serde_json::to_string(&record).map_err(|e| e.to_string())?;
        if let Some(parent) = self.answers_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.answers_path)
            .map_err(|e| format!("open {}: {e}", self.answers_path.display()))?;
        writeln!(file, "{line}").map_err(|e| e.to_string())?;
        file.flush().map_err(|e| e.to_string())?;
        Ok(seq)
    }

    /// Reads all JSONL answer records written so far.
    pub fn read_answers(&self) -> Vec<Value> {
        let Ok(raw) = fs::read_to_string(&self.answers_path) else {
            return Vec::new();
        };
        raw.lines()
            .filter(|l| !l.trim().is_empty())
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .collect()
    }
}

/// Running preview HTTP + SSE server.
pub struct PreviewServer {
    pub addr: SocketAddr,
    stop: Arc<AtomicBool>,
    shared: Arc<PreviewShared>,
    handle: Option<JoinHandle<()>>,
}

impl PreviewServer {
    pub fn start(host: &str, port: u16, shared: Arc<PreviewShared>) -> Result<Self, CliError> {
        let listener = TcpListener::bind((host, port)).map_err(|e| {
            CliError::new(format!(
                "could not bind hobel preview server on {host}:{port}: {e} (try --port 0)"
            ))
        })?;
        let addr = listener
            .local_addr()
            .map_err(|e| CliError::new(format!("could not read bound address: {e}")))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| CliError::new(format!("could not configure listener: {e}")))?;

        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let shared_loop = Arc::clone(&shared);

        let handle = thread::spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let sh = Arc::clone(&shared_loop);
                        let st = Arc::clone(&stop_flag);
                        thread::spawn(move || {
                            drop(handle_connection(stream, sh, st));
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20));
                    }
                    Err(_) => {
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            }
        });

        Ok(Self {
            addr,
            stop,
            shared,
            handle: Some(handle),
        })
    }

    pub fn display_url(&self, requested_host: &str) -> String {
        let host = if requested_host == "0.0.0.0" || requested_host == "::" {
            "localhost"
        } else {
            requested_host
        };
        format!("http://{host}:{}", self.addr.port())
    }

    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.shared.bundle_cv.notify_all();
        drop(TcpStream::connect(self.addr));
        if let Some(h) = self.handle.take() {
            drop(h.join());
        }
    }
}

impl Drop for PreviewServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn handle_connection(
    mut stream: TcpStream,
    shared: Arc<PreviewShared>,
    stop: Arc<AtomicBool>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(15))).ok();

    let Some(req) = read_http_request(&mut stream)? else {
        return Ok(());
    };
    let path = req.target.split('?').next().unwrap_or("/");
    match (req.method.as_str(), path) {
        ("GET" | "HEAD", "/api/bundle") => {
            let (_, json) = shared.current_bundle();
            return write_response(
                &mut stream,
                "200 OK",
                "application/json",
                json.as_bytes(),
                req.method == "HEAD",
            );
        }
        ("GET", "/api/events") => return stream_sse(stream, shared, stop),
        _ => {}
    }
    let Some(player_dir) = &shared.player_dir else {
        return write_response(
            &mut stream,
            "404 Not Found",
            "text/plain",
            b"Not Found",
            req.method == "HEAD",
        );
    };

    match (req.method.as_str(), path) {
        ("OPTIONS", _) => write_response(
            &mut stream,
            "204 No Content",
            "text/plain",
            b"",
            false,
        ),
        ("GET" | "HEAD", "/favicon.ico") => write_response(
            &mut stream,
            "204 No Content",
            "image/x-icon",
            b"",
            false,
        ),
        ("GET" | "HEAD", "/") | ("GET" | "HEAD", "/index.html") => {
            let html = render_preview_html(&shared.title);
            write_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                html.as_bytes(),
                req.method == "HEAD",
            )
        }
        ("GET" | "HEAD", "/api/health") => {
            let (rev, _) = shared.current_bundle();
            let body = json!({
                "ok": true,
                "rev": rev,
                "answers": shared.answers_path.display().to_string(),
            })
            .to_string();
            write_response(
                &mut stream,
                "200 OK",
                "application/json",
                body.as_bytes(),
                req.method == "HEAD",
            )
        }
        ("GET" | "HEAD", "/api/answers") => {
            let body = serde_json::to_string(&shared.read_answers()).unwrap_or_else(|_| "[]".into());
            write_response(
                &mut stream,
                "200 OK",
                "application/json",
                body.as_bytes(),
                req.method == "HEAD",
            )
        }
        ("POST", "/api/answers") => {
            let parsed: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(err) => {
                    let msg = json!({ "ok": false, "error": format!("invalid JSON: {err}") }).to_string();
                    return write_response(
                        &mut stream,
                        "400 Bad Request",
                        "application/json",
                        msg.as_bytes(),
                        false,
                    );
                }
            };
            match shared.append_answer(parsed) {
                Ok(seq) => {
                    let msg = json!({ "ok": true, "seq": seq }).to_string();
                    write_response(&mut stream, "200 OK", "application/json", msg.as_bytes(), false)
                }
                Err(err) => {
                    let msg = json!({ "ok": false, "error": err }).to_string();
                    write_response(
                        &mut stream,
                        "500 Internal Server Error",
                        "application/json",
                        msg.as_bytes(),
                        false,
                    )
                }
            }
        }
        ("GET" | "HEAD", "/api/draft") => {
            let body = shared
                .draft
                .lock()
                .ok()
                .map(|g| g.to_string())
                .unwrap_or_else(|| "null".to_owned());
            write_response(
                &mut stream,
                "200 OK",
                "application/json",
                body.as_bytes(),
                req.method == "HEAD",
            )
        }
        ("POST", "/api/draft") => {
            let parsed: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            if let Ok(mut g) = shared.draft.lock() {
                *g = parsed;
            }
            write_response(
                &mut stream,
                "200 OK",
                "application/json",
                br#"{"ok":true}"#,
                false,
            )
        }
        ("GET" | "HEAD", static_path) => {
            serve_static_asset(&mut stream, player_dir, static_path, req.method == "HEAD")
        }
        _ => write_response(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain",
            b"Method Not Allowed",
            false,
        ),
    }
}

fn stream_sse(
    mut stream: TcpStream,
    shared: Arc<PreviewShared>,
    stop: Arc<AtomicBool>,
) -> std::io::Result<()> {
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok();
    let header = "HTTP/1.1 200 OK\r\n\
Content-Type: text/event-stream\r\n\
Cache-Control: no-cache\r\n\
Connection: keep-alive\r\n\
Cross-Origin-Opener-Policy: same-origin\r\n\
Cross-Origin-Embedder-Policy: require-corp\r\n\r\n";
    stream.write_all(header.as_bytes())?;
    stream.flush()?;

    shared.active_sse.fetch_add(1, Ordering::Relaxed);
    struct DropGuard(Arc<PreviewShared>);
    impl Drop for DropGuard {
        fn drop(&mut self) {
            self.0.active_sse.fetch_sub(1, Ordering::Relaxed);
        }
    }
    let _guard = DropGuard(Arc::clone(&shared));

    let mut last_rev = shared
        .bundle
        .lock()
        .map_err(|_| std::io::Error::other("preview bundle lock poisoned"))?
        .rev;
    stream.write_all(format!("event: connected\ndata: {{\"rev\":{last_rev}}}\n\n").as_bytes())?;
    stream.flush()?;

    while !stop.load(Ordering::Relaxed) {
        let next = {
            let Ok(guard) = shared.bundle.lock() else {
                break;
            };
            if guard.rev > last_rev {
                Some((guard.rev, guard.json.clone()))
            } else {
                match shared.bundle_cv.wait_timeout(guard, Duration::from_secs(15)) {
                    Ok((g, _)) if g.rev > last_rev => Some((g.rev, g.json.clone())),
                    Ok(_) => None,
                    Err(_) => break,
                }
            }
        };

        if let Some((rev, json)) = next {
            last_rev = rev;
            let frame = format!("event: reload\nid: {rev}\ndata: {json}\n\n");
            if stream.write_all(frame.as_bytes()).is_err() || stream.flush().is_err() {
                break;
            }
        } else if stream.write_all(b": keepalive\n\n").is_err() || stream.flush().is_err() {
            break;
        }
    }
    Ok(())
}

fn serve_static_asset(
    stream: &mut TcpStream,
    root: &Path,
    path: &str,
    head_only: bool,
) -> std::io::Result<()> {
    let Some(file_path) = resolve_safe_path(root, path) else {
        return write_response(stream, "403 Forbidden", "text/plain", b"Forbidden", head_only);
    };
    if let Ok(bytes) = fs::read(&file_path) {
        return write_response(
            stream,
            "200 OK",
            mime_type(&file_path),
            &bytes,
            head_only,
        );
    }
    if let Some(name) = file_path.file_name().and_then(|s| s.to_str())
        && matches!(name, "Inter-Regular.ttf" | "Inter-Medium.ttf" | "Inter-SemiBold.ttf")
    {
        let ws_root = option_env!("HOBEL_WORKSPACE_ROOT").unwrap_or("");
        if !ws_root.is_empty() {
            let fallback = Path::new(ws_root).join("crates/hobel/assets/web").join(name);
            if let Ok(bytes) = fs::read(&fallback) {
                return write_response(stream, "200 OK", "font/ttf", &bytes, head_only);
            }
        }
    }
    write_response(stream, "404 Not Found", "text/plain", b"Not Found", head_only)
}

struct HttpRequest {
    method: String,
    target: String,
    body: Vec<u8>,
}

fn read_http_request(stream: &mut TcpStream) -> std::io::Result<Option<HttpRequest>> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
    let mut header_end: Option<usize> = None;

    while header_end.is_none() {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = find_header_end(&buf) {
            header_end = Some(pos);
        }
        if buf.len() > 64 * 1024 {
            return Ok(None);
        }
    }

    let Some(end) = header_end else {
        return Ok(None);
    };
    let header_text = String::from_utf8_lossy(&buf[..end]);
    let mut lines = header_text.lines();
    let Some(first) = lines.next() else {
        return Ok(None);
    };
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_owned();
    let target = parts.next().unwrap_or("/").to_owned();

    let mut content_len: usize = 0;
    for line in lines {
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
            && let Ok(n) = v.trim().parse::<usize>()
        {
            content_len = n.min(8 * 1024 * 1024);
        }
    }

    let body_start = end + 4;
    let mut body = buf[body_start..].to_vec();
    while body.len() < content_len {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_len);

    Ok(Some(HttpRequest {
        method,
        target,
        body,
    }))
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    head_only: bool,
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\n\
Content-Type: {content_type}\r\n\
Content-Length: {}\r\n\
Cache-Control: no-store\r\n\
Cross-Origin-Opener-Policy: same-origin\r\n\
Cross-Origin-Embedder-Policy: require-corp\r\n\
Access-Control-Allow-Origin: *\r\n\
Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
Access-Control-Allow-Headers: Content-Type\r\n\
Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    if !head_only && !body.is_empty() {
        stream.write_all(body)?;
    }
    stream.flush()
}

fn resolve_safe_path(root: &Path, request_path: &str) -> Option<PathBuf> {
    let trimmed = request_path.trim_start_matches('/');
    let mut rel = PathBuf::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(part) => rel.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(root.join(rel))
}

fn mime_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ttf") => "font/ttf",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn count_existing_lines(path: &Path) -> u64 {
    fs::read_to_string(path)
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count() as u64)
        .unwrap_or(0)
}

/// HTML shell that boots the cached Hobel WASM player and streams live SSE reloads directly into
/// `hobel_preview_reload` without ever restarting the GPU renderer or losing user input.
pub fn render_preview_html(title: &str) -> String {
    let safe_title = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no,viewport-fit=cover">
<meta name="color-scheme" content="light dark">
<title>{safe_title}</title>
<style>
html,body{{margin:0;width:100%;height:100%;overflow:hidden;overscroll-behavior:none;touch-action:none;background:#111318;color:#e4e7ee}}
#hobel-preview-status{{position:fixed;inset:0;display:flex;align-items:center;justify-content:center;font:14px/1.5 system-ui,-apple-system,sans-serif;pointer-events:none}}
</style>
<div id="hobel-preview-status">Starting Hobel Preview…</div>
<script type="module">
const statusEl = document.querySelector('#hobel-preview-status');
try {{
    const mod = await import('./app.js');
    await mod.default({{ module_or_path: './app_bg.wasm' }});
    statusEl?.remove();
    window.__hobelPreview = {{
        reload: (json) => mod.hobel_preview_reload(typeof json === 'string' ? json : JSON.stringify(json)),
        catalog: () => JSON.parse(mod.hobel_preview_catalog()),
        reloads: 0,
    }};
    const es = new EventSource('/api/events');
    es.addEventListener('reload', (ev) => {{
        const ok = mod.hobel_preview_reload(ev.data);
        window.__hobelPreview.reloads += 1;
        window.__hobelPreview.lastRev = Number(ev.lastEventId || 0);
        window.__hobelPreview.lastOk = ok;
    }});
}} catch (error) {{
    if (statusEl) statusEl.textContent = 'Hobel Preview failed: ' + String(error);
    console.error(error);
}}
</script>
</html>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http_req(addr: SocketAddr, raw: &str) -> String {
        let mut s = TcpStream::connect(addr).expect("connect");
        s.set_read_timeout(Some(Duration::from_secs(3))).ok();
        s.write_all(raw.as_bytes()).expect("write");
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    #[test]
    fn preview_server_serves_bundle_and_appends_answers_jsonl() {
        let tmp = std::env::temp_dir().join(format!(
            "hobel-preview-srv-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&tmp).unwrap();
        let answers = tmp.join("answers.jsonl");
        let shared = Arc::new(PreviewShared::new(
            r#"{"rev":1,"entry":"init.tsx","files":{"init.tsx":"export default {}"}}"#.to_owned(),
            answers.clone(),
            tmp.clone(),
            "Test Preview".to_owned(),
        ));
        let mut srv = PreviewServer::start("127.0.0.1", 0, Arc::clone(&shared)).unwrap();

        let bundle_resp = http_req(
            srv.addr,
            "GET /api/bundle HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
        assert!(bundle_resp.starts_with("HTTP/1.1 200 OK"));
        assert!(bundle_resp.contains("\"entry\":\"init.tsx\""));

        let body = r#"{"round":1,"choice":"b","notes":"looks sharp"}"#;
        let post_resp = http_req(
            srv.addr,
            &format!(
                "POST /api/answers HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ),
        );
        assert!(post_resp.contains("\"ok\":true"));
        assert!(post_resp.contains("\"seq\":1"));

        let saved = fs::read_to_string(&answers).unwrap();
        assert!(saved.contains("\"choice\":\"b\""));
        assert!(saved.contains("\"notes\":\"looks sharp\""));

        srv.shutdown();
        let _ = fs::remove_dir_all(&tmp);
    }
}
