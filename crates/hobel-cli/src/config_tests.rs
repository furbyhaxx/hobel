use std::path::{Path, PathBuf};

use crate::args::DevMode;
use crate::cargo_meta::PackageMeta;
use crate::config::{CONFIG_FILE_NAME, parse_hobel_toml_str, resolve_app_identity};

#[test]
fn parses_full_hobel_toml_schema_and_merges_flavors_and_cli_defines() {
    let sample = r#"
[app]
name = "Field Notes"
id = "ch.hobel.notes"
version = "1.2.3"
build_number = 42
icon = "assets/icon.png"
schemes = ["fieldnotes"]

[app.capabilities]
location = true
connectivity = true
biometrics = false
microphone = true
media_playback = true
background_jobs = false
share_targets = ["text/plain", "image/*"]
android_permissions = ["android.permission.VIBRATE"]

[assets]
paths = ["assets/"]
fonts = ["assets/fonts/Inter.ttf"]

[run]
package = "field-notes"
bin = "field-notes"
features = ["dev-overlay"]
mode = "hot"
port = 18888
web_port = 8123
patch = ["src/view.rs", "src/pages/**/*.rs"]
interactive = false
tokens = "themes/dev.json"

[build.desktop]
profile = "perf"
features = ["desktop-fx"]

[build.web]
out = "dist/web"
opt = true
html = true
names = false
features = ["webgl"]

[build.android]
abis = ["arm64-v8a", "x86_64"]
min_sdk = 28
manifest = "android/AndroidManifest.xml"
kotlin_src = ["android/src"]
keystore = "keys/release.jks"
key_alias = "upload"
features = ["mobile-ui"]

[build.ios]
deployment_target = "16.0"
sign = "-"
provisioning_profile = "ios/app.mobileprovision"
entitlements = "ios/App.entitlements"
features = ["ios-fx"]

[build.macos]
min_os = "14.0"
sign = "Developer ID Application"
features = ["mac-menu"]

[flavors.staging]
id_suffix = ".staging"
name_suffix = " (Staging)"
features = ["staging"]
define = { API_URL = "https://staging.example.com", REGION = "eu-central" }
"#;

    let cfg = parse_hobel_toml_str(sample, Path::new(CONFIG_FILE_NAME)).unwrap();
    assert_eq!(cfg.app.name.as_deref(), Some("Field Notes"));
    assert_eq!(cfg.app.id.as_deref(), Some("ch.hobel.notes"));
    assert_eq!(cfg.app.build_number, Some(42));
    assert_eq!(cfg.app.schemes, vec!["fieldnotes"]);
    assert!(cfg.app.capabilities.location);
    assert!(cfg.app.capabilities.microphone);
    assert!(cfg.app.capabilities.media_playback);
    assert_eq!(cfg.run.mode, Some(DevMode::Hot));
    assert_eq!(cfg.run.port, Some(18888));
    assert_eq!(cfg.run.web_port, Some(8123));
    assert_eq!(cfg.run.interactive, Some(false));
    assert_eq!(cfg.run.tokens.as_deref(), Some(Path::new("themes/dev.json")));
    assert_eq!(cfg.build.web.out, Some(PathBuf::from("dist/web")));
    assert_eq!(cfg.build.android.abis, vec!["arm64-v8a", "x86_64"]);
    assert_eq!(cfg.build.android.min_sdk, Some(28));
    assert_eq!(cfg.build.ios.deployment_target.as_deref(), Some("16.0"));
    assert_eq!(cfg.build.macos.min_os.as_deref(), Some("14.0"));

    let fake_pkg = PackageMeta {
        name: "field-notes".to_string(),
        version: "0.1.0".to_string(),
        manifest_path: PathBuf::from("/proj/Cargo.toml"),
        crate_dir: PathBuf::from("/proj"),
        default_run: None,
        features: Default::default(),
        targets: Vec::new(),
        workspace_deps: Vec::new(),
    };

    let (identity, flavor_feats) = resolve_app_identity(
        &cfg,
        Path::new("/proj"),
        &fake_pkg,
        Some("staging"),
        Some("2.0.0"),
        Some(99),
        &[(
            "API_URL".to_string(),
            "https://override.example.com".to_string(),
        )],
    )
    .unwrap();

    assert_eq!(identity.name, "Field Notes (Staging)");
    assert_eq!(identity.id, "ch.hobel.notes.staging");
    assert_eq!(identity.version, "2.0.0");
    assert_eq!(identity.build_number, 99);
    assert_eq!(identity.icon, Some(PathBuf::from("/proj/assets/icon.png")));
    assert_eq!(flavor_feats, vec!["staging"]);
    assert_eq!(
        identity.defines.get("API_URL").map(String::as_str),
        Some("https://override.example.com")
    );
    assert_eq!(
        identity.defines.get("REGION").map(String::as_str),
        Some("eu-central")
    );
}

#[test]
fn rejects_unknown_keys_and_unknown_flavors_with_actionable_errors() {
    let bad_top = "[dev]\nport = 18000\n";
    let err = parse_hobel_toml_str(bad_top, Path::new("Hobel.toml")).unwrap_err();
    assert!(
        err.message.contains("unknown key `dev`"),
        "unexpected error: {}",
        err.message
    );

    let bad_nested = "[run]\npatch_globs = []\n";
    let err2 = parse_hobel_toml_str(bad_nested, Path::new("Hobel.toml")).unwrap_err();
    assert!(
        err2.message.contains("unknown key `patch_globs` in [run]"),
        "unexpected error: {}",
        err2.message
    );

    let cfg = parse_hobel_toml_str("[app]\nname = \"Demo\"\n", Path::new("Hobel.toml")).unwrap();
    let fake_pkg = PackageMeta {
        name: "demo".to_string(),
        version: "0.1.0".to_string(),
        manifest_path: PathBuf::from("/proj/Cargo.toml"),
        crate_dir: PathBuf::from("/proj"),
        default_run: None,
        features: Default::default(),
        targets: Vec::new(),
        workspace_deps: Vec::new(),
    };
    let err3 = resolve_app_identity(
        &cfg,
        Path::new("/proj"),
        &fake_pkg,
        Some("prod"),
        None,
        None,
        &[],
    )
    .unwrap_err();
    assert!(err3.message.contains("unknown --flavor 'prod'"));
}

#[test]
fn android_home_and_alarm_config_rejects_invalid_input() {
    let parse = |text: &str| parse_hobel_toml_str(text, Path::new("project/Hobel.toml"));
    for (text, key) in [
        ("[app.capabilities]\nexact_alarms = true", "exact_alarms"),
        (
            "[app.capabilities]\nfull_screen_alarms = true",
            "full_screen_alarms",
        ),
        ("[app.capabilities]\nalarms = 'yes'", "alarms"),
    ] {
        let err = parse(text).unwrap_err().message;
        assert!(
            err.contains("project/Hobel.toml") && err.contains(key),
            "{err}"
        );
    }
    for capabilities in [
        "",
        "alarms = true",
        "alarms = true\nexact_alarms = true",
        "alarm_clock = true",
        "alarm_clock = true\nfull_screen_alarms = true",
        "alarms = true\nalarm_clock = true\nexact_alarms = true\nfull_screen_alarms = true",
    ] {
        parse(&format!("[app.capabilities]\n{capabilities}\n")).unwrap();
    }
    let entry = "id = 'new'\nlabel = '@string/new_session'\nicon = '@drawable/new_session'\nurl = 'demo://home/new'\n";
    let prefix = "[app]\nschemes = ['demo']\n[[build.android.shortcuts]]\n";
    for (bad, field) in [
        (entry.replace("id = 'new'", "id = 'New'"), "id"),
        (
            entry.replace("id = 'new'", &format!("id = '{}'", "a".repeat(49))),
            "id",
        ),
        (entry.replace("@string/new_session", "New session"), "label"),
        (
            entry.replace("@drawable/new_session", "@string/new_session"),
            "icon",
        ),
        (entry.replace("demo://home/new", "other://home/new"), "url"),
        (entry.replace("demo://home/new", "demo://home/%xx"), "url"),
        (format!("{entry}typo = true\n"), "typo"),
        (
            entry.replace("icon = '@drawable/new_session'\n", ""),
            "icon",
        ),
        (format!("{entry}[[build.android.shortcuts]]\n{entry}"), "id"),
    ] {
        let err = parse(&format!("{prefix}{bad}")).unwrap_err().message;
        assert!(
            err.contains("project/Hobel.toml") && err.contains(field),
            "{err}"
        );
    }
    let widget = "[app]\nschemes = ['demo']\n[[build.android.widgets]]\nid = 'sessions'\nlabel = '@string/sessions'\nempty = '@string/open'\nurl = 'demo://home/list'\n";
    assert!(parse(widget).is_ok());
    assert!(
        parse(&widget.replace("@string/open", "open"))
            .unwrap_err()
            .message
            .contains("empty")
    );
    assert!(parse(&format!("{widget}[[build.android.widgets]]\nid = 'sessions'\nlabel = '@string/a'\nempty = '@string/b'\nurl = 'demo://home/list'\n")).unwrap_err().message.contains("id"));
}

#[test]
fn android_packager_arguments_preserve_flavor_order_and_opt_ins() {
    use crate::args::{self, Command};
    use crate::build_cmd::build_android_packager_args;

    let text = r#"
[app]
id = "dev.example.app"
schemes = ["demo"]
[app.capabilities]
alarms = true
exact_alarms = true
alarm_clock = true
full_screen_alarms = true
[[build.android.shortcuts]]
id = "new"
label = "@string/new_session"
icon = "@drawable/new_session"
url = "demo://home/new"
[[build.android.shortcuts]]
id = "list"
label = "@string/list"
icon = "@mipmap/icon"
url = "demo://home/list"
[[build.android.widgets]]
id = "sessions"
label = "@string/sessions"
empty = "@string/open"
url = "demo://home/list"
[flavors.staging]
id_suffix = ".staging"
"#;
    let cfg = parse_hobel_toml_str(text, Path::new("Hobel.toml")).unwrap();
    let pkg = PackageMeta {
        name: "demo".into(),
        version: "1.0.0".into(),
        manifest_path: "Cargo.toml".into(),
        crate_dir: ".".into(),
        default_run: None,
        features: Default::default(),
        targets: vec![],
        workspace_deps: vec![],
    };
    let (identity, features) =
        resolve_app_identity(&cfg, Path::new("."), &pkg, Some("staging"), None, None, &[]).unwrap();
    let Command::Build(opts) =
        args::parse(&["hobel".into(), "build".into(), "apk".into()]).unwrap()
    else {
        panic!("expected build")
    };
    for (bundle, install) in [(false, Some(Some("device"))), (false, None), (true, None)] {
        let args = build_android_packager_args(
            &opts,
            bundle,
            install,
            "demo",
            Path::new("Cargo.toml"),
            &cfg,
            Path::new("."),
            &identity,
            &features,
        );
        assert!(
            args.windows(2)
                .any(|p| p == ["--app-id", "dev.example.app.staging"])
        );
        for flag in [
            "--alarms",
            "--exact-alarms",
            "--alarm-clock",
            "--full-screen-alarms",
        ] {
            assert!(args.iter().any(|a| a == flag));
        }
        let objects = |flag: &str| {
            args.windows(2)
                .filter(|pair| pair[0] == flag)
                .map(|pair| serde_json::from_str::<serde_json::Value>(&pair[1]).unwrap())
                .collect::<Vec<_>>()
        };
        let shortcuts = objects("--app-shortcut");
        assert_eq!(
            shortcuts
                .iter()
                .map(|s| s["id"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["new", "list"]
        );
        assert_eq!(shortcuts[0]["url"], "demo://home/new");
        assert_eq!(objects("--home-widget")[0]["empty"], "@string/open");
        assert_eq!(args.iter().any(|s| s == "--aab"), bundle);
    }
    let empty = crate::config::HobelConfig::default();
    let (identity, _) =
        resolve_app_identity(&empty, Path::new("."), &pkg, None, None, None, &[]).unwrap();
    let args = build_android_packager_args(
        &opts,
        false,
        None,
        "demo",
        Path::new("Cargo.toml"),
        &empty,
        Path::new("."),
        &identity,
        &[],
    );
    for flag in [
        "--alarms",
        "--exact-alarms",
        "--alarm-clock",
        "--full-screen-alarms",
        "--app-shortcut",
        "--home-widget",
    ] {
        assert!(!args.iter().any(|a| a == flag));
    }
}

#[test]
fn run_tokens_must_be_a_relative_json_path() {
    for value in [r#""../outside.json""#, r#""/etc/file.json""#, r#""Cargo.toml""#, "7"] {
        let input = format!("[run]\ntokens = {value}");
        assert!(parse_hobel_toml_str(&input, Path::new(CONFIG_FILE_NAME)).is_err());
    }
}
