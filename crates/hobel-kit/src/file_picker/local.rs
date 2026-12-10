//! Native local-filesystem helpers for [`FilePicker`](super::FilePicker).
//!
//! These functions perform blocking `std::fs` calls and are meant to be executed on a worker
//! thread, never on the UI thread inside a frame or event handler.

use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use super::{
    EntryKind, FsEntry, Place, PlaceIcon, expand_tilde, join_path, normalize_path,
};

/// Reads the entries of a local directory at `path`.
///
/// Marks dotfiles as hidden, tags child directories containing a `.git` entry with
/// `badge: Some("git".into())`, and captures file sizes and modification times.
pub fn list_local_dir(path: &str) -> Result<Vec<FsEntry>, String> {
    let norm_dir = normalize_path(path);
    let read_dir = fs::read_dir(&norm_dir)
        .map_err(|err| format!("Could not read \"{norm_dir}\": {err}"))?;

    let mut entries = Vec::new();
    for item in read_dir {
        let Ok(entry) = item else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.is_empty() {
            continue;
        }
        let full = join_path(&norm_dir, &name);
        let symlink_meta = fs::symlink_metadata(entry.path()).ok();
        let target_meta = fs::metadata(entry.path()).ok();

        let is_symlink = symlink_meta.as_ref().is_some_and(|m| m.file_type().is_symlink());
        let kind = if target_meta.as_ref().is_some_and(|m| m.is_dir()) {
            EntryKind::Dir
        } else if is_symlink {
            EntryKind::Symlink
        } else {
            EntryKind::File
        };

        let meta = target_meta.or(symlink_meta);
        let size = (kind != EntryKind::Dir).then(|| meta.as_ref().map(|m| m.len())).flatten();
        let modified_secs = meta.as_ref().and_then(|m| {
            m.modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
        });
        let hidden = name.starts_with('.');
        let badge = (kind == EntryKind::Dir && entry.path().join(".git").exists())
            .then(|| "git".to_owned());

        entries.push(FsEntry { name, path: full, kind, size, modified_secs, hidden, badge });
    }
    Ok(entries)
}

/// Lists local filesystem paths matching the prefix `query` for path-bar autocomplete.
pub fn search_local_paths(
    query: &str,
    home: Option<&str>,
    dirs_only: bool,
    limit: usize,
) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let replaced = trimmed.replace('\\', "/");
    let ends_with_sep = replaced.ends_with('/');
    let expanded = expand_tilde(&replaced, home);
    if expanded.is_empty() {
        return Vec::new();
    }

    let (dir_to_scan, prefix) = if ends_with_sep || (Path::new(&expanded).is_dir() && replaced == "~") {
        (expanded, String::new())
    } else {
        match expanded.rfind('/') {
            Some(0) => ("/".to_owned(), expanded[1..].to_ascii_lowercase()),
            Some(idx) => {
                let base = &expanded[..idx];
                let dir = if base.len() == 2 && base.ends_with(':') {
                    format!("{base}/")
                } else {
                    base.to_owned()
                };
                (dir, expanded[idx + 1..].to_ascii_lowercase())
            }
            None => return Vec::new(),
        }
    };

    let Ok(read_dir) = fs::read_dir(&dir_to_scan) else {
        return Vec::new();
    };
    let mut matches = Vec::new();
    for item in read_dir.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        if name.is_empty() {
            continue;
        }
        if !prefix.starts_with('.') && name.starts_with('.') {
            continue;
        }
        if !name.to_ascii_lowercase().starts_with(&prefix) {
            continue;
        }
        let is_dir = fs::metadata(item.path()).is_ok_and(|m| m.is_dir());
        if dirs_only && !is_dir {
            continue;
        }
        matches.push(join_path(&dir_to_scan, &name));
    }
    matches.sort_by(|a, b| crate::natural_cmp(a, b));
    matches.truncate(limit);
    matches
}

/// Validates `name` and creates a new directory inside `parent`, returning its normalized path.
pub fn create_local_dir(parent: &str, name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Folder name cannot be empty.".to_owned());
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains('/') || trimmed.contains('\\') {
        return Err("Folder name cannot contain path separators or be '.' or '..'.".to_owned());
    }
    let full = join_path(parent, trimmed);
    fs::create_dir(&full).map_err(|err| format!("Could not create \"{full}\": {err}"))?;
    Ok(full)
}

/// Returns the current user's normalized home directory from environment variables, if set.
#[must_use]
pub fn local_home_dir() -> Option<String> {
    hobel::env::var("HOME")
        .or_else(|| hobel::env::var("USERPROFILE"))
        .map(|h| normalize_path(&h))
        .filter(|h| !h.is_empty())
}

/// Builds a default set of local Places (Home, Root, and existing common folders).
#[must_use]
pub fn local_places() -> Vec<Place> {
    let mut places = Vec::new();
    let home = local_home_dir();
    if let Some(h) = &home {
        places.push(Place::new("Home", h.clone(), PlaceIcon::Home));
        for folder in ["Desktop", "Documents", "Downloads", "Projects"] {
            let candidate = join_path(h, folder);
            if Path::new(&candidate).is_dir() {
                places.push(Place::new(folder, candidate, PlaceIcon::Folder));
            }
        }
    }
    #[cfg(windows)]
    {
        places.push(Place::new("C:/", "C:/", PlaceIcon::Drive));
    }
    #[cfg(not(windows))]
    {
        places.push(Place::new("Root", "/", PlaceIcon::Root));
    }
    places
}
