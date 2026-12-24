use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hobel_cli::args::{
    parse, AuditArgs, BuildTarget, Command, CreateArgs, MobilePreview, Platform,
};
use hobel_cli::audit::{audit_dir, audit_source};
use hobel_cli::config::{resolve_run_config, RunOverrides, CONFIG_FILE_NAME};
use hobel_cli::new;
use hobel_cli::web::render_index_html;
use hobel_cli::web_server::DevHttpServer;

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    #[allow(clippy::unwrap_used)]
    fn new(tag: &str) -> Self {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "hobel-cli-web-audit-{tag}-{}-{id}",
            std::process::id()
        ));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn svec(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn parse_verb_first_web_build_and_builtin_dev_http_server() {
    let build = parse(&svec(&[
        "hobel",
        "build",
        "web",
        "--manifest-path",
        "app/Cargo.toml",
        "-p",
        "demo",
        "-F",
        "webgl,foo",
        "--out",
        "dist",
        "--opt",
        "--no-html",
        "--names",
    ]))
    .unwrap();
    match build {
        Command::Build(b) => {
            assert_eq!(b.target, BuildTarget::Web);
            assert_eq!(b.package.as_deref(), Some("demo"));
            assert_eq!(b.features, svec(&["webgl", "foo"]));
            assert_eq!(b.out, Some(PathBuf::from("dist")));
            assert!(b.opt && b.no_html && b.names);
        }
        other => panic!("expected Build, got {other:?}"),
    }

    let dev = parse(&svec(&[
        "hobel",
        "run",
        "-d",
        "web",
        "--web-port=9090",
        "--open",
    ]))
    .unwrap();
    match dev {
        Command::Run(r) => {
            assert_eq!(r.device.as_deref(), Some("web"));
            assert_eq!(r.web_port, Some(9090));
            assert!(r.open);
        }
        other => panic!("expected Run, got {other:?}"),
    }

    assert!(render_index_html(true, "A", false).contains("reload.js"));
    let page = render_index_html(false, "A & B", true);
    assert!(!page.contains("reload.js"));
    assert!(page.contains("<title>A &amp; B</title>"));
    assert!(page.contains("rel=\"manifest\""));
    assert!(!render_index_html(false, "A", false).contains("rel=\"icon\""));

    // Verify built-in pure-Rust DevHttpServer serves HTML/WASM with COOP/COEP headers and blocks traversal.
    let tmp = TempDir::new("http-srv");
    fs::write(tmp.path().join("index.html"), b"<h1>Hobel Web</h1>").unwrap();
    fs::write(tmp.path().join("app_bg.wasm"), b"\0asm\x01\0\0\0").unwrap();
    let mut srv = DevHttpServer::start(tmp.path().to_path_buf(), 0).unwrap();

    let fetch = |req_path: &str| -> String {
        let mut s = TcpStream::connect(srv.addr).unwrap();
        write!(s, "GET {req_path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    };

    let root_resp = fetch("/");
    assert!(root_resp.starts_with("HTTP/1.1 200 OK"), "{root_resp}");
    assert!(root_resp.contains("Content-Type: text/html; charset=utf-8"));
    assert!(root_resp.contains("Cross-Origin-Opener-Policy: same-origin"));
    assert!(root_resp.contains("<h1>Hobel Web</h1>"));

    let wasm_resp = fetch("/app_bg.wasm?v=123");
    assert!(wasm_resp.starts_with("HTTP/1.1 200 OK"));
    assert!(wasm_resp.contains("Content-Type: application/wasm"));

    let blocked = fetch("/../secret.txt");
    assert!(blocked.starts_with("HTTP/1.1 403 Forbidden"), "{blocked}");

    srv.shutdown();
}

#[test]
fn parse_audit_and_detect_static_performance_findings() {
    let cmd = parse(&svec(&["hobel", "audit", "--strict", "src"])).unwrap();
    assert_eq!(
        cmd,
        Command::Audit(AuditArgs {
            path: Some(PathBuf::from("src")),
            strict: true,
        })
    );

    let tmp = TempDir::new("audit-fixture");
    fs::create_dir_all(tmp.path().join("src")).unwrap();
    fs::create_dir_all(tmp.path().join("target")).unwrap();

    fs::write(
        tmp.path().join("src/bad.rs"),
        r#"
use std::collections::HashMap;
static CACHE: HashMap<String, Vec<u8>> = HashMap::new();

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let _ = std::fs::read_to_string("config.toml");
    let _ = cx.window_layout("pane");
    let r = cx.layout("box");
    let _w = r[2];
    tx.wake_after(Duration::from_millis(16));
    let list = col().virtualize(40.0).child(text("row"));
    list.on_layout(|_, _| {})
        .on_hover(|_| {})
}

#[cfg(test)]
mod tests {
    fn ignored() {
        let _ = std::fs::read_to_string("ok-in-tests.txt");
    }
}
"#,
    )
    .unwrap();

    fs::write(
        tmp.path().join("target/generated.rs"),
        "fn view() { let _ = std::fs::read_to_string(\"skip\"); }\n",
    )
    .unwrap();

    let findings = audit_dir(tmp.path()).unwrap();
    let checks: Vec<&str> = findings.iter().map(|f| f.check).collect();
    assert!(checks.contains(&"blocking call near view/poll/init"));
    assert!(checks.contains(&"virtualize over built rows"));
    assert!(checks.contains(&"wake_after <= 33 ms, unconditional"));
    assert!(checks.contains(&"layout rect read for one size"));
    assert!(checks.contains(&"static map cache with no eviction in file"));
    assert!(checks.contains(&"window_layout read (re-runs each scroll frame)"));
    assert!(checks.contains(&"layout handler without live_only"));
    assert!(checks.contains(&"hover kept in state"));
    assert!(findings.iter().all(|f| !f.file.starts_with("target/")));

    let mut clean = Vec::new();
    audit_source(
        "src/clean.rs",
        r#"
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let _size = cx.layout_size("box");
    let panel = col().on_layout_tx(|_, _, tx| { tx.live_only(); });
    let chart = BarChart::new().hovered(s.bar).on_hover(|s: &mut State, bar| s.bar = bar);
    let card = HoverCard::new("preview").on_hover(
        move |s: &mut State, over| s.open = over,
    );
    panel.child(chart.build(k)).child(card.build(k))
}
"#,
        &mut clean,
    );
    assert!(clean.is_empty(), "expected clean file, got {clean:?}");
}

#[test]
fn run_mobile_flag_forwards_mobile_preset_to_app_args() {
    let parsed_default = parse(&svec(&["hobel", "run", "--mobile"])).unwrap();
    match parsed_default {
        Command::Run(d) => assert_eq!(d.mobile, Some(MobilePreview::Phone)),
        other => panic!("expected Run, got {other:?}"),
    }
    let parsed_tablet = parse(&svec(&[
        "hobel",
        "run",
        "--mobile=tablet",
        "--",
        "--scene",
        "on",
    ]))
    .unwrap();
    match parsed_tablet {
        Command::Run(d) => {
            assert_eq!(d.mobile, Some(MobilePreview::Tablet));
            assert_eq!(d.app_args, svec(&["--scene", "on"]));
        }
        other => panic!("expected Run, got {other:?}"),
    }
    assert!(parse(&svec(&["hobel", "run", "--mobile=watch"])).is_err());

    let tmp = TempDir::new("run-mobile");
    fs::create_dir_all(tmp.path().join("src")).unwrap();
    fs::write(tmp.path().join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(
        tmp.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    let cfg = resolve_run_config(
        &RunOverrides {
            jobs: Some(2),
            mobile: Some(MobilePreview::Tablet),
            app_args: svec(&["--scene", "on"]),
            ..RunOverrides::default()
        },
        tmp.path(),
    )
    .unwrap();
    assert_eq!(cfg.app_args, svec(&["--mobile=tablet", "--scene", "on"]));
}

#[test]
fn hobel_create_multiplatform_scaffolds_desktop_android_and_web_targets() {
    let cmd = parse(&svec(&[
        "hobel",
        "create",
        "mobile-app",
        "--platforms",
        "desktop,android,web",
        "--no-git",
        "--no-lockfile",
    ]))
    .unwrap();
    match cmd {
        Command::Create(n) => assert!(n.has_android() && n.has_web()),
        other => panic!("expected Create, got {other:?}"),
    }

    let tmp = TempDir::new("create-mobile");
    let app_dir = tmp.path().join("my-mobile-app");
    new::run(&CreateArgs {
        target: app_dir.clone(),
        name: None,
        app_id: Some("ch.hobel.mobile".to_string()),
        rev: Some("0123456789abcdef0123456789abcdef01234567".to_string()),
        git: None,
        hobel_path: None,
        platforms: vec![Platform::Desktop, Platform::Android, Platform::Web],
        force: false,
        no_git: true,
        no_lockfile: true,
        with_skill: true,
    })
    .unwrap();

    assert!(app_dir.join(".agents/skills/hobel/SKILL.md").is_file());
    assert!(app_dir
        .join(".agents/skills/hobel-mobile/SKILL.md")
        .is_file());

    let manifest = fs::read_to_string(app_dir.join("Cargo.toml")).unwrap();
    let hobel_toml = fs::read_to_string(app_dir.join(CONFIG_FILE_NAME)).unwrap();
    let lib_rs = fs::read_to_string(app_dir.join("src/lib.rs")).unwrap();
    assert!(manifest.contains("crate-type = [\"cdylib\", \"rlib\"]"));
    assert!(manifest.contains("wasm-bindgen = \"0.2\""));
    assert!(hobel_toml.contains("id = \"ch.hobel.mobile\""));
    assert!(hobel_toml.contains("[build.web]"));
    assert!(hobel_toml.contains("[build.android]"));
    assert!(app_dir.join("AndroidManifest.xml").is_file());
    assert!(lib_rs.contains("hobel::android_main!(start);"));
    assert!(lib_rs.contains("wasm_bindgen(start)"));
}

#[test]
fn missing_wasm_opt_is_named_before_the_build_and_by_doctor() {
    let tmp = TempDir::new("shrink");
    let app_dir = tmp.path().join("web-app");
    new::run(&CreateArgs {
        target: app_dir.clone(),
        name: None,
        app_id: None,
        rev: Some("0123456789abcdef0123456789abcdef01234567".to_string()),
        git: None,
        hobel_path: None,
        platforms: vec![Platform::Desktop, Platform::Web],
        force: false,
        no_git: true,
        no_lockfile: true,
        with_skill: false,
    })
    .unwrap();
    let hobel = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_hobel"))
            .args(args)
            .arg("--manifest-path")
            .arg(app_dir.join("Cargo.toml"))
            .env("PATH", tmp.path())
            .output()
            .unwrap()
    };

    let build = hobel(&["build", "web"]);
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert!(!build.status.success());
    assert!(
        stderr.contains("wasm-opt is missing: install Binaryen"),
        "{stderr}"
    );

    let doctor = hobel(&["doctor", "--web"]);
    let stdout = String::from_utf8_lossy(&doctor.stdout);
    assert!(stdout.contains("[err]  wasm-opt: missing"), "{stdout}");

    let config = app_dir.join(CONFIG_FILE_NAME);
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, text.replace("opt = true", "opt = false")).unwrap();
    let doctor = hobel(&["doctor", "--web"]);
    let stdout = String::from_utf8_lossy(&doctor.stdout);
    assert!(!stdout.contains("wasm-opt"), "{stdout}");
}

#[cfg(unix)]
fn write_script(path: &Path, body: &str) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(path.with_file_name(""))?;
    fs::write(path, format!("#!/bin/sh\n{body}\n"))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(unix)]
fn write_plain_app(dir: &Path) -> std::io::Result<PathBuf> {
    let manifest = dir.join("Cargo.toml");
    fs::create_dir_all(dir.join("src"))?;
    fs::write(dir.join("src/main.rs"), "fn main() {}\n")?;
    fs::write(
        &manifest,
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
    )?;
    Ok(manifest)
}

#[cfg(unix)]
#[test]
fn target_dir_jobs_and_defines_reach_cargo_in_web_and_android_builds() {
    let tmp = TempDir::new("build-flags");
    let root = fs::canonicalize(tmp.path()).unwrap();
    let manifest = write_plain_app(&root.join("app")).unwrap();
    let tools = root.join("tools");
    write_script(
        &tools.join("cargo"),
        r#"[ "$1" = build ] || exec "$REAL_CARGO" "$@"
wasm="$CARGO_TARGET_DIR/wasm32-unknown-unknown/web-dev/demo.wasm"
mkdir -p "${wasm%/*}" && echo "jobs=$CARGO_BUILD_JOBS define=$HOBEL_DEFINE_API" > "$wasm""#,
    )
    .unwrap();
    write_script(
        &tools.join("wasm-bindgen"),
        r#"cp "$7" "$4/app_bg.wasm" && : > "$4/app.js""#,
    )
    .unwrap();
    write_script(
        &tools.join("python3"),
        r#"cat > /dev/null; echo "target=$CARGO_TARGET_DIR jobs=$CARGO_BUILD_JOBS define=$HOBEL_DEFINE_API""#,
    )
    .unwrap();
    let path = format!("{}:{}", tools.display(), std::env::var_os("PATH").unwrap().display());
    let hobel = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_hobel"))
            .args(args)
            .arg("--manifest-path")
            .arg(&manifest)
            .args(["--target-dir", "out", "--jobs", "3", "--define", "API=local"])
            .current_dir(&root)
            .env("CARGO", tools.join("cargo"))
            .env("REAL_CARGO", std::env::var_os("CARGO").unwrap())
            .env("HOBEL_WASM_BINDGEN", tools.join("wasm-bindgen"))
            .env("PATH", &path)
            .env_remove("CARGO_TARGET_DIR")
            .env_remove("CARGO_BUILD_JOBS")
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {stderr}");
        String::from_utf8(out.stdout).unwrap()
    };

    hobel(&["build", "web", "--debug", "--out", "site"]);
    let wasm = fs::read_to_string(root.join("site/app_bg.wasm")).unwrap();
    assert_eq!(wasm, "jobs=3 define=local\n");
    assert!(root.join("out/wasm32-unknown-unknown/web-dev/demo.wasm").is_file());

    let expected = format!("target={}/out jobs=3 define=local\n", root.display());
    for args in [&["build", "apk"][..], &["build", "aab"], &["run", "-d", "android"]] {
        assert_eq!(hobel(args), expected, "{args:?}");
    }
}

#[cfg(unix)]
#[test]
fn install_takes_the_newest_apk_of_the_profile() {
    let tmp = TempDir::new("install");
    let manifest = write_plain_app(&tmp.path().join("app")).unwrap();
    write_script(&tmp.path().join("sdk/platform-tools/adb"), r#"echo "$@""#).unwrap();
    let built = tmp.path().join("app/target/android/demo");
    for (minute, apk) in [
        (2, "x86_64/demo-x86_64.apk"),
        (3, "all/demo-all.apk"),
        (1, "arm64-v8a/demo-arm64-v8a.apk"),
        (4, "arm64-v8a/release/demo-arm64-v8a.apk"),
    ] {
        let path = built.join(apk);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(60 * minute);
        fs::File::create(&path).unwrap().set_modified(time).unwrap();
    }
    let install = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_hobel"))
            .arg("install")
            .args(args)
            .arg("--manifest-path")
            .arg(&manifest)
            .env("ANDROID_HOME", tmp.path().join("sdk"))
            .env_remove("CARGO_TARGET_DIR")
            .output()
            .unwrap()
    };
    for (args, apk) in [
        (&[][..], "android/demo/all/demo-all.apk"),
        (&["--release"], "android/demo/arm64-v8a/release/demo-arm64-v8a.apk"),
    ] {
        let out = install(args);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let adb = stdout.lines().next().unwrap_or_default();
        assert!(adb.starts_with("install -r") && adb.ends_with(apk), "{stdout}{stderr}");
    }

    fs::remove_dir_all(&built).unwrap();
    let out = install(&["--release"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(stderr.contains("hobel build apk --release"), "{stderr}");
}
