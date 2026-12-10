//! Target discovery and emulator launching for `hobel devices` and `hobel emulators`.

use std::env;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::CliError;
use crate::args::EmulatorsArgs;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceEntry {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmulatorEntry {
    pub id: String,
    pub name: String,
    pub platform: String,
}

/// Executes `hobel devices`, printing all available targets (desktop, web, Android ADB, iOS Simulators).
pub fn run_devices() -> Result<(), CliError> {
    let devices = discover_devices();
    println!("{:<24} {:<30} {:<16} STATUS", "ID", "NAME", "PLATFORM");
    println!("{}", "-".repeat(82));
    for d in &devices {
        println!(
            "{:<24} {:<30} {:<16} {}",
            d.id, d.name, d.platform, d.status
        );
    }
    Ok(())
}

/// Collects all connected/built-in targets without failing if optional SDKs are missing.
pub fn discover_devices() -> Vec<DeviceEntry> {
    let mut out = vec![
        DeviceEntry {
            id: "desktop".to_string(),
            name: format!("{} ({})", host_os_label(), env::consts::ARCH),
            platform: env::consts::OS.to_string(),
            status: "ready".to_string(),
        },
        DeviceEntry {
            id: "web".to_string(),
            name: "WebAssembly Dev Server".to_string(),
            platform: "web-wasm32".to_string(),
            status: "ready".to_string(),
        },
    ];

    out.extend(discover_adb_devices());
    if cfg!(target_os = "macos") {
        out.extend(discover_ios_simulators(true));
    }
    out
}

/// Executes `hobel emulators [--launch <id>]`.
pub fn run_emulators(opts: &EmulatorsArgs) -> Result<(), CliError> {
    let emulators = discover_emulators();
    if let Some(target) = &opts.launch {
        return launch_emulator(target, &emulators);
    }

    if emulators.is_empty() {
        println!("No Android AVDs or iOS Simulators found.");
        println!("Create an Android AVD with `avdmanager` or set ANDROID_HOME.");
        return Ok(());
    }

    println!("{:<38} {:<32} PLATFORM", "ID", "NAME");
    println!("{}", "-".repeat(82));
    for e in &emulators {
        println!("{:<38} {:<32} {}", e.id, e.name, e.platform);
    }
    println!();
    println!("Launch one with: hobel emulators --launch <id>");
    Ok(())
}

pub fn discover_emulators() -> Vec<EmulatorEntry> {
    let mut out = Vec::new();
    if let Some(emu_bin) = find_android_tool("emulator", "emulator")
        && let Ok(res) = Command::new(emu_bin).arg("-list-avds").output()
        && res.status.success()
    {
        for line in String::from_utf8_lossy(&res.stdout).lines() {
            let avd = line.trim();
            if !avd.is_empty() && !avd.starts_with("INFO") {
                out.push(EmulatorEntry {
                    id: avd.to_string(),
                    name: avd.to_string(),
                    platform: "android".to_string(),
                });
            }
        }
    }

    if cfg!(target_os = "macos") {
        for sim in discover_ios_simulators(false) {
            out.push(EmulatorEntry {
                id: sim.id,
                name: sim.name,
                platform: "ios-simulator".to_string(),
            });
        }
    }
    out
}

fn launch_emulator(target: &str, known: &[EmulatorEntry]) -> Result<(), CliError> {
    let matched = known
        .iter()
        .find(|e| e.id == target || e.name.eq_ignore_ascii_case(target));

    let is_ios = matched.is_some_and(|m| m.platform == "ios-simulator");
    if is_ios {
        let udid = &matched.map(|m| m.id.as_str()).unwrap_or(target);
        let status = Command::new("xcrun")
            .args(["simctl", "boot", udid])
            .status()
            .map_err(|e| CliError::new(format!("failed to run xcrun simctl boot: {e}")))?;
        Command::new("open").args(["-a", "Simulator"]).status().ok();
        if status.success() {
            println!("Booted iOS Simulator {udid}.");
            return Ok(());
        }
        return Err(CliError::new(format!(
            "xcrun simctl boot {udid} exited with status {}",
            status.code().unwrap_or(1)
        )));
    }

    let emu_bin = find_android_tool("emulator", "emulator").ok_or_else(|| {
        CliError::new("Android `emulator` binary not found; set ANDROID_HOME or add it to PATH")
    })?;
    let avd = matched.map(|m| m.id.as_str()).unwrap_or(target);
    Command::new(&emu_bin)
        .args(["-avd", avd])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| CliError::new(format!("failed to start Android emulator '{avd}': {e}")))?;
    println!("Launching Android emulator '{avd}' in background...");
    Ok(())
}

fn discover_adb_devices() -> Vec<DeviceEntry> {
    let Some(adb) = find_android_tool("platform-tools", "adb") else {
        return Vec::new();
    };
    let Ok(out) = Command::new(adb).args(["devices", "-l"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let mut list = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('*') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(serial) = parts.next() else {
            continue;
        };
        let Some(state) = parts.next() else {
            continue;
        };
        let mut model = None;
        for token in parts {
            if let Some(m) = token.strip_prefix("model:") {
                model = Some(m.replace('_', " "));
            }
        }
        list.push(DeviceEntry {
            id: serial.to_string(),
            name: model.unwrap_or_else(|| "Android Device".to_string()),
            platform: "android".to_string(),
            status: state.to_string(),
        });
    }
    list
}

fn discover_ios_simulators(booted_only: bool) -> Vec<DeviceEntry> {
    let Ok(out) = Command::new("xcrun")
        .args(["simctl", "list", "devices", "available", "-j"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let Ok(json) = serde_json::from_slice::<Value>(&out.stdout) else {
        return Vec::new();
    };
    let Some(runtimes) = json["devices"].as_object() else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for (runtime, arr) in runtimes {
        if !runtime.contains("iOS") {
            continue;
        }
        let Some(devs) = arr.as_array() else {
            continue;
        };
        for d in devs {
            let state = d["state"].as_str().unwrap_or("Shutdown");
            if booted_only && state != "Booted" {
                continue;
            }
            if let (Some(udid), Some(name)) = (d["udid"].as_str(), d["name"].as_str()) {
                list.push(DeviceEntry {
                    id: udid.to_string(),
                    name: name.to_string(),
                    platform: "ios-simulator".to_string(),
                    status: state.to_ascii_lowercase(),
                });
            }
        }
    }
    list
}

pub fn find_android_tool(subdir: &str, tool: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        format!("{tool}.exe")
    } else {
        tool.to_string()
    };
    for key in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(root) = env::var_os(key) {
            let candidate = PathBuf::from(root).join(subdir).join(&exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if Command::new(&exe)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
    {
        return Some(PathBuf::from(exe));
    }
    None
}

fn host_os_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "macOS Desktop"
    } else if cfg!(target_os = "windows") {
        "Windows Desktop"
    } else if cfg!(target_os = "linux") {
        "Linux Desktop"
    } else {
        "Desktop"
    }
}
