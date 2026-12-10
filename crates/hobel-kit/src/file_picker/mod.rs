//! File and folder browser component for both remote and local filesystems.
//!
//! The core data model, state machine ([`FilePickerState`]), and view ([`FilePicker`]) contain
//! no `std::fs` or `PathBuf` dependencies so they compile cleanly on `wasm32` and can browse
//! remote servers over RPC/HTTP. On native targets, [`local`] provides ready-to-use local
//! filesystem helpers meant to run off the UI thread.

#[cfg(not(target_arch = "wasm32"))]
pub mod local;
mod state;
mod view;

#[cfg(test)]
mod tests;

pub use state::{
    FILTER_INPUT_KEY, FilePickerEffect, FilePickerEvent, FilePickerState, LIST_KEY, ListingState,
    NEW_FOLDER_INPUT_KEY, NewFolderState, PATH_INPUT_KEY, PathBarMode, PathSuggest,
};
pub use view::FilePicker;

/// What kind of filesystem selection the picker confirms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PickMode {
    /// Select a single folder (either a highlighted subfolder or the current directory).
    Folder,
    /// Select a single file.
    #[default]
    File,
    /// Select one or more files.
    Files,
}

/// The kind of a filesystem entry shown in a directory listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// A directory that can be navigated into.
    Dir,
    /// A regular file.
    File,
    /// A symbolic link.
    Symlink,
}

/// One item in a directory listing.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FsEntry {
    /// Display name (the final path segment).
    pub name: String,
    /// Full normalized path to this entry.
    pub path: String,
    /// Directory, file, or symlink.
    pub kind: EntryKind,
    /// File size in bytes, when known.
    pub size: Option<u64>,
    /// Last-modified timestamp as Unix epoch seconds, when known.
    pub modified_secs: Option<i64>,
    /// Whether this entry is hidden (e.g. a dotfile).
    pub hidden: bool,
    /// Optional short tag rendered as a pill badge (e.g. `"git"`).
    pub badge: Option<String>,
}

impl FsEntry {
    /// Returns `true` when this entry is a directory.
    #[must_use]
    pub const fn is_dir(&self) -> bool {
        matches!(self.kind, EntryKind::Dir)
    }

    /// Returns the lowercase file extension without a leading dot, if present.
    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        let dot = self.name.rfind('.')?;
        if dot == 0 || dot + 1 >= self.name.len() {
            return None;
        }
        Some(&self.name[dot + 1..])
    }
}

/// Icon role for a sidebar shortcut [`Place`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlaceIcon {
    Home,
    Root,
    Folder,
    Drive,
    Recent,
    Bookmark,
}

/// A quick-navigation shortcut shown in the Places sidebar or strip.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    /// Short display name (e.g. `"Home"`, `"Projects"`).
    pub label: String,
    /// Target directory path.
    pub path: String,
    /// Icon rendered beside the label.
    pub icon: PlaceIcon,
    /// Optional muted secondary line (e.g. host or drive label).
    pub subtitle: Option<String>,
}

impl Place {
    /// Creates a new shortcut place.
    #[must_use]
    pub fn new(label: impl Into<String>, path: impl Into<String>, icon: PlaceIcon) -> Self {
        Self { label: label.into(), path: path.into(), icon, subtitle: None }
    }

    /// Attaches a muted subtitle to this place.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }
}

/// Field by which directory entries are sorted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FileSortKey {
    #[default]
    Name,
    Size,
    Modified,
}

impl FileSortKey {
    /// Human-readable label for the sort control.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Size => "Size",
            Self::Modified => "Modified",
        }
    }

    /// Cycles to the next sort key.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Name => Self::Size,
            Self::Size => Self::Modified,
            Self::Modified => Self::Name,
        }
    }
}

/// Configuration for a [`FilePickerState`] instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePickerConfig {
    /// Selection mode (folder, single file, or multiple files).
    pub mode: PickMode,
    /// Dialog or panel title.
    pub title: String,
    /// Optional muted subtitle (e.g. `"Local computer"` or a remote hostname).
    pub subtitle: Option<String>,
    /// Override for the primary confirm button label.
    pub confirm_label: Option<String>,
    /// Override for the cancel button label.
    pub cancel_label: Option<String>,
    /// Allowed file extensions (without leading dot, case-insensitive). Empty means all files.
    pub filters: Vec<String>,
    /// Whether hidden files (dotfiles) are shown initially.
    pub show_hidden: bool,
    /// Whether the "New folder" toolbar action is available.
    pub allow_create_dir: bool,
    /// Whether typing in the path bar requests live path suggestions.
    pub allow_path_suggestions: bool,
}

impl Default for FilePickerConfig {
    fn default() -> Self {
        Self::file("Open file")
    }
}

impl FilePickerConfig {
    /// Creates a configuration for `mode` and `title`.
    #[must_use]
    pub fn new(mode: PickMode, title: impl Into<String>) -> Self {
        Self {
            mode,
            title: title.into(),
            subtitle: None,
            confirm_label: None,
            cancel_label: None,
            filters: Vec::new(),
            show_hidden: false,
            allow_create_dir: matches!(mode, PickMode::Folder),
            allow_path_suggestions: true,
        }
    }

    /// Convenience constructor for selecting a folder.
    #[must_use]
    pub fn folder(title: impl Into<String>) -> Self {
        Self::new(PickMode::Folder, title)
    }

    /// Convenience constructor for selecting a single file.
    #[must_use]
    pub fn file(title: impl Into<String>) -> Self {
        Self::new(PickMode::File, title)
    }

    /// Convenience constructor for selecting multiple files.
    #[must_use]
    pub fn files(title: impl Into<String>) -> Self {
        Self::new(PickMode::Files, title)
    }

    /// Sets the optional header subtitle.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Overrides the confirm button label.
    #[must_use]
    pub fn confirm_label(mut self, label: impl Into<String>) -> Self {
        self.confirm_label = Some(label.into());
        self
    }

    /// Overrides the cancel button label.
    #[must_use]
    pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_label = Some(label.into());
        self
    }

    /// Sets allowed file extensions (leading dots are stripped and normalized to lowercase).
    #[must_use]
    pub fn filters(mut self, extensions: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.filters = extensions
            .into_iter()
            .map(|e| e.into().trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        self
    }

    /// Sets whether hidden files are visible initially.
    #[must_use]
    pub const fn show_hidden(mut self, show: bool) -> Self {
        self.show_hidden = show;
        self
    }

    /// Enables or disables the inline "New folder" action.
    #[must_use]
    pub const fn allow_create_dir(mut self, allow: bool) -> Self {
        self.allow_create_dir = allow;
        self
    }

    /// Enables or disables live path autocomplete suggestions while editing the path bar.
    #[must_use]
    pub const fn allow_path_suggestions(mut self, allow: bool) -> Self {
        self.allow_path_suggestions = allow;
        self
    }
}

/// Returns the Windows drive prefix (e.g. `"C:"`) if `s` starts with an ASCII drive letter
/// followed by `:` and either end-of-string or a slash.
fn windows_drive_prefix(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    if bytes.len() >= 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes.len() == 2 || bytes[2] == b'/' || bytes[2] == b'\\')
    {
        Some(&s[..2])
    } else {
        None
    }
}

/// Normalizes a POSIX or Windows path string without touching the host filesystem.
///
/// Backslashes become `/`, duplicate slashes collapse, `.` and `..` segments are resolved, and
/// trailing slashes are removed except on roots (`/` or `C:/`).
#[must_use]
pub fn normalize_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let replaced = trimmed.replace('\\', "/");

    let (prefix, rest, is_abs) = if let Some(drive) = windows_drive_prefix(&replaced) {
        let rest = replaced[drive.len()..].trim_start_matches('/');
        (format!("{}/", drive.to_ascii_uppercase()), rest, true)
    } else if replaced.starts_with('/') {
        ("/".to_owned(), replaced.trim_start_matches('/'), true)
    } else {
        (String::new(), replaced.as_str(), false)
    };

    let mut stack: Vec<&str> = Vec::new();
    for seg in rest.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if let Some(last) = stack.last() {
                    if *last != ".." {
                        stack.pop();
                    } else if !is_abs {
                        stack.push("..");
                    }
                } else if !is_abs {
                    stack.push("..");
                }
            }
            s => stack.push(s),
        }
    }

    if is_abs {
        if stack.is_empty() { prefix } else { format!("{prefix}{}", stack.join("/")) }
    } else if stack.is_empty() {
        ".".to_owned()
    } else {
        stack.join("/")
    }
}

/// Expands a leading `~` or `~/` using `home` (when provided) and normalizes the result.
#[must_use]
pub fn expand_tilde(path: &str, home: Option<&str>) -> String {
    let trimmed = path.trim();
    if let Some(home_dir) = home.filter(|h| !h.trim().is_empty()) {
        if trimmed == "~" {
            return normalize_path(home_dir);
        }
        if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
            return join_path(home_dir, rest);
        }
    }
    normalize_path(trimmed)
}

/// Returns the parent directory of `path`, or `None` when `path` is empty or already a root.
#[must_use]
pub fn parent_path(path: &str) -> Option<String> {
    let norm = normalize_path(path);
    if norm.is_empty() || norm == "/" {
        return None;
    }
    if let Some(drive) = windows_drive_prefix(&norm) {
        if norm.len() <= drive.len() + 1 {
            return None;
        }
        let after = &norm[drive.len() + 1..];
        return match after.rfind('/') {
            Some(idx) => Some(format!("{drive}/{}", &after[..idx])),
            None => Some(format!("{drive}/")),
        };
    }
    if let Some(after) = norm.strip_prefix('/') {
        return match after.rfind('/') {
            Some(idx) => Some(format!("/{}", &after[..idx])),
            None => Some("/".to_owned()),
        };
    }
    norm.rfind('/').map(|idx| norm[..idx].to_owned())
}

/// Joins `child` onto `base` and normalizes the result.
///
/// If `child` is already absolute, it replaces `base`.
#[must_use]
pub fn join_path(base: &str, child: &str) -> String {
    let child_trim = child.trim();
    if child_trim.is_empty() {
        return normalize_path(base);
    }
    if child_trim.starts_with('/')
        || child_trim.starts_with('\\')
        || windows_drive_prefix(child_trim).is_some()
    {
        return normalize_path(child_trim);
    }
    let base_norm = normalize_path(base);
    if base_norm.is_empty() {
        return normalize_path(child_trim);
    }
    if base_norm.ends_with('/') {
        normalize_path(&format!("{base_norm}{child_trim}"))
    } else {
        normalize_path(&format!("{base_norm}/{child_trim}"))
    }
}

/// Splits `path` into clickable `(label, full_path)` breadcrumb segments.
///
/// When `home` is provided and `path` lies inside it, the home prefix collapses into a leading
/// `("~", home)` crumb.
#[must_use]
pub fn breadcrumbs(path: &str, home: Option<&str>) -> Vec<(String, String)> {
    let norm = normalize_path(path);
    if norm.is_empty() {
        return Vec::new();
    }

    let norm_home = home.map(normalize_path).filter(|h| !h.is_empty() && h != "/");
    if let Some(h) = &norm_home {
        if norm == *h {
            return vec![("~".to_owned(), h.clone())];
        }
        let prefix = if h.ends_with('/') { h.clone() } else { format!("{h}/") };
        if let Some(rest) = norm.strip_prefix(&prefix) {
            let mut out = vec![("~".to_owned(), h.clone())];
            let mut acc = h.clone();
            for seg in rest.split('/').filter(|s| !s.is_empty()) {
                acc = join_path(&acc, seg);
                out.push((seg.to_owned(), acc.clone()));
            }
            return out;
        }
    }

    let mut out = Vec::new();
    if let Some(drive) = windows_drive_prefix(&norm) {
        let root = format!("{drive}/");
        out.push((root.clone(), root.clone()));
        let mut acc = root;
        for seg in norm[drive.len() + 1..].split('/').filter(|s| !s.is_empty()) {
            acc = join_path(&acc, seg);
            out.push((seg.to_owned(), acc.clone()));
        }
    } else if let Some(rest) = norm.strip_prefix('/') {
        out.push(("/".to_owned(), "/".to_owned()));
        let mut acc = "/".to_owned();
        for seg in rest.split('/').filter(|s| !s.is_empty()) {
            acc = join_path(&acc, seg);
            out.push((seg.to_owned(), acc.clone()));
        }
    } else {
        let mut acc = String::new();
        for seg in norm.split('/').filter(|s| !s.is_empty()) {
            acc = if acc.is_empty() { seg.to_owned() } else { format!("{acc}/{seg}") };
            out.push((seg.to_owned(), acc.clone()));
        }
    }
    out
}

/// Formats `path` for display, collapsing a matching `home` prefix to `~`.
#[must_use]
pub fn display_path(path: &str, home: Option<&str>) -> String {
    let norm = normalize_path(path);
    if let Some(h) = home.map(normalize_path).filter(|h| !h.is_empty() && h != "/") {
        if norm == h {
            return "~".to_owned();
        }
        let prefix = if h.ends_with('/') { h } else { format!("{h}/") };
        if let Some(rest) = norm.strip_prefix(&prefix) {
            return format!("~/{rest}");
        }
    }
    norm
}

/// Formats a byte count into a compact human-readable string (e.g. `"512 B"`, `"1.5 KB"`, `"24 MB"`).
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}
