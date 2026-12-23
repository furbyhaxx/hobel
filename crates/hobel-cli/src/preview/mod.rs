//! `hobel preview`: zero-recompile GPU preview server (browser WASM + SSE hot reload) and
//! optional native desktop preview runner for `hobel-script` TSX/JSX/TS/JS projects.
//!
//! Supports all built-in Hobel widgets (Kit, OpenCode, Fluent, Islands, Markdown, Mermaid,
//! Charts) plus custom TSX widgets (`--widgets`) and custom Rust player crates (`--player`).

#![allow(clippy::disallowed_methods)]

pub mod server;

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use crate::CliError;
use crate::args::{PreviewArgs, WebAction, WebArgs};
use crate::web;
use crate::web_server::open_browser;

use self::server::{PreviewServer, PreviewShared};

/// File extensions collected from the preview folder into the live `hobel-script` bundle.
/// Package of the built-in preview player.
const BUILTIN_PLAYER: &str = "hobel-preview";
/// Bundle layout version, `hobel_preview::BUNDLE_FORMAT` (the CLI doesn't link the player).
const BUNDLE_FORMAT: u32 = 1;
const SCRIPT_EXTS: &[&str] = &["tsx", "jsx", "ts", "js", "json", "md"];

/// Runs `hobel preview`.
pub fn run(args: &PreviewArgs) -> Result<(), CliError> {
    if args.catalog {
        return run_catalog(args);
    }

    let cwd = env::current_dir()
        .map_err(|e| CliError::new(format!("cannot read current directory: {e}")))?;
    let target = args.path.clone().unwrap_or_else(|| cwd.clone());
    let target_abs = if target.is_absolute() {
        target
    } else {
        cwd.join(target)
    };

    if !target_abs.exists() {
        return Err(CliError::new(format!(
            "preview path does not exist: {}",
            target_abs.display()
        )));
    }

    let (watch_dir, forced_entry) = if target_abs.is_file() {
        let parent = target_abs
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| cwd.clone());
        let name = target_abs
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned);
        (parent, args.entry.clone().or(name))
    } else {
        (target_abs.clone(), args.entry.clone())
    };

    let answers_path = match &args.answers {
        Some(p) if p.is_absolute() => p.clone(),
        Some(p) => cwd.join(p),
        None => watch_dir.join("answers.jsonl"),
    };

    let widgets_abs: Vec<PathBuf> = args
        .widgets
        .iter()
        .map(|p| if p.is_absolute() { p.clone() } else { cwd.join(p) })
        .collect();
    for wp in &widgets_abs {
        if !wp.is_file() {
            return Err(CliError::new(format!(
                "--widgets file does not exist: {}",
                wp.display()
            )));
        }
    }

    if args.desktop {
        return run_desktop(args, &watch_dir, forced_entry.as_deref(), &answers_path);
    }

    let player_dir = ensure_wasm_player(args, &cwd)?;
    let initial = collect_bundle(&watch_dir, forced_entry.as_deref(), &widgets_abs, args, 1)?;
    let title = args
        .title
        .clone()
        .or_else(|| {
            watch_dir
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| format!("Hobel Preview — {s}"))
        })
        .unwrap_or_else(|| "Hobel Preview".to_owned());

    let shared = Arc::new(PreviewShared::new(
        initial,
        answers_path.clone(),
        player_dir.clone(),
        title,
    ));

    let server = PreviewServer::start(&args.host, args.port, Arc::clone(&shared))?;
    let url = server.display_url(&args.host);
    println!("hobel preview: serving {} at {url}", watch_dir.display());
    println!("  player:  {}", player_dir.display());
    println!("  answers: {}", answers_path.display());
    println!(
        "  theme={} viewport={} watch={}",
        args.theme, args.viewport, args.watch
    );

    if args.open {
        open_browser(&url);
    }

    if !args.watch {
        loop {
            thread::sleep(Duration::from_secs(60));
        }
    }

    let mut last_snapshot = scan_watch_mtimes(&watch_dir, &widgets_abs);
    let mut rev: u64 = 1;
    loop {
        thread::sleep(Duration::from_millis(120));
        let next_snapshot = scan_watch_mtimes(&watch_dir, &widgets_abs);
        if next_snapshot == last_snapshot {
            continue;
        }
        last_snapshot = next_snapshot;
        rev += 1;
        match collect_bundle(&watch_dir, forced_entry.as_deref(), &widgets_abs, args, rev) {
            Ok(bundle_json) => {
                let listeners = shared.publish_bundle(rev, bundle_json);
                println!("hobel preview: reloaded rev {rev} ({listeners} browser client(s))");
            }
            Err(err) => {
                eprintln!("hobel preview: reload error: {}", err.message);
            }
        }
    }
}

fn run_catalog(args: &PreviewArgs) -> Result<(), CliError> {
    let cwd = env::current_dir()
        .map_err(|e| CliError::new(format!("cannot read current directory: {e}")))?;
    let (manifest, pkg) = resolve_player_manifest(args, &cwd)?;
    let status = Command::new("cargo")
        .args(["run", "--quiet", "--manifest-path"])
        .arg(&manifest)
        .args(["-p", &pkg])
        .args(player_feature(&pkg).into_iter().flat_map(|f| ["--features", f]))
        .args(["--", "--catalog"])
        .status()
        .map_err(|e| CliError::new(format!("failed to invoke {pkg} --catalog: {e}")))?;
    if !status.success() {
        return Err(CliError::with_code(
            format!("{pkg} --catalog failed"),
            status.code().unwrap_or(1),
        ));
    }
    Ok(())
}

fn run_desktop(
    args: &PreviewArgs,
    watch_dir: &Path,
    entry: Option<&str>,
    answers: &Path,
) -> Result<(), CliError> {
    let cwd = env::current_dir()
        .map_err(|e| CliError::new(format!("cannot read current directory: {e}")))?;
    let (manifest, pkg) = resolve_player_manifest(args, &cwd)?;
    let mut cmd = Command::new("cargo");
    cmd.args(["run", "--manifest-path"])
        .arg(&manifest)
        .args(["-p", &pkg])
        .args(player_feature(&pkg).into_iter().flat_map(|f| ["--features", f]))
        .arg("--")
        .arg(watch_dir)
        .args(["--theme", &args.theme, "--viewport", &args.viewport])
        .arg("--answers")
        .arg(answers);
    if let Some(e) = entry {
        cmd.args(["--entry", e]);
    }
    if args.frameless {
        cmd.arg("--frameless");
    }
    if let Some(true) = args.dark {
        cmd.arg("--dark");
    } else if let Some(false) = args.dark {
        cmd.arg("--light");
    }
    if let Some(title) = &args.title {
        cmd.args(["--title", title]);
    }
    let status = cmd
        .status()
        .map_err(|e| CliError::new(format!("failed to launch desktop preview player: {e}")))?;
    if !status.success() {
        return Err(CliError::with_code(
            "desktop preview exited with error",
            status.code().unwrap_or(1),
        ));
    }
    Ok(())
}

/// Ensures a compiled `wasm32` player directory (`app.js` + `app_bg.wasm`) exists in the local
/// preview cache, building it once via `hobel build web` when missing or stale.
fn ensure_wasm_player(args: &PreviewArgs, cwd: &Path) -> Result<PathBuf, CliError> {
    if let Some(dir) = &args.player_dir {
        let abs = if dir.is_absolute() {
            dir.clone()
        } else {
            cwd.join(dir)
        };
        if !abs.join("app.js").is_file() || !abs.join("app_bg.wasm").is_file() {
            return Err(CliError::new(format!(
                "--player-dir {} must contain app.js and app_bg.wasm",
                abs.display()
            )));
        }
        return Ok(abs);
    }

    let (manifest, pkg) = resolve_player_manifest(args, cwd)?;
    let digest = player_cache_digest(&manifest, &pkg);
    let cache_root = preview_cache_root();
    let out_dir = cache_root.join(format!("{pkg}-{digest}"));
    let stamp_file = out_dir.join(".hobel-preview-ready");

    if !args.rebuild_player
        && stamp_file.is_file()
        && out_dir.join("app.js").is_file()
        && out_dir.join("app_bg.wasm").is_file()
    {
        return Ok(out_dir);
    }

    println!(
        "hobel preview: compiling WASM player `{pkg}` once (cached at {})...",
        out_dir.display()
    );
    fs::create_dir_all(&out_dir)
        .map_err(|e| CliError::new(format!("failed to create {}: {e}", out_dir.display())))?;

    let features = player_feature(&pkg).map(str::to_owned).into_iter().collect();
    let web_args = WebArgs {
        action: WebAction::Build,
        manifest_path: Some(manifest),
        package: Some(pkg),
        example: None,
        features,
        no_default_features: false,
        out: Some(out_dir.clone()),
        dev: true,
        watch: false,
        opt: false,
        no_html: true,
        names: false,
        web_port: None,
        open: false,
        title: Some("Hobel Preview".to_owned()),
        defines: BTreeMap::new(),
    };
    web::run(&web_args)?;

    fs::write(&stamp_file, format!("{digest}\n"))
        .map_err(|e| CliError::new(format!("failed to write player cache stamp: {e}")))?;
    Ok(out_dir)
}

/// The cargo feature the built-in `hobel-preview` package keeps its player and browser entry
/// behind; custom player packages enable `hobel-preview/player` in their own manifest.
fn player_feature(pkg: &str) -> Option<&'static str> {
    (pkg == BUILTIN_PLAYER).then_some("player-entry")
}

fn resolve_player_manifest(args: &PreviewArgs, cwd: &Path) -> Result<(PathBuf, String), CliError> {
    let pkg = args
        .player
        .clone()
        .unwrap_or_else(|| BUILTIN_PLAYER.to_owned());

    if let Some(m) = &args.player_manifest {
        let abs = if m.is_absolute() {
            m.clone()
        } else {
            cwd.join(m)
        };
        if !abs.is_file() {
            return Err(CliError::new(format!(
                "--player-manifest does not exist: {}",
                abs.display()
            )));
        }
        return Ok((abs, pkg));
    }

    // 1. Check current directory / ancestor Cargo.toml when a custom `--player` is requested or
    //    when running inside a Hobel checkout.
    if let Some(local) = find_ancestor_manifest(cwd) {
        if args.player.is_some() {
            return Ok((local, pkg));
        }
        if let Ok(text) = fs::read_to_string(&local)
            && text.contains("crates/hobel-preview")
        {
            return Ok((local, pkg));
        }
    }

    // 2. Explicit environment override.
    if let Ok(env_path) = env::var("HOBEL_PREVIEW_MANIFEST") {
        let p = PathBuf::from(env_path);
        if p.is_file() {
            return Ok((p, pkg));
        }
    }

    // 3. Compile-time Hobel workspace root captured when `hobel-cli` was built from source.
    let built_root = option_env!("HOBEL_WORKSPACE_ROOT").unwrap_or("");
    if !built_root.is_empty() {
        let candidate = Path::new(built_root).join("Cargo.toml");
        if candidate.is_file() {
            return Ok((candidate, pkg));
        }
    }

    Err(CliError::new(format!(
        "could not locate Cargo.toml for preview player `{pkg}`. Pass --player-manifest <Cargo.toml>, --player-dir <prebuilt-wasm-dir>, or set HOBEL_PREVIEW_MANIFEST."
    )))
}

fn find_ancestor_manifest(start: &Path) -> Option<PathBuf> {
    let mut cur = Some(start);
    while let Some(dir) = cur {
        let cand = dir.join("Cargo.toml");
        if cand.is_file() {
            return Some(cand);
        }
        cur = dir.parent();
    }
    None
}

fn preview_cache_root() -> PathBuf {
    if let Ok(custom) = env::var("HOBEL_PREVIEW_CACHE")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    if let Ok(xdg) = env::var("XDG_CACHE_HOME")
        && !xdg.trim().is_empty()
    {
        return PathBuf::from(xdg).join("hobel").join("preview-player");
    }
    if let Ok(home) = env::var("HOME") {
        return PathBuf::from(home)
            .join(".cache")
            .join("hobel")
            .join("preview-player");
    }
    env::temp_dir().join("hobel-preview-player")
}

fn player_cache_digest(manifest: &Path, pkg: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(pkg.as_bytes());
    hasher.update(b"\0");
    hasher.update(manifest.to_string_lossy().as_bytes());
    hasher.update(b"\0");
    hasher.update(crate::BUILD_REV.as_bytes());
    if let Ok(bytes) = fs::read(manifest) {
        hasher.update(&bytes);
    }
    if let Some(dir) = manifest.parent() {
        let crate_dir = dir.join("crates").join(pkg);
        if crate_dir.is_dir() {
            hash_dir_mtimes(&crate_dir, &mut hasher);
        }
    }
    let hex = hasher.finalize().to_hex();
    hex[..16].to_owned()
}

fn hash_dir_mtimes(dir: &Path, hasher: &mut blake3::Hasher) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut items: Vec<_> = entries.flatten().collect();
    items.sort_by_key(|e| e.file_name());
    for entry in items {
        let path = entry.path();
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if matches!(name_s.as_ref(), "target" | ".git") {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            hash_dir_mtimes(&path, hasher);
        } else if ft.is_file() {
            hasher.update(path.to_string_lossy().as_bytes());
            if let Ok(meta) = entry.metadata() {
                hasher.update(&meta.len().to_le_bytes());
                if let Ok(modified) = meta.modified()
                    && let Ok(dur) = modified.duration_since(SystemTime::UNIX_EPOCH)
                {
                    hasher.update(&dur.as_secs().to_le_bytes());
                }
            }
        }
    }
}

/// Collects all script/data files in `watch_dir` plus any `--widgets` files into a serialized
/// `BundlePayload` JSON string for `/api/bundle` and SSE `reload` events.
pub fn collect_bundle(
    watch_dir: &Path,
    forced_entry: Option<&str>,
    widgets: &[PathBuf],
    args: &PreviewArgs,
    rev: u64,
) -> Result<String, CliError> {
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    walk_script_files(watch_dir, watch_dir, &mut files)?;

    // Inject `--widgets` files under `__hobel_widgets/` so scripts can import `@hobel/widgets`
    // (or `@hobel/widgets/<stem>` when multiple widget files are supplied).
    for (idx, wp) in widgets.iter().enumerate() {
        let content = fs::read_to_string(wp).map_err(|e| {
            CliError::new(format!(
                "failed to read --widgets file {}: {e}",
                wp.display()
            ))
        })?;
        let ext = wp.extension().and_then(|s| s.to_str()).unwrap_or("tsx");
        let stem = wp
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("widgets");
        if idx == 0 {
            files.insert(format!("__hobel_widgets/index.{ext}"), content.clone());
        }
        files.insert(format!("__hobel_widgets/{stem}.{ext}"), content);
    }

    // Convenience: if no `--widgets` flag was passed but the folder itself contains `widgets.tsx`
    // (or `.jsx`/`.ts`/`.js`), mirror it to `__hobel_widgets/index.<ext>` so `@hobel/widgets` works
    // out of the box.
    if widgets.is_empty() {
        for ext in ["tsx", "jsx", "ts", "js"] {
            let local_name = format!("widgets.{ext}");
            if let Some(src) = files.get(&local_name).cloned() {
                files.insert(format!("__hobel_widgets/index.{ext}"), src);
                break;
            }
        }
    }

    if files.is_empty() {
        return Err(CliError::new(format!(
            "no .tsx/.jsx/.ts/.js files found in {}",
            watch_dir.display()
        )));
    }

    let entry = forced_entry
        .map(str::to_owned)
        .or_else(|| detect_entry(&files))
        .ok_or_else(|| {
            CliError::new(format!(
                "no init.tsx / init.jsx / init.ts / init.js entry found in {} (pass --entry <file>)",
                watch_dir.display()
            ))
        })?;

    if !files.contains_key(&entry) {
        return Err(CliError::new(format!(
            "preview entry `{entry}` not found in {}",
            watch_dir.display()
        )));
    }
    let mut bytecode: BTreeMap<String, String> = BTreeMap::new();
    let mut data_files: BTreeMap<String, String> = BTreeMap::new();
    let mut compile_error: Option<String> = None;

    for (path, content) in &files {
        let ext = Path::new(path)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(ext.as_str(), "tsx" | "jsx" | "ts" | "js") {
            match hobel_script::precompile_module(path, content) {
                Ok(psbc) => {
                    bytecode.insert(path.clone(), encode_base64(&psbc));
                }
                Err(err) => {
                    compile_error = Some(format!("{path}: {}", err.message));
                    break;
                }
            }
        } else {
            data_files.insert(path.clone(), content.clone());
        }
    }

    let payload: Value = json!({
        "format": BUNDLE_FORMAT,
        "rev": rev,
        "entry": entry,
        "files": data_files,
        "bytecode": bytecode,
        "error": compile_error,
        "config": {
            "theme": args.theme,
            "dark": args.dark,
            "viewport": args.viewport,
            "frameless": args.frameless,
            "title": args.title,
        }
    });
    serde_json::to_string(&payload)
        .map_err(|e| CliError::new(format!("failed to serialize preview bundle: {e}")))
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 { u32::from(chunk[1]) } else { 0 };
        let b2 = if chunk.len() > 2 { u32::from(chunk[2]) } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn detect_entry(files: &BTreeMap<String, String>) -> Option<String> {
    for candidate in [
        "init.tsx",
        "init.jsx",
        "init.ts",
        "init.js",
        "index.tsx",
        "index.jsx",
        "index.ts",
        "index.js",
    ] {
        if files.contains_key(candidate) {
            return Some(candidate.to_owned());
        }
    }
    files
        .keys()
        .find(|k| !k.starts_with("__hobel_widgets/") && !k.ends_with(".json") && !k.ends_with(".md"))
        .cloned()
}

fn walk_script_files(
    root: &Path,
    dir: &Path,
    out: &mut BTreeMap<String, String>,
) -> Result<(), CliError> {
    let entries = fs::read_dir(dir)
        .map_err(|e| CliError::new(format!("failed to read {}: {e}", dir.display())))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if name_s.starts_with('.') || matches!(name_s.as_ref(), "target" | "node_modules" | "dist") {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            walk_script_files(root, &path, out)?;
        } else if ft.is_file() {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !SCRIPT_EXTS.contains(&ext.as_str()) {
                continue;
            }
            if name_s == "answers.jsonl" {
                continue;
            }
            if let Ok(rel) = path.strip_prefix(root) {
                let rel_key = rel.to_string_lossy().replace('\\', "/");
                if let Ok(text) = fs::read_to_string(&path) {
                    out.insert(rel_key, text);
                }
            }
        }
    }
    Ok(())
}

fn scan_watch_mtimes(watch_dir: &Path, widgets: &[PathBuf]) -> BTreeMap<PathBuf, (u64, SystemTime)> {
    let mut map = BTreeMap::new();
    walk_watch_mtimes(watch_dir, &mut map);
    for wp in widgets {
        if let Ok(meta) = fs::metadata(wp)
            && let Ok(modified) = meta.modified()
        {
            map.insert(wp.clone(), (meta.len(), modified));
        }
    }
    map
}

fn walk_watch_mtimes(dir: &Path, out: &mut BTreeMap<PathBuf, (u64, SystemTime)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if name_s.starts_with('.') || matches!(name_s.as_ref(), "target" | "node_modules" | "dist") {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            walk_watch_mtimes(&path, out);
        } else if ft.is_file() {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if SCRIPT_EXTS.contains(&ext.as_str())
                && let Ok(meta) = entry.metadata()
                && let Ok(modified) = meta.modified()
            {
                out.insert(path, (meta.len(), modified));
            }
        }
    }
}
