use std::collections::HashSet;
use std::path::Path;

use toml_edit::{Item, TableLike};

use super::{check_allowed_keys, expect_str};
use crate::CliError;
use crate::config::{AndroidShortcut, AndroidWidget, HobelConfig};

fn tables<'a>(item: &'a Item, key: &str, path: &Path) -> Result<Vec<&'a dyn TableLike>, CliError> {
    if let Some(tables) = item.as_array_of_tables() {
        return Ok(tables.iter().map(|table| table as &dyn TableLike).collect());
    }
    if let Some(array) = item.as_array() {
        return array
            .iter()
            .map(|value| {
                value
                    .as_inline_table()
                    .map(|table| table as &dyn TableLike)
                    .ok_or_else(|| {
                        CliError::new(format!(
                            "{}: `{key}` must be an array of tables",
                            path.display()
                        ))
                    })
            })
            .collect();
    }
    Err(CliError::new(format!(
        "{}: `{key}` must be an array of tables",
        path.display()
    )))
}

fn field(
    table: &dyn TableLike,
    section: &str,
    name: &str,
    path: &Path,
) -> Result<String, CliError> {
    let key = format!("{section}.{name}");
    let value = table
        .get(name)
        .ok_or_else(|| CliError::new(format!("{}: missing `{key}`", path.display())))?;
    Ok(expect_str(value, &key, path)?.to_string())
}

pub(super) fn shortcuts(item: &Item, path: &Path) -> Result<Vec<AndroidShortcut>, CliError> {
    tables(item, "build.android.shortcuts", path)?
        .iter()
        .enumerate()
        .map(|(i, table)| {
            let section = format!("build.android.shortcuts[{i}]");
            check_allowed_keys(*table, &["id", "label", "icon", "url"], &section, path)?;
            Ok(AndroidShortcut {
                id: field(*table, &section, "id", path)?,
                label: field(*table, &section, "label", path)?,
                icon: field(*table, &section, "icon", path)?,
                url: field(*table, &section, "url", path)?,
            })
        })
        .collect()
}

pub(super) fn widgets(item: &Item, path: &Path) -> Result<Vec<AndroidWidget>, CliError> {
    tables(item, "build.android.widgets", path)?
        .iter()
        .enumerate()
        .map(|(i, table)| {
            let section = format!("build.android.widgets[{i}]");
            check_allowed_keys(*table, &["id", "label", "empty", "url"], &section, path)?;
            Ok(AndroidWidget {
                id: field(*table, &section, "id", path)?,
                label: field(*table, &section, "label", path)?,
                empty: field(*table, &section, "empty", path)?,
                url: field(*table, &section, "url", path)?,
            })
        })
        .collect()
}

fn invalid(path: &Path, key: &str, reason: &str) -> CliError {
    CliError::new(format!("{}: `{key}` {reason}", path.display()))
}

fn valid_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    id.len() <= 48
        && bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn resource(value: &str, types: &[&str]) -> bool {
    let Some((kind, name)) = value.strip_prefix('@').and_then(|v| v.split_once('/')) else {
        return false;
    };
    types.contains(&kind)
        && !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && name.as_bytes()[0].is_ascii_lowercase()
}

fn route(value: &str, scheme: Option<&str>) -> bool {
    let Some((actual, rest)) = value.split_once("://") else {
        return false;
    };
    let mut scheme_bytes = actual.bytes();
    if !scheme_bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        || !scheme_bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        || Some(actual) != scheme
        || rest.is_empty()
        || rest.starts_with(['/', '?', '#'])
        || value
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
    {
        return false;
    }
    let bytes = value.as_bytes();
    bytes.iter().enumerate().all(|(i, b)| {
        *b != b'%'
            || (i + 2 < bytes.len()
                && bytes[i + 1].is_ascii_hexdigit()
                && bytes[i + 2].is_ascii_hexdigit())
    })
}

pub(super) fn validate(cfg: &HobelConfig, path: &Path) -> Result<(), CliError> {
    let cap = &cfg.app.capabilities;
    if cap.exact_alarms && !cap.alarms {
        return Err(invalid(
            path,
            "app.capabilities.exact_alarms",
            "requires app.capabilities.alarms",
        ));
    }
    if cap.full_screen_alarms && !cap.alarm_clock {
        return Err(invalid(
            path,
            "app.capabilities.full_screen_alarms",
            "requires app.capabilities.alarm_clock",
        ));
    }
    let scheme = cfg.app.schemes.first().map(String::as_str);
    for (kind, entries) in [
        (
            "shortcuts",
            cfg.build
                .android
                .shortcuts
                .iter()
                .map(|s| (&s.id, &s.label, &s.icon, &s.url))
                .collect::<Vec<_>>(),
        ),
        (
            "widgets",
            cfg.build
                .android
                .widgets
                .iter()
                .map(|w| (&w.id, &w.label, &w.empty, &w.url))
                .collect::<Vec<_>>(),
        ),
    ] {
        let mut ids = HashSet::new();
        for (i, (id, label, extra, url)) in entries.into_iter().enumerate() {
            let section = format!("build.android.{kind}[{i}]");
            if !valid_id(id) {
                return Err(invalid(
                    path,
                    &format!("{section}.id"),
                    "must match [a-z][a-z0-9_]{0,47}",
                ));
            }
            if !ids.insert(id) {
                return Err(invalid(
                    path,
                    &format!("{section}.id"),
                    "duplicates an earlier ID",
                ));
            }
            if !resource(label, &["string"]) {
                return Err(invalid(
                    path,
                    &format!("{section}.label"),
                    "must be an @string resource reference",
                ));
            }
            let (extra_name, types): (&str, &[&str]) = if kind == "shortcuts" {
                ("icon", &["drawable", "mipmap"])
            } else {
                ("empty", &["string"])
            };
            if !resource(extra, types) {
                return Err(invalid(
                    path,
                    &format!("{section}.{extra_name}"),
                    "must be a valid Android resource reference",
                ));
            }
            if !route(url, scheme) {
                return Err(invalid(
                    path,
                    &format!("{section}.url"),
                    "must be a valid route using the first app.schemes entry",
                ));
            }
        }
    }
    Ok(())
}
