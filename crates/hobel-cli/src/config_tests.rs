use std::path::{Path, PathBuf};

use crate::args::DevMode;
use crate::cargo_meta::PackageMeta;
use crate::config::{parse_hobel_toml_str, resolve_app_identity, CONFIG_FILE_NAME};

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
