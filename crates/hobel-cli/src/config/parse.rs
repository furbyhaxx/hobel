//! Strict TOML table parsers for `Hobel.toml`.

use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, Item, TableLike};

use crate::CliError;
use crate::args::DevMode;
use super::{
    AppConfig, AssetsConfig, BuildSections, CapabilitiesConfig, FlavorConfig, HobelConfig,
    RunConfig,
};

#[path = "android.rs"]
mod android;

/// Parses and strictly validates a `Hobel.toml` string.
pub fn parse_hobel_toml_str(text: &str, path: &Path) -> Result<HobelConfig, CliError> {
    let doc = parse_toml(text, path)?;
    check_allowed_keys(
        doc.as_table(),
        &["app", "assets", "run", "build", "flavors"],
        "top-level",
        path,
    )?;

    let mut cfg = HobelConfig::default();

    if let Some(item) = doc.get("app") {
        let tbl = expect_table(item, "app", path)?;
        cfg.app = parse_app_table(tbl, path)?;
    }
    if let Some(item) = doc.get("assets") {
        let tbl = expect_table(item, "assets", path)?;
        cfg.assets = parse_assets_table(tbl, path)?;
    }
    if let Some(item) = doc.get("run") {
        let tbl = expect_table(item, "run", path)?;
        cfg.run = parse_run_table(tbl, path)?;
    }
    if let Some(item) = doc.get("build") {
        let tbl = expect_table(item, "build", path)?;
        cfg.build = parse_build_table(tbl, path)?;
    }
    if let Some(item) = doc.get("flavors") {
        let tbl = expect_table(item, "flavors", path)?;
        for (name, val) in tbl.iter() {
            let ftbl = expect_table(val, &format!("flavors.{name}"), path)?;
            cfg.flavors
                .insert(name.to_string(), parse_flavor_table(ftbl, name, path)?);
        }
    }

    android::validate(&cfg, path)?;
    Ok(cfg)
}

fn parse_app_table(tbl: &dyn TableLike, path: &Path) -> Result<AppConfig, CliError> {
    check_allowed_keys(
        tbl,
        &[
            "name",
            "id",
            "version",
            "build_number",
            "icon",
            "schemes",
            "capabilities",
        ],
        "[app]",
        path,
    )?;
    let mut app = AppConfig::default();
    if let Some(v) = tbl.get("name") {
        app.name = Some(expect_str(v, "app.name", path)?.to_string());
    }
    if let Some(v) = tbl.get("id") {
        app.id = Some(expect_str(v, "app.id", path)?.to_string());
    }
    if let Some(v) = tbl.get("version") {
        app.version = Some(expect_str(v, "app.version", path)?.to_string());
    }
    if let Some(v) = tbl.get("build_number") {
        app.build_number = Some(expect_pos_u32(v, "app.build_number", path)?);
    }
    if let Some(v) = tbl.get("icon") {
        app.icon = Some(PathBuf::from(expect_str(v, "app.icon", path)?));
    }
    if let Some(v) = tbl.get("schemes") {
        app.schemes = parse_string_array(v, "app.schemes", path)?;
    }
    if let Some(v) = tbl.get("capabilities") {
        let ctbl = expect_table(v, "app.capabilities", path)?;
        app.capabilities = parse_capabilities_table(ctbl, path)?;
    }
    Ok(app)
}

fn parse_capabilities_table(
    tbl: &dyn TableLike,
    path: &Path,
) -> Result<CapabilitiesConfig, CliError> {
    check_allowed_keys(
        tbl,
        &[
            "location",
            "connectivity",
            "biometrics",
            "microphone",
            "media_playback",
            "background_jobs",
            "alarms",
            "exact_alarms",
            "alarm_clock",
            "full_screen_alarms",
            "share_targets",
            "android_permissions",
        ],
        "[app.capabilities]",
        path,
    )?;
    let mut cap = CapabilitiesConfig::default();
    if let Some(v) = tbl.get("location") {
        cap.location = expect_bool(v, "app.capabilities.location", path)?;
    }
    if let Some(v) = tbl.get("connectivity") {
        cap.connectivity = expect_bool(v, "app.capabilities.connectivity", path)?;
    }
    if let Some(v) = tbl.get("biometrics") {
        cap.biometrics = expect_bool(v, "app.capabilities.biometrics", path)?;
    }
    if let Some(v) = tbl.get("microphone") {
        cap.microphone = expect_bool(v, "app.capabilities.microphone", path)?;
    }
    if let Some(v) = tbl.get("media_playback") {
        cap.media_playback = expect_bool(v, "app.capabilities.media_playback", path)?;
    }
    if let Some(v) = tbl.get("background_jobs") {
        cap.background_jobs = expect_bool(v, "app.capabilities.background_jobs", path)?;
    }
    for (key, target) in [
        ("alarms", &mut cap.alarms),
        ("exact_alarms", &mut cap.exact_alarms),
        ("alarm_clock", &mut cap.alarm_clock),
        ("full_screen_alarms", &mut cap.full_screen_alarms),
    ] {
        if let Some(v) = tbl.get(key) {
            *target = expect_bool(v, &format!("app.capabilities.{key}"), path)?;
        }
    }
    if let Some(v) = tbl.get("share_targets") {
        cap.share_targets = parse_string_array(v, "app.capabilities.share_targets", path)?;
    }
    if let Some(v) = tbl.get("android_permissions") {
        cap.android_permissions =
            parse_string_array(v, "app.capabilities.android_permissions", path)?;
    }
    Ok(cap)
}

fn parse_assets_table(tbl: &dyn TableLike, path: &Path) -> Result<AssetsConfig, CliError> {
    check_allowed_keys(tbl, &["paths", "fonts"], "[assets]", path)?;
    let mut assets = AssetsConfig::default();
    if let Some(v) = tbl.get("paths") {
        assets.paths = parse_string_array(v, "assets.paths", path)?
            .into_iter()
            .map(PathBuf::from)
            .collect();
    }
    if let Some(v) = tbl.get("fonts") {
        assets.fonts = parse_string_array(v, "assets.fonts", path)?
            .into_iter()
            .map(PathBuf::from)
            .collect();
    }
    Ok(assets)
}

fn parse_run_table(tbl: &dyn TableLike, path: &Path) -> Result<RunConfig, CliError> {
    check_allowed_keys(
        tbl,
        &[
            "package",
            "bin",
            "features",
            "mode",
            "port",
            "web_port",
            "patch",
            "tokens",
            "reload_assets",
            "literals",
            "interactive",
        ],
        "[run]",
        path,
    )?;
    let mut cfg = RunConfig::default();
    if let Some(v) = tbl.get("literals") {
        cfg.literals = parse_string_array(v, "run.literals", path)?;
        if cfg.literals.len() > 32 || cfg.literals.iter().any(|name| {
            !name.ends_with(".rs") || name.contains([':', '\\']) ||
            name.split('/').any(|part| part.is_empty() || part.starts_with('.') || part == "target")
        }) {
            return Err(CliError::new(format!("{}: run.literals expects up to 32 relative Rust paths using /", path.display())));
        }
    }
    if let Some(v) = tbl.get("reload_assets") {
        cfg.reload_assets = parse_string_array(v, "run.reload_assets", path)?;
        if cfg.reload_assets.len() > 32 || cfg.reload_assets.iter().any(|name| {
            name.len() > 256 || name.contains('\\') || name.split('/').any(|part| {
                part.is_empty() || part.starts_with('.') || part == "target"
            }) || matches!(Path::new(name).extension().and_then(|ext| ext.to_str()),
               Some("rs" | "toml" | "lock" | "pem" | "key"))
        }) {
            return Err(CliError::new(format!("{}: run.reload_assets expects up to 32 relative asset paths using /", path.display())));
        }
    }
    if let Some(v) = tbl.get("tokens") {
        let file = Path::new(expect_str(v, "run.tokens", path)?);
        if !matches!(file.extension().and_then(|s| s.to_str()), Some("json" | "toml"))
            || file.file_name().and_then(|name| name.to_str()).is_some_and(|name| {
                ["Cargo.toml", "Hobel.toml", "rust-toolchain.toml", "config.toml"].iter().any(|reserved| name.eq_ignore_ascii_case(reserved))
            })
            || file.components().any(|part| !matches!(part, std::path::Component::Normal(_) | std::path::Component::CurDir))
        {
            return Err(CliError::new(format!(
                "{}: run.tokens requires a relative theme .json or .toml path beneath Hobel.toml",
                path.display()
            )));
        }
        cfg.tokens = Some(file.to_path_buf());
    }
    if let Some(v) = tbl.get("patch") {
        cfg.patch = Some(parse_string_array(v, "run.patch", path)?);
    }
    if let Some(v) = tbl.get("features") {
        cfg.features = Some(parse_string_array(v, "run.features", path)?);
    }
    if let Some(v) = tbl.get("bin") {
        cfg.bin = Some(expect_str(v, "run.bin", path)?.to_string());
    }
    if let Some(v) = tbl.get("package") {
        cfg.package = Some(expect_str(v, "run.package", path)?.to_string());
    }
    if let Some(v) = tbl.get("port") {
        cfg.port = Some(expect_port(v, "run.port", path)?);
    }
    if let Some(v) = tbl.get("web_port") {
        cfg.web_port = Some(expect_port(v, "run.web_port", path)?);
    }
    if let Some(v) = tbl.get("mode") {
        cfg.mode = Some(DevMode::parse(expect_str(v, "run.mode", path)?)?);
    }
    if let Some(v) = tbl.get("interactive") {
        cfg.interactive = Some(expect_bool(v, "run.interactive", path)?);
    }
    Ok(cfg)
}

fn parse_build_table(tbl: &dyn TableLike, path: &Path) -> Result<BuildSections, CliError> {
    check_allowed_keys(
        tbl,
        &["desktop", "web", "android", "ios", "macos"],
        "[build]",
        path,
    )?;
    let mut out = BuildSections::default();

    if let Some(item) = tbl.get("desktop") {
        let t = expect_table(item, "build.desktop", path)?;
        check_allowed_keys(t, &["profile", "features"], "[build.desktop]", path)?;
        if let Some(v) = t.get("profile") {
            out.desktop.profile = Some(expect_str(v, "build.desktop.profile", path)?.to_string());
        }
        if let Some(v) = t.get("features") {
            out.desktop.features = parse_string_array(v, "build.desktop.features", path)?;
        }
    }

    if let Some(item) = tbl.get("web") {
        let t = expect_table(item, "build.web", path)?;
        check_allowed_keys(
            t,
            &["out", "opt", "html", "names", "features"],
            "[build.web]",
            path,
        )?;
        if let Some(v) = t.get("out") {
            out.web.out = Some(PathBuf::from(expect_str(v, "build.web.out", path)?));
        }
        if let Some(v) = t.get("opt") {
            out.web.opt = Some(expect_bool(v, "build.web.opt", path)?);
        }
        if let Some(v) = t.get("html") {
            out.web.html = Some(expect_bool(v, "build.web.html", path)?);
        }
        if let Some(v) = t.get("names") {
            out.web.names = Some(expect_bool(v, "build.web.names", path)?);
        }
        if let Some(v) = t.get("features") {
            out.web.features = parse_string_array(v, "build.web.features", path)?;
        }
    }

    if let Some(item) = tbl.get("android") {
        let t = expect_table(item, "build.android", path)?;
        check_allowed_keys(
            t,
            &[
                "abis",
                "min_sdk",
                "manifest",
                "kotlin_src",
                "keystore",
                "key_alias",
                "features",
                "shortcuts",
                "widgets",
            ],
            "[build.android]",
            path,
        )?;
        if let Some(v) = t.get("abis") {
            out.android.abis = parse_string_array(v, "build.android.abis", path)?;
        }
        if let Some(v) = t.get("min_sdk") {
            out.android.min_sdk = Some(expect_pos_u32(v, "build.android.min_sdk", path)?);
        }
        if let Some(v) = t.get("manifest") {
            out.android.manifest =
                Some(PathBuf::from(expect_str(v, "build.android.manifest", path)?));
        }
        if let Some(v) = t.get("kotlin_src") {
            out.android.kotlin_src = parse_string_array(v, "build.android.kotlin_src", path)?
                .into_iter()
                .map(PathBuf::from)
                .collect();
        }
        if let Some(v) = t.get("keystore") {
            let s = expect_str(v, "build.android.keystore", path)?;
            if !s.is_empty() {
                out.android.keystore = Some(PathBuf::from(s));
            }
        }
        if let Some(v) = t.get("key_alias") {
            let s = expect_str(v, "build.android.key_alias", path)?;
            if !s.is_empty() {
                out.android.key_alias = Some(s.to_string());
            }
        }
        if let Some(v) = t.get("features") {
            out.android.features = parse_string_array(v, "build.android.features", path)?;
        }
        if let Some(v) = t.get("shortcuts") {
            out.android.shortcuts = android::shortcuts(v, path)?;
        }
        if let Some(v) = t.get("widgets") {
            out.android.widgets = android::widgets(v, path)?;
        }
    }

    if let Some(item) = tbl.get("ios") {
        let t = expect_table(item, "build.ios", path)?;
        check_allowed_keys(
            t,
            &[
                "deployment_target",
                "sign",
                "provisioning_profile",
                "entitlements",
                "features",
            ],
            "[build.ios]",
            path,
        )?;
        if let Some(v) = t.get("deployment_target") {
            out.ios.deployment_target =
                Some(expect_str(v, "build.ios.deployment_target", path)?.to_string());
        }
        if let Some(v) = t.get("sign") {
            let s = expect_str(v, "build.ios.sign", path)?;
            if !s.is_empty() {
                out.ios.sign = Some(s.to_string());
            }
        }
        if let Some(v) = t.get("provisioning_profile") {
            let s = expect_str(v, "build.ios.provisioning_profile", path)?;
            if !s.is_empty() {
                out.ios.provisioning_profile = Some(PathBuf::from(s));
            }
        }
        if let Some(v) = t.get("entitlements") {
            let s = expect_str(v, "build.ios.entitlements", path)?;
            if !s.is_empty() {
                out.ios.entitlements = Some(PathBuf::from(s));
            }
        }
        if let Some(v) = t.get("features") {
            out.ios.features = parse_string_array(v, "build.ios.features", path)?;
        }
    }

    if let Some(item) = tbl.get("macos") {
        let t = expect_table(item, "build.macos", path)?;
        check_allowed_keys(t, &["min_os", "sign", "features"], "[build.macos]", path)?;
        if let Some(v) = t.get("min_os") {
            out.macos.min_os = Some(expect_str(v, "build.macos.min_os", path)?.to_string());
        }
        if let Some(v) = t.get("sign") {
            let s = expect_str(v, "build.macos.sign", path)?;
            if !s.is_empty() {
                out.macos.sign = Some(s.to_string());
            }
        }
        if let Some(v) = t.get("features") {
            out.macos.features = parse_string_array(v, "build.macos.features", path)?;
        }
    }

    Ok(out)
}

fn parse_flavor_table(
    tbl: &dyn TableLike,
    name: &str,
    path: &Path,
) -> Result<FlavorConfig, CliError> {
    let section = format!("[flavors.{name}]");
    check_allowed_keys(
        tbl,
        &["id_suffix", "name_suffix", "features", "define"],
        &section,
        path,
    )?;
    let mut fl = FlavorConfig::default();
    if let Some(v) = tbl.get("id_suffix") {
        fl.id_suffix = Some(expect_str(v, &format!("flavors.{name}.id_suffix"), path)?.to_string());
    }
    if let Some(v) = tbl.get("name_suffix") {
        fl.name_suffix =
            Some(expect_str(v, &format!("flavors.{name}.name_suffix"), path)?.to_string());
    }
    if let Some(v) = tbl.get("features") {
        fl.features = parse_string_array(v, &format!("flavors.{name}.features"), path)?;
    }
    if let Some(v) = tbl.get("define") {
        let dtbl = expect_table(v, &format!("flavors.{name}.define"), path)?;
        for (k, dv) in dtbl.iter() {
            let s = expect_str(dv, &format!("flavors.{name}.define.{k}"), path)?;
            fl.define.insert(k.to_string(), s.to_string());
        }
    }
    Ok(fl)
}

fn check_allowed_keys(
    tbl: &dyn TableLike,
    allowed: &[&str],
    section: &str,
    path: &Path,
) -> Result<(), CliError> {
    for (key, _) in tbl.iter() {
        if !allowed.contains(&key) {
            return Err(CliError::new(format!(
                "{}: unknown key `{key}` in {section} (allowed: {})",
                path.display(),
                allowed.join(", ")
            )));
        }
    }
    Ok(())
}

fn expect_table<'a>(
    item: &'a Item,
    key: &str,
    path: &Path,
) -> Result<&'a dyn TableLike, CliError> {
    item.as_table_like().ok_or_else(|| {
        CliError::new(format!("{}: `{key}` must be a table", path.display()))
    })
}

fn expect_str<'a>(item: &'a Item, key: &str, path: &Path) -> Result<&'a str, CliError> {
    item.as_str().ok_or_else(|| {
        CliError::new(format!("{}: `{key}` must be a string", path.display()))
    })
}

fn expect_bool(item: &Item, key: &str, path: &Path) -> Result<bool, CliError> {
    item.as_bool().ok_or_else(|| {
        CliError::new(format!("{}: `{key}` must be a boolean", path.display()))
    })
}

fn expect_pos_u32(item: &Item, key: &str, path: &Path) -> Result<u32, CliError> {
    let n = item.as_integer().ok_or_else(|| {
        CliError::new(format!("{}: `{key}` must be an integer", path.display()))
    })?;
    u32::try_from(n).ok().filter(|v| *v > 0).ok_or_else(|| {
        CliError::new(format!(
            "{}: `{key}` must be a positive integer",
            path.display()
        ))
    })
}

fn expect_port(item: &Item, key: &str, path: &Path) -> Result<u16, CliError> {
    let n = item.as_integer().ok_or_else(|| {
        CliError::new(format!("{}: `{key}` must be an integer", path.display()))
    })?;
    u16::try_from(n).ok().filter(|p| *p > 0).ok_or_else(|| {
        CliError::new(format!(
            "{}: `{key}` must be between 1 and 65535",
            path.display()
        ))
    })
}

fn parse_string_array(item: &Item, key: &str, path: &Path) -> Result<Vec<String>, CliError> {
    let arr = item.as_array().ok_or_else(|| {
        CliError::new(format!(
            "{}: `{key}` must be an array of strings",
            path.display()
        ))
    })?;
    let mut values = Vec::with_capacity(arr.len());
    for elem in arr.iter() {
        let s = elem.as_str().ok_or_else(|| {
            CliError::new(format!(
                "{}: every entry in `{key}` must be a string",
                path.display()
            ))
        })?;
        values.push(s.to_string());
    }
    Ok(values)
}

pub(crate) fn parse_toml(text: &str, path: &Path) -> Result<DocumentMut, CliError> {
    text.parse::<DocumentMut>()
        .map_err(|err| CliError::new(format!("invalid TOML in {}: {err}", path.display())))
}
