//! Field Notes matching and navigation for the title-bar search.
use super::state::{Page, State};
use hobel::{El, Tx, text};
use hobel_fluent::{FluentTheme, SearchBinding, SearchResult, SearchResults, SuggestingSearchBox};
use hobel_icons as glyph;

pub(super) use hobel_fluent::SearchSuggestions as Suggestions;

fn matches(s: &State, query: &str) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    s.notes
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            n.name().to_lowercase().contains(&needle)
                || n.body.text.to_lowercase().contains(&needle)
        })
        .map(|(i, _)| i)
        .take(8)
        .collect()
}
pub(super) fn open_note(s: &mut State, id: &str, tx: &mut Tx) {
    if let Ok(index) = id.parse() {
        s.go(Page::Note(index), tx);
        tx.focus("note-title", true);
    }
}

pub(super) fn results_for(s: &State, query: &str) -> SearchResults {
    SearchResults::Ready(
        matches(s, query)
            .into_iter()
            .map(|id| {
                let note = &s.notes[id];
                SearchResult {
                    id: id.to_string(),
                    label: note.name().to_owned(),
                    detail: Some(if note.archived { "Archive" } else { "Notebook" }.to_owned()),
                    icon: Some(&glyph::FILE_TEXT),
                }
            })
            .collect(),
    )
}

pub(super) fn build(s: &State, t: &FluentTheme) -> (El, Option<El>) {
    SuggestingSearchBox {
        key: "search",
        placeholder: "Search notes",
        clear_label: "Clear search",
        results_label: "Matching notes",
        empty_label: "No matching notes",
        footer: Some(
            text("Enter to open  ·  Esc to close")
                .font(t.scaled_text(FluentTheme::CAPTION))
                .px(18.0)
                .py(9.0)
                .color(t.secondary_text()),
        ),
    }
    .build(
        s,
        &s.query,
        &s.suggestions,
        SearchBinding {
            edit: |s| &mut s.query,
            suggestions: |s| &mut s.suggestions,
            results: |s| results_for(s, &s.query.text),
            choose: open_note,
            on_query_change: None,
        },
        t,
    )
}
