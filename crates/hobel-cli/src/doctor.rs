//! Environment and project health diagnostics for `hobel doctor`.

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::args::DoctorArgs;
use crate::config::{find_manifest, load_crate_meta, load_hobel_toml, CONFIG_FILE_NAME};
use crate::dx::{self, DxStatus};
use crate::pins::{check_pins, combine_workspace_and_crate_if_needed, resolve_required_patches};
use crate::web::WASM_OPT_HINT;
use crate::{CliError, REQUIRED_DX_VERSION};

pub fn run(opts: &DoctorArgs) -> Result<(), CliError> {
    let mut errors = 0usize;

    match tool_version("rustc", &["--version"]) {
        Some(ver) => println!("[ok]   rustc: {ver}"),
        None => {
            println!("[err]  rustc: not found on PATH");
            errors += 1;
        }
    }
    match tool_version("cargo", &["--version"]) {
        Some(ver) => println!("[ok]   cargo: {ver}"),
        None => {
            println!("[err]  cargo: not found on PATH");
            errors += 1;
        }
    }

    if let Some(host) = rustc_host_triple() {
        println!("[ok]   host target: {host}");
        check_platform_prereqs(&host);
    }

    match dx::detect() {
        DxStatus::Ready { path, version } => {
            let unpinned_tag = if dx::is_required_dioxus_version(&version) {
                ""
            } else {
                " [unpinned; default pin is 0.7.10]"
            };
            if cfg!(windows) {
                println!(
                    "[warn] dx: {version} ({}){unpinned_tag} — stock upstream dx {REQUIRED_DX_VERSION} has known Windows patching bugs; `hobel run` defaults to watch-and-restart (pass `--hot` with a patched/newer dx via HOBEL_DX or HOBEL_DX_UNPINNED=1 to opt in)",
                    path.display()
                );
            } else {
                println!("[ok]   dx: {version} ({}){unpinned_tag}", path.display());
            }
        }
        DxStatus::WrongVersion { path, version } => {
            println!(
                "[warn] dx: found '{}' at {}, expected dioxus-cli {REQUIRED_DX_VERSION} (the Deno `dx` command is unrelated). Install with: {} (or set HOBEL_DX / HOBEL_DX_UNPINNED=1)",
                version,
                path.display(),
                DxStatus::install_hint()
            );
        }
        DxStatus::Missing => {
            println!(
                "[warn] dx: not found. `hobel run` will use watch-and-restart mode. For live fn-body patching, install: {}",
                DxStatus::install_hint()
            );
        }
    }

    let cwd = env::current_dir()
        .map_err(|err| CliError::new(format!("cannot read current directory: {err}")))?;
    let manifest = match find_manifest(opts.manifest_path.as_deref(), &cwd) {
        Ok(manifest) => {
            errors += check_project(&manifest, opts.hobel_manifest.as_deref());
            Some(manifest)
        }
        Err(err) if opts.manifest_path.is_some() => return Err(err),
        Err(_) => {
            println!("[info] project: no Cargo.toml found in current directory");
            None
        }
    };
    let project_cwd = manifest.as_deref().and_then(Path::parent).unwrap_or(&cwd);

    errors += check_web(opts, manifest.as_deref());
    errors += check_android(opts, project_cwd);
    errors += check_ios(opts);

    if errors > 0 {
        Err(CliError::new(format!("doctor reported {errors} error(s)")))
    } else {
        Ok(())
    }
}

fn check_web(opts: &DoctorArgs, manifest: Option<&Path>) -> usize {
    let mut errors = 0usize;
    let has_target = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .is_some_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.trim() == "wasm32-unknown-unknown")
        });
    let bindgen = tool_version("wasm-bindgen", &["--version"]);

    if !opts.web && !has_target && bindgen.is_none() {
        println!(
            "[info] Web toolchain not configured; run `hobel doctor --web` for WebAssembly checks"
        );
        return 0;
    }

    if has_target {
        println!("[ok]   wasm32 target: wasm32-unknown-unknown installed");
    } else {
        let tag = if opts.web { "[err] " } else { "[warn]" };
        println!("{tag} wasm32 target: missing (run `rustup target add wasm32-unknown-unknown`)");
        if opts.web {
            errors += 1;
        }
    }

    match bindgen {
        Some(v) => println!("[ok]   wasm-bindgen: {v}"),
        None => {
            let tag = if opts.web { "[err] " } else { "[warn]" };
            println!("{tag} wasm-bindgen: missing (run `cargo install wasm-bindgen-cli`)");
            if opts.web {
                errors += 1;
            }
        }
    }

    match tool_version("wasm-opt", &["--version"]) {
        Some(v) => println!("[ok]   wasm-opt: {v}"),
        None if needs_wasm_opt(manifest) => {
            let tag = if opts.web { "[err] " } else { "[warn]" };
            println!("{tag} wasm-opt: missing ({WASM_OPT_HINT})");
            if opts.web {
                errors += 1;
            }
        }
        None => {}
    }
    errors
}

/// Without a project the answer is yes, because `hobel create` turns `opt` on.
fn needs_wasm_opt(manifest: Option<&Path>) -> bool {
    let Some(manifest) = manifest else {
        return true;
    };
    let Ok(meta) = load_crate_meta(manifest) else {
        return false;
    };
    matches!(
        load_hobel_toml(&meta.crate_dir, &meta.workspace_root),
        Ok(Some((_, config))) if config.build.web.opt == Some(true)
    )
}

fn check_ios(opts: &DoctorArgs) -> usize {
    if !opts.ios && !cfg!(target_os = "macos") {
        return 0;
    }
    if !cfg!(target_os = "macos") {
        println!("[err]  iOS: requires a macOS host with Xcode installed");
        return 1;
    }
    let mut errors = 0usize;
    match tool_version("xcodebuild", &["-version"]) {
        Some(v) => println!("[ok]   Xcode: {v}"),
        None => {
            if opts.ios {
                println!("[err]  Xcode: `xcodebuild` not found (install Xcode from the App Store)");
                errors += 1;
            } else {
                println!("[info] Xcode: not configured; run `hobel doctor --ios` for iOS checks");
            }
        }
    }
    errors
}

fn check_android(opts: &DoctorArgs, cwd: &Path) -> usize {
    let configured = [
        "ANDROID_HOME",
        "ANDROID_SDK_ROOT",
        "ANDROID_NDK_HOME",
        "ANDROID_NDK_LATEST_HOME",
    ]
    .iter()
    .any(|name| env::var_os(name).is_some_and(|value| !value.is_empty()));
    if !opts.android && !configured {
        println!(
            "[info] Android SDK not configured; run `hobel doctor --android` for Android setup checks"
        );
        return 0;
    }
    match crate::android::invoke("doctor", [cwd]) {
        Ok(0) => 0,
        Ok(_) => usize::from(opts.android),
        Err(err) => {
            println!("[warn] Android: {err}");
            usize::from(opts.android)
        }
    }
}

fn check_project(manifest: &Path, hobel_manifest: Option<&Path>) -> usize {
    let mut errors = 0usize;
    let meta = match load_crate_meta(manifest) {
        Ok(m) => m,
        Err(err) => {
            println!("[info] project: {} ({})", manifest.display(), err.message);
            return 0;
        }
    };

    println!(
        "[ok]   project: {} ({})",
        meta.package_name,
        meta.manifest_path.display()
    );

    if meta.has_hot_feature {
        println!("[ok]   hot feature: [features] hot is defined");
    } else {
        println!(
            "[warn] hot feature: missing in {} — add `hot = [\"hobel/hot\"]` under [features] for live patching",
            meta.manifest_path.display()
        );
    }

    if meta.has_hot_profile {
        println!("[ok]   hot profile: [profile.hobel-hot] is defined");
    } else {
        println!(
            "[info] hot profile: not in Cargo.toml (`hobel run` supplies one automatically when needed)"
        );
    }

    match load_hobel_toml(&meta.crate_dir, &meta.workspace_root) {
        Ok(Some((path, _))) => println!("[ok]   config: {}", path.display()),
        Ok(None) => println!("[info] config: no {CONFIG_FILE_NAME} (using built-in defaults)"),
        Err(err) => {
            println!("[err]  config: {}", err.message);
            errors += 1;
        }
    }

    let ws_manifest = meta.workspace_root.join("Cargo.toml");
    let required = match resolve_required_patches(hobel_manifest) {
        Ok(r) => r,
        Err(err) => {
            println!("[err]  hobel manifest: {}", err.message);
            return errors + 1;
        }
    };
    if let (Ok(ws_text), Ok(crate_text)) = (
        fs::read_to_string(&ws_manifest),
        fs::read_to_string(&meta.manifest_path),
    ) {
        let lock_path = meta.workspace_root.join("Cargo.lock");
        let lock_text = fs::read_to_string(&lock_path).ok();
        if lock_text.is_none() {
            println!(
                "[info] lockfile: no Cargo.lock yet (run `cargo generate-lockfile` or `hobel run` to generate one)"
            );
        }
        match combine_workspace_and_crate_if_needed(
            &ws_manifest,
            &ws_text,
            &meta.manifest_path,
            &crate_text,
        )
        .and_then(|combined| {
            check_pins(&combined, &required, lock_text.as_deref(), None).map_err(CliError::new)
        }) {
            Ok(problems) if problems.is_empty() => {
                println!("[ok]   Hobel pins: URL, rev, and [patch.crates-io] agree");
            }
            Ok(problems) => {
                for p in problems {
                    println!("[warn] Hobel pins: {p}");
                }
            }
            Err(err) => {
                println!("[err]  Hobel pins: {}", err.message);
                errors += 1;
            }
        }
    }

    errors
}

fn check_platform_prereqs(host: &str) {
    if host.contains("windows-gnu") {
        let has_dlltool = tool_version("dlltool", &["--version"]).is_some();
        let has_as = tool_version("as", &["--version"]).is_some();
        if has_dlltool && has_as {
            println!("[ok]   windows-gnu binutils: dlltool and as found on PATH");
        } else {
            println!(
                "[warn] windows-gnu binutils: missing dlltool/as on PATH (install MSYS2 mingw-w64-ucrt-x86_64-binutils or switch to x86_64-pc-windows-msvc)"
            );
        }
    }

    #[cfg(target_os = "linux")]
    {
        for lib in ["xkbcommon", "wayland-client"] {
            let ok = Command::new("pkg-config")
                .args(["--exists", lib])
                .status()
                .is_ok_and(|s| s.success());
            if ok {
                println!("[ok]   linux library: {lib} found via pkg-config");
            } else {
                println!(
                    "[warn] linux library: {lib} not found via pkg-config (install libxkbcommon-dev and libwayland-dev)"
                );
            }
        }
    }
}

pub(crate) fn tool_version(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if line.is_empty() {
        None
    } else {
        Some(line)
    }
}

fn rustc_host_triple() -> Option<String> {
    let out = Command::new("rustc").arg("-vV").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .find_map(|line| line.strip_prefix("host:").map(|v| v.trim().to_string()))
}
