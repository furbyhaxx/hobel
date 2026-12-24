//! `Hobel.toml` discovery, strict schema parsing, flavor merging, and effective run/build resolution.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::CliError;
use crate::args::{DevMode, MobilePreview};
use crate::cargo_meta::{
    PackageMeta, WorkspaceMeta, find_manifest as find_cargo_manifest, load_workspace_meta,
};
pub use crate::cargo_meta::{
    canonical_or_self, find_workspace_root, strip_windows_verbatim,
};

pub const CONFIG_FILE_NAME: &str = "Hobel.toml";
pub const DEFAULT_PORT: u16 = 18745;
pub const DEFAULT_WEB_PORT: u16 = 8080;

pub fn default_patch_globs() -> Vec<String> {
    vec![
        "src/view.rs".to_string(),
        "src/ui/**/*.rs".to_string(),
        "src/main.rs".to_string(),
    ]
}

/// `[app]` section in `Hobel.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppConfig {
    pub name: Option<String>,
    pub id: Option<String>,
    pub version: Option<String>,
    pub build_number: Option<u32>,
    pub icon: Option<PathBuf>,
    pub schemes: Vec<String>,
    pub capabilities: CapabilitiesConfig,
}

/// `[app.capabilities]` declarative permissions across Android, iOS, and macOS.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapabilitiesConfig {
    pub location: bool,
    pub connectivity: bool,
    pub biometrics: bool,
    pub microphone: bool,
    pub media_playback: bool,
    pub background_jobs: bool,
    /// Enable Android notification reminders.
    pub alarms: bool,
    /// Allow exact reminder timing; requires `alarms`.
    pub exact_alarms: bool,
    /// Enable the independent Android alarm clock.
    pub alarm_clock: bool,
    /// Allow full-screen alarm presentation; requires `alarm_clock`.
    pub full_screen_alarms: bool,
    pub share_targets: Vec<String>,
    pub android_permissions: Vec<String>,
}

/// `[assets]` section in `Hobel.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AssetsConfig {
    pub paths: Vec<PathBuf>,
    pub fonts: Vec<PathBuf>,
}

/// `[run]` section in `Hobel.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunConfig {
    pub package: Option<String>,
    pub bin: Option<String>,
    pub features: Option<Vec<String>>,
    pub mode: Option<DevMode>,
    pub port: Option<u16>,
    pub web_port: Option<u16>,
    pub patch: Option<Vec<String>>,
    pub tokens: Option<PathBuf>,
    pub reload_assets: Vec<String>,
    pub literals: Vec<String>,
    pub interactive: Option<bool>,
}

/// `[build]` section in `Hobel.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildSections {
    pub desktop: DesktopBuildConfig,
    pub web: WebBuildConfig,
    pub android: AndroidBuildConfig,
    pub ios: IosBuildConfig,
    pub macos: MacosBuildConfig,
}

/// `[build.desktop]` section in `Hobel.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopBuildConfig {
    pub profile: Option<String>,
    pub features: Vec<String>,
}

/// `[build.web]` section in `Hobel.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebBuildConfig {
    pub out: Option<PathBuf>,
    pub opt: Option<bool>,
    pub html: Option<bool>,
    pub names: Option<bool>,
    pub features: Vec<String>,
}

/// `[build.android]` section in `Hobel.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AndroidBuildConfig {
    pub abis: Vec<String>,
    pub min_sdk: Option<u32>,
    pub manifest: Option<PathBuf>,
    pub kotlin_src: Vec<PathBuf>,
    pub keystore: Option<PathBuf>,
    pub key_alias: Option<String>,
    pub features: Vec<String>,
    /// Static launcher shortcuts, in launcher order.
    pub shortcuts: Vec<AndroidShortcut>,
    /// Home widget kinds.
    pub widgets: Vec<AndroidWidget>,
}

/// A static Android launcher shortcut with resource references and an app route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidShortcut {
    /// Stable shortcut identifier.
    pub id: String,
    /// Android string resource for the short label.
    pub label: String,
    /// Android drawable or mipmap resource for the icon.
    pub icon: String,
    /// App route opened by the shortcut.
    pub url: String,
}

/// An Android home widget kind with resource references and an app route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidWidget {
    /// Stable widget kind identifier.
    pub id: String,
    /// Android string resource for the picker label.
    pub label: String,
    /// Android string resource for the empty state.
    pub empty: String,
    /// App route opened by the empty widget.
    pub url: String,
}

/// `[build.ios]` section in `Hobel.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IosBuildConfig {
    pub deployment_target: Option<String>,
    pub sign: Option<String>,
    pub provisioning_profile: Option<PathBuf>,
    pub entitlements: Option<PathBuf>,
    pub features: Vec<String>,
}

/// `[build.macos]` section in `Hobel.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MacosBuildConfig {
    pub min_os: Option<String>,
    pub sign: Option<String>,
    pub features: Vec<String>,
}

/// `[flavors.<name>]` section in `Hobel.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlavorConfig {
    pub id_suffix: Option<String>,
    pub name_suffix: Option<String>,
    pub features: Vec<String>,
    pub define: BTreeMap<String, String>,
}

/// Parsed `Hobel.toml` document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HobelConfig {
    pub app: AppConfig,
    pub assets: AssetsConfig,
    pub run: RunConfig,
    pub build: BuildSections,
    pub flavors: BTreeMap<String, FlavorConfig>,
}

/// Compact crate/workspace metadata kept for compatibility with dev/doctor callers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrateMeta {
    pub manifest_path: PathBuf,
    pub crate_dir: PathBuf,
    pub workspace_root: PathBuf,
    pub package_name: String,
    pub package_version: Option<String>,
    pub has_hot_feature: bool,
    pub has_hot_profile: bool,
}

impl CrateMeta {
    pub fn from_ws(ws: &WorkspaceMeta, pkg: &PackageMeta) -> Self {
        Self {
            manifest_path: pkg.manifest_path.clone(),
            crate_dir: pkg.crate_dir.clone(),
            workspace_root: ws.workspace_root.clone(),
            package_name: pkg.name.clone(),
            package_version: (!pkg.version.is_empty()).then(|| pkg.version.clone()),
            has_hot_feature: pkg.has_hot_feature(),
            has_hot_profile: ws.has_hot_profile,
        }
    }

    pub fn package_spec(&self) -> String {
        match &self.package_version {
            Some(ver) if !ver.is_empty() => format!("{}@{ver}", self.package_name),
            _ => self.package_name.clone(),
        }
    }
}

/// Effective resolved app identity (after flavor + CLI `--build-name` / `--build-number` / `--define`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAppIdentity {
    pub name: String,
    pub id: String,
    pub version: String,
    pub build_number: u32,
    pub icon: Option<PathBuf>,
    pub schemes: Vec<String>,
    pub capabilities: CapabilitiesConfig,
    pub defines: BTreeMap<String, String>,
}

/// Effective resolved settings for desktop `hobel run`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRunConfig {
    pub meta: CrateMeta,
    pub hobel_config: HobelConfig,
    pub config_source: Option<PathBuf>,
    pub app: ResolvedAppIdentity,
    pub package: String,
    pub bin: Option<String>,
    pub features: Vec<String>,
    pub no_default_features: bool,
    pub profile: Option<String>,
    pub release: bool,
    pub patch: Vec<String>,
    pub port: u16,
    pub web_port: u16,
    pub mode: DevMode,
    pub interactive: Option<bool>,
    pub jobs: usize,
    pub target_dir: Option<PathBuf>,
    pub app_args: Vec<String>,
}

/// Inputs used to resolve [`ResolvedRunConfig`] from `Hobel.toml` + flavor + CLI flags.
#[derive(Debug, Clone, Default)]
pub struct RunOverrides {
    pub manifest_path: Option<PathBuf>,
    pub package: Option<String>,
    pub bin: Option<String>,
    pub features: Vec<String>,
    pub no_default_features: bool,
    pub profile: Option<String>,
    pub release: bool,
    pub flavor: Option<String>,
    pub defines: Vec<(String, String)>,
    pub patch: Vec<String>,
    pub port: Option<u16>,
    pub web_port: Option<u16>,
    pub mode: Option<DevMode>,
    pub interactive: Option<bool>,
    pub jobs: Option<usize>,
    pub target_dir: Option<PathBuf>,
    pub mobile: Option<MobilePreview>,
    pub app_args: Vec<String>,
}

/// Locates `Cargo.toml` from an explicit `--manifest-path` or by walking up from `start_dir`.
pub fn find_manifest(explicit: Option<&Path>, start_dir: &Path) -> Result<PathBuf, CliError> {
    find_cargo_manifest(explicit, start_dir)
}

/// Loads [`CrateMeta`] for `manifest_path` via `cargo metadata`.
pub fn load_crate_meta(manifest_path: &Path) -> Result<CrateMeta, CliError> {
    let ws = load_workspace_meta(manifest_path)?;
    let pkg = ws.select_package(None, manifest_path)?;
    Ok(CrateMeta::from_ws(&ws, pkg))
}

/// Loads `Hobel.toml` beside the crate manifest, falling back to the workspace root.
pub fn load_hobel_toml(
    crate_dir: &Path,
    workspace_root: &Path,
) -> Result<Option<(PathBuf, HobelConfig)>, CliError> {
    // Reject lowercase `hobel.toml` on case-sensitive filesystems with a clear hint toward `Hobel.toml`.
    for dir in [crate_dir, workspace_root] {
        let exact = has_exact_filename(dir, CONFIG_FILE_NAME);
        if exact {
            let path = dir.join(CONFIG_FILE_NAME);
            let text = fs::read_to_string(&path).map_err(|err| {
                CliError::new(format!("failed to read {}: {err}", path.display()))
            })?;
            let cfg = parse_hobel_toml_str(&text, &path)?;
            return Ok(Some((path, cfg)));
        }
        if has_exact_filename(dir, "hobel.toml") {
            return Err(CliError::new(format!(
                "found lowercase `{}` — rename it to `{CONFIG_FILE_NAME}` (capital H)",
                dir.join("hobel.toml").display()
            )));
        }
    }
    Ok(None)
}

fn has_exact_filename(dir: &Path, expected: &str) -> bool {
    fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| entry.file_name().to_str() == Some(expected) && entry.path().is_file())
}

/// Resolves app identity, flavor overrides, and compile-time `HOBEL_DEFINE_*` map.
pub fn resolve_app_identity(
    hobel_cfg: &HobelConfig,
    config_base_dir: &Path,
    pkg: &PackageMeta,
    flavor_name: Option<&str>,
    build_name: Option<&str>,
    build_number: Option<u32>,
    cli_defines: &[(String, String)],
) -> Result<(ResolvedAppIdentity, Vec<String>), CliError> {
    let mut extra_features = Vec::new();
    let mut defines = BTreeMap::new();

    let flavor = match flavor_name {
        Some(name) => Some(hobel_cfg.flavors.get(name).ok_or_else(|| {
            let known: Vec<&str> = hobel_cfg.flavors.keys().map(String::as_str).collect();
            if known.is_empty() {
                CliError::usage(format!(
                    "unknown --flavor '{name}': no [flavors.*] tables defined in {CONFIG_FILE_NAME}"
                ))
            } else {
                CliError::usage(format!(
                    "unknown --flavor '{name}'; available flavors: {}",
                    known.join(", ")
                ))
            }
        })?),
        None => None,
    };

    let mut name = hobel_cfg
        .app
        .name
        .clone()
        .unwrap_or_else(|| default_display_name(&pkg.name));
    let mut id = hobel_cfg.app.id.clone().unwrap_or_else(|| {
        format!(
            "dev.hobel.{}",
            pkg.name.replace('-', "_").to_ascii_lowercase()
        )
    });

    if let Some(fl) = flavor {
        if let Some(suf) = &fl.name_suffix {
            name.push_str(suf);
        }
        if let Some(suf) = &fl.id_suffix {
            id.push_str(suf);
        }
        for f in &fl.features {
            if !extra_features.contains(f) {
                extra_features.push(f.clone());
            }
        }
        for (k, v) in &fl.define {
            defines.insert(k.clone(), v.clone());
        }
    }

    for (k, v) in cli_defines {
        defines.insert(k.clone(), v.clone());
    }

    let version = build_name
        .map(ToString::to_string)
        .or_else(|| hobel_cfg.app.version.clone())
        .unwrap_or_else(|| {
            if pkg.version.is_empty() {
                "0.1.0".to_string()
            } else {
                pkg.version.clone()
            }
        });
    let resolved_build_number = build_number.or(hobel_cfg.app.build_number).unwrap_or(1);
    let icon = hobel_cfg.app.icon.as_ref().map(|p| {
        if p.is_absolute() {
            p.clone()
        } else {
            config_base_dir.join(p)
        }
    });

    Ok((
        ResolvedAppIdentity {
            name,
            id,
            version,
            build_number: resolved_build_number,
            icon,
            schemes: hobel_cfg.app.schemes.clone(),
            capabilities: hobel_cfg.app.capabilities.clone(),
            defines,
        },
        extra_features,
    ))
}

/// Resolves effective settings for `hobel run` with precedence:
/// built-in defaults < `Hobel.toml` < `--flavor` < CLI flags.
pub fn resolve_run_config(opts: &RunOverrides, cwd: &Path) -> Result<ResolvedRunConfig, CliError> {
    let manifest_path = find_manifest(opts.manifest_path.as_deref(), cwd)?;
    let ws = load_workspace_meta(&manifest_path)?;
    let mut cfg = resolve_workspace_run(opts, &manifest_path, &ws)?;
    // Cargo starts in the app's folder or in a copy of it, so a relative path is settled here.
    cfg.target_dir = cfg.target_dir.map(|dir| cwd.join(dir));
    Ok(cfg)
}

pub(crate) fn resolve_workspace_run(
    opts: &RunOverrides,
    manifest_path: &Path,
    ws: &WorkspaceMeta,
) -> Result<ResolvedRunConfig, CliError> {
    let prelim_dir = manifest_path.parent().unwrap_or(&ws.workspace_root);
    let preliminary_hobel = load_hobel_toml(prelim_dir, &ws.workspace_root)?;
    let desired_pkg = opts
        .package
        .as_deref()
        .or_else(|| preliminary_hobel.as_ref().and_then(|(_, c)| c.run.package.as_deref()));

    let pkg = ws.select_package(desired_pkg, manifest_path)?;
    let hobel_loaded = load_hobel_toml(&pkg.crate_dir, &ws.workspace_root)?;
    let (config_source, hobel_config) = match hobel_loaded {
        Some((p, c)) => (Some(p), c),
        None => (None, HobelConfig::default()),
    };
    let config_base = config_source
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(&pkg.crate_dir);

    let (app, flavor_features) = resolve_app_identity(
        &hobel_config,
        config_base,
        pkg,
        opts.flavor.as_deref(),
        None,
        None,
        &opts.defines,
    )?;

    let meta = CrateMeta::from_ws(ws, pkg);
    let package = opts
        .package
        .clone()
        .or_else(|| hobel_config.run.package.clone())
        .unwrap_or_else(|| pkg.name.clone());
    let bin = opts.bin.clone().or_else(|| hobel_config.run.bin.clone());

    let mut features = hobel_config.run.features.clone().unwrap_or_default();
    for f in flavor_features.iter().chain(opts.features.iter()) {
        if !features.contains(f) {
            features.push(f.clone());
        }
    }

    let patch = if !opts.patch.is_empty() {
        opts.patch.clone()
    } else {
        hobel_config
            .run
            .patch
            .clone()
            .unwrap_or_else(default_patch_globs)
    };

    let port = opts.port.or(hobel_config.run.port).unwrap_or(DEFAULT_PORT);
    let web_port = opts
        .web_port
        .or(hobel_config.run.web_port)
        .unwrap_or(DEFAULT_WEB_PORT);
    let mode = opts.mode.or(hobel_config.run.mode).unwrap_or(DevMode::Auto);
    let interactive = opts.interactive.or(hobel_config.run.interactive);
    let jobs = opts.jobs.unwrap_or_else(default_jobs);
    let target_dir = opts.target_dir.clone().or_else(|| {
        env::var_os("HOBEL_DEV_TARGET_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    });

    let mut app_args = Vec::new();
    if let Some(mobile) = opts.mobile {
        app_args.push(format!("--mobile={}", mobile.as_str()));
    }
    app_args.extend(opts.app_args.iter().cloned());

    Ok(ResolvedRunConfig {
        meta,
        hobel_config,
        config_source,
        app,
        package,
        bin,
        features,
        no_default_features: opts.no_default_features,
        profile: opts.profile.clone(),
        release: opts.release,
        patch,
        port,
        web_port,
        mode,
        interactive,
        jobs,
        target_dir,
        app_args,
    })
}

pub fn default_jobs() -> usize {
    for key in ["HOBEL_DEV_JOBS", "CARGO_BUILD_JOBS"] {
        if let Some(val) = env::var_os(key).and_then(|v| v.into_string().ok())
            && let Ok(parsed) = val.trim().parse::<usize>()
            && parsed > 0
        {
            return parsed;
        }
    }
    2
}

pub fn default_display_name(pkg_name: &str) -> String {
    pkg_name
        .split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

mod parse;
pub use parse::parse_hobel_toml_str;
pub(crate) use parse::parse_toml;
