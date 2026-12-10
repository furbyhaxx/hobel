use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use hobel_cli::args::{Command as CliCommand, DevMode, parse};
use hobel_cli::config::{RunOverrides, resolve_run_config};
use hobel_cli::dev::fingerprint::{
    clear_manifest_fingerprints, is_manifest_change, should_bust_crate,
};
use hobel_cli::dev::hot::{
    build_dx_args, build_dx_args_with_tty, format_hot_banner, resolve_interactive, shell_join,
    shell_quote_arg,
};
use hobel_cli::dev::mirror::{
    default_target_dir_for, discover_layout, sync_generated_lockfile, sync_mirror, touch_bin_entries,
};
use hobel_cli::dev::proc::ChildGuard;
use hobel_cli::dx::{accepts_version, is_any_dioxus_version, parse_unpinned_flag};
use hobel_cli::watch::{FileCache, scan_sources};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    #[allow(clippy::expect_used)]
    fn new(tag: &str) -> Self {
        let id = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir()
            .join(format!("hobel-cli-hot-test-{tag}-{}-{id}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).expect("create temp dir");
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

fn posix_split(input: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            ' ' | '\t' | '\n' if !in_word => {}
            ' ' | '\t' | '\n' => {
                words.push(std::mem::take(&mut cur));
                in_word = false;
            }
            '\'' => {
                in_word = true;
                for c in chars.by_ref() {
                    if c == '\'' {
                        break;
                    }
                    cur.push(c);
                }
            }
            '"' => {
                in_word = true;
                while let Some(c) = chars.next() {
                    if c == '"' {
                        break;
                    }
                    if c == '\\'
                        && let Some(&next) = chars.peek()
                        && matches!(next, '"' | '\\' | '$' | '\x60')
                    {
                        cur.push(chars.next().unwrap_or(next));
                    } else {
                        cur.push(c);
                    }
                }
            }
            '\\' => {
                in_word = true;
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            }
            other => {
                in_word = true;
                cur.push(other);
            }
        }
    }
    if in_word {
        words.push(cur);
    }
    words
}

#[test]
fn cargo_args_are_shell_quoted_and_accepted_by_real_cargo() {
    let tmp = TempDir::new("cargo-args");
    let app = tmp.path().join("app");
    fs::create_dir_all(app.join("src")).unwrap();
    fs::write(
        app.join("Cargo.toml"),
        r#"[package]
name = "quote-probe"
version = "0.1.0"
edition = "2024"

[features]
hot = []
"#,
    )
    .unwrap();
    fs::write(app.join("src/main.rs"), "fn main() {}").unwrap();

    let cfg = resolve_run_config(
        &RunOverrides {
            manifest_path: Some(app.join("Cargo.toml")),
            jobs: Some(2),
            ..RunOverrides::default()
        },
        &app,
    )
    .unwrap();

    let dx_args = build_dx_args(&cfg);
    let cargo_args_flag = dx_args
        .iter()
        .find_map(|a| a.strip_prefix("--cargo-args="))
        .expect("--cargo-args flag must be emitted when [profile.hobel-hot] is absent");

    let split = posix_split(cargo_args_flag);
    assert!(
        split.contains(&r#"profile.hobel-hot.inherits="dev""#.to_string()),
        "POSIX shell split must preserve TOML quotes around \"dev\"; raw={cargo_args_flag}, split={split:?}"
    );

    let output = Command::new("cargo")
        .arg("metadata")
        .arg("--no-deps")
        .arg("--format-version=1")
        .arg("--manifest-path")
        .arg(app.join("Cargo.toml"))
        .args(&split)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "cargo rejected parsed --cargo-args ({split:?}): {}",
        String::from_utf8_lossy(&output.stderr)
    );

    assert_eq!(shell_quote_arg(""), "''");
    assert_eq!(shell_quote_arg("--config"), "--config");
    assert_eq!(
        shell_quote_arg(r#"profile.hobel-hot.inherits="dev""#),
        r#"'profile.hobel-hot.inherits="dev"'"#
    );
    let tricky = vec![
        "--flag".to_string(),
        "a b".to_string(),
        "it's".to_string(),
        "".to_string(),
    ];
    assert_eq!(posix_split(&shell_join(&tricky)), tricky);
}

#[test]
fn dx_pin_policy_supports_explicit_hobel_dx_and_unpinned_while_rejecting_deno() {
    assert!(is_any_dioxus_version("dioxus 0.7.10"));
    assert!(is_any_dioxus_version("dioxus-cli 0.8.0-alpha.1"));
    assert!(!is_any_dioxus_version("deno 2.1.0"));

    assert!(accepts_version("dioxus 0.7.10", false, false));
    assert!(accepts_version("dioxus 0.7.10-local (abc123)", false, false));
    assert!(!accepts_version("dioxus 0.7.11", false, false));
    assert!(!accepts_version("dioxus 0.8.0", false, false));
    assert!(!accepts_version("deno 2.1.0", false, false));

    assert!(accepts_version("dioxus 0.7.11", false, true));
    assert!(accepts_version("dioxus 0.8.0-alpha.0", false, true));
    assert!(!accepts_version("deno 2.1.0", false, true));

    assert!(accepts_version("dioxus 0.7.10", true, false));
    assert!(accepts_version("dioxus 0.8.0", true, false));
    assert!(!accepts_version("deno 2.1.0", true, false));

    assert!(accepts_version("custom-dx-fork 1.0", true, true));
    assert!(!accepts_version("failed to execute: not found", true, true));

    assert!(parse_unpinned_flag("1"));
    assert!(parse_unpinned_flag("true"));
    assert!(parse_unpinned_flag("YES"));
    assert!(parse_unpinned_flag(" on "));
    assert!(!parse_unpinned_flag("0"));
    assert!(!parse_unpinned_flag("false"));
    assert!(!parse_unpinned_flag(""));
}

#[test]
fn default_target_dir_uses_workspace_target_for_standalone_and_member_crates() {
    let tmp = TempDir::new("target-dir");

    let standalone = tmp.path().join("standalone");
    fs::create_dir_all(&standalone).unwrap();
    let standalone_manifest = standalone.join("Cargo.toml");
    fs::write(
        &standalone_manifest,
        "[package]\nname = \"solo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    assert_eq!(
        default_target_dir_for(&standalone_manifest),
        fs::canonicalize(&standalone)
            .map(strip_verbatim)
            .unwrap_or(standalone)
            .join("target")
    );

    let ws = tmp.path().join("ws");
    let member = ws.join("apps/demo");
    fs::create_dir_all(&member).unwrap();
    fs::write(
        ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"apps/demo\"]\n",
    )
    .unwrap();
    let member_manifest = member.join("Cargo.toml");
    fs::write(
        &member_manifest,
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    assert_eq!(
        default_target_dir_for(&member_manifest),
        fs::canonicalize(&ws)
            .map(strip_verbatim)
            .unwrap_or(ws)
            .join("target")
    );
}

#[test]
fn manifest_fingerprint_clearing_handles_both_cargo_layouts_and_preserves_third_party() {
    assert!(is_manifest_change(&["external/app/Cargo.toml".to_string()]));
    assert!(is_manifest_change(&["external/Cargo.lock".to_string()]));
    assert!(is_manifest_change(&[
        "external/.cargo/config.toml".to_string()
    ]));
    assert!(!is_manifest_change(&["external/app/src/view.rs".to_string()]));
    assert!(!is_manifest_change(&["external/app/Hobel.toml".to_string()]));

    assert!(should_bust_crate("my-app", "my-app"));
    assert!(should_bust_crate("my_app", "my-app"));
    assert!(should_bust_crate("hobel", "my-app"));
    assert!(should_bust_crate("hobel-text", "my-app"));
    assert!(should_bust_crate("hobel_core", "my-app"));
    assert!(!should_bust_crate("wgpu", "my-app"));
    assert!(!should_bust_crate("syn", "my-app"));

    let tmp = TempDir::new("fingerprints");
    let target = tmp.path().join("target");
    let legacy = target.join("hobel-hot/.fingerprint");
    let build_dir = target.join("hobel-hot/build");

    let app_fp = legacy.join("my-app-0123456789abcdef");
    let hobel_fp = legacy.join("hobel-text-abcdef0123456789");
    let build_script_fp = legacy.join("hobel-1111222233334444");
    let third_party_fp = legacy.join("wgpu-9999888877776666");
    for d in [&app_fp, &hobel_fp, &build_script_fp, &third_party_fp] {
        fs::create_dir_all(d).unwrap();
    }
    fs::write(app_fp.join("bin-my-app"), b"x").unwrap();
    fs::write(hobel_fp.join("lib-hobel_text"), b"x").unwrap();
    fs::write(build_script_fp.join("run-build-script-build"), b"x").unwrap();
    fs::write(build_script_fp.join("invoked.timestamp"), b"x").unwrap();
    fs::write(third_party_fp.join("lib-wgpu"), b"x").unwrap();

    let new_app_fp = build_dir.join("my-app/aaaa1111/fingerprint");
    let new_hobel_fp = build_dir.join("hobel-core/bbbb2222/fingerprint");
    let new_hobel_script_unit = build_dir.join("hobel/cccc3333");
    let new_third_party_fp = build_dir.join("syn/dddd4444/fingerprint");
    fs::create_dir_all(&new_app_fp).unwrap();
    fs::create_dir_all(&new_hobel_fp).unwrap();
    fs::create_dir_all(new_hobel_script_unit.join("fingerprint")).unwrap();
    fs::create_dir_all(new_hobel_script_unit.join("run")).unwrap();
    fs::create_dir_all(&new_third_party_fp).unwrap();

    let removed = clear_manifest_fingerprints(&target, "hobel-hot", "my-app");
    assert_eq!(removed, 4);

    assert!(!app_fp.exists());
    assert!(!hobel_fp.exists());
    assert!(build_script_fp.exists());
    assert!(third_party_fp.exists());
    assert!(!new_app_fp.exists());
    assert!(!new_hobel_fp.exists());
    assert!(new_hobel_script_unit.join("fingerprint").exists());
    assert!(new_third_party_fp.exists());
}

#[test]
fn sync_generated_lockfile_persists_standalone_lock_and_skips_pruned_workspace() {
    let tmp = TempDir::new("lockfile");

    let app = tmp.path().join("app");
    fs::create_dir_all(app.join("src")).unwrap();
    fs::write(
        app.join("Cargo.toml"),
        "[package]\nname = \"solo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(app.join("src/main.rs"), "fn main() {}").unwrap();

    let layout = discover_layout(&app.join("Cargo.toml")).unwrap();
    let mut cache = FileCache::default();
    let snap = scan_sources(&mut cache, &layout.source_entries()).unwrap();
    let mirror = tmp.path().join("mirror");
    sync_mirror(&mirror, &layout.crate_key, &snap).unwrap();

    let generated = b"# generated lock\nversion = 4\n";
    fs::write(mirror.join("external/Cargo.lock"), generated).unwrap();

    let ws_root = fs::canonicalize(&app).map(strip_verbatim).unwrap_or(app.clone());
    assert!(sync_generated_lockfile(&mirror, &layout, &ws_root, &snap).unwrap());
    assert_eq!(fs::read(app.join("Cargo.lock")).unwrap(), generated);

    fs::write(mirror.join("external/Cargo.lock"), b"# newer").unwrap();
    assert!(!sync_generated_lockfile(&mirror, &layout, &ws_root, &snap).unwrap());
    assert_eq!(fs::read(app.join("Cargo.lock")).unwrap(), generated);

    let ws = tmp.path().join("ws");
    let member = ws.join("crates/app");
    fs::create_dir_all(member.join("src")).unwrap();
    fs::write(
        ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/*\"]\n",
    )
    .unwrap();
    fs::write(ws.join("Hobel.toml"), "[run]\nport = 19000\n").unwrap();
    fs::write(
        member.join("Cargo.toml"),
        "[package]\nname = \"ws-app\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(member.join("src/main.rs"), "fn main() {}").unwrap();

    let ws_layout = discover_layout(&member.join("Cargo.toml")).unwrap();
    let ws_snap = scan_sources(&mut cache, &ws_layout.source_entries()).unwrap();
    assert!(
        ws_snap.contains_key("external/Hobel.toml"),
        "workspace-root Hobel.toml must be tracked; keys={:?}",
        ws_snap.keys().collect::<Vec<_>>()
    );
    let ws_mirror = tmp.path().join("ws-mirror");
    sync_mirror(&ws_mirror, &ws_layout.crate_key, &ws_snap).unwrap();
    fs::write(ws_mirror.join("external/Cargo.lock"), b"# partial").unwrap();
    let ws_canon = fs::canonicalize(&ws).map(strip_verbatim).unwrap_or(ws.clone());
    assert!(!sync_generated_lockfile(&ws_mirror, &ws_layout, &ws_canon, &ws_snap).unwrap());
    assert!(!ws.join("Cargo.lock").exists());
}

#[test]
fn child_guard_isolates_process_group_and_stops_child_without_affecting_parent() {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("ping");
        c.args(["-n", "30", "127.0.0.1"]);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("sleep");
        c.arg("30");
        c
    };

    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let mut guard = ChildGuard::spawn(&mut cmd).expect("spawn child");
    assert!(guard.id().is_some());
    assert!(guard.try_wait().unwrap().is_none());

    guard.stop_with_timeout(Duration::from_millis(600));
    assert!(guard.id().is_none());
    assert!(guard.try_wait().unwrap().is_none());
}

#[test]
fn doctor_honors_explicit_hobel_dx_and_hobel_dx_unpinned_end_to_end() {
    let exe = env!("CARGO_BIN_EXE_hobel");
    let tmp = TempDir::new("dx-env");

    let make_fake_dx = |name: &str, version_line: &str| -> PathBuf {
        #[cfg(windows)]
        {
            let p = tmp.path().join(format!("{name}.cmd"));
            fs::write(&p, format!("@echo off\r\necho {version_line}\r\n")).unwrap();
            p
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let p = tmp.path().join(name);
            fs::write(&p, format!("#!/bin/sh\necho '{version_line}'\n")).unwrap();
            let mut perms = fs::metadata(&p).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&p, perms).unwrap();
            p
        }
    };

    let patched_dx = make_fake_dx("patched-dx", "dioxus 0.8.0-patched");
    let out_patched = Command::new(exe)
        .arg("doctor")
        .env("HOBEL_DX", &patched_dx)
        .env_remove("HOBEL_DX_UNPINNED")
        .current_dir(tmp.path())
        .output()
        .unwrap();
    assert!(out_patched.status.success());
    let stdout_patched = String::from_utf8_lossy(&out_patched.stdout);
    assert!(
        stdout_patched.contains("dioxus 0.8.0-patched")
            && stdout_patched.contains("unpinned; default pin is 0.7.10"),
        "{stdout_patched}"
    );

    let deno_dx = make_fake_dx("deno-dx", "deno 2.1.0");
    let out_deno = Command::new(exe)
        .arg("doctor")
        .env("HOBEL_DX", &deno_dx)
        .env_remove("HOBEL_DX_UNPINNED")
        .current_dir(tmp.path())
        .output()
        .unwrap();
    assert!(out_deno.status.success());
    let stdout_deno = String::from_utf8_lossy(&out_deno.stdout);
    assert!(stdout_deno.contains("expected dioxus-cli 0.7.10"), "{stdout_deno}");
}

fn interactive_flag_value(dx_args: &[String]) -> Option<&str> {
    dx_args
        .windows(2)
        .find(|w| w[0] == "--interactive")
        .map(|w| w[1].as_str())
}

#[test]
fn run_interactive_auto_detects_tty_honors_hobel_toml_overrides_and_formats_banner() {
    let svec = |items: &[&str]| items.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();

    match parse(&svec(&["hobel", "run", "--interactive", "--hot"])).unwrap() {
        CliCommand::Run(d) => {
            assert_eq!(d.interactive, Some(true));
            assert_eq!(d.mode, Some(DevMode::Hot));
        }
        other => panic!("expected Run, got {other:?}"),
    }
    match parse(&svec(&["hobel", "run", "--interactive=false"])).unwrap() {
        CliCommand::Run(d) => assert_eq!(d.interactive, Some(false)),
        other => panic!("expected Run, got {other:?}"),
    }
    match parse(&svec(&["hobel", "run", "--no-interactive"])).unwrap() {
        CliCommand::Run(d) => assert_eq!(d.interactive, Some(false)),
        other => panic!("expected Run, got {other:?}"),
    }
    assert!(parse(&svec(&["hobel", "run", "--interactive=maybe"])).is_err());
    assert!(parse(&svec(&["hobel", "run", "--no-interactive=true"])).is_err());

    assert!(resolve_interactive(None, true, true));
    assert!(!resolve_interactive(None, false, true));
    assert!(!resolve_interactive(None, true, false));
    assert!(!resolve_interactive(None, false, false));
    assert!(resolve_interactive(Some(true), false, false));
    assert!(!resolve_interactive(Some(false), true, true));

    let tmp = TempDir::new("interactive-cfg");
    let app = tmp.path();
    fs::create_dir_all(app.join("src")).unwrap();
    fs::write(app.join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(
        app.join("Cargo.toml"),
        "[package]\nname = \"tty-probe\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[features]\nhot = []\n",
    )
    .unwrap();

    let base_args = RunOverrides {
        jobs: Some(2),
        ..RunOverrides::default()
    };

    let cfg_default = resolve_run_config(&base_args, app).unwrap();
    assert_eq!(cfg_default.interactive, None);
    assert_eq!(interactive_flag_value(&build_dx_args_with_tty(&cfg_default, true, true)), Some("true"));
    assert_eq!(interactive_flag_value(&build_dx_args_with_tty(&cfg_default, false, false)), Some("false"));

    let banner_tty = format_hot_banner(&cfg_default, true, true);
    assert!(banner_tty.contains("interactive: on"), "{banner_tty}");

    fs::write(app.join("Hobel.toml"), "[run]\ninteractive = false\n").unwrap();
    let cfg_toml = resolve_run_config(&base_args, app).unwrap();
    assert_eq!(cfg_toml.interactive, Some(false));
    assert_eq!(interactive_flag_value(&build_dx_args_with_tty(&cfg_toml, true, true)), Some("false"));

    let cli_on = RunOverrides {
        interactive: Some(true),
        ..base_args.clone()
    };
    let cfg_cli = resolve_run_config(&cli_on, app).unwrap();
    assert_eq!(cfg_cli.interactive, Some(true));

    fs::write(app.join("Hobel.toml"), "[run]\ninteractive = \"yes\"\n").unwrap();
    let err = resolve_run_config(&base_args, app).unwrap_err();
    assert!(err.message.contains("`run.interactive` must be a boolean"), "{}", err.message);
}

#[test]
fn child_guard_spawn_interactive_stops_and_reaps_cleanly() {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("ping");
        c.args(["-n", "30", "127.0.0.1"]);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("sleep");
        c.arg("30");
        c
    };

    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let mut guard = ChildGuard::spawn_interactive(&mut cmd).expect("spawn interactive child");
    assert!(guard.id().is_some());
    assert!(guard.try_wait().unwrap().is_none());

    guard.stop_with_timeout(Duration::from_millis(600));
    assert!(guard.id().is_none());
    assert!(guard.try_wait().unwrap().is_none());
}

#[test]
fn classify_change_patches_value_only_consts_and_setup_but_restarts_cross_file_layouts() {
    use hobel_cli::dev::hot::{ChangeDecision, classify_change};
    use hobel_cli::watch::Snapshot;

    let globs = vec!["src/**/*.rs".to_string()];
    let theme_before = "pub const ACCENT: &str = \"#1264A3\"; pub const PAD: f32 = 12.0; pub const ACCENT_HEX: u32 = 0x1264A3; pub const MAX_ITEMS: usize = 8;";
    let view_rs = "fn setup(s: &mut State, _w: Waker) { s.pad = crate::theme::PAD; } fn view() -> u32 { crate::theme::ACCENT_HEX }";
    let state_rs = "pub struct State { pub pad: f32, pub items: [u8; crate::theme::MAX_ITEMS] }";

    let mut before = Snapshot::new();
    before.insert("app/src/theme.rs".into(), theme_before.as_bytes().to_vec());
    before.insert("app/src/view.rs".into(), view_rs.as_bytes().to_vec());
    before.insert("app/src/state.rs".into(), state_rs.as_bytes().to_vec());

    let mut after_theme = before.clone();
    after_theme.insert(
        "app/src/theme.rs".into(),
        theme_before
            .replace("#1264A3", "#E04F5F")
            .replace("12.0", "16.0")
            .replace("0x1264A3", "0xFF5500")
            .into_bytes(),
    );
    assert_eq!(
        classify_change("app", &globs, &before, &after_theme),
        Some(ChangeDecision::Patch {
            files: vec!["app/src/theme.rs".to_string()],
        })
    );

    let mut after_setup = before.clone();
    after_setup.insert(
        "app/src/view.rs".into(),
        view_rs.replace("s.pad = crate::theme::PAD;", "s.pad = crate::theme::PAD + 4.0;").into_bytes(),
    );
    assert_eq!(
        classify_change("app", &globs, &before, &after_setup),
        Some(ChangeDecision::Patch {
            files: vec!["app/src/view.rs".to_string()],
        })
    );

    let mut after_layout_const = before.clone();
    after_layout_const.insert(
        "app/src/theme.rs".into(),
        theme_before.replace("= 8;", "= 16;").into_bytes(),
    );
    assert!(matches!(
        classify_change("app", &globs, &before, &after_layout_const),
        Some(ChangeDecision::Restart { .. })
    ));
}

fn strip_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(s) = path.to_str()
            && let Some(stripped) = s.strip_prefix(r"\\?\")
        {
            if let Some(unc) = stripped.strip_prefix("UNC\\") {
                return PathBuf::from(format!(r"\\{unc}"));
            }
            return PathBuf::from(stripped);
        }
    }
    path
}

#[test]
fn touch_bin_entries_advances_mtime_preserving_bytes_and_forces_cargo_relink_on_warm_target() {
    let tmp = TempDir::new("hot-relink");
    let src = tmp.path().join("app");
    fs::create_dir_all(src.join("src")).unwrap();
    fs::write(
        src.join("Cargo.toml"),
        r#"[package]
name = "relink-probe"
version = "0.1.0"
edition = "2024"

[profile.hobel-hot]
inherits = "dev"
debug = 0
incremental = true
"#,
    )
    .unwrap();
    let lib_src = b"pub fn greeting() -> &'static str { \"ok\" }\n";
    let main_src = b"fn main() { let _ = relink_probe::greeting(); }\n";
    fs::write(src.join("src/lib.rs"), lib_src).unwrap();
    fs::write(src.join("src/main.rs"), main_src).unwrap();

    let layout = discover_layout(&src.join("Cargo.toml")).unwrap();
    let mut cache = FileCache::default();
    let snap = scan_sources(&mut cache, &layout.source_entries()).unwrap();

    let mirror = tmp.path().join("mirror");
    let target_dir = tmp.path().join("target");
    sync_mirror(&mirror, &layout.crate_key, &snap).unwrap();

    let mirror_manifest = mirror.join("external/Cargo.toml");
    let mirror_main = mirror.join("external/src/main.rs");
    let mirror_lib = mirror.join("external/src/lib.rs");

    let run_cargo = || {
        std::process::Command::new("cargo")
            .args([
                "build",
                "--manifest-path",
                mirror_manifest.to_str().unwrap(),
                "--profile",
                "hobel-hot",
                "-v",
            ])
            .env("CARGO_TARGET_DIR", &target_dir)
            .env("CARGO_INCREMENTAL", "1")
            .env("RUSTC_WRAPPER", "")
            .output()
            .unwrap()
    };

    let build1 = run_cargo();
    assert!(build1.status.success());

    sync_mirror(&mirror, &layout.crate_key, &snap).unwrap();
    let build2_untouched = run_cargo();
    assert!(build2_untouched.status.success());
    let build2_err = String::from_utf8_lossy(&build2_untouched.stderr);
    assert!(!build2_err.contains("--crate-type bin"));

    let main_mtime_before = fs::metadata(&mirror_main).unwrap().modified().unwrap();
    let lib_mtime_before = fs::metadata(&mirror_lib).unwrap().modified().unwrap();
    let touched = touch_bin_entries(
        &mirror,
        &layout.crate_key,
        &snap,
        Some("relink-probe"),
        None,
    )
    .unwrap();
    assert_eq!(touched, vec![mirror_main.clone()]);
    assert_eq!(fs::read(&mirror_main).unwrap(), main_src);
    let main_mtime_after = fs::metadata(&mirror_main).unwrap().modified().unwrap();
    let lib_mtime_after = fs::metadata(&mirror_lib).unwrap().modified().unwrap();
    assert!(main_mtime_after > main_mtime_before);
    assert_eq!(lib_mtime_after, lib_mtime_before);

    let build3_touched = run_cargo();
    assert!(build3_touched.status.success());
    let build3_err = String::from_utf8_lossy(&build3_touched.stderr);
    assert!(build3_err.contains("--crate-type bin"));
    assert!(!build3_err.contains("--crate-type lib"));
}
