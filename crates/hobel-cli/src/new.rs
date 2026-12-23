//! Project scaffolding for `hobel create <path>`.

mod starter;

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

    let title = default_display_name(&pkg_name);
    let lib = pkg_name.replace('-', "_");
    let app_id = opts
        .app_id
        .clone()
        .unwrap_or_else(|| format!("dev.hobel.{}", lib.to_ascii_lowercase()));

    starter::App {
        package: &pkg_name,
        title: &title,
        id: &app_id,
        source: &source,
        opts,
    }
    .write(&target_dir)?;
    if opts.has_android() {
        let manifest = crate::android::MANIFEST
            .replace("__HOBEL_APP_ID__", &app_id)
            .replace("__HOBEL_VERSION__", "0.1.0")
            .replace("__HOBEL_LABEL__", &title)
            .replace("__HOBEL_LIB__", &lib);
        write_file(&target_dir.join("AndroidManifest.xml"), manifest)?;
    }
    write_file(
        &target_dir.join("Cargo.toml"),
        render_cargo_toml(&pkg_name, &source, &patches),
    )?;
    write_file(
        &target_dir.join(CONFIG_FILE_NAME),
        render_hobel_toml(&pkg_name, &title, &app_id, &opts.platforms),
    )?;
    write_file(&target_dir.join(".gitignore"), "/target\n")?;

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
    if let HobelSource::Git { rev, .. } = &source {
        crate::print_create_pin(rev.as_deref());
    }
    println!();
    println!("Next steps:");
    println!("  cd {}", opts.target.display());
    println!("  hobel run              # desktop, live reload");
    println!("  hobel review           # every screen on phone, tablet and desktop");
    if opts.has_android() {
        println!("  hobel run -d android");
    }
    if opts.has_web() {
        println!("  hobel run -d web --open");
    }
    if opts.has_ios() {
        println!("  hobel run -d ios");
    }
    Ok(())
}

/// Renders the generated project's `Cargo.toml`.
pub fn render_cargo_toml(pkg_name: &str, source: &HobelSource, patches: &[String]) -> String {
    let mut out = format!(
        "[package]\nname = \"{pkg_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n\n[features]\nhot = [\"hobel/hot\"]\n\n[dependencies]\n"
    );
    let dependency = |crate_dir: &str| match source {
        HobelSource::Git { url, rev } => git_spec(url, rev.as_deref()),
        HobelSource::LocalPath(root) => format!("{{ path = \"{}\" }}", toml_path(&root.join(crate_dir))),
    };
    for name in ["hobel", "hobel-icons", "hobel-kit"] {
        out.push_str(&format!("{name} = {}\n", dependency(&format!("crates/{name}"))));
    }
    out.push_str(
        "serde = { version = \"1\", features = [\"derive\"] }\n\n[target.'cfg(target_arch = \"wasm32\")'.dependencies]\nwasm-bindgen = \"0.2\"\n\n",
    );
    out.push_str(
        "# Cargo does not take [patch.crates-io] from dependencies. Keep these on the same source as `hobel`.\n[patch.crates-io]\n",
    );
    for patch in patches {
        out.push_str(&format!("{patch} = {}\n", dependency(&format!("vendor/{patch}"))));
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
        "[app]\nname = \"{title}\"\nid = \"{app_id}\"\nicon = \"assets/icon.png\"\n\n[run]\nbin = \"{pkg_name}\"\npatch = [\"src/ui/**/*.rs\", \"src/theme.rs\"]\nfeatures = []\n"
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

fn write_file(path: &Path, content: impl AsRef<[u8]>) -> Result<(), CliError> {
    let failed = |err| CliError::new(format!("failed to write {}: {err}", path.display()));
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    fs::write(path, content).map_err(failed)
}
