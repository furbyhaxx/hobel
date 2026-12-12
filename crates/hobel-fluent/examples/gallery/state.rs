//! In-session workspace and note editing state.

use super::search::Suggestions;
use hobel::{Image, Live, TextEdit, Tx};
use hobel_kit::headless::DisclosureState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Overview,
    Notebook,
    Archive,
    Preferences,
    Components,
    Note(usize),
}

pub(super) struct Note {
    pub(super) title: TextEdit,
    pub(super) body: TextEdit,
    pub(super) archived: bool,
}

impl Note {
    fn new(title: &str, body: &str, archived: bool) -> Self {
        Self {
            title: TextEdit::new(title),
            body: TextEdit::new(body),
            archived,
        }
    }

    pub(super) fn name(&self) -> &str {
        let title = self.title.text.trim();
        if title.is_empty() {
            "Untitled note"
        } else {
            title
        }
    }
}

pub(super) struct State {
    pub(super) audit_reduce_motion: bool,
    pub(super) archive_grid: hobel_kit::TableState,
    pub(super) archive_summary: hobel_kit::TableState,
    pub(super) catalog: super::catalog::Catalog,
    pub(super) page: Page,
    pub(super) query: TextEdit,
    pub(super) notes: Vec<Note>,
    pub(super) visit_order: Vec<usize>,
    pub(super) compact: bool,
    pub(super) word_count: bool,
    pub(super) focused: bool,
    pub(super) menu: DisclosureState,
    pub(super) details: DisclosureState,
    pub(super) breadcrumb: DisclosureState,
    pub(super) suggestions: Suggestions,
    pub(super) covers: Option<[Image; 2]>,
    pub(super) offset: Live<f32>,
    pub(super) history: Vec<(Page, f32)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            audit_reduce_motion: false,
            archive_grid: hobel_kit::TableState::new().key("archive-grid").multi_select(true),
            archive_summary: hobel_kit::TableState::new().key("archive-summary"),
            catalog: Default::default(),
            page: Page::Overview,
            query: TextEdit::new(""),
            notes: vec![
                Note::new(
                    "River walk observations",
                    "Follow the eastern bank from the footbridge. Look for the new reed beds and mark a return route.",
                    false,
                ),
                Note::new(
                    "Trail kit checklist",
                    "Map, notebook, pencil, water and spare batteries.",
                    false,
                ),
                Note::new(
                    "Ideas for the next outing",
                    "Sketch the old railway arches and compare the stonework along the canal.",
                    false,
                ),
                Note::new(
                    "Spring route sketch",
                    "An early route draft, kept for reference.",
                    true,
                ),
            ],
            compact: false,
            visit_order: vec![0, 1, 2, 3],
            word_count: true,
            focused: false,
            menu: DisclosureState::default(),
            details: DisclosureState::new(true),
            breadcrumb: DisclosureState::default(),
            suggestions: Suggestions::default(),
            covers: None,
            offset: Live::new(0.0),
            history: Vec::new(),
        }
    }
}

impl State {
    pub(super) fn section(&self) -> Page {
        match self.page {
            Page::Note(index) if self.notes[index].archived => Page::Archive,
            Page::Note(_) => Page::Notebook,
            page => page,
        }
    }

    pub(super) fn open(&mut self, page: Page) {
        if let Page::Note(id) = page {
            self.visit_order.retain(|&previous| previous != id);
            self.visit_order.insert(0, id);
        }
        if page != self.page {
            if self.history.len() == 128 {
                self.history.remove(0);
            }
            self.history.push((self.page, self.offset.get()));
        }
        self.catalog.dismiss();
        self.breadcrumb.close();
        self.page = page;
        self.menu.close();
        self.suggestions = Suggestions::default();
        self.query = TextEdit::new("");
    }

    pub(super) fn go(&mut self, page: Page, tx: &mut Tx) {
        self.open(page);
        tx.scroll_to_instant("viewport", 0.0, 0.0);
    }
    pub(super) fn back(&mut self, tx: &mut Tx) {
        if let Some((page, y)) = self.history.pop() {
            self.catalog.dismiss();
            self.breadcrumb.close();
            self.page = page;
            self.menu.close();
            self.suggestions = Suggestions::default();
            self.query.clear();
            tx.scroll_to_instant("viewport", 0.0, y);
        }
    }

    pub(super) fn add_note(&mut self) {
        let index = self.notes.len();
        self.notes.push(Note::new("", "", false));
        self.open(Page::Note(index));
    }
}
