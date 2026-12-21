//! Host-owned stateful widget storage living outside the JS VM so `Script::reload` preserves
//! typed text, IME state, open accordions/selects, slider drags, and ratings.

use std::cell::RefCell;
use std::rc::Rc;

use hobel::TextEdit;
use rustc_hash::FxHashMap;

/// Read/write bridge trait implemented by [`crate::PreviewState`] and by any downstream app
/// state that wants to host `hobel-preview`'s stateful widgets directly.
pub trait HasWidgetStore: 'static {
    fn widget_store(&self) -> &WidgetStore;
    fn widget_store_mut(&mut self) -> &mut WidgetStore;
}

/// Snapshot readable by `HostNode` builders during view construction without borrowing `&mut S`.
#[derive(Default)]
pub struct StoreSnapshot {
    edits: FxHashMap<String, TextEdit>,
    pending_edit_inits: FxHashMap<String, String>,
    open_keys: FxHashMap<String, bool>,
    sliders: FxHashMap<String, f32>,
    ratings: FxHashMap<String, f32>,
}

/// Shared handle handed to `HostNode` closures and `@hobel/preview` host functions.
#[derive(Clone, Default)]
pub struct StoreHandle {
    inner: Rc<RefCell<StoreSnapshot>>,
}

impl StoreHandle {
    /// Returns the live [`TextEdit`] snapshot for `key`, seeding `initial` if never seen before.
    pub fn text_edit_for_view(&self, key: &str, initial: Option<&str>) -> TextEdit {
        let mut snap = self.inner.borrow_mut();
        if let Some(existing) = snap.edits.get(key) {
            return existing.clone();
        }
        let seed = initial.unwrap_or("").to_owned();
        snap.pending_edit_inits.entry(key.to_owned()).or_insert_with(|| seed.clone());
        TextEdit::new(seed)
    }

    /// Reads the latest text string for `key` (returns empty string if unknown).
    pub fn text_value(&self, key: &str) -> String {
        let snap = self.inner.borrow();
        if let Some(edit) = snap.edits.get(key) {
            return edit.text.clone();
        }
        snap.pending_edit_inits.get(key).cloned().unwrap_or_default()
    }

    /// Returns whether a stateful disclosure/select `key` is currently open.
    pub fn is_open(&self, key: &str, default_open: bool) -> bool {
        self.inner
            .borrow()
            .open_keys
            .get(key)
            .copied()
            .unwrap_or(default_open)
    }

    /// Returns the stored slider value for `key` or `fallback`.
    pub fn slider_value(&self, key: &str, fallback: f32) -> f32 {
        self.inner
            .borrow()
            .sliders
            .get(key)
            .copied()
            .unwrap_or(fallback)
    }

    /// Returns the stored rating value for `key` or `fallback`.
    pub fn rating_value(&self, key: &str, fallback: f32) -> f32 {
        self.inner
            .borrow()
            .ratings
            .get(key)
            .copied()
            .unwrap_or(fallback)
    }

    /// Records a programmatic text update requested from JS (`preview.setFieldValue`).
    pub fn queue_text_set(&self, key: String, value: String) {
        let mut snap = self.inner.borrow_mut();
        snap.edits.insert(key.clone(), TextEdit::new(value.clone()));
        snap.pending_edit_inits.insert(key, value);
    }
}

/// Owned widget state held directly on `S` so `El::on_edit(|s| s.widget_store_mut().edit_mut(k))`
/// yields `&mut TextEdit` with zero `unsafe`.
pub struct WidgetStore {
    edits: FxHashMap<String, TextEdit>,
    open_keys: FxHashMap<String, bool>,
    sliders: FxHashMap<String, f32>,
    ratings: FxHashMap<String, f32>,
    handle: StoreHandle,
    generation: u64,
}

impl Default for WidgetStore {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetStore {
    pub fn new() -> Self {
        Self {
            edits: FxHashMap::default(),
            open_keys: FxHashMap::default(),
            sliders: FxHashMap::default(),
            ratings: FxHashMap::default(),
            handle: StoreHandle::default(),
            generation: 0,
        }
    }

    /// Returns a cloneable read handle for `HostNode` builders.
    pub fn handle(&self) -> StoreHandle {
        self.handle.clone()
    }

    /// Monotonic generation counter bumped on every stateful widget mutation.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Synchronizes any pending initializations from the view pass and updates the read snapshot.
    pub fn sync_snapshot(&mut self) {
        let mut snap = self.handle.inner.borrow_mut();
        for (k, initial) in snap.pending_edit_inits.drain() {
            self.edits
                .entry(k)
                .or_insert_with(|| TextEdit::new(initial));
        }
        // Pull back any programmatic sets from JS (`setFieldValue`) that touched `snap.edits`.
        for (k, edit) in &self.edits {
            snap.edits.insert(k.clone(), edit.clone());
        }
        snap.open_keys.clone_from(&self.open_keys);
        snap.sliders.clone_from(&self.sliders);
        snap.ratings.clone_from(&self.ratings);
    }

    /// Mutable access to the real [`TextEdit`] for `key`, creating it from any seeded initial text.
    pub fn edit_mut(&mut self, key: &str) -> &mut TextEdit {
        self.generation = self.generation.wrapping_add(1);
        let seeded = self.handle.inner.borrow_mut().pending_edit_inits.remove(key);
        let edit = self
            .edits
            .entry(key.to_owned())
            .or_insert_with(|| TextEdit::new(seeded.unwrap_or_default()));
        edit
    }

    /// Updates the read snapshot for `key` immediately after an edit or change callback.
    pub fn publish_edit(&mut self, key: &str) -> String {
        let value = self
            .edits
            .get(key)
            .map(|e| e.text.clone())
            .unwrap_or_default();
        if let Some(edit) = self.edits.get(key) {
            self.handle
                .inner
                .borrow_mut()
                .edits
                .insert(key.to_owned(), edit.clone());
        }
        self.generation = self.generation.wrapping_add(1);
        value
    }

    /// Programmatically sets a field's text value (keeps caret at end).
    pub fn set_text(&mut self, key: &str, value: impl Into<String>) {
        let edit = TextEdit::new(value.into());
        self.edits.insert(key.to_owned(), edit.clone());
        self.handle
            .inner
            .borrow_mut()
            .edits
            .insert(key.to_owned(), edit);
        self.generation = self.generation.wrapping_add(1);
    }

    /// Returns the current text of field `key`.
    pub fn text(&self, key: &str) -> &str {
        self.edits.get(key).map_or("", |e| e.text.as_str())
    }

    /// Toggles open/closed state for an accordion, select dropdown, or dialog key.
    pub fn toggle_open(&mut self, key: &str, default_open: bool) -> bool {
        let next = !self
            .open_keys
            .get(key)
            .copied()
            .unwrap_or(default_open);
        self.set_open(key, next);
        next
    }

    /// Sets open/closed state for `key`.
    pub fn set_open(&mut self, key: &str, open: bool) {
        self.open_keys.insert(key.to_owned(), open);
        self.handle
            .inner
            .borrow_mut()
            .open_keys
            .insert(key.to_owned(), open);
        self.generation = self.generation.wrapping_add(1);
    }

    /// Sets the stored slider value for `key`.
    pub fn set_slider(&mut self, key: &str, value: f32) {
        self.sliders.insert(key.to_owned(), value);
        self.handle
            .inner
            .borrow_mut()
            .sliders
            .insert(key.to_owned(), value);
        self.generation = self.generation.wrapping_add(1);
    }

    /// Sets the stored rating value for `key`.
    pub fn set_rating(&mut self, key: &str, value: f32) {
        self.ratings.insert(key.to_owned(), value);
        self.handle
            .inner
            .borrow_mut()
            .ratings
            .insert(key.to_owned(), value);
        self.generation = self.generation.wrapping_add(1);
    }
}
