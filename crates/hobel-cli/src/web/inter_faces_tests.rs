use serde_json::json;

use super::*;

/// An app whose `hobel` sits in `checkout`, reached through `hobel-kit` as a normal or dev dependency.
fn metadata(checkout: &Path, features: &[&str], kind: Option<&str>) -> Value {
    let git = "git+https://example.com/hobel.git?rev=abc#abc";
    json!({
        "workspace_members": ["app"],
        "packages": [
            { "id": "app", "name": "app", "source": null, "manifest_path": "/app/Cargo.toml" },
            { "id": "kit", "name": "hobel-kit", "source": git, "manifest_path": "/kit/Cargo.toml" },
            { "id": "hobel", "name": "hobel", "source": git, "manifest_path": checkout.join("Cargo.toml") },
        ],
        "resolve": { "nodes": [
            { "id": "app", "features": [], "deps": [{ "pkg": "kit", "dep_kinds": [{ "kind": kind }] }] },
            { "id": "kit", "features": [], "deps": [{ "pkg": "hobel", "dep_kinds": [{ "kind": null }] }] },
            { "id": "hobel", "features": features, "deps": [] },
        ] },
    })
}

#[test]
fn an_app_that_pins_hobel_by_revision_gets_the_full_faces() {
    let dir = std::env::temp_dir().join(format!("hobel-inter-faces-{}", std::process::id()));
    let (checkout, app, out) = (dir.join("hobel"), dir.join("app"), dir.join("out"));
    for d in [&checkout.join("assets/web"), &app, &out] {
        fs::create_dir_all(d).unwrap();
    }
    for face in FACES {
        fs::write(checkout.join("assets/web").join(face), face).unwrap();
    }
    fs::write(app.join("app.d"), "/app/target/app.wasm: /app/src/lib.rs").unwrap();
    fs::write(
        app.join("Cargo.lock"),
        "[[package]]\nname = \"hobel\"\nversion = \"0.0.1\"\nsource = \"git+https://example.com/hobel.git#abc\"\n",
    )
    .unwrap();

    copy(&app.join("app.d"), &app, &out, "app", false, || Ok(metadata(&checkout, &["embedded-fonts"], None))).unwrap();
    for face in FACES {
        assert_eq!(fs::read_to_string(out.join(face)).unwrap(), face);
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_app_with_its_own_fonts_or_a_dev_only_hobel_gets_none() {
    let checkout = Path::new("/hobel");
    let dir = |features: &[&str], kind, example| in_metadata(&metadata(checkout, features, kind), "app", example).unwrap();
    let faces = Some(checkout.join("assets/web"));
    assert_eq!(dir(&[], None, false), None);
    assert_eq!(dir(&["embedded-fonts"], Some("dev"), false), None);
    assert_eq!(dir(&["embedded-fonts"], Some("dev"), true), faces);
}

#[test]
fn a_path_dependency_is_found_in_dep_info_with_spaces_in_its_path() {
    let text = "/t/app.wasm: /my\\ src/crates/hobel/assets/web/first/Inter-Regular.ttf /app/src/lib.rs";
    assert_eq!(in_dep_info(text, Path::new("/ws")), Some(PathBuf::from("/my src/crates/hobel/assets/web")));
    assert_eq!(in_dep_info("/t/app.wasm: /app/src/lib.rs", Path::new("/ws")), None);
}
