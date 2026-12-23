//! Host-owned stateful widget storage living outside the JS VM so `Script::reload` preserves
//! typed text, IME state, open accordions/selects, slider drags, and ratings.

use std::cell::RefCell;
use std::rc::Rc;

use hobel::TextEdit;
use rustc_hash::FxHashMap;

#[derive(Default)]
struct StoreState {
    edits: FxHashMap<String, Rc<RefCell<TextEdit>>>,
    open_keys: FxHashMap<String, bool>,
    sliders: FxHashMap<String, f32>,
    ratings: FxHashMap<String, f32>,
}

/// One preview surface's stateful widget values, keyed by each widget's `key` prop.
///
/// A cheap handle: clones share the same values. Text fields keep their [`TextEdit`] in a shared
/// cell the runtime edits directly (`El::on_edit_shared`), so typing, IME composition and undo
/// history work without the host app's state and survive script reloads.
#[derive(Clone, Default)]
pub struct WidgetStore {
    inner: Rc<RefCell<StoreState>>,
}

impl WidgetStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// The shared [`TextEdit`] of field `key`, created from `initial` the first time it's seen.
    pub fn edit_cell(&self, key: &str, initial: Option<&str>) -> Rc<RefCell<TextEdit>> {
        let mut state = self.inner.borrow_mut();
        if let Some(cell) = state.edits.get(key) {
            return Rc::clone(cell);
        }
        let cell = Rc::new(RefCell::new(TextEdit::new(initial.unwrap_or_default())));
        state.edits.insert(key.to_owned(), Rc::clone(&cell));
        cell
    }

    /// The current text of field `key` (empty when the field was never shown or set).
    pub fn text(&self, key: &str) -> String {
        self.inner
            .borrow()
            .edits
            .get(key)
            .map(|cell| cell.borrow().text.clone())
            .unwrap_or_default()
    }

    /// Replaces field `key`'s text, caret at the end (its undo history starts over).
    pub fn set_text(&self, key: &str, value: impl Into<String>) {
        let value = value.into();
        let cell = self.edit_cell(key, None);
        let mut edit = cell.borrow_mut();
        if edit.text != value {
            edit.replace_text(value);
        }
    }

    /// Whether disclosure or select `key` is open, `default_open` when never toggled.
    pub fn is_open(&self, key: &str, default_open: bool) -> bool {
        self.inner
            .borrow()
            .open_keys
            .get(key)
            .copied()
            .unwrap_or(default_open)
    }

    /// Flips disclosure or select `key` and returns the new state.
    pub fn toggle_open(&self, key: &str, default_open: bool) -> bool {
        let next = !self.is_open(key, default_open);
        self.set_open(key, next);
        next
    }

    /// Opens or closes disclosure or select `key`.
    pub fn set_open(&self, key: &str, open: bool) {
        self.inner
            .borrow_mut()
            .open_keys
            .insert(key.to_owned(), open);
    }

    /// Slider `key`'s value, `fallback` when never moved.
    pub fn slider_value(&self, key: &str, fallback: f32) -> f32 {
        self.inner
            .borrow()
            .sliders
            .get(key)
            .copied()
            .unwrap_or(fallback)
    }

    /// Stores slider `key`'s value.
    pub fn set_slider(&self, key: &str, value: f32) {
        self.inner
            .borrow_mut()
            .sliders
            .insert(key.to_owned(), value);
    }

    /// Rating `key`'s value, `fallback` when never set.
    pub fn rating_value(&self, key: &str, fallback: f32) -> f32 {
        self.inner
            .borrow()
            .ratings
            .get(key)
            .copied()
            .unwrap_or(fallback)
    }

    /// Stores rating `key`'s value.
    pub fn set_rating(&self, key: &str, value: f32) {
        self.inner
            .borrow_mut()
            .ratings
            .insert(key.to_owned(), value);
    }
}
