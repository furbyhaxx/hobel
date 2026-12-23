use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hobel_cli::args::{parse, BuildTarget, Command, CreateArgs, DevMode, Platform, ShellKind};
use hobel_cli::config::{resolve_run_config, RunOverrides, CONFIG_FILE_NAME};
use hobel_cli::dev::hot::{build_dx_args, classify_change, ChangeDecision};
use hobel_cli::dev::mirror::{
    discover_layout, prune_workspace_manifest, resolve_bin_entry_keys, resolve_package_crate_key,
    sync_mirror,
};
use hobel_cli::dev::restart::build_cargo_run_args;
use hobel_cli::dev::{select_mode, SelectedMode};
use hobel_cli::dx::{is_required_dioxus_version, DxStatus};
use hobel_cli::glob;
use hobel_cli::guard::{check_edit, contract, GuardOutcome};
use hobel_cli::new::{self, render_cargo_toml, validate_package_name, HobelSource};
use hobel_cli::pins::{check_pins, required_patches_from_manifest};
use hobel_cli::watch::{diff_snapshots, scan_sources, FileCache, Snapshot};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    #[allow(clippy::expect_used)]
    fn new(tag: &str) -> Self {
        let id = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("hobel-cli-test-{tag}-{}-{id}", std::process::id()));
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

fn svec(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn args_parse_all_verb_first_commands_and_cargo_subcommand_prefix() {
    let cmd = parse(&svec(&[
        "hobel",
        "create",
        "my-app",
        "--rev",
        "abc1234",
        "--platforms",
        "desktop,android,web",
        "--app-id",
        "ch.hobel.demo",
        "--no-git",
        "--no-lockfile",
    ]))
    .unwrap();
    assert_eq!(
        cmd,
        Command::Create(CreateArgs {
            target: PathBuf::from("my-app"),
            name: None,
            app_id: Some("ch.hobel.demo".to_string()),
            rev: Some("abc1234".to_string()),
            git: None,
            hobel_path: None,
            platforms: vec![Platform::Desktop, Platform::Android, Platform::Web],
            force: false,
            no_git: true,
            no_lockfile: true,
            with_skill: false,
        })
    );

    let cargo_cmd = parse(&svec(&[
        "cargo-hobel",
        "hobel",
        "run",
        "-d",
        "desktop",
        "--port=19000",
        "--hot",
        "--flavor",
        "staging",
        "--define",
        "API_URL=https://example.com",
        "--patch",
        "src/ui/**/*.rs",
        "-F",
        "a,b",
        "--",
        "--scene",
        "on",
    ]))
    .unwrap();
    match cargo_cmd {
        Command::Run(run) => {
            assert_eq!(run.device.as_deref(), Some("desktop"));
            assert_eq!(run.port, Some(19000));
            assert_eq!(run.mode, Some(DevMode::Hot));
            assert_eq!(run.flavor.as_deref(), Some("staging"));
            assert_eq!(
                run.defines,
                vec![("API_URL".to_string(), "https://example.com".to_string())]
            );
            assert_eq!(run.patch, svec(&["src/ui/**/*.rs"]));
            assert_eq!(run.features, svec(&["a", "b"]));
            assert_eq!(run.app_args, svec(&["--scene", "on"]));
        }
        other => panic!("expected Run, got {other:?}"),
    }

    for (target_str, target_enum) in [
        ("desktop", BuildTarget::Desktop),
        ("web", BuildTarget::Web),
        ("apk", BuildTarget::Apk),
        ("aab", BuildTarget::Aab),
        ("macos", BuildTarget::Macos),
        ("ios", BuildTarget::Ios),
        ("ipa", BuildTarget::Ipa),
    ] {
        match parse(&svec(&[
            "cargo-hobel",
            "hobel",
            "build",
            target_str,
            "--release",
            "--build-name",
            "1.2.0",
            "--build-number",
            "7",
        ]))
        .unwrap()
        {
            Command::Build(b) => {
                assert_eq!(b.target, target_enum);
                assert!(b.release);
                assert_eq!(b.build_name.as_deref(), Some("1.2.0"));
                assert_eq!(b.build_number, Some(7));
            }
            other => panic!("expected Build, got {other:?}"),
        }
    }

    assert_eq!(
        parse(&svec(&["hobel", "devices"])).unwrap(),
        Command::Devices
    );
    assert!(matches!(
        parse(&svec(&["hobel", "emulators", "--launch", "Pixel_8"])).unwrap(),
        Command::Emulators(e) if e.launch.as_deref() == Some("Pixel_8")
    ));
    assert!(matches!(
        parse(&svec(&["hobel", "logs", "-d", "emulator-5554", "--", "-d", "-s", "Hobel"])).unwrap(),
        Command::Logs(l) if l.device.as_deref() == Some("emulator-5554") && l.extra_args == svec(&["-d", "-s", "Hobel"])
    ));
    assert!(matches!(
        parse(&svec(&["hobel", "install", "-d", "emulator-5554", "--apk", "app.apk"])).unwrap(),
        Command::Install(i) if i.device.as_deref() == Some("emulator-5554")
    ));
    assert!(matches!(
        parse(&svec(&["hobel", "test", "--headless", "--", "--nocapture"])).unwrap(),
        Command::Test(t) if t.headless
    ));
    assert!(matches!(
        parse(&svec(&["hobel", "clean", "-p", "demo"])).unwrap(),
        Command::Clean(c) if c.package.as_deref() == Some("demo")
    ));
    assert!(matches!(
        parse(&svec(&["hobel", "screenshot", "-o", "snap.png", "--size", "800x600", "--tree", "--scene", "on"])).unwrap(),
        Command::Screenshot(s) if s.size == Some((800, 600)) && s.tree && s.scene.as_deref() == Some("on")
    ));
    std::assert_matches!(
        parse(&svec(&["hobel", "review", "--scenes=default,login", "--themes", "dark", "--devices", "desktop,phone",
            "-p", "my-app", "--example", "demo", "-F", "svg,debug", "--flavor", "brand", "-o", "review", "--strict", "--json"])).unwrap(),
        Command::Review(r) if r.scenes == ["default", "login"] && r.devices == ["phone", "desktop"] && r.themes == ["dark"]
            && r.package.as_deref() == Some("my-app") && r.example.as_deref() == Some("demo") && r.features == ["svg", "debug"]
            && r.flavor.as_deref() == Some("brand") && r.out.as_deref() == Some(Path::new("review")) && r.strict && r.json
    );
    for flags in [["--devices", "watch"], ["--themes", ""], ["--scenes", "a,"]] {
        assert_eq!(parse(&svec(&["hobel", "review", flags[0], flags[1]])).unwrap_err().exit_code, 2);
    }
    assert_eq!(
        parse(&svec(&["hobel", "completions", "zsh"])).unwrap(),
        Command::Completions(ShellKind::Zsh)
    );

    // Old platform-first verbs and invalid flags must fail cleanly with exit code 2.
    assert_eq!(
        parse(&svec(&["hobel", "android", "build"]))
            .unwrap_err()
            .exit_code,
        2
    );
    assert_eq!(
        parse(&svec(&["hobel", "web", "dev"]))
            .unwrap_err()
            .exit_code,
        2
    );
    assert!(parse(&svec(&[
        "hobel", "create", "a", "--path", ".", "--rev", "deadbeef"
    ]))
    .is_err());
    assert!(parse(&svec(&["hobel", "run", "--port", "0"])).is_err());
    assert!(parse(&svec(&["hobel", "run", "--mode", "bogus"])).is_err());
    assert!(parse(&svec(&["hobel", "unknown"])).is_err());
}

#[test]
#[cfg(unix)]
fn android_doctor_reports_missing_sdk_without_breaking_desktop_diagnostics() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new("android-doctor");
    let jdk_bin = dir.path().join("jdk/bin");
    fs::create_dir_all(&jdk_bin).unwrap();
    for tool in ["java", "javac", "keytool", "jarsigner"] {
        let path = jdk_bin.join(tool);
        fs::write(&path, "#!/bin/sh\nprintf 'javac 11.0.1\\n'\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut hobel = std::process::Command::new(env!("CARGO_BIN_EXE_hobel"));
    hobel
        .arg("doctor")
        .current_dir(dir.path())
        .env("ANDROID_HOME", dir.path().join("missing-sdk"))
        .env("JAVA_HOME", dir.path().join("jdk"))
        .env_remove("ANDROID_SDK_ROOT")
        .env_remove("ANDROID_NDK_HOME")
        .env_remove("ANDROID_NDK_LATEST_HOME");
    let optional = hobel.output().unwrap();
    let strict = hobel.arg("--android").output().unwrap();
    assert!(optional.status.success());
    assert!(String::from_utf8_lossy(&optional.stdout).contains("missing Android SDK"));
    assert_eq!(strict.status.code(), Some(1));
    let output = String::from_utf8_lossy(&strict.stdout);
    assert!(
        output.contains("missing Android SDK: install the Android SDK and set ANDROID_HOME"),
        "{output}"
    );
    assert!(
        output.contains("missing Android build-tools") && output.contains("sdkmanager"),
        "{output}"
    );
    assert!(
        output.contains("found javac 11; install JDK 17 or later"),
        "{output}"
    );
}

#[test]
fn glob_handles_double_star_classes_and_windows_separators() {
    assert!(glob::matches("src/ui/button.rs", "src/ui/**/*.rs"));
    assert!(glob::matches(
        "src/ui/nested/deep/button.rs",
        "src/ui/**/*.rs"
    ));
    assert!(glob::matches(r"src\ui\nested\button.rs", "src/ui/**/*.rs"));
    assert!(!glob::matches("src/main.rs", "src/ui/**/*.rs"));
    assert!(glob::matches("src/view.rs", "./src/view.rs"));
    assert!(glob::matches("a/b1.rs", "a/b[0-9].rs"));
    assert!(!glob::matches("a/bx.rs", "a/b[0-9].rs"));
    assert!(glob::matches("a/bx.rs", "a/b[!0-9].rs"));
    assert!(!glob::matches("src/a/b.rs", "src/*.rs"));
}

#[test]
fn guard_matches_hobel_dev_guard_contract_rules() {
    let base = "struct S { a: u32, b: u32 } fn view(s: &S) -> u32 { s.a + 1 } fn main() { let s = S { a: 1, b: 2 }; }";
    assert_eq!(
        check_edit(base, &base.replace("s.a + 1", "s.b + 20")),
        GuardOutcome::Compatible
    );
    for edit in [
        base.replace("a: u32, b: u32", "b: u32, a: u32"),
        base.replace("s: &S", "s: &mut S"),
        base.replace("a: 1", "a: 9"),
        base.replace("s.a + 1", "static X: u32 = 3; s.a + X"),
        base.replace("s.a + 1", "mystery!(s)"),
    ] {
        assert_eq!(check_edit(base, &edit), GuardOutcome::RestartNeeded);
    }

    let inherent = "struct Layout; impl Layout { fn main(&self) -> &'static str { \"Home\" } } fn main() { let x = 1; }";
    assert_eq!(
        check_edit(inherent, &inherent.replace("\"Home\"", "\"Start\"")),
        GuardOutcome::Compatible
    );
    assert_eq!(
        check_edit(inherent, &inherent.replace("let x = 1;", "let x = 2;")),
        GuardOutcome::RestartNeeded
    );

    for kept in [
        "impl Layout { const fn n() -> usize { 1 } }",
        "impl Layout { #[persistent] fn n(&self) -> usize { 1 } }",
        "#[persistent] impl Layout { fn n(&self) -> usize { 1 } }",
        "impl T for Layout { fn n(&self) -> usize { 1 } }",
    ] {
        assert_ne!(
            contract(kept).unwrap(),
            contract(&kept.replace("{ 1 }", "{ 2 }")).unwrap()
        );
    }

    let inert_attrs =
        "#[doc = \"view\"] #[inline(never)] #[cold] #[allow(unused)] fn view() { let n = 1; }";
    assert_eq!(
        check_edit(inert_attrs, &inert_attrs.replace("n = 1", "n = 2")),
        GuardOutcome::Compatible
    );
    assert_eq!(
        check_edit(
            inert_attrs,
            &inert_attrs.replace("inline(never)", "inline(always)")
        ),
        GuardOutcome::RestartNeeded
    );

    assert_eq!(
        check_edit("fn view() { vec![1, 2]; }", "fn view() { vec![3; 4]; }"),
        GuardOutcome::Compatible
    );
    assert_eq!(
        check_edit(
            "fn view() { vec![{ static X: u32 = 1; X }]; }",
            "fn view() { vec![{ static X: f32 = 1; X }]; }",
        ),
        GuardOutcome::RestartNeeded
    );
    assert!(matches!(
        check_edit("fn view() {}", "fn view( {"),
        GuardOutcome::SyntaxError(_)
    ));
}

#[test]
fn dx_version_parser_distinguishes_dioxus_0_7_10_from_deno_and_other_versions() {
    assert!(is_required_dioxus_version("dioxus 0.7.10 (abc123)"));
    assert!(is_required_dioxus_version("dioxus-cli v0.7.10"));
    assert!(!is_required_dioxus_version("dioxus 0.7.100"));
    assert!(!is_required_dioxus_version("dioxus 0.7.9"));
    assert!(!is_required_dioxus_version("deno 2.1.0"));
}

#[test]
fn dev_mode_selection_handles_windows_missing_dx_and_explicit_modes() {
    let ready = DxStatus::Ready {
        path: PathBuf::from("/usr/local/bin/dx"),
        version: "dioxus 0.7.10".to_string(),
    };
    let wrong = DxStatus::WrongVersion {
        path: PathBuf::from("/usr/local/bin/dx"),
        version: "deno 2.0".to_string(),
    };

    assert_eq!(
        select_mode(DevMode::Auto, false, true, &ready).unwrap(),
        SelectedMode::Hot {
            dx_path: PathBuf::from("/usr/local/bin/dx"),
            windows_opt_in_notice: false,
        }
    );
    assert!(matches!(
        select_mode(DevMode::Auto, true, true, &ready).unwrap(),
        SelectedMode::Restart { reason: Some(_) }
    ));
    assert_eq!(
        select_mode(DevMode::Hot, true, true, &ready).unwrap(),
        SelectedMode::Hot {
            dx_path: PathBuf::from("/usr/local/bin/dx"),
            windows_opt_in_notice: true,
        }
    );
    assert!(matches!(
        select_mode(DevMode::Auto, false, true, &DxStatus::Missing).unwrap(),
        SelectedMode::Restart { reason: Some(_) }
    ));
    assert!(matches!(
        select_mode(DevMode::Auto, false, true, &wrong).unwrap(),
        SelectedMode::Restart { reason: Some(_) }
    ));
    assert!(matches!(
        select_mode(DevMode::Auto, false, false, &ready).unwrap(),
        SelectedMode::Restart { reason: Some(_) }
    ));
    assert!(select_mode(DevMode::Hot, false, true, &DxStatus::Missing).is_err());
    assert!(select_mode(DevMode::Hot, false, true, &wrong).is_err());
    assert!(select_mode(DevMode::Hot, false, false, &ready).is_err());
}

#[test]
fn hobel_create_scaffolds_valid_pinned_project_with_capital_hobel_toml_and_passes_pin_checks() {
    let tmp = TempDir::new("create-git");
    let app_dir = tmp.path().join("my-hobel-app");
    let rev = "0123456789abcdef0123456789abcdef01234567";
    new::run(&CreateArgs {
        target: app_dir.clone(),
        name: None,
        app_id: None,
        rev: Some(rev.to_string()),
        git: None,
        hobel_path: None,
        platforms: vec![Platform::Desktop],
        force: false,
        no_git: true,
        no_lockfile: true,
        with_skill: false,
    })
    .unwrap();

    assert!(app_dir.join("Cargo.toml").is_file());
    assert!(app_dir.join(CONFIG_FILE_NAME).is_file());
    assert!(app_dir.join("src/main.rs").is_file());
    let theme = fs::read_to_string(app_dir.join("src/theme.rs")).unwrap();
    assert!(theme.contains("\"My Hobel App\"") && theme.contains("\"dev.hobel.my_hobel_app\""));
    let main = fs::read_to_string(app_dir.join("src/main.rs")).unwrap();
    assert!(main.contains("my_hobel_app::start()"));
    assert!(app_dir.join("assets/icon.png").is_file());
    assert!(app_dir.join(".gitignore").is_file());
    assert!(app_dir.join("README.md").is_file());

    let manifest = fs::read_to_string(app_dir.join("Cargo.toml")).unwrap();
    assert!(manifest.contains(&format!("git = \"{}\"", hobel_cli::DEFAULT_REPO_URL)));
    assert!(manifest.contains(&format!("rev = \"{rev}\"")));
    assert!(manifest.contains("hot = [\"hobel/hot\"]"));
    assert!(manifest.contains("[profile.hobel-hot]"));

    let root_manifest =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml")).unwrap();
    let required = required_patches_from_manifest(&root_manifest).unwrap();
    assert!(!required.is_empty());
    let problems = check_pins(&manifest, &required, None, None).unwrap();
    assert!(problems.is_empty(), "unexpected pin problems: {problems:?}");

    assert!(new::run(&CreateArgs {
        target: app_dir,
        name: None,
        app_id: None,
        rev: Some(rev.to_string()),
        git: None,
        hobel_path: None,
        platforms: vec![Platform::Desktop],
        force: false,
        no_git: true,
        no_lockfile: true,
        with_skill: false,
    })
    .is_err());

    assert!(validate_package_name("good-app_1").is_ok());
    assert!(validate_package_name("1bad").is_err());
    assert!(validate_package_name("match").is_err());
    assert!(validate_package_name("bad name").is_err());
}

#[test]
fn config_merges_hobel_toml_flavors_and_cli_flags_and_rejects_lowercase_file() {
    let tmp = TempDir::new("config");
    let dir = tmp.path();
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        r#"[package]
name = "demo"
version = "0.2.0"
edition = "2024"

[features]
hot = []
staging = []
extra = []
"#,
    )
    .unwrap();

    // Lowercase hobel.toml is rejected cleanly on case-sensitive platforms.
    #[cfg(target_os = "linux")]
    {
        fs::write(dir.join("hobel.toml"), "[run]\nport = 18002\n").unwrap();
        let err = resolve_run_config(&RunOverrides::default(), dir).unwrap_err();
        assert!(err.message.contains("Hobel.toml"), "{}", err.message);
        fs::remove_file(dir.join("hobel.toml")).unwrap();
    }

    fs::write(
        dir.join("Hobel.toml"),
        r#"[app]
name = "Demo"
id = "ch.hobel.demo"

[run]
bin = "toml-bin"
features = ["from-toml"]
patch = ["src/view.rs"]
port = 18002
mode = "restart"

[flavors.staging]
id_suffix = ".stg"
name_suffix = " Staging"
features = ["staging"]
define = { ENV = "staging" }
"#,
    )
    .unwrap();

    let base = RunOverrides {
        jobs: Some(2),
        ..RunOverrides::default()
    };
    let cfg_toml = resolve_run_config(&base, dir).unwrap();
    assert_eq!(cfg_toml.patch, svec(&["src/view.rs"]));
    assert_eq!(cfg_toml.port, 18002);
    assert_eq!(cfg_toml.mode, DevMode::Restart);
    assert_eq!(cfg_toml.bin.as_deref(), Some("toml-bin"));

    let cli_args = RunOverrides {
        bin: Some("cli-bin".to_string()),
        features: svec(&["extra"]),
        flavor: Some("staging".to_string()),
        patch: svec(&["src/custom/**/*.rs"]),
        port: Some(18003),
        mode: Some(DevMode::Hot),
        app_args: svec(&["--scene", "on"]),
        ..base
    };
    let cfg_cli = resolve_run_config(&cli_args, dir).unwrap();
    assert_eq!(cfg_cli.app.name, "Demo Staging");
    assert_eq!(cfg_cli.app.id, "ch.hobel.demo.stg");
    assert_eq!(cfg_cli.bin.as_deref(), Some("cli-bin"));
    assert_eq!(cfg_cli.features, svec(&["from-toml", "staging", "extra"]));
    assert_eq!(cfg_cli.patch, svec(&["src/custom/**/*.rs"]));
    assert_eq!(cfg_cli.port, 18003);
    assert_eq!(cfg_cli.mode, DevMode::Hot);

    let dx_args = build_dx_args(&cfg_cli);
    assert!(dx_args.contains(&"--hot-patch".to_string()));
    assert!(dx_args.contains(&"hot,from-toml,staging,extra".to_string()));
    assert!(dx_args.iter().any(|a| a.starts_with("--cargo-args=")));
    assert!(dx_args.contains(&"--args=--scene on".to_string()));

    let run_args = build_cargo_run_args(&cfg_cli);
    assert_eq!(run_args[0], "run");
    assert!(run_args.contains(&"--bin".to_string()));
    assert!(run_args.contains(&"cli-bin".to_string()));
    assert!(run_args.ends_with(&svec(&["--", "--scene", "on"])));
}

#[test]
fn pins_detects_missing_patch_mismatched_rev_and_lock_drift() {
    let required = svec(&["wgpu-hal", "winit"]);
    let manifest = render_cargo_toml(
        "demo",
        &HobelSource::Git {
            url: "https://github.com/furbyhaxx/hobel".to_string(),
            rev: Some("aaaaaaaaaaaa".to_string()),
        },
        &required,
    );
    assert!(check_pins(&manifest, &required, None, None)
        .unwrap()
        .is_empty());

    let missing = manifest.replace(
        "winit = { git = \"https://github.com/furbyhaxx/hobel\", rev = \"aaaaaaaaaaaa\" }\n",
        "",
    );
    let probs = check_pins(&missing, &required, None, None).unwrap();
    assert!(probs
        .iter()
        .any(|p| p.contains("patch.crates-io.winit: missing")));

    let mismatched = manifest.replace(
        "winit = { git = \"https://github.com/furbyhaxx/hobel\", rev = \"aaaaaaaaaaaa\" }",
        "winit = { git = \"https://github.com/furbyhaxx/hobel\", rev = \"bbbbbbbbbbbb\" }",
    );
    let probs = check_pins(&mismatched, &required, None, None).unwrap();
    assert!(probs.iter().any(|p| p.contains("Hobel git lines differ")));

    let bad_lock = r#"[[package]]
name = "hobel"
version = "0.0.1"
source = "git+https://github.com/furbyhaxx/hobel?rev=cccccccccccc#cccccccccccc1111111111111111111111111111"
"#;
    let probs = check_pins(&manifest, &required, Some(bad_lock), None).unwrap();
    assert!(probs
        .iter()
        .any(|p| p.contains("Cargo.lock: Hobel is locked at")));
}

#[test]
fn hot_change_classifier_patches_fn_body_waits_on_syntax_and_restarts_on_schema_or_unpatched_file()
{
    let mut before: Snapshot = BTreeMap::new();
    before.insert(
        "external/app/src/view.rs".to_string(),
        b"struct S { x: u32 } pub fn view(s: &S) -> u32 { s.x + 1 }".to_vec(),
    );
    before.insert(
        "external/app/Cargo.toml".to_string(),
        b"[package]\nname = \"app\"\n".to_vec(),
    );
    let globs = svec(&["src/view.rs", "src/ui/**/*.rs"]);

    let mut after_patch = before.clone();
    after_patch.insert(
        "external/app/src/view.rs".to_string(),
        b"struct S { x: u32 } pub fn view(s: &S) -> u32 { s.x + 2 }".to_vec(),
    );
    assert_eq!(
        classify_change("external/app", &globs, &before, &after_patch),
        Some(ChangeDecision::Patch {
            files: svec(&["external/app/src/view.rs"]),
        })
    );

    let mut after_syntax = before.clone();
    after_syntax.insert(
        "external/app/src/view.rs".to_string(),
        b"pub fn view( {".to_vec(),
    );
    assert!(matches!(
        classify_change("external/app", &globs, &before, &after_syntax),
        Some(ChangeDecision::WaitForSyntax { .. })
    ));

    let mut after_struct = before.clone();
    after_struct.insert(
        "external/app/src/view.rs".to_string(),
        b"struct S { x: i64 } pub fn view(s: &S) -> u32 { s.x as u32 + 1 }".to_vec(),
    );
    assert!(matches!(
        classify_change("external/app", &globs, &before, &after_struct),
        Some(ChangeDecision::Restart { .. })
    ));

    let mut after_manifest = before.clone();
    after_manifest.insert(
        "external/app/Cargo.toml".to_string(),
        b"[package]\nname = \"app\"\nversion = \"0.2.0\"\n".to_vec(),
    );
    assert!(matches!(
        classify_change("external/app", &globs, &before, &after_manifest),
        Some(ChangeDecision::Restart { .. })
    ));
}

#[test]
fn mirror_prunes_workspace_members_and_syncs_stale_files() {
    let ws = r#"[workspace]
members = ["apps/*", "crates/*"]
default-members = ["apps/*"]
exclude = ["apps/ignored"]
"#;
    let pruned =
        prune_workspace_manifest(ws, &svec(&["apps/demo", "apps/ignored", "crates/shared"]))
            .unwrap();
    let members_line = pruned
        .lines()
        .find(|l| l.trim_start().starts_with("members"))
        .expect("members line");
    assert!(members_line.contains("apps/demo"));
    assert!(members_line.contains("crates/shared"));
    assert!(!members_line.contains("apps/ignored"));
    let default_line = pruned
        .lines()
        .find(|l| l.trim_start().starts_with("default-members"))
        .expect("default-members line");
    assert!(default_line.contains("apps/demo"));
    assert!(!default_line.contains("apps/ignored"));

    let tmp = TempDir::new("mirror");
    let src = tmp.path().join("proj");
    fs::create_dir_all(src.join("src")).unwrap();
    fs::write(
        src.join("Cargo.toml"),
        "[package]\nname = \"proj\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(src.join("src/main.rs"), "fn main() {}").unwrap();
    fs::write(src.join(".env"), "SECRET=1").unwrap();
    fs::write(src.join(".git"), "gitdir: ../.git/worktrees/proj\n").unwrap();
    fs::write(src.join(".gitignore"), "/target\n").unwrap();
    fs::create_dir_all(src.join("vendor/sub")).unwrap();
    fs::write(
        src.join("vendor/sub/.git"),
        "gitdir: ../../.git/modules/sub\n",
    )
    .unwrap();
    fs::write(src.join("vendor/sub/lib.rs"), "pub fn sub() {}").unwrap();

    let layout = discover_layout(&src.join("Cargo.toml")).unwrap();
    let mut cache = FileCache::default();
    let snap1 = scan_sources(&mut cache, &layout.source_entries()).unwrap();
    assert!(!snap1.keys().any(|k| k.ends_with(".env")));
    assert!(!snap1
        .keys()
        .any(|k| k == "external/.git" || k.ends_with("/.git")));
    assert!(snap1.contains_key("external/.gitignore"));
    assert!(snap1.contains_key("external/vendor/sub/lib.rs"));

    let mirror = tmp.path().join("mirror");
    sync_mirror(&mirror, &layout.crate_key, &snap1).unwrap();
    assert!(mirror.join("external/src/main.rs").is_file());
    assert!(!mirror.join("external/.git").exists());
    assert!(!mirror.join("external/vendor/sub/.git").exists());

    fs::write(src.join("src/extra.rs"), "pub fn x() {}").unwrap();
    let snap2 = scan_sources(&mut cache, &layout.source_entries()).unwrap();
    assert_eq!(
        diff_snapshots(&snap1, &snap2).added,
        svec(&["external/src/extra.rs"])
    );
    sync_mirror(&mirror, &layout.crate_key, &snap2).unwrap();
    assert!(mirror.join("external/src/extra.rs").is_file());

    fs::remove_file(src.join("src/extra.rs")).unwrap();
    let snap3 = scan_sources(&mut cache, &layout.source_entries()).unwrap();
    sync_mirror(&mirror, &layout.crate_key, &snap3).unwrap();
    assert!(!mirror.join("external/src/extra.rs").exists());
}

#[test]
fn hobel_and_cargo_hobel_binaries_work_end_to_end() {
    let exe = env!("CARGO_BIN_EXE_hobel");
    let cargo_hobel = env!("CARGO_BIN_EXE_cargo-hobel");
    let tmp = TempDir::new("e2e-bin");
    let app_dir = tmp.path().join("smoke-app");
    let rev = "1111111111111111111111111111111111111111";

    for (bin, prefix) in [(exe, &[][..]), (cargo_hobel, &["hobel"][..])] {
        let ver = std::process::Command::new(bin)
            .args(prefix)
            .arg("--version")
            .output()
            .unwrap();
        assert!(ver.status.success());
        assert!(String::from_utf8_lossy(&ver.stdout).starts_with("hobel "));
    }

    let created = std::process::Command::new(exe)
        .args([
            "create",
            app_dir.to_str().unwrap(),
            "--rev",
            rev,
            "--no-git",
            "--no-lockfile",
        ])
        .output()
        .unwrap();
    assert!(
        created.status.success(),
        "hobel create failed: {}",
        String::from_utf8_lossy(&created.stderr)
    );

    let checked = std::process::Command::new(cargo_hobel)
        .args([
            "hobel",
            "check",
            "--pins-only",
            "--manifest-path",
            app_dir.join("Cargo.toml").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        checked.status.success(),
        "cargo-hobel check --pins-only failed: {}",
        String::from_utf8_lossy(&checked.stderr)
    );
    assert!(String::from_utf8_lossy(&checked.stdout).contains("Hobel pins agree"));

    let devices_out = std::process::Command::new(exe)
        .arg("devices")
        .output()
        .unwrap();
    assert!(devices_out.status.success());
    let dev_txt = String::from_utf8_lossy(&devices_out.stdout);
    assert!(
        dev_txt.contains("desktop") && dev_txt.contains("web"),
        "{dev_txt}"
    );

    let comp_out = std::process::Command::new(exe)
        .args(["completions", "bash"])
        .output()
        .unwrap();
    assert!(comp_out.status.success());
    assert!(String::from_utf8_lossy(&comp_out.stdout).contains("complete -F _hobel_complete hobel"));

    let doctor = std::process::Command::new(exe)
        .args([
            "doctor",
            "--manifest-path",
            app_dir.join("Cargo.toml").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        doctor.status.success(),
        "hobel doctor failed: {}",
        String::from_utf8_lossy(&doctor.stderr)
    );
    let doc_out = String::from_utf8_lossy(&doctor.stdout);
    assert!(doc_out.contains("project: smoke-app"));
    assert!(doc_out.contains("Hobel.toml"));
    assert!(doc_out.contains("Hobel pins: URL, rev, and [patch.crates-io] agree"));
}

#[test]
fn bin_entry_resolution_handles_default_custom_named_autobins_and_workspace_packages() {
    let mut snap: Snapshot = BTreeMap::new();
    snap.insert(
        "external/app/Cargo.toml".to_string(),
        br#"[package]
name = "app"
version = "0.1.0"
default-run = "tool"

[[bin]]
name = "custom"
path = "./src/custom_entry.rs"

[[bin]]
name = "inferred"
"#
        .to_vec(),
    );
    snap.insert(
        "external/app/src/main.rs".to_string(),
        b"fn main() {}".to_vec(),
    );
    snap.insert(
        "external/app/src/custom_entry.rs".to_string(),
        b"fn main() {}".to_vec(),
    );
    snap.insert(
        "external/app/src/bin/tool.rs".to_string(),
        b"fn main() {}".to_vec(),
    );
    snap.insert(
        "external/app/src/bin/inferred/main.rs".to_string(),
        b"fn main() {}".to_vec(),
    );
    snap.insert(
        "external/app/src/bin/extra/main.rs".to_string(),
        b"fn main() {}".to_vec(),
    );
    snap.insert(
        "external/app/src/lib.rs".to_string(),
        b"pub fn f() {}".to_vec(),
    );

    assert_eq!(
        resolve_bin_entry_keys("external/app", &snap, None),
        svec(&["external/app/src/bin/tool.rs"])
    );
    assert_eq!(
        resolve_bin_entry_keys("external/app", &snap, Some("custom")),
        svec(&["external/app/src/custom_entry.rs"])
    );
    assert_eq!(
        resolve_bin_entry_keys("external/app", &snap, Some("inferred")),
        svec(&["external/app/src/bin/inferred/main.rs"])
    );
    assert_eq!(
        resolve_bin_entry_keys("external/app", &snap, Some("extra")),
        svec(&["external/app/src/bin/extra/main.rs"])
    );
    assert_eq!(
        resolve_bin_entry_keys("external/app", &snap, Some("app")),
        svec(&["external/app/src/main.rs"])
    );

    let mut no_auto: Snapshot = BTreeMap::new();
    no_auto.insert(
        "external/app/Cargo.toml".to_string(),
        br#"[package]
name = "app"
version = "0.1.0"
autobins = false

[[bin]]
name = "only"
path = "bin/only.rs"
"#
        .to_vec(),
    );
    no_auto.insert(
        "external/app/src/main.rs".to_string(),
        b"fn main() {}".to_vec(),
    );
    no_auto.insert(
        "external/app/bin/only.rs".to_string(),
        b"fn main() {}".to_vec(),
    );
    assert_eq!(
        resolve_bin_entry_keys("external/app", &no_auto, None),
        svec(&["external/app/bin/only.rs"])
    );

    let mut ws_snap: Snapshot = BTreeMap::new();
    ws_snap.insert(
        "external/apps/a/Cargo.toml".to_string(),
        b"[package]\nname = \"alpha\"\n".to_vec(),
    );
    ws_snap.insert(
        "external/apps/a/src/main.rs".to_string(),
        b"fn main() {}".to_vec(),
    );
    ws_snap.insert(
        "external/apps/b/Cargo.toml".to_string(),
        b"[package]\nname = \"beta\"\n".to_vec(),
    );
    ws_snap.insert(
        "external/apps/b/src/main.rs".to_string(),
        b"fn main() {}".to_vec(),
    );
    assert_eq!(
        resolve_package_crate_key("external/apps/a", &ws_snap, Some("beta")),
        "external/apps/b"
    );
}
