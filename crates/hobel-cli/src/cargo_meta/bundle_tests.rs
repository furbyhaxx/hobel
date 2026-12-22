use super::*;
use serde_json::json;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("hobel-bundle-test-{}", getrandom::u64().unwrap()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn declaration(value: Value) -> Declaration {
    serde_json::from_value(value).unwrap()
}

#[test]
fn bundle_graph_ignores_build_dev_and_unrelated_crates_and_deduplicates_diamonds() {
    let f = Fixture::new();
    fs::write(f.0.join("image"), b"pixels").unwrap();
    let manifest = f.0.join("Cargo.toml");
    let graph = json!({
        "resolve":{"root":"app","nodes":[
            {"id":"app","deps":[
                {"pkg":"a","dep_kinds":[{"kind":null}]},
                {"pkg":"b","dep_kinds":[{"kind":null}]},
                {"pkg":"dev","dep_kinds":[{"kind":"dev"}]},
                {"pkg":"build","dep_kinds":[{"kind":"build"}]}
            ]},
            {"id":"a","deps":[{"pkg":"b","dep_kinds":[{"kind":null}]}]},
            {"id":"b","deps":[]}
        ]},
        "packages":[
            {"id":"app"},{"id":"a"},
            {"id":"b","manifest_path":manifest,"metadata":{"hobel":{"assets":{"logo":"image","alias":"image"}}}},
            {"id":"other","metadata":{"hobel":{"bad":true}}}
        ]
    });
    let mut bundle = Bundle::default();
    let mut seen = BTreeSet::new();
    for _ in 0..2 {
        bundle
            .merge_graph(&graph, &mut seen, BuildTarget::Desktop, false)
            .unwrap();
    }
    assert_eq!(bundle.assets.len(), 2);
    let mut args = Vec::new();
    let stage = bundle.append_args(&mut args).unwrap().unwrap();
    let dir = Path::new(&args[1]).join("hob-assets");
    let manifest = fs::read(dir.join("manifest.json")).unwrap();
    let value: Value = serde_json::from_slice(&manifest).unwrap();
    let hash = blake3::hash(b"pixels").to_hex().to_string();
    assert_eq!(value["blake3"]["logo"], hash);
    assert_eq!(fs::read(dir.join(&hash)).unwrap(), b"pixels");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    bundle.publish(&f.0, "app").unwrap();
    assert_eq!(
        manifest,
        fs::read(f.0.join("hob-assets/app/manifest.json")).unwrap()
    );
    let output = f.0.join("hob-assets/app");
    fs::write(output.join("foreign.txt"), "other").unwrap();
    Bundle::default().publish(&f.0, "app").unwrap();
    assert!(!output.join(&hash).exists());
    assert!(!output.join("manifest.json").exists());
    assert!(output.join("foreign.txt").exists());
    drop(stage);
    assert!(!dir.exists());
}

#[test]
fn bundle_rejects_conflicting_permissions_duplicate_assets_escaping_paths_and_unknown_fields() {
    let f = Fixture::new();
    fs::write(f.0.join("item"), "asset").unwrap();
    let base = f.0.join("sub");
    fs::create_dir(&base).unwrap();
    let mut b = Bundle::default();
    let asset = json!({"assets":{"copy":"item"}});
    b.merge(&f.0, declaration(asset.clone()), BuildTarget::Web)
        .unwrap();
    assert!(
        b.merge(&f.0, declaration(asset), BuildTarget::Web)
            .unwrap_err()
            .to_string()
            .contains("duplicate")
    );
    assert!(
        b.merge(
            &base,
            declaration(json!({"assets":{"escape":"../item"}})),
            BuildTarget::Web
        )
        .is_err()
    );
    assert!(serde_json::from_value::<Declaration>(json!({"andriod":{}})).is_err());
    b.merge(
        &f.0,
        declaration(json!({"android":{"deny_permissions":["android.permission.CAMERA"]}})),
        BuildTarget::Apk,
    )
    .unwrap();
    assert!(b.validate_permissions(&["CAMERA".into()]).is_err());
    b.merge(
        &f.0,
        declaration(json!({"android":{"permissions":["CAMERA"]}})),
        BuildTarget::Apk,
    )
    .unwrap();
    assert!(b.validate_permissions(&[]).is_err());
}

#[test]
fn bundle_native_bridges_merge_in_a_stable_order_and_report_conflicts() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("kt")).unwrap();
    fs::write(f.0.join("Native.swift"), "").unwrap();
    let mut b = Bundle::default();
    let decl = json!({"android":{"min_sdk":28,"permissions":["CAMERA"],"gradle":["org.example:camera:1.0"],"kotlin_src":["kt"]},
        "ios":{"swift_src":["Native.swift"],"frameworks":["AVFoundation"],"plist":{"NSCameraUsageDescription":"Capture images"}}});
    b.merge(&f.0, declaration(decl.clone()), BuildTarget::Apk)
        .unwrap();
    assert!(b.swift.is_empty());
    assert!(b.validate_sdk(Some(27)).is_err());
    b.validate_sdk(Some(28)).unwrap();
    let mut args = Vec::new();
    b.append_args(&mut args).unwrap();
    assert_eq!(
        &args[..4],
        [
            "--hob-min-sdk",
            "28",
            "--permission",
            "android.permission.CAMERA"
        ]
    );
    assert!(args.iter().any(|a| a == "org.example:camera:1.0"));
    assert!(
        b.merge(
            &f.0,
            declaration(json!({"android":{"gradle":["org.example:camera:2.0"]}})),
            BuildTarget::Apk
        )
        .is_err()
    );
    let mut ios = Bundle::default();
    ios.merge(&f.0, declaration(decl), BuildTarget::Ios)
        .unwrap();
    assert!(ios.permissions.is_empty());
    let mut args = Vec::new();
    ios.append_args(&mut args).unwrap();
    assert_eq!(args[0], "--hob-swift");
    assert_eq!(
        &args[2..],
        [
            "--hob-framework",
            "AVFoundation",
            "--hob-plist",
            "NSCameraUsageDescription",
            "Capture images"
        ]
    );
    assert!(
        ios.merge(
            &f.0,
            declaration(json!({"ios":{"plist":{"NSCameraUsageDescription":"different"}}})),
            BuildTarget::Ipa
        )
        .is_err()
    );
}

#[test]
fn bundle_resolves_transitive_metadata_from_the_selected_cargo_package_and_platform() {
    let f = Fixture::new();
    let make = |name: &str, tail: &str| {
        let dir = f.0.join(name);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/lib.rs"), "").unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            format!("[package]\nname = '{name}'\nversion = '0.1.0'\nedition = '2024'\n{tail}"),
        )
        .unwrap();
    };
    fs::write(
        f.0.join("Cargo.toml"),
        "[workspace]\nresolver='3'\nmembers=['app','bridge','images','mobile']",
    )
    .unwrap();
    make(
        "app",
        r#"[dependencies]
bridge = { path = "../bridge" }
[target.'cfg(target_os = "android")'.dependencies]
mobile = { path = "../mobile" }
"#,
    );
    make("bridge", "[dependencies]\nimages = { path = '../images' }");
    make(
        "images",
        "[package.metadata.hobel.assets]\nlogo = 'logo.png'",
    );
    make(
        "mobile",
        "[package.metadata.hobel.android]\npermissions = ['CAMERA']\n[package.metadata.hobel.assets]\nmobile = 'src/lib.rs'",
    );
    fs::write(f.0.join("images/logo.png"), "data").unwrap();

    let manifest = f.0.join("app/Cargo.toml");
    for target in ["desktop", "web", "apk", "ios"] {
        let crate::args::Command::Build(mut opts) =
            crate::args::parse(&["hobel".into(), "build".into(), target.into()]).unwrap()
        else {
            panic!("expected build");
        };
        if target == "apk" {
            opts.abi = Some("arm64-v8a".into());
        }
        let bundle =
            Bundle::discover_build(&opts, &manifest, &HobelConfig::default(), &[]).unwrap();
        assert_eq!(fs::read(&bundle.assets["logo"]).unwrap(), b"data");
        let mut args = Vec::new();
        let _stage = bundle.append_args(&mut args).unwrap();
        let output = if matches!(target, "desktop" | "web") {
            let base = f.0.join(target);
            bundle.publish(&base, "app").unwrap();
            base.join("hob-assets/app")
        } else {
            assert_eq!(args[0], "--hob-assets");
            Path::new(&args[1]).join("hob-assets")
        };
        let index: Value =
            serde_json::from_slice(&fs::read(output.join("manifest.json")).unwrap()).unwrap();
        let digest = index["blake3"]["logo"].as_str().unwrap();
        assert_eq!(digest, blake3::hash(b"data").to_hex().as_str());
        assert_eq!(fs::read(output.join(digest)).unwrap(), b"data");
        assert_eq!(bundle.assets.contains_key("mobile"), target == "apk");
        assert_eq!(
            bundle.permissions.contains("android.permission.CAMERA"),
            target == "apk"
        );
    }
}
