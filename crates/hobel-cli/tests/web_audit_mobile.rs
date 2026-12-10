use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hobel_cli::args::{
    parse, AuditArgs, Command, DevArgs, MobilePreview, NewArgs, WebAction, WebArgs,
};
use hobel_cli::audit::{audit_dir, audit_source};
use hobel_cli::config::resolve_dev_config;
use hobel_cli::new;
use hobel_cli::web::render_index_html;

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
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
fn parse_web_build_and_dev_flags() {
    let build = parse(&svec(&[
        "hobel",
        "web",
        "build",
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
    assert_eq!(
        build,
        Command::Web(WebArgs {
            action: WebAction::Build,
            manifest_path: Some(PathBuf::from("app/Cargo.toml")),
            package: Some("demo".to_string()),
            example: None,
            features: svec(&["webgl", "foo"]),
            no_default_features: false,
            out: Some(PathBuf::from("dist")),
            opt: true,
            dev: false,
            watch: false,
            no_html: true,
            names: true,
        })
    );

    let dev = parse(&svec(&["hobel", "web", "dev", "--out=out-web"])).unwrap();
    match dev {
        Command::Web(w) => {
            assert_eq!(w.action, WebAction::Dev);
            assert!(w.dev && w.watch);
            assert_eq!(w.out, Some(PathBuf::from("out-web")));
        }
        other => panic!("expected Web, got {other:?}"),
    }

    assert!(parse(&svec(&["hobel", "web", "unknown"])).is_err());
    assert!(render_index_html(true).contains("reload.js"));
    assert!(!render_index_html(false).contains("reload.js"));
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

    // Fixture with every rule triggered + a #[cfg(test)] section that must be ignored.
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
        .on_hover(|_, _| {})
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

    // Files under target/ must be skipped.
    fs::write(
        tmp.path().join("target/generated.rs"),
        "fn view() { let _ = std::fs::read_to_string(\"skip\"); }\n",
    )
    .unwrap();

    let findings = audit_dir(tmp.path()).unwrap();
    let checks: Vec<&str> = findings.iter().map(|f| f.check).collect();
    assert!(
        checks.contains(&"blocking call near view/poll/init"),
        "checks={checks:?}"
    );
    assert!(
        checks.contains(&"virtualize over built rows"),
        "checks={checks:?}"
    );
    assert!(
        checks.contains(&"wake_after <= 33 ms, unconditional"),
        "checks={checks:?}"
    );
    assert!(
        checks.contains(&"layout rect read for one size"),
        "checks={checks:?}"
    );
    assert!(
        checks.contains(&"static map cache with no eviction in file"),
        "checks={checks:?}"
    );
    assert!(
        checks.contains(&"window_layout read (re-runs each scroll frame)"),
        "checks={checks:?}"
    );
    assert!(
        checks.contains(&"layout handler without live_only"),
        "checks={checks:?}"
    );
    assert!(checks.contains(&"hover kept in state"), "checks={checks:?}");
    assert!(
        findings.iter().all(|f| !f.file.starts_with("target/")),
        "target/ must be skipped: {findings:?}"
    );

    // Clean source produces zero findings.
    let mut clean = Vec::new();
    audit_source(
        "src/clean.rs",
        r#"
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let _size = cx.layout_size("box");
    col().on_layout_tx(|_, _, tx| { tx.live_only(); })
}
"#,
        &mut clean,
    );
    assert!(clean.is_empty(), "expected clean file, got {clean:?}");
}

#[test]
fn dev_mobile_flag_forwards_mobile_preset_to_app_args() {
    let parsed_default = parse(&svec(&["hobel", "dev", "--mobile"])).unwrap();
    match parsed_default {
        Command::Dev(d) => assert_eq!(d.mobile, Some(MobilePreview::Phone)),
        other => panic!("expected Dev, got {other:?}"),
    }
    let parsed_tablet = parse(&svec(&[
        "hobel",
        "dev",
        "--mobile=tablet",
        "--",
        "--scene",
        "on",
    ]))
    .unwrap();
    match parsed_tablet {
        Command::Dev(d) => {
            assert_eq!(d.mobile, Some(MobilePreview::Tablet));
            assert_eq!(d.app_args, svec(&["--scene", "on"]));
        }
        other => panic!("expected Dev, got {other:?}"),
    }
    assert!(parse(&svec(&["hobel", "dev", "--mobile=watch"])).is_err());

    let tmp = TempDir::new("dev-mobile");
    fs::write(
        tmp.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    let cfg = resolve_dev_config(
        &DevArgs {
            manifest_path: None,
            package: None,
            bin: None,
            features: Vec::new(),
            patch: Vec::new(),
            port: None,
            mode: None,
            interactive: None,
            jobs: Some(2),
            target_dir: None,
            mobile: Some(MobilePreview::Tablet),
            app_args: svec(&["--scene", "on"]),
        },
        tmp.path(),
    )
    .unwrap();
    assert_eq!(cfg.app_args, svec(&["--mobile=tablet", "--scene", "on"]));
}

#[test]
fn hobel_new_mobile_scaffolds_desktop_android_and_web_targets() {
    let cmd = parse(&svec(&[
        "hobel",
        "new",
        "mobile-app",
        "--mobile",
        "--no-git",
        "--no-lockfile",
    ]))
    .unwrap();
    match cmd {
        Command::New(n) => assert!(n.android && n.web),
        other => panic!("expected New, got {other:?}"),
    }

    let tmp = TempDir::new("new-mobile");
    let app_dir = tmp.path().join("my-mobile-app");
    new::run(&NewArgs {
        target: app_dir.clone(),
        name: None,
        rev: Some("0123456789abcdef0123456789abcdef01234567".to_string()),
        git: None,
        hobel_path: None,
        force: false,
        no_git: true,
        no_lockfile: true,
        android: true,
        web: true,
    })
    .unwrap();

    let manifest = fs::read_to_string(app_dir.join("Cargo.toml")).unwrap();
    let lib_rs = fs::read_to_string(app_dir.join("src/lib.rs")).unwrap();
    assert!(manifest.contains("crate-type = [\"cdylib\", \"rlib\"]"));
    assert!(manifest.contains("wasm-bindgen = \"0.2\""));
    assert!(app_dir.join("AndroidManifest.xml").is_file());
    assert!(lib_rs.contains("hobel::android_main!(start);"));
    assert!(lib_rs.contains("wasm_bindgen(start)"));
}
