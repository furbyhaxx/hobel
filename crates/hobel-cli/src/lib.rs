//! Cross-platform verb-first CLI (`hobel` and `cargo hobel`) for creating, running, building,
//! testing, and checking Hobel applications configured by `Hobel.toml`.
//!
//! Workspace lints enforce `deny(unsafe_code)` across the crate; only the leaf process-group
//! signal helpers in `dev::proc` opt in locally.

mod android;
mod apple;
pub mod args;
pub mod audit;
pub mod build_cmd;
pub mod cargo_meta;
pub mod completions;
pub mod config;
#[cfg(test)]
mod config_tests;
pub mod dev;
pub mod devices;
pub mod doctor;
pub mod dx;
pub mod git_rev;
pub mod glob;
pub mod guard;
mod inspect;
mod inspect_tunnel;
pub mod new;
pub mod ops;
pub mod pins;
pub mod preview;
pub mod skill;
pub mod wasm_bindgen;
pub mod watch;
pub mod web;
pub mod web_server;

use std::fmt;

// The standalone CLI uses the host clock and has no dependency on hobel-core.
#[allow(clippy::disallowed_methods)]
fn monotonic_now() -> std::time::Instant {
    std::time::Instant::now()
}

/// Default Hobel git repository URL used when scaffolding new apps.
pub const DEFAULT_REPO_URL: &str = "https://github.com/furbyhaxx/hobel";

/// Git commit `hobel-cli` itself was compiled from (empty if built outside a git checkout).
pub const BUILD_REV: &str = env!("HOBEL_BUILD_REV");

/// Verified upstream `furbyhaxx/hobel` revision captured at compile time (empty if built from an
/// unverified fork, Cargo git checkout, or outside git; `hobel create` falls back to `git ls-remote`).
pub const DEFAULT_REV: &str = env!("HOBEL_DEFAULT_REV");

/// Required Dioxus CLI version for live function-body hot patching.
pub const REQUIRED_DX_VERSION: &str = "0.7.10";

const DEFAULT_PATCHES_CSV: &str = env!("HOBEL_DEFAULT_PATCHES");

/// Returns the `[patch.crates-io]` crate names required by Hobel at the revision this CLI was built from.
pub fn default_patches() -> Vec<String> {
    DEFAULT_PATCHES_CSV
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// Structured CLI error carrying a user-facing message and process exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliError {
    pub message: String,
    pub exit_code: i32,
}

impl CliError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            exit_code: 1,
        }
    }

    pub fn usage(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            exit_code: 2,
        }
    }

    pub fn with_code(message: impl Into<String>, exit_code: i32) -> Self {
        Self {
            message: message.into(),
            exit_code,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CliError {}

/// Parses `argv` (including `argv[0]`) and executes the requested subcommand.
pub fn run(argv: &[String]) -> Result<(), CliError> {
    let command = args::parse(argv)?;
    match command {
        args::Command::Help(topic) => {
            print!("{}", args::help_text(topic.as_deref()));
            Ok(())
        }
        args::Command::VersionJson => {
            let rev = (BUILD_REV.len() == 40 && git_rev::is_valid_git_sha(BUILD_REV))
                .then_some(BUILD_REV);
            println!(
                "{}",
                serde_json::json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "rev": rev,
                    "format": preview::BUNDLE_FORMAT,
                })
            );
            Ok(())
        }
        args::Command::Version => {
            let shown = if BUILD_REV.is_empty() {
                DEFAULT_REV
            } else {
                BUILD_REV
            };
            if shown.is_empty() {
                println!("hobel {}", env!("CARGO_PKG_VERSION"));
            } else {
                let short = &shown[..shown.len().min(12)];
                println!("hobel {} ({short})", env!("CARGO_PKG_VERSION"));
            }
            Ok(())
        }
        args::Command::Create(opts) => new::run(&opts),
        args::Command::Run(opts) => dev::run(&opts),
        args::Command::Build(opts) => build_cmd::run(&opts),
        args::Command::Install(opts) => ops::run_install(&opts),
        args::Command::Devices => devices::run_devices(),
        args::Command::Emulators(opts) => devices::run_emulators(&opts),
        args::Command::Logs(opts) => ops::run_logs(&opts),
        args::Command::Test(opts) => ops::run_test(&opts),
        args::Command::Check(opts) => pins::run_check(&opts),
        args::Command::Audit(opts) => audit::run(&opts),
        args::Command::Doctor(opts) => doctor::run(&opts),
        args::Command::Clean(opts) => ops::run_clean(&opts),
        args::Command::Screenshot(opts) => ops::run_screenshot(&opts),
        args::Command::Inspect(opts) => inspect::run(&opts),
        args::Command::Preview(opts) => preview::run(&opts),
        args::Command::Skill(opts) => skill::run(&opts),
        args::Command::Completions(shell) => completions::run(shell),
    }
}
