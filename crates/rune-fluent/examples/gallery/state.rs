//! In-session workspace and note editing state.

use rune::TextEdit;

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
    pub(super) page: Page,
    pub(super) query: TextEdit,
    pub(super) notes: Vec<Note>,
    pub(super) compact: bool,
    pub(super) word_count: bool,
    pub(super) focused: bool,
    pub(super) last_action: Option<&'static str>,
}

impl Default for State {
    fn default() -> Self {
        Self {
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
            word_count: true,
            focused: false,
            last_action: None,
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
        self.page = page;
        self.query = TextEdit::new("");
    }

    pub(super) fn add_note(&mut self) {
        let index = self.notes.len();
        self.notes.push(Note::new("", "", false));
        self.open(Page::Note(index));
    }
}
