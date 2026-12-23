//! Argument parser and help text for the `hobel` and `cargo hobel` CLI.

use std::collections::BTreeMap;
use std::num::NonZeroU16;
use std::path::PathBuf;

use crate::CliError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevMode {
    Auto,
    Hot,
    Restart,
}

impl DevMode {
    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value {
            "auto" => Ok(Self::Auto),
            "hot" => Ok(Self::Hot),
            "restart" => Ok(Self::Restart),
            other => Err(CliError::usage(format!(
                "invalid --mode '{other}'; expected one of: auto, hot, restart"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Hot => "hot",
            Self::Restart => "restart",
        }
    }
}

/// Mobile preview preset forwarded to the app by `hobel run --mobile [phone|tablet]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobilePreview {
    Phone,
    Tablet,
}

impl MobilePreview {
    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value {
            "phone" => Ok(Self::Phone),
            "tablet" => Ok(Self::Tablet),
            other => Err(CliError::usage(format!(
                "invalid --mobile '{other}'; expected one of: phone, tablet"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Phone => "phone",
            Self::Tablet => "tablet",
        }
    }
}

/// Target platform selected for `hobel create --platforms ...`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Platform {
    Desktop,
    Android,
    Web,
    Ios,
}

impl Platform {
    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value {
            "desktop" => Ok(Self::Desktop),
            "android" => Ok(Self::Android),
            "web" => Ok(Self::Web),
            "ios" => Ok(Self::Ios),
            other => Err(CliError::usage(format!(
                "unknown platform '{other}' in --platforms; expected desktop, android, web, or ios"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateArgs {
    pub target: PathBuf,
    pub name: Option<String>,
    pub app_id: Option<String>,
    pub rev: Option<String>,
    pub git: Option<String>,
    pub hobel_path: Option<PathBuf>,
    pub platforms: Vec<Platform>,
    pub force: bool,
    pub no_git: bool,
    pub no_lockfile: bool,
    pub with_skill: bool,
}

impl CreateArgs {
    pub fn has_android(&self) -> bool {
        self.platforms.contains(&Platform::Android)
    }
    pub fn has_web(&self) -> bool {
        self.platforms.contains(&Platform::Web)
    }
    pub fn has_ios(&self) -> bool {
        self.platforms.contains(&Platform::Ios)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunArgs {
    pub device: Option<String>,
    pub manifest_path: Option<PathBuf>,
    pub package: Option<String>,
    pub bin: Option<String>,
    pub example: Option<String>,
    pub features: Vec<String>,
    pub no_default_features: bool,
    pub release: bool,
    pub debug: bool,
    pub profile: Option<String>,
    pub flavor: Option<String>,
    pub defines: Vec<(String, String)>,
    pub patch: Vec<String>,
    pub port: Option<u16>,
    pub web_port: Option<u16>,
    pub open: bool,
    pub mode: Option<DevMode>,
    pub interactive: Option<bool>,
    pub jobs: Option<usize>,
    pub target_dir: Option<PathBuf>,
    pub mobile: Option<MobilePreview>,
    pub app_args: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildTarget {
    Desktop,
    Web,
    Apk,
    Aab,
    Macos,
    Ios,
    Ipa,
}

impl BuildTarget {
    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value {
            "desktop" => Ok(Self::Desktop),
            "web" => Ok(Self::Web),
            "apk" => Ok(Self::Apk),
            "aab" | "appbundle" => Ok(Self::Aab),
            "macos" => Ok(Self::Macos),
            "ios" => Ok(Self::Ios),
            "ipa" => Ok(Self::Ipa),
            other => Err(CliError::usage(format!(
                "unknown build target '{other}'; expected one of: desktop, web, apk, aab, macos, ios, ipa"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildArgs {
    pub target: BuildTarget,
    pub manifest_path: Option<PathBuf>,
    pub package: Option<String>,
    pub bin: Option<String>,
    pub example: Option<String>,
    pub features: Vec<String>,
    pub no_default_features: bool,
    pub release: bool,
    pub debug: bool,
    pub profile: Option<String>,
    pub flavor: Option<String>,
    pub build_name: Option<String>,
    pub build_number: Option<u32>,
    pub defines: Vec<(String, String)>,
    pub abi: Option<String>,
    pub out: Option<PathBuf>,
    pub opt: bool,
    pub no_html: bool,
    pub names: bool,
    pub jobs: Option<usize>,
    pub target_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallArgs {
    pub device: Option<String>,
    pub manifest_path: Option<PathBuf>,
    pub package: Option<String>,
    pub flavor: Option<String>,
    pub apk: Option<PathBuf>,
    pub bundle: Option<PathBuf>,
    pub release: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmulatorsArgs {
    pub launch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogsArgs {
    pub device: Option<String>,
    pub extra_args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestArgs {
    pub manifest_path: Option<PathBuf>,
    pub package: Option<String>,
    pub features: Vec<String>,
    pub no_default_features: bool,
    pub release: bool,
    pub profile: Option<String>,
    pub headless: bool,
    pub no_strict: bool,
    pub jobs: Option<usize>,
    pub target_dir: Option<PathBuf>,
    pub cargo_args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckArgs {
    pub manifest_path: Option<PathBuf>,
    pub lock_path: Option<PathBuf>,
    pub hobel_manifest: Option<PathBuf>,
    pub wasm_bindgen_cli: Option<String>,
    pub pins_only: bool,
    pub audit: bool,
    pub cargo_args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorArgs {
    pub manifest_path: Option<PathBuf>,
    pub hobel_manifest: Option<PathBuf>,
    pub android: bool,
    pub web: bool,
    pub ios: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditArgs {
    pub path: Option<PathBuf>,
    pub strict: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanArgs {
    pub manifest_path: Option<PathBuf>,
    pub package: Option<String>,
    pub target_dir: Option<PathBuf>,
}

/// Inputs to a headless, multi-scene UI review.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewArgs {
    /// Cargo manifest to inspect.
    pub manifest_path: Option<PathBuf>,
    /// Workspace member to build and audit.
    pub package: Option<String>,
    /// Cargo binary target.
    pub bin: Option<String>,
    /// Cargo example target instead of a binary.
    pub example: Option<String>,
    /// Additional Cargo features.
    pub features: Vec<String>,
    /// Disable Cargo's default features.
    pub no_default_features: bool,
    /// Hobel.toml flavor.
    pub flavor: Option<String>,
    /// Use this tooling-enabled executable instead of building.
    pub exe: Option<PathBuf>,
    /// Destination for captures, sheets and reports.
    pub out: Option<PathBuf>,
    /// Selected scene names; empty discovers all scenes.
    pub scenes: Vec<String>,
    /// Device columns, in sheet order.
    pub devices: Vec<&'static str>,
    /// Theme rows, in sheet order.
    pub themes: Vec<&'static str>,
    /// Fail for warnings as well as errors.
    pub strict: bool,
    /// Write machine-readable output to stdout.
    pub json: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScreenshotArgs {
    pub manifest_path: Option<PathBuf>,
    pub package: Option<String>,
    pub bin: Option<String>,
    pub example: Option<String>,
    pub features: Vec<String>,
    pub no_default_features: bool,
    pub release: bool,
    pub out: Option<PathBuf>,
    pub scene: Option<String>,
    pub size: Option<(u32, u32)>,
    pub tree: bool,
    pub script: Option<PathBuf>,
    pub app_args: Vec<String>,
    pub(crate) live: Option<Box<InspectArgs>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    Bash,
    Zsh,
    Fish,
    Powershell,
}

impl ShellKind {
    pub fn parse(value: &str) -> Result<Self, CliError> {
        match value {
            "bash" => Ok(Self::Bash),
            "zsh" => Ok(Self::Zsh),
            "fish" => Ok(Self::Fish),
            "powershell" | "pwsh" => Ok(Self::Powershell),
            other => Err(CliError::usage(format!(
                "unknown shell '{other}'; expected one of: bash, zsh, fish, powershell"
            ))),
        }
    }
}

/// Internal driver configuration passed to `web::run`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebAction {
    Build,
    Dev,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebArgs {
    pub action: WebAction,
    pub manifest_path: Option<PathBuf>,
    pub package: Option<String>,
    pub example: Option<String>,
    pub features: Vec<String>,
    pub no_default_features: bool,
    pub out: Option<PathBuf>,
    pub opt: bool,
    pub dev: bool,
    pub watch: bool,
    pub no_html: bool,
    pub names: bool,
    pub web_port: Option<u16>,
    pub open: bool,
    pub title: Option<String>,
    /// PNG used as favicon and home-screen icon.
    pub icon: Option<PathBuf>,
    pub defines: BTreeMap<String, String>,
}

/// Options for a local inspector query.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InspectArgs {
    /// Unix socket path, numeric TCP port, or `127.0.0.1:<port>`.
    pub socket: Option<PathBuf>,
    /// Android serial or iOS device identifier.
    pub device: Option<String>,
    /// Remote inspector port when connecting through a mobile device.
    pub port: Option<NonZeroU16>,
    /// Token for an authenticated TCP session.
    pub token: Option<InspectToken>,
    /// The requested inspector operation.
    pub query: InspectQuery,
    /// Explicit duration for recording, swiping, or temporary controls.
    pub duration_ms: Option<u64>,
    /// Key to highlight until disconnect.
    pub highlight: Option<String>,
    /// Key to hover until disconnect.
    pub hover: Option<String>,
    /// Motion scale to hold until disconnect, as a decimal string.
    pub motion_scale: Option<String>,
    pub(crate) gestures: bool,
    pub(crate) actions: Vec<crate::inspect::actions::InlineAction>,
    pub(crate) settle_ms: Option<u64>,
    pub(crate) screenshot: Option<PathBuf>,
    pub(crate) burst: Option<crate::inspect::capture::Burst>,
    pub(crate) crop: Option<[f64; 4]>,
}

/// A nonempty inspector token that is hidden in debug output.
#[derive(Clone, PartialEq, Eq)]
pub struct InspectToken(String);

impl InspectToken {
    pub(crate) fn new(token: String) -> Result<Self, CliError> {
        if token.is_empty() || token.contains(['\r', '\n']) {
            return Err(CliError::usage(
                "inspector token must be nonempty and single-line",
            ));
        }
        Ok(Self(token))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for InspectToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<redacted>")
    }
}

/// One operation requested from a local inspector.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum InspectQuery {
    /// Open a native, interactive inspector.
    Ui,
    /// Return the current tree.
    Snapshot,
    /// Pick a point in logical window coordinates.
    Pick {
        /// Horizontal coordinate, in logical points.
        x: String,
        /// Vertical coordinate, in logical points.
        y: String,
    },
    /// Return recorded frames.
    Frames,
    /// Record up to this many frames, then return them.
    Record(usize),
    /// Apply temporary controls without querying the tree.
    #[default]
    Controls,
    /// Find elements by a key, text, or role selector.
    Query(serde_json::Value),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillArgs {
    pub action: SkillAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillAction {
    List,
    Install {
        dir: Option<PathBuf>,
        global: bool,
        only: Vec<String>,
        claude_symlink: bool,
    },
}

/// Options for `hobel preview [path] [options]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewArgs {
    pub path: Option<std::path::PathBuf>,
    pub entry: Option<String>,
    pub host: String,
    pub port: u16,
    pub theme: String,
    pub dark: Option<bool>,
    pub viewport: String,
    pub frameless: bool,
    pub title: Option<String>,
    pub answers: Option<std::path::PathBuf>,
    pub widgets: Vec<std::path::PathBuf>,
    pub player: Option<String>,
    pub player_manifest: Option<std::path::PathBuf>,
    pub player_dir: Option<std::path::PathBuf>,
    pub desktop: bool,
    pub open: bool,
    pub catalog: bool,
    pub rebuild_player: bool,
    pub watch: bool,
    /// Serve only the bundle and reload stream, without a player.
    pub bundles_only: bool,
    /// Write one JSON event per stdout line instead of human-readable status.
    pub json: bool,
    /// Write one compiled bundle here instead of starting a server.
    pub emit_bundle: Option<std::path::PathBuf>,
    /// Write native, offscreen preview images to this directory.
    pub snapshot: Option<std::path::PathBuf>,
    /// Logical dimensions and pixel ratios, in command-line order.
    pub sizes: Vec<String>,
    /// Named state exposed through preview.state().
    pub state: Option<String>,
    /// Include authored elements in the snapshot report.
    pub tree: bool,
}

impl Default for PreviewArgs {
    fn default() -> Self {
        Self {
            path: None,
            entry: None,
            host: "127.0.0.1".to_owned(),
            port: 4173,
            theme: "kit".to_owned(),
            dark: None,
            viewport: "desktop".to_owned(),
            frameless: false,
            title: None,
            answers: None,
            widgets: Vec::new(),
            player: None,
            player_manifest: None,
            player_dir: None,
            desktop: false,
            open: false,
            catalog: false,
            rebuild_player: false,
            watch: true,
            bundles_only: false,
            json: false,
            emit_bundle: None,
            snapshot: None,
            sizes: Vec::new(),
            state: None,
            tree: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Create(CreateArgs),
    Run(RunArgs),
    Build(BuildArgs),
    Install(InstallArgs),
    Devices,
    Emulators(EmulatorsArgs),
    Logs(LogsArgs),
    Test(TestArgs),
    Check(CheckArgs),
    Audit(AuditArgs),
    Doctor(DoctorArgs),
    Clean(CleanArgs),
    Screenshot(ScreenshotArgs),
    /// Render and lint the app's scenes across viewports and themes.
    Review(ReviewArgs),
    Inspect(InspectArgs),
    Preview(PreviewArgs),
    Skill(SkillArgs),
    Completions(ShellKind),
    Help(Option<String>),
    Version,
    /// Report the full build revision and preview bundle format as JSON.
    VersionJson,
}

/// Parses command-line arguments (including `argv[0]`).
/// When invoked as a Cargo subcommand (`cargo hobel ...`), strips the leading `"hobel"` token.
pub fn parse(argv: &[String]) -> Result<Command, CliError> {
    let mut slice = argv.get(1..).unwrap_or(&[]);
    if let Some(exe) = argv.first() {
        let stem = std::path::Path::new(exe)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if stem == "cargo-hobel" && slice.first().is_some_and(|a| a == "hobel") {
            slice = &slice[1..];
        }
    }

    let Some(first) = slice.first().map(String::as_str) else {
        return Ok(Command::Help(None));
    };

    match first {
        "-h" | "--help" => Ok(Command::Help(None)),
        "help" => Ok(Command::Help(slice.get(1).cloned())),
        "-V" | "--version" | "version" => match &slice[1..] {
            [] => Ok(Command::Version),
            [flag] if flag == "--json" => Ok(Command::VersionJson),
            _ => Err(CliError::usage("usage: hobel --version [--json]")),
        },
        "create" => parse::parse_create(&slice[1..]),
        "run" => parse::parse_run(&slice[1..]),
        "build" => parse::parse_build(&slice[1..]),
        "install" => parse::parse_install(&slice[1..]),
        "devices" => parse::parse_devices(&slice[1..]),
        "emulators" => parse::parse_emulators(&slice[1..]),
        "logs" => parse::parse_logs(&slice[1..]),
        "test" => parse::parse_test(&slice[1..]),
        "check" => parse::parse_check(&slice[1..]),
        "audit" => parse::parse_audit(&slice[1..]),
        "doctor" => parse::parse_doctor(&slice[1..]),
        "clean" => parse::parse_clean(&slice[1..]),
        "screenshot" => screenshot::parse_screenshot(&slice[1..]),
        "review" => review::parse(&slice[1..]),
        "inspect" => inspect::parse(&slice[1..]),
        "preview" => preview::parse(&slice[1..]),
        "skill" => skill::parse(&slice[1..]),
        "completions" => help::parse_completions(&slice[1..]),
        other => Err(CliError::usage(format!(
            "unknown command '{other}'. Run `hobel --help` to see available commands."
        ))),
    }
}

mod help;
mod inspect;
mod parse;
mod preview;
mod review;
mod screenshot;
mod skill;
pub use help::help_text;
