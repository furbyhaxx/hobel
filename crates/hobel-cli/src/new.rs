//! Project scaffolding for `hobel create <path>`.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::args::{CreateArgs, Platform};
use crate::config::{canonical_or_self, default_display_name, CONFIG_FILE_NAME};
use crate::git_rev;
use crate::{default_patches, CliError, DEFAULT_REPO_URL, DEFAULT_REV};

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual", "yield", "gen",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HobelSource {
    Git { url: String, rev: Option<String> },
    LocalPath(PathBuf),
}

/// Validates a Cargo package name.
pub fn validate_package_name(name: &str) -> Result<(), CliError> {
    if name.is_empty() {
        return Err(CliError::usage("package name cannot be empty"));
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap_or('\0');
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(CliError::usage(format!(
            "invalid package name '{name}': must start with an ASCII letter or '_'"
        )));
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(CliError::usage(format!(
            "invalid package name '{name}': only ASCII letters, digits, '-' and '_' are allowed"
        )));
    }
    if RUST_KEYWORDS.contains(&name) {
        return Err(CliError::usage(format!(
            "invalid package name '{name}': Rust keyword cannot be used as a package name"
        )));
    }
    Ok(())
}

/// Executes `hobel create`, writing a ready-to-run Hobel app with `Hobel.toml` to `opts.target`.
pub fn run(opts: &CreateArgs) -> Result<(), CliError> {
    let cwd = std::env::current_dir()
        .map_err(|err| CliError::new(format!("cannot read current directory: {err}")))?;
    let target_dir = if opts.target.is_absolute() {
        opts.target.clone()
    } else {
        cwd.join(&opts.target)
    };

    let pkg_name = match &opts.name {
        Some(n) => n.clone(),
        None => target_dir
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| {
                CliError::usage("could not infer package name from path; pass --name <package>")
            })?
            .to_string(),
    };
    validate_package_name(&pkg_name)?;

    if target_dir.exists() && !opts.force {
        let mut entries = fs::read_dir(&target_dir).map_err(|err| {
            CliError::new(format!("failed to inspect {}: {err}", target_dir.display()))
        })?;
        if entries.next().is_some() {
            return Err(CliError::new(format!(
                "destination {} already exists and is not empty (pass --force to overwrite)",
                target_dir.display()
            )));
        }
    }

    let source = if let Some(hobel_path) = &opts.hobel_path {
        let resolved = if hobel_path.is_absolute() {
            hobel_path.clone()
        } else {
            cwd.join(hobel_path)
        };
        let resolved = canonical_or_self(&resolved)?;
        if !resolved.join("crates/hobel/Cargo.toml").is_file() {
            return Err(CliError::new(format!(
                "--path {} does not look like a Hobel repository (missing crates/hobel/Cargo.toml)",
                resolved.display()
            )));
        }
        HobelSource::LocalPath(resolved)
    } else {
        let url = opts
            .git
            .clone()
            .unwrap_or_else(|| DEFAULT_REPO_URL.to_string());
        let rev = git_rev::resolve_git_rev(
            opts.rev.as_deref(),
            &url,
            DEFAULT_REPO_URL,
            DEFAULT_REV,
            git_rev::resolve_remote_dev_rev,
        );
        HobelSource::Git { url, rev }
    };

    let patches = match &source {
        HobelSource::LocalPath(root) => {
            let root_manifest = root.join("Cargo.toml");
            fs::read_to_string(&root_manifest)
                .ok()
                .and_then(|t| crate::pins::required_patches_from_manifest(&t).ok())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(default_patches)
        }
        HobelSource::Git { .. } => default_patches(),
    };

    let src_dir = target_dir.join("src");
    fs::create_dir_all(&src_dir)
        .map_err(|err| CliError::new(format!("failed to create {}: {err}", src_dir.display())))?;

    let title = default_display_name(&pkg_name);
    let lib = pkg_name.replace('-', "_");
    let app_id = opts
        .app_id
        .clone()
        .unwrap_or_else(|| format!("dev.hobel.{}", lib.to_ascii_lowercase()));

    let android = opts.has_android();
    let web = opts.has_web();
    let ios = opts.has_ios();

    let mut cargo_toml = render_cargo_toml(&pkg_name, &source, &patches);
    let has_lib = android || web;
    if has_lib {
        if web {
            cargo_toml.push_str(
                "\n[target.'cfg(target_arch = \"wasm32\")'.dependencies]\nwasm-bindgen = \"0.2\"\n",
            );
        }
        cargo_toml.push_str("\n[lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n");
        write_file(
            &src_dir.join("lib.rs"),
            &render_app_rs(&title, android, web),
        )?;
        write_file(
            &src_dir.join("main.rs"),
            &format!("fn main() {{\n    {lib}::start();\n}}\n"),
        )?;
        if android {
            let manifest = crate::android::MANIFEST
                .replace("__HOBEL_APP_ID__", &app_id)
                .replace("__HOBEL_VERSION__", "0.1.0")
                .replace("__HOBEL_LABEL__", &title)
                .replace("__HOBEL_LIB__", &lib);
            write_file(&target_dir.join("AndroidManifest.xml"), &manifest)?;
        }
    } else {
        write_file(
            &src_dir.join("main.rs"),
            &render_app_rs(&title, false, false),
        )?;
    }

    write_file(&target_dir.join("Cargo.toml"), &cargo_toml)?;
    write_file(
        &target_dir.join(CONFIG_FILE_NAME),
        &render_hobel_toml(&pkg_name, &title, &app_id, &opts.platforms),
    )?;
    write_file(&src_dir.join("view.rs"), RENDER_VIEW_RS)?;
    write_file(&target_dir.join(".gitignore"), "/target\n")?;
    write_file(
        &target_dir.join("README.md"),
        &render_readme(&pkg_name, &source, android, web, ios),
    )?;

    if opts.with_skill {
        let skills_dir = target_dir.join(".agents").join("skills");
        crate::skill::install_skills(&skills_dir, &[], true)?;
    }

    if !opts.no_git && !inside_git_repo(&target_dir) {
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(&target_dir)
            .status()
            .ok();
    }

    if !opts.no_lockfile {
        println!("Generating Cargo.lock...");
        if let Err(err) = generate_lockfile(&target_dir.join("Cargo.toml")) {
            eprintln!(
                "hobel create: note: could not generate Cargo.lock ({err}); the project was created and the first build will resolve dependencies instead"
            );
        }
    }

    println!(
        "Created Hobel app `{pkg_name}` in {}",
        opts.target.display()
    );
    println!();
    println!("Next steps:");
    println!("  cd {}", opts.target.display());
    println!("  hobel run");
    if android {
        println!("  hobel run --mobile");
        println!("  hobel doctor --android");
        println!("  hobel run -d android");
    }
    if web {
        println!("  hobel run -d web --open");
    }
    if ios {
        println!("  hobel run -d ios");
    }
    Ok(())
}

/// Renders the generated project's `Cargo.toml`.
pub fn render_cargo_toml(pkg_name: &str, source: &HobelSource, patches: &[String]) -> String {
    let mut out = format!(
        "[package]\nname = \"{pkg_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[features]\nhot = [\"hobel/hot\"]\n\n[dependencies]\n"
    );

    match source {
        HobelSource::Git { url, rev } => {
            let spec = git_spec(url, rev.as_deref());
            out.push_str(&format!("hobel = {spec}\n\n"));
            if rev.is_none() {
                out.push_str(
                    "# Tip: pin a specific `dev` commit with `rev = \"<sha>\"` so builds stay reproducible.\n",
                );
            }
            out.push_str(
                "# Cargo does not inherit [patch.crates-io] from dependencies; keep these on the same URL and rev as `hobel`.\n[patch.crates-io]\n",
            );
            for patch in patches {
                out.push_str(&format!("{patch} = {spec}\n"));
            }
        }
        HobelSource::LocalPath(root) => {
            let hobel_crate = toml_path(&root.join("crates/hobel"));
            out.push_str(&format!("hobel = {{ path = \"{hobel_crate}\" }}\n\n"));
            out.push_str(
                "# Cargo does not inherit [patch.crates-io] from dependencies; match Hobel's root Cargo.toml.\n[patch.crates-io]\n",
            );
            for patch in patches {
                let vendor = toml_path(&root.join("vendor").join(patch));
                out.push_str(&format!("{patch} = {{ path = \"{vendor}\" }}\n"));
            }
        }
    }

    out.push_str(
        "\n[profile.hobel-hot]\ninherits = \"dev\"\ndebug = 0\nincremental = true\n\n[profile.hobel-hot.package.png]\nopt-level = 3\n\n[profile.hobel-hot.package.fdeflate]\nopt-level = 3\n",
    );
    out
}

/// Renders the generated project's `Hobel.toml`.
pub fn render_hobel_toml(
    pkg_name: &str,
    title: &str,
    app_id: &str,
    platforms: &[Platform],
) -> String {
    let mut out = format!(
        "[app]\nname = \"{title}\"\nid = \"{app_id}\"\n\n[run]\nbin = \"{pkg_name}\"\npatch = [\"src/view.rs\", \"src/ui/**/*.rs\"]\nfeatures = []\n"
    );
    if platforms.contains(&Platform::Web) {
        out.push_str("\n[build.web]\nout = \"target/web\"\nopt = true\n");
    }
    if platforms.contains(&Platform::Android) {
        out.push_str("\n[build.android]\nabis = [\"arm64-v8a\"]\n# See the hobel-cli README for optional shortcuts, widgets and alarms.\n");
    }
    if platforms.contains(&Platform::Ios) {
        out.push_str("\n[build.ios]\ndeployment_target = \"15.0\"\n");
    }
    out
}

fn render_app_rs(title: &str, android: bool, web: bool) -> String {
    let entry = if android || web {
        "pub fn start"
    } else {
        "fn main"
    };
    let mut target_entries = String::new();
    if android {
        target_entries.push_str("\nhobel::android_main!(start);\n");
    }
    if web {
        target_entries.push_str(
            "\n#[cfg(target_arch = \"wasm32\")]\n#[wasm_bindgen::prelude::wasm_bindgen(start)]\npub fn web_start() {\n    start();\n}\n",
        );
    }
    format!(
        r#"#![forbid(unsafe_code)]

mod view;

use hobel::AppSpec;

#[derive(Default)]
pub struct State {{
    pub on: bool,
}}

{entry}() {{
    hobel::run(AppSpec::<State> {{
        scenes: &[("on", |s| s.on = true)],
        ..AppSpec::new("{title}", (360.0, 220.0), State::default, view::view)
    }});
}}
{target_entries}
#[cfg(test)]
mod tests {{
    use super::*;
    use hobel::{{Env, Runtime}};

    #[test]
    fn tapping_the_switch_springs_the_knob_across() {{
        let env = Env {{
            system_dark: true,
            scale: 2.0,
        }};
        let mut rt = Runtime::new(State::default(), view::view, (360.0, 220.0), env);
        rt.frame(0.0);
        let knob_x = |rt: &Runtime<State>| rt.presented("knob").unwrap().0[0];
        let off = knob_x(&rt);

        let (x, y) = rt.find("switch").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        for _ in 0..6 {{
            rt.frame(1.0 / 60.0);
        }}
        assert!(rt.state.on);
        let mid = knob_x(&rt);
        for _ in 0..60 {{
            rt.frame(1.0 / 60.0);
        }}
        let on = knob_x(&rt);
        assert!(off < mid && mid < on, "knob travels: {{off}} -> {{mid}} -> {{on}}");
        assert!((on - off - 16.0).abs() < 0.01);
    }}
}}
"#
    )
}

const RENDER_VIEW_RS: &str = r#"//! View function for the app.
//! Under `hobel run`, edits to function bodies in this file patch live without restarting.

use hobel::tok::{self, motion, type_};
use hobel::{Cx, El, col, el, text};

use crate::State;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let t = tok::theme(dark);

    let title = text(if s.on { "Lights on" } else { "Lights off" })
        .font(type_::TITLE)
        .color(t.text);

    let knob = el()
        .key("knob")
        .size(18.0, 18.0)
        .radius(9.0)
        .fill(t.knob)
        .absolute(if s.on { 18.0 } else { 2.0 }, 2.0);

    let switch = el()
        .key("switch")
        .role("switch")
        .label("Lights")
        .checked(s.on)
        .focusable(true)
        .size(38.0, 22.0)
        .radius(11.0)
        .fill(if s.on {
            tok::accent(0, dark)
        } else {
            t.control_off
        })
        .motion(motion::SNAPPY)
        .on_press(|s: &mut State| s.on = !s.on)
        .child(knob);

    col()
        .w_full()
        .h_full()
        .center()
        .gap(16.0)
        .fill(t.bg)
        .child(title)
        .child(switch)
}
"#;

fn render_readme(
    pkg_name: &str,
    source: &HobelSource,
    android: bool,
    web: bool,
    ios: bool,
) -> String {
    let pin_note = match source {
        HobelSource::Git { rev: Some(rev), .. } => {
            let short = &rev[..rev.len().min(12)];
            format!(
                "Pinned to Hobel `dev` revision `{short}`. Update `hobel` and every `[patch.crates-io]` entry together, then run `hobel check --pins-only`.\n"
            )
        }
        HobelSource::Git { rev: None, .. } => {
            "Tracks Hobel `dev`. Pin a specific `rev = \"<sha>\"` on `hobel` and every `[patch.crates-io]` entry before shipping, then verify with `hobel check --pins-only`.\n".to_string()
        }
        HobelSource::LocalPath(_) => {
            "Configured against a local Hobel checkout via `path` dependencies.\n".to_string()
        }
    };

    let mut targets = vec!["desktop"];
    if android {
        targets.push("Android");
    }
    if web {
        targets.push("Web");
    }
    if ios {
        targets.push("iOS");
    }
    let platforms = targets.join(", ");

    let mut extra_docs = String::new();
    if android {
        extra_docs.push_str("\n## Android\n\nPreview mobile layout on desktop with `hobel run --mobile` (press `F8` to toggle a simulated soft keyboard).\n\nWith an emulator running or a device connected:\n\n```sh\nhobel doctor --android\nhobel run -d android\nhobel build apk --release\n```\n");
    }
    if web {
        extra_docs.push_str("\n## Web\n\n```sh\nhobel run -d web --open\nhobel build web\n```\n");
    }
    if ios {
        extra_docs.push_str("\n## iOS\n\n```sh\nhobel run -d ios\nhobel build ipa\n```\n");
    }
    format!(
        "# {pkg_name}\n\nA Hobel application targeting {platforms}.\n\n## Develop\n\n```sh\nhobel run\n```\n\nEdit `src/view.rs` to see live updates. Struct/state or signature changes automatically trigger a rebuild and relaunch.\n{extra_docs}\n## Verify\n\n```sh\nhobel check --audit\nhobel test\nhobel screenshot -o preview.png --scene on\n```\n\n## Hobel pin\n\n{pin_note}"
    )
}

fn git_spec(url: &str, rev: Option<&str>) -> String {
    match rev {
        Some(r) => format!("{{ git = \"{url}\", rev = \"{r}\" }}"),
        None => format!("{{ git = \"{url}\", branch = \"dev\" }}"),
    }
}

fn toml_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn inside_git_repo(dir: &Path) -> bool {
    let mut cur = Some(dir);
    while let Some(d) = cur {
        if d.join(".git").exists() {
            return true;
        }
        cur = d.parent();
    }
    false
}

/// Runs `cargo generate-lockfile` for `manifest_path`.
pub fn generate_lockfile(manifest_path: &Path) -> Result<(), String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    generate_lockfile_with(&cargo, manifest_path)
}

/// Runs `<cargo_bin> generate-lockfile` for `manifest_path`.
pub fn generate_lockfile_with(cargo_bin: &OsStr, manifest_path: &Path) -> Result<(), String> {
    let mut cmd = Command::new(cargo_bin);
    cmd.arg("generate-lockfile")
        .arg("--manifest-path")
        .arg(manifest_path);
    if let Some(dir) = manifest_path.parent() {
        cmd.current_dir(dir);
    }
    let status = cmd
        .status()
        .map_err(|err| format!("failed to invoke cargo: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "cargo generate-lockfile exited with status {}",
            status.code().unwrap_or(1)
        ))
    }
}

fn write_file(path: &Path, content: &str) -> Result<(), CliError> {
    fs::write(path, content)
        .map_err(|err| CliError::new(format!("failed to write {}: {err}", path.display())))
}
