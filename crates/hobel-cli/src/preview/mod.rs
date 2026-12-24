//! `hobel preview`: zero-recompile GPU preview server (browser WASM + SSE hot reload) and
//! optional native desktop preview runner for `hobel-script` TSX/JSX/TS/JS projects.
//!
//! Supports all built-in Hobel widgets (Kit, OpenCode, Fluent, Islands, Markdown, Mermaid,
//! Charts) plus custom TSX widgets (`--widgets`) and custom Rust player crates (`--player`).

#![allow(clippy::disallowed_methods)]

pub mod server;
#[cfg(feature = "snapshot")]
mod snapshot;

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use serde::Serialize;

use crate::CliError;
use crate::args::{PreviewArgs, WebAction, WebArgs};
use crate::web;
use crate::web_server::open_browser;

use self::server::{PreviewServer, PreviewShared};

/// Package of the built-in preview player.
const BUILTIN_PLAYER: &str = "hobel-preview";
/// Bundle layout version, `hobel_preview::BUNDLE_FORMAT` (the CLI doesn't link the player).
pub(crate) const BUNDLE_FORMAT: u32 = 1;
const SCRIPT_EXTS: &[&str] = &["tsx", "jsx", "ts", "js"];
const DATA_EXTS: &[&str] = &["json", "md", "toml"];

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

    if let Some(output) = &args.snapshot {
        #[cfg(feature = "snapshot")]
        return snapshot::run(args, output, &watch_dir, forced_entry, &widgets_abs);
        #[cfg(not(feature = "snapshot"))]
        return Err(CliError::new(format!("cannot render {}: rebuild hobel-cli with --features snapshot", output.display())));
    }

    if args.desktop {
        return run_desktop(args, &watch_dir, forced_entry.as_deref(), &answers_path);
    }

    let player = if args.bundles_only {
        None
    } else {
        Some(ensure_wasm_player(args, &cwd)?)
    };
    serve(
        args,
        &watch_dir,
        forced_entry.as_deref(),
        &widgets_abs,
        answers_path,
        player,
    )
}

fn serve(
    args: &PreviewArgs,
    dir: &Path,
    entry: Option<&str>,
    widgets: &[PathBuf],
    answers: PathBuf,
    player: Option<PathBuf>,
) -> Result<(), CliError> {
    let mut snapshot = args.watch.then(|| scan_watch_mtimes(dir, widgets));
    let mut rev = 1;
    let (initial, errors) = compile_bundle(dir, entry, widgets, args, rev)?;
    if let Some(output) = &args.emit_bundle {
        fs::write(output, initial)
            .map_err(|e| CliError::new(format!("cannot write {}: {e}", output.display())))?;
        if args.json {
            Event::Bundle { rev, errors }.print()?;
        }
        return Ok(());
    }

    let shared = Arc::new(if let Some(player) = player {
        let title = args.title.clone().unwrap_or_else(|| match dir.file_name() {
            Some(name) => format!("Hobel Preview — {}", name.to_string_lossy()),
            None => "Hobel Preview".to_owned(),
        });
        PreviewShared::new(initial, answers, player, title)
    } else {
        PreviewShared::bundles_only(initial)
    });
    let server = PreviewServer::start(&args.host, args.port, Arc::clone(&shared))?;
    let (stop, stopped) = mpsc::sync_channel(1);
    ctrlc::set_handler(move || {
        stop.try_send(()).ok();
    })
    .map_err(|e| CliError::new(format!("cannot install preview stop handler: {e}")))?;
    if args.json {
        let port = server.addr.port();
        if !(Event::Listening { port }).print()? || !(Event::Bundle { rev, errors }).print()? {
            return Ok(());
        }
    } else {
        let url = server.display_url(&args.host);
        println!("hobel preview: serving {} at {url}", dir.display());
        if let Some((player, answers)) = shared.player_paths() {
            println!("  player:  {}", player.display());
            println!("  answers: {}", answers.display());
        }
        println!(
            "  theme={} viewport={} watch={}",
            args.theme, args.viewport, args.watch
        );
        if args.open {
            open_browser(&url);
        }
    }
    let Some(last) = &mut snapshot else {
        stopped.recv().ok();
        return Ok(());
    };
    while stopped.recv_timeout(Duration::from_millis(120)) == Err(mpsc::RecvTimeoutError::Timeout) {
        let next = scan_watch_mtimes(dir, widgets);
        if next == *last {
            continue;
        }
        *last = next;
        match compile_bundle(dir, entry, widgets, args, rev + 1) {
            Ok((json, errors)) => {
                rev += 1;
                let listeners = shared.publish_bundle(rev, json);
                if args.json {
                    if !(Event::Bundle { rev, errors }).print()? {
                        break;
                    }
                } else {
                    println!("hobel preview: reloaded rev {rev} ({listeners} client(s))");
                }
            }
            Err(err) => eprintln!("hobel preview: reload error: {}", err.message),
        }
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "lowercase")]
enum Event {
    Listening { port: u16 },
    Bundle { rev: u64, errors: usize },
}

impl Event {
    fn print(&self) -> Result<bool, CliError> {
        let mut stdout = io::stdout().lock();
        let line = serde_json::to_string(self)
            .map_err(|e| CliError::new(format!("cannot serialize preview event: {e}")))?;
        match writeln!(stdout, "{line}").and_then(|()| stdout.flush()) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(false),
            Err(e) => Err(CliError::new(format!("cannot write preview event: {e}"))),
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
        icon: None,
        cargo_env: Default::default(),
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
    compile_bundle(watch_dir, forced_entry, widgets, args, rev).map(|(json, _)| json)
}

fn collect_files(
    watch_dir: &Path,
    widgets: &[PathBuf],
) -> Result<BTreeMap<String, String>, CliError> {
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
        for ext in SCRIPT_EXTS {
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

    Ok(files)
}

fn compile_bundle(
    watch_dir: &Path,
    forced_entry: Option<&str>,
    widgets: &[PathBuf],
    args: &PreviewArgs,
    rev: u64,
) -> Result<(String, usize), CliError> {
    let files = collect_files(watch_dir, widgets)?;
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
    let mut bytecode = BTreeMap::new();
    let mut data_files = BTreeMap::new();
    let mut errors = BTreeMap::new();
    let mut error = None;
    for (path, content) in files {
        if has_extension(Path::new(&path), SCRIPT_EXTS) {
            match hobel_script::precompile_module(&path, &content) {
                Ok(psbc) => {
                    bytecode.insert(path, encode_base64(&psbc));
                }
                Err(err) => {
                    if !args.bundles_only && error.is_none() {
                        error = Some(err.message.clone());
                    }
                    let diagnostic = Diagnostic::parse(&path, &err.message);
                    errors.insert(path, diagnostic);
                }
            }
        } else {
            data_files.insert(path, content);
        }
    }

    let count = errors.len();
    let payload = Bundle {
        format: BUNDLE_FORMAT,
        rev,
        entry,
        files: data_files,
        bytecode,
        errors,
        error,
        config: BundleConfig {
            theme: &args.theme,
            dark: args.dark,
            viewport: &args.viewport,
            frameless: args.frameless,
            title: args.title.as_deref(),
        },
    };
    serde_json::to_string(&payload)
        .map(|json| (json, count))
        .map_err(|e| CliError::new(format!("failed to serialize preview bundle: {e}")))
}

#[derive(Serialize)]
struct Bundle<'a> {
    format: u32,
    rev: u64,
    entry: String,
    files: BTreeMap<String, String>,
    bytecode: BTreeMap<String, String>,
    errors: BTreeMap<String, Diagnostic>,
    error: Option<String>,
    config: BundleConfig<'a>,
}

#[derive(Serialize)]
struct BundleConfig<'a> {
    theme: &'a str,
    dark: Option<bool>,
    viewport: &'a str,
    frameless: bool,
    title: Option<&'a str>,
}

#[derive(Serialize)]
struct Diagnostic {
    line: Option<usize>,
    column: Option<usize>,
    message: String,
}

impl Diagnostic {
    fn parse(path: &str, message: &str) -> Self {
        // hobel-script exposes source locations as `path:line:column: message`.
        let text = message
            .strip_prefix(path)
            .and_then(|s| s.strip_prefix(':'))
            .unwrap_or(message);
        if let Some((line, rest)) = text.split_once(':')
            && let Some((column, reason)) = rest.split_once(": ")
            && let (Ok(line), Ok(column)) = (line.parse(), column.parse())
        {
            return Self {
                line: Some(line),
                column: Some(column),
                message: reason.to_owned(),
            };
        }
        Self {
            line: None,
            column: None,
            message: text.trim_start().to_owned(),
        }
    }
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

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| extensions.iter().any(|s| ext.eq_ignore_ascii_case(s)))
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
        .find(|k| !k.starts_with("__hobel_widgets/") && has_extension(Path::new(k), SCRIPT_EXTS))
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
            if !has_extension(&path, SCRIPT_EXTS) && !has_extension(&path, DATA_EXTS) {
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
        } else if ft.is_file()
            && (has_extension(&path, SCRIPT_EXTS) || has_extension(&path, DATA_EXTS))
            && let Ok(meta) = entry.metadata()
            && let Ok(modified) = meta.modified()
        {
            out.insert(path, (meta.len(), modified));
        }
    }
}
