//! Explicit state machine for [`FilePicker`](super::FilePicker).

use std::cmp::Ordering;

use hobel::machine::{Attempt, Effects, Seq};
use hobel::{Key, KeyEvent, TextEdit};

use super::{
    FilePickerConfig, FileSortKey, FsEntry, PickMode, Place, expand_tilde, normalize_path,
    parent_path,
};
use crate::{SortDir, natural_cmp};

/// Focus key for the editable path bar input.
pub const PATH_INPUT_KEY: &str = "fp-path-input";
/// Focus key for the directory filter input.
pub const FILTER_INPUT_KEY: &str = "fp-filter-input";
/// Focus key for the inline new-folder name input.
pub const NEW_FOLDER_INPUT_KEY: &str = "fp-new-folder-input";
/// Focus key for the directory listing container.
pub const LIST_KEY: &str = "fp-list";

/// Directory loading phase.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ListingState {
    #[default]
    Idle,
    Loading { attempt: Attempt, path: String },
    Loaded { path: String, entries: Vec<FsEntry> },
    Error { path: String, message: String },
}

/// Live path-autocomplete suggestion state while editing the path bar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PathSuggest {
    #[default]
    Closed,
    Searching { attempt: Attempt, query: String },
    Shown { items: Vec<String>, active: Option<usize> },
}

/// Path bar display or raw-text editing mode.
#[derive(Clone, Debug, Default)]
pub enum PathBarMode {
    #[default]
    Breadcrumbs,
    Editing { input: Box<TextEdit>, suggest: PathSuggest },
}

/// Inline "New folder" creation bar state.
#[derive(Clone, Debug, Default)]
pub enum NewFolderState {
    #[default]
    Closed,
    Editing { input: Box<TextEdit>, error: Option<String> },
    Creating { attempt: Attempt, name: String },
}

/// Input events accepted by [`FilePickerState::step`].
#[derive(Clone, Debug)]
pub enum FilePickerEvent {
    Open { initial_path: String, home: Option<String>, places: Vec<Place> },
    Navigate(String),
    GoBack,
    GoForward,
    GoParent,
    GoHome,
    Refresh,
    DirLoaded { attempt: Attempt, path: String, entries: Vec<FsEntry> },
    DirFailed { attempt: Attempt, path: String, message: String },
    StartPathEdit,
    CommitPathEdit,
    CancelPathEdit,
    PathInputChanged,
    SuggestionsLoaded { attempt: Attempt, items: Vec<String> },
    PickSuggestion(String),
    CopyText(String),
    FilterChanged,
    ClearFilter,
    ToggleHidden,
    SetSort(FileSortKey),
    SelectIndex { index: usize, toggle: bool, range: bool },
    ActivateIndex(usize),
    OpenNewFolder,
    CancelNewFolder,
    SubmitNewFolder,
    DirCreated { attempt: Attempt, path: String },
    DirCreateFailed { attempt: Attempt, message: String },
    Confirm,
    Cancel,
    Key(KeyEvent),
}

/// Side effects returned by [`FilePickerState::step`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilePickerEffect {
    ListDir { attempt: Attempt, path: String },
    SearchPath { attempt: Attempt, query: String },
    CreateDir { attempt: Attempt, parent: String, name: String },
    Picked(Vec<String>),
    Cancelled,
    Focus(&'static str),
    CopyText(String),
}

/// State owned by the app for one [`FilePicker`](super::FilePicker) instance.
#[derive(Clone, Debug)]
pub struct FilePickerState {
    pub config: FilePickerConfig,
    pub path: String,
    pub home: Option<String>,
    pub places: Vec<Place>,
    pub back_stack: Vec<String>,
    pub forward_stack: Vec<String>,
    pub listing: ListingState,
    pub path_bar: PathBarMode,
    pub filter: TextEdit,
    pub show_hidden: bool,
    pub sort_key: FileSortKey,
    pub sort_dir: SortDir,
    pub dirs_first: bool,
    pub selected: Vec<String>,
    pub cursor: Option<usize>,
    pub new_folder: NewFolderState,
    seq: Seq,
    selection_anchor: Option<usize>,
    fallback_edit: TextEdit,
}

impl Default for FilePickerState {
    fn default() -> Self {
        Self::new(FilePickerConfig::default())
    }
}

impl FilePickerState {
    /// Creates a new idle picker state with `config`.
    #[must_use]
    pub fn new(config: FilePickerConfig) -> Self {
        let show_hidden = config.show_hidden;
        Self {
            config,
            path: String::new(),
            home: None,
            places: Vec::new(),
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            listing: ListingState::Idle,
            path_bar: PathBarMode::Breadcrumbs,
            filter: TextEdit::default(),
            show_hidden,
            sort_key: FileSortKey::Name,
            sort_dir: SortDir::Ascending,
            dirs_first: true,
            selected: Vec::new(),
            cursor: None,
            new_folder: NewFolderState::Closed,
            seq: Seq::default(),
            selection_anchor: None,
            fallback_edit: TextEdit::default(),
        }
    }

    /// Mutable access to the path bar's [`TextEdit`] for wiring [`crate::TextInput::on_edit`].
    pub fn path_input_mut(&mut self) -> &mut TextEdit {
        match &mut self.path_bar {
            PathBarMode::Editing { input, .. } => input,
            PathBarMode::Breadcrumbs => &mut self.fallback_edit,
        }
    }

    /// Mutable access to the new-folder bar's [`TextEdit`] for wiring [`crate::TextInput::on_edit`].
    pub fn new_folder_input_mut(&mut self) -> &mut TextEdit {
        match &mut self.new_folder {
            NewFolderState::Editing { input, .. } => input,
            NewFolderState::Closed | NewFolderState::Creating { .. } => &mut self.fallback_edit,
        }
    }

    /// Whether the path bar is currently in raw text-editing mode.
    #[must_use]
    pub const fn is_editing_path(&self) -> bool {
        matches!(self.path_bar, PathBarMode::Editing { .. })
    }

    /// Whether the inline new-folder bar is currently open.
    #[must_use]
    pub const fn is_creating_folder(&self) -> bool {
        !matches!(self.new_folder, NewFolderState::Closed)
    }

    /// Whether there is a previous directory in the Back history.
    #[must_use]
    pub fn can_go_back(&self) -> bool {
        !self.back_stack.is_empty()
    }

    /// Whether there is a next directory in the Forward history.
    #[must_use]
    pub fn can_go_forward(&self) -> bool {
        !self.forward_stack.is_empty()
    }

    /// Whether the current directory has a parent directory.
    #[must_use]
    pub fn can_go_parent(&self) -> bool {
        parent_path(&self.path).is_some()
    }

    /// Returns the filtered and sorted entries visible in the current listing.
    #[must_use]
    pub fn visible_entries(&self) -> Vec<&FsEntry> {
        let ListingState::Loaded { entries, .. } = &self.listing else {
            return Vec::new();
        };
        let query = self.filter.text.trim().to_ascii_lowercase();
        let mut out: Vec<&FsEntry> = entries
            .iter()
            .filter(|e| self.show_hidden || !e.hidden)
            .filter(|e| query.is_empty() || e.name.to_ascii_lowercase().contains(&query))
            .filter(|e| self.matches_extension_filter(e))
            .collect();

        out.sort_by(|a, b| self.compare_entries(a, b));
        out
    }

    /// Paths that would be confirmed right now.
    #[must_use]
    pub fn confirm_targets(&self) -> Vec<String> {
        match self.config.mode {
            PickMode::Folder => {
                if !self.selected.is_empty() {
                    self.selected.clone()
                } else if matches!(self.listing, ListingState::Loaded { .. }) && !self.path.is_empty()
                {
                    vec![self.path.clone()]
                } else {
                    Vec::new()
                }
            }
            PickMode::File => self.selected.iter().take(1).cloned().collect(),
            PickMode::Files => self.selected.clone(),
        }
    }

    /// Whether the primary confirm action is enabled.
    #[must_use]
    pub fn can_confirm(&self) -> bool {
        !self.confirm_targets().is_empty()
    }

    /// Advances the state machine by one event and returns the resulting effects.
    pub fn step(&mut self, event: FilePickerEvent) -> Effects<FilePickerEffect> {
        match event {
            FilePickerEvent::Open { initial_path, home, places } => {
                self.home = home.map(|h| normalize_path(&h)).filter(|h| !h.is_empty());
                self.places = places;
                self.back_stack.clear();
                self.forward_stack.clear();
                self.filter.clear();
                self.selected.clear();
                self.cursor = None;
                self.selection_anchor = None;
                self.path_bar = PathBarMode::Breadcrumbs;
                self.new_folder = NewFolderState::Closed;
                let target = expand_tilde(&initial_path, self.home.as_deref());
                self.begin_load(target)
            }
            FilePickerEvent::Navigate(raw) => {
                let target = expand_tilde(&raw, self.home.as_deref());
                if target.is_empty() {
                    return Effects::none();
                }
                self.navigate_push(target)
            }
            FilePickerEvent::GoBack => {
                let Some(prev) = self.back_stack.pop() else {
                    return Effects::none();
                };
                if !self.path.is_empty() {
                    self.forward_stack.push(self.path.clone());
                }
                self.begin_load(prev)
            }
            FilePickerEvent::GoForward => {
                let Some(next) = self.forward_stack.pop() else {
                    return Effects::none();
                };
                if !self.path.is_empty() {
                    self.back_stack.push(self.path.clone());
                }
                self.begin_load(next)
            }
            FilePickerEvent::GoParent => {
                let Some(parent) = parent_path(&self.path) else {
                    return Effects::none();
                };
                self.navigate_push(parent)
            }
            FilePickerEvent::GoHome => {
                let Some(home) = self.home.clone() else {
                    return Effects::none();
                };
                self.navigate_push(home)
            }
            FilePickerEvent::Refresh => {
                if self.path.is_empty() {
                    return Effects::none();
                }
                let path = self.path.clone();
                self.begin_load(path)
            }
            FilePickerEvent::DirLoaded { attempt, path, entries } => {
                let ListingState::Loading { attempt: expected, .. } = self.listing else {
                    return Effects::none();
                };
                if attempt != expected {
                    return Effects::none();
                }
                let norm = normalize_path(&path);
                self.path = norm.clone();
                self.listing = ListingState::Loaded { path: norm, entries };
                self.selected.clear();
                self.cursor = None;
                self.selection_anchor = None;
                Effects::none()
            }
            FilePickerEvent::DirFailed { attempt, path, message } => {
                let ListingState::Loading { attempt: expected, .. } = self.listing else {
                    return Effects::none();
                };
                if attempt != expected {
                    return Effects::none();
                }
                self.listing = ListingState::Error { path: normalize_path(&path), message };
                Effects::none()
            }
            FilePickerEvent::StartPathEdit => {
                let mut input = TextEdit::new(self.path.clone());
                let len = input.text.len();
                input.set_selection(0, len);
                self.path_bar = PathBarMode::Editing { input: Box::new(input), suggest: PathSuggest::Closed };
                Effects::one(FilePickerEffect::Focus(PATH_INPUT_KEY))
            }
            FilePickerEvent::CancelPathEdit => {
                self.path_bar = PathBarMode::Breadcrumbs;
                Effects::one(FilePickerEffect::Focus(LIST_KEY))
            }
            FilePickerEvent::PathInputChanged => self.handle_path_input_changed(),
            FilePickerEvent::SuggestionsLoaded { attempt, items } => {
                let PathBarMode::Editing { suggest, .. } = &mut self.path_bar else {
                    return Effects::none();
                };
                let PathSuggest::Searching { attempt: expected, .. } = *suggest else {
                    return Effects::none();
                };
                if attempt != expected {
                    return Effects::none();
                }
                *suggest = if items.is_empty() {
                    PathSuggest::Closed
                } else {
                    PathSuggest::Shown { items, active: None }
                };
                Effects::none()
            }
            FilePickerEvent::PickSuggestion(path) => {
                let target = expand_tilde(&path, self.home.as_deref());
                self.path_bar = PathBarMode::Breadcrumbs;
                if target.is_empty() { Effects::none() } else { self.navigate_push(target) }
            }
            FilePickerEvent::CommitPathEdit => self.handle_commit_path_edit(),
            FilePickerEvent::FilterChanged => {
                self.clamp_cursor();
                Effects::none()
            }
            FilePickerEvent::ClearFilter => {
                self.filter.clear();
                self.clamp_cursor();
                Effects::none()
            }
            FilePickerEvent::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                self.clamp_cursor();
                Effects::none()
            }
            FilePickerEvent::SetSort(key) => {
                if self.sort_key == key {
                    self.sort_dir = self.sort_dir.flip();
                } else {
                    self.sort_key = key;
                    self.sort_dir = SortDir::Ascending;
                }
                Effects::none()
            }
            FilePickerEvent::SelectIndex { index, toggle, range } => {
                self.select_index(index, toggle, range);
                Effects::none()
            }
            FilePickerEvent::ActivateIndex(index) => self.activate_index(index),
            FilePickerEvent::OpenNewFolder => {
                if !self.config.allow_create_dir {
                    return Effects::none();
                }
                self.new_folder =
                    NewFolderState::Editing { input: Box::new(TextEdit::default()), error: None };
                Effects::one(FilePickerEffect::Focus(NEW_FOLDER_INPUT_KEY))
            }
            FilePickerEvent::CancelNewFolder => {
                self.new_folder = NewFolderState::Closed;
                Effects::one(FilePickerEffect::Focus(LIST_KEY))
            }
            FilePickerEvent::SubmitNewFolder => self.handle_submit_new_folder(),
            FilePickerEvent::DirCreated { attempt, path } => {
                let NewFolderState::Creating { attempt: expected, .. } = self.new_folder else {
                    return Effects::none();
                };
                if attempt != expected {
                    return Effects::none();
                }
                self.new_folder = NewFolderState::Closed;
                let target = normalize_path(&path);
                self.navigate_push(target)
            }
            FilePickerEvent::DirCreateFailed { attempt, message } => {
                let NewFolderState::Creating { attempt: expected, name } = &self.new_folder
                else {
                    return Effects::none();
                };
                if attempt != *expected {
                    return Effects::none();
                }
                let name = name.clone();
                self.new_folder =
                    NewFolderState::Editing { input: Box::new(TextEdit::new(name)), error: Some(message) };
                Effects::one(FilePickerEffect::Focus(NEW_FOLDER_INPUT_KEY))
            }
            FilePickerEvent::Confirm => {
                let targets = self.confirm_targets();
                if targets.is_empty() {
                    Effects::none()
                } else {
                    Effects::one(FilePickerEffect::Picked(targets))
                }
            }
            FilePickerEvent::Cancel => Effects::one(FilePickerEffect::Cancelled),
            FilePickerEvent::CopyText(text) => Effects::one(FilePickerEffect::CopyText(text)),
            FilePickerEvent::Key(ev) => self.handle_key(ev),
        }
    }

    fn navigate_push(&mut self, target: String) -> Effects<FilePickerEffect> {
        if target != self.path && !self.path.is_empty() {
            self.back_stack.push(self.path.clone());
            self.forward_stack.clear();
        }
        self.begin_load(target)
    }

    fn begin_load(&mut self, target: String) -> Effects<FilePickerEffect> {
        self.path = target.clone();
        self.selected.clear();
        self.cursor = None;
        self.selection_anchor = None;
        self.filter.clear();
        self.path_bar = PathBarMode::Breadcrumbs;
        self.new_folder = NewFolderState::Closed;
        let attempt = self.seq.next();
        self.listing = ListingState::Loading { attempt, path: target.clone() };
        Effects::one(FilePickerEffect::ListDir { attempt, path: target })
    }

    fn handle_path_input_changed(&mut self) -> Effects<FilePickerEffect> {
        let PathBarMode::Editing { input, suggest } = &mut self.path_bar else {
            return Effects::none();
        };
        if !self.config.allow_path_suggestions {
            *suggest = PathSuggest::Closed;
            return Effects::none();
        }
        let query = input.text.trim().to_owned();
        if query.is_empty() {
            *suggest = PathSuggest::Closed;
            return Effects::none();
        }
        let attempt = self.seq.next();
        *suggest = PathSuggest::Searching { attempt, query: query.clone() };
        Effects::one(FilePickerEffect::SearchPath { attempt, query })
    }

    fn handle_commit_path_edit(&mut self) -> Effects<FilePickerEffect> {
        let picked = match &self.path_bar {
            PathBarMode::Editing { input, suggest } => {
                if let PathSuggest::Shown { items, active: Some(idx) } = suggest
                    && let Some(item) = items.get(*idx)
                {
                    item.clone()
                } else {
                    input.text.trim().to_owned()
                }
            }
            PathBarMode::Breadcrumbs => return Effects::none(),
        };
        self.path_bar = PathBarMode::Breadcrumbs;
        if picked.is_empty() {
            Effects::one(FilePickerEffect::Focus(LIST_KEY))
        } else {
            let target = expand_tilde(&picked, self.home.as_deref());
            self.navigate_push(target)
        }
    }

    fn handle_submit_new_folder(&mut self) -> Effects<FilePickerEffect> {
        let NewFolderState::Editing { input, error } = &mut self.new_folder else {
            return Effects::none();
        };
        let name = input.text.trim().to_owned();
        if name.is_empty() {
            *error = Some("Folder name cannot be empty.".to_owned());
            return Effects::none();
        }
        if name == "." || name == ".." || name.contains('/') || name.contains('\\') {
            *error = Some("Folder name cannot contain slashes or be '.' or '..'.".to_owned());
            return Effects::none();
        }
        let attempt = self.seq.next();
        let parent = self.path.clone();
        self.new_folder = NewFolderState::Creating { attempt, name: name.clone() };
        Effects::one(FilePickerEffect::CreateDir { attempt, parent, name })
    }

    fn select_index(&mut self, index: usize, toggle: bool, range: bool) {
        let entries: Vec<(String, bool)> =
            self.visible_entries().into_iter().map(|e| (e.path.clone(), e.is_dir())).collect();
        let Some((path, is_dir)) = entries.get(index).cloned() else {
            return;
        };
        self.cursor = Some(index);
        match self.config.mode {
            PickMode::Folder => {
                if is_dir {
                    self.selected = vec![path];
                    self.selection_anchor = Some(index);
                } else {
                    self.selected.clear();
                    self.selection_anchor = None;
                }
            }
            PickMode::File => {
                if is_dir {
                    self.selected.clear();
                    self.selection_anchor = None;
                } else {
                    self.selected = vec![path];
                    self.selection_anchor = Some(index);
                }
            }
            PickMode::Files => {
                if is_dir {
                    return;
                }
                if range && let Some(anchor) = self.selection_anchor {
                    let lo = anchor.min(index);
                    let hi = anchor.max(index);
                    self.selected = entries[lo..=hi]
                        .iter()
                        .filter(|(_, d)| !*d)
                        .map(|(p, _)| p.clone())
                        .collect();
                } else if toggle {
                    if let Some(pos) = self.selected.iter().position(|p| p == &path) {
                        self.selected.remove(pos);
                    } else {
                        self.selected.push(path);
                    }
                    self.selection_anchor = Some(index);
                } else {
                    self.selected = vec![path];
                    self.selection_anchor = Some(index);
                }
            }
        }
    }

    fn activate_index(&mut self, index: usize) -> Effects<FilePickerEffect> {
        let entry = self.visible_entries().get(index).map(|e| (e.path.clone(), e.is_dir()));
        let Some((path, is_dir)) = entry else {
            return Effects::none();
        };
        if is_dir {
            self.navigate_push(path)
        } else if matches!(self.config.mode, PickMode::File | PickMode::Files) {
            self.cursor = Some(index);
            if !self.selected.contains(&path) {
                self.selected = vec![path.clone()];
            }
            Effects::one(FilePickerEffect::Picked(vec![path]))
        } else {
            Effects::none()
        }
    }

    fn handle_key(&mut self, ev: KeyEvent) -> Effects<FilePickerEffect> {
        if ev.is_command('l') {
            return self.step(FilePickerEvent::StartPathEdit);
        }
        if ev.mods.alt && !ev.mods.cmd && !ev.mods.ctrl {
            match ev.key {
                Key::Left => return self.step(FilePickerEvent::GoBack),
                Key::Right => return self.step(FilePickerEvent::GoForward),
                Key::Up => return self.step(FilePickerEvent::GoParent),
                _ => {}
            }
        }
        if matches!(ev.key, Key::Escape) {
            if self.is_creating_folder() {
                return self.step(FilePickerEvent::CancelNewFolder);
            }
            if self.is_editing_path() {
                return self.step(FilePickerEvent::CancelPathEdit);
            }
            if !self.filter.text.is_empty() {
                return self.step(FilePickerEvent::ClearFilter);
            }
            return self.step(FilePickerEvent::Cancel);
        }

        if let PathBarMode::Editing { suggest: PathSuggest::Shown { items, active }, .. } =
            &mut self.path_bar
        {
            match ev.key {
                Key::Down if !items.is_empty() => {
                    *active = Some(match *active {
                        None => 0,
                        Some(i) => (i + 1) % items.len(),
                    });
                    return Effects::none();
                }
                Key::Up if !items.is_empty() => {
                    *active = Some(match *active {
                        None | Some(0) => items.len() - 1,
                        Some(i) => i - 1,
                    });
                    return Effects::none();
                }
                Key::Enter => return self.step(FilePickerEvent::CommitPathEdit),
                _ => return Effects::none(),
            }
        }
        if self.is_editing_path() || self.is_creating_folder() {
            return Effects::none();
        }

        let count = self.visible_entries().len();
        match ev.key {
            Key::Down if count > 0 => {
                let next = self.cursor.map_or(0, |c| (c + 1).min(count - 1));
                self.select_index(next, false, ev.mods.shift);
                Effects::none()
            }
            Key::Up if count > 0 => {
                let prev = self.cursor.map_or(count - 1, |c| c.saturating_sub(1));
                self.select_index(prev, false, ev.mods.shift);
                Effects::none()
            }
            Key::Home if count > 0 => {
                self.select_index(0, false, ev.mods.shift);
                Effects::none()
            }
            Key::End if count > 0 => {
                self.select_index(count - 1, false, ev.mods.shift);
                Effects::none()
            }
            Key::PageDown if count > 0 => {
                let next = self.cursor.map_or(0, |c| (c + 10).min(count - 1));
                self.select_index(next, false, ev.mods.shift);
                Effects::none()
            }
            Key::PageUp if count > 0 => {
                let prev = self.cursor.map_or(0, |c| c.saturating_sub(10));
                self.select_index(prev, false, ev.mods.shift);
                Effects::none()
            }
            Key::Enter => {
                if let Some(idx) = self.cursor {
                    self.activate_index(idx)
                } else {
                    self.step(FilePickerEvent::Confirm)
                }
            }
            Key::Right => {
                if let Some(idx) = self.cursor
                    && self.visible_entries().get(idx).is_some_and(|e| e.is_dir())
                {
                    return self.activate_index(idx);
                }
                Effects::none()
            }
            Key::Left | Key::Backspace
                if !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.shift =>
            {
                self.step(FilePickerEvent::GoParent)
            }
            _ => Effects::none(),
        }
    }

    fn matches_extension_filter(&self, entry: &FsEntry) -> bool {
        if entry.is_dir() || self.config.filters.is_empty() {
            return true;
        }
        entry.extension().is_some_and(|ext| {
            self.config.filters.iter().any(|allowed| allowed.eq_ignore_ascii_case(ext))
        })
    }

    fn compare_entries(&self, a: &FsEntry, b: &FsEntry) -> Ordering {
        if self.dirs_first {
            match (a.is_dir(), b.is_dir()) {
                (true, false) => return Ordering::Less,
                (false, true) => return Ordering::Greater,
                _ => {}
            }
        }
        let primary = match self.sort_key {
            FileSortKey::Name => natural_cmp(&a.name, &b.name),
            FileSortKey::Size => a.size.unwrap_or(0).cmp(&b.size.unwrap_or(0)),
            FileSortKey::Modified => a.modified_secs.unwrap_or(0).cmp(&b.modified_secs.unwrap_or(0)),
        };
        let ordered = match self.sort_dir {
            SortDir::Ascending => primary,
            SortDir::Descending => primary.reverse(),
        };
        ordered.then_with(|| natural_cmp(&a.name, &b.name))
    }

    fn clamp_cursor(&mut self) {
        let len = self.visible_entries().len();
        self.cursor = self.cursor.filter(|&c| c < len);
    }
}
