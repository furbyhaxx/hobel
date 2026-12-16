//! Search result navigation shared by in-content and title-bar search.

use hobel::{El, HasPopup, Key, KeyEvent, LiveRegion, TextEdit, Tx, col, icon, row, text};
use hobel_kit::headless::{SuggestionEffect, SuggestionEvent};

use crate::{FluentTheme, SearchBox};

pub use hobel_kit::headless::SuggestionState as SearchSuggestions;

/// A stable, app-owned search result.
#[derive(Clone)]
pub struct SearchResult {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    pub icon: Option<&'static hobel::Icon>,
}

/// Results for the current query. The app supplies localized status text.
#[derive(Clone)]
pub enum SearchResults {
    Loading(String),
    Ready(Vec<SearchResult>),
    Failed(String),
}

/// A background result associated with the query that produced it.
///
/// Use this as the payload of a `hobel::Latest` request. The latest-wins
/// request handles out-of-order completions. Checking the query again when
/// displaying an answer also covers edits that clear or cancel the search.
pub struct QuerySearchResults {
    pub query: String,
    pub results: SearchResults,
}

impl QuerySearchResults {
    /// Read an answer only while its full committed query still matches.
    pub fn for_query(&self, current: &str, loading_label: impl Into<String>) -> SearchResults {
        if self.query == current {
            self.results.clone()
        } else if current.trim().is_empty() {
            SearchResults::Ready(Vec::new())
        } else {
            SearchResults::Loading(loading_label.into())
        }
    }
}

#[cfg(test)]
#[path = "search_suggestions_tests.rs"]
mod tests;

impl SearchResults {
    fn items(&self) -> &[SearchResult] {
        match self {
            Self::Ready(items) => items,
            _ => &[],
        }
    }
}

/// Binds search to application state. Matching and selection effects belong to the application.
pub struct SearchBinding<S> {
    pub edit: fn(&mut S) -> &mut TextEdit,
    pub suggestions: fn(&mut S) -> &mut SearchSuggestions,
    pub results: fn(&S) -> SearchResults,
    pub choose: fn(&mut S, &str, &mut Tx),
    /// Start or cancel an app-owned request after committed edits and explicit clearing.
    pub on_query_change: Option<fn(&mut S, &mut Tx)>,
}

/// Chrome and localized labels for an editor with an anchored suggestion surface.
pub struct SuggestingSearchBox<'a> {
    pub key: &'a str,
    pub placeholder: &'a str,
    pub clear_label: &'a str,
    pub results_label: &'a str,
    pub empty_label: &'a str,
    pub footer: Option<El>,
}

impl SuggestingSearchBox<'_> {
    /// Returns the field and a popup for mounting at the window overlay root.
    pub fn build<S: 'static>(
        self,
        state: &S,
        edit: &TextEdit,
        navigation: &SearchSuggestions,
        binding: SearchBinding<S>,
        theme: &FluentTheme,
    ) -> (El, Option<El>) {
        let key = self.key.to_owned();
        let field_key = format!("{key}-field");
        let list_key = format!("{key}-results");
        let open = navigation.is_open() && !edit.text.trim().is_empty();
        let results = if open {
            (binding.results)(state)
        } else {
            SearchResults::Ready(Vec::new())
        };
        let ids: Vec<_> = results
            .items()
            .iter()
            .map(|result| result.id.as_str())
            .collect();
        let current = navigation.active(&ids);
        let SearchBinding {
            edit: access,
            suggestions,
            choose,
            on_query_change,
            ..
        } = binding;
        let input_key = key.clone();
        let mut field = SearchBox::with_clear_changed(
            &key,
            self.placeholder,
            self.clear_label,
            edit,
            theme,
            access,
            |input| {
                let mut input = input
                    .role("combobox")
                    .has_popup(HasPopup::Listbox)
                    .expanded(open)
                    .on_input_change(move |s: &mut S, tx| {
                        let show = !access(s).text.trim().is_empty();
                        suggestions(s).step(SuggestionEvent::Edit { show }, &[]);
                        if let Some(changed) = on_query_change {
                            changed(s, tx);
                        }
                    })
                    .on_focus_change(move |s: &mut S, focused, _| {
                        let show = focused && !access(s).text.trim().is_empty();
                        suggestions(s).step(SuggestionEvent::Edit { show }, &[]);
                    })
                    .on_input_key(move |s: &mut S, ev, tx| {
                        search_key(s, ev, tx, &input_key, &binding)
                    });
                if open {
                    input = input.controls(&list_key);
                }
                if let Some(id) = current {
                    input = input.active_descendant(option_key(&key, id));
                }
                input
            },
            on_query_change,
        )
        .key(&field_key)
        .no_window_drag();
        if !open {
            return (field, None);
        }
        field = field.fill(theme.canvas()).corners([14.0, 14.0, 0.0, 0.0]);
        let mut list = col()
            .key(&list_key)
            .role("listbox")
            .label(self.results_label)
            .w_full()
            .gap(4.0)
            .padding(8.0)
            .max_h(320.0)
            .min_h(0.0)
            .shrink()
            .scroll(Default::default());
        let status = match &results {
            SearchResults::Loading(message) | SearchResults::Failed(message) => {
                Some(message.as_str())
            }
            SearchResults::Ready(items) if items.is_empty() => Some(self.empty_label),
            _ => None,
        };
        if let Some(message) = status {
            list = list.child(
                text(message)
                    .font(theme.scaled_text(FluentTheme::BODY))
                    .role("status")
                    .live_region(LiveRegion::Polite)
                    .padding(10.0)
                    .color(theme.secondary_text()),
            );
        }
        for result in results.items() {
            let id = result.id.clone();
            let highlight = id.clone();
            list = list.child(
                result_row(result, current == Some(id.as_str()), &key, theme)
                    .on_hover(move |s: &mut S| {
                        suggestions(s).step(SuggestionEvent::Highlight(&highlight), &[&highlight]);
                    })
                    .on_press_tx(move |s: &mut S, tx| {
                        if access(s).preedit().is_none()
                            && suggestions(s).step(SuggestionEvent::Choose(&id), &[&id]).0
                        {
                            choose(s, &id, tx);
                        }
                    }),
            );
        }
        let popup = SearchBox::suggestions(&field_key, list, self.footer, theme)
            .key(format!("{key}-popup"));
        (field, Some(popup))
    }
}

fn option_key(key: &str, id: &str) -> String {
    format!("{key}-match-{id}")
}

fn result_row(result: &SearchResult, selected: bool, key: &str, theme: &FluentTheme) -> El {
    let ink = if selected {
        theme.selected_text()
    } else {
        theme.text()
    };
    row()
        .key(option_key(key, &result.id))
        .role("option")
        .focus_selected(selected)
        .label(&result.label)
        .preserve_focus_on_press(true)
        .min_h(theme.scaled_height(60.0))
        .w_full()
        .center_y()
        .gap(12.0)
        .px(12.0)
        .radius(4.0)
        .fill(if selected && theme.forced_colors() {
            theme.selected()
        } else if selected {
            theme.control()
        } else {
            theme.surface()
        })
        .children(selected.then(|| {
            hobel::el()
                .absolute(0.0, (theme.scaled_height(60.0) - 18.0) / 2.0)
                .w(3.0)
                .h(18.0)
                .radius(1.5)
                .fill(theme.accent())
        }))
        .children(
            result
                .icon
                .map(|glyph| icon(glyph, 18.0).color(ink).a11y_hidden()),
        )
        .child(
            col()
                .min_w(0.0)
                .shrink()
                .child(
                    text(&result.label)
                        .font(theme.scaled_text(FluentTheme::BODY))
                        .color(ink)
                        .truncate(),
                )
                .children(result.detail.as_ref().map(|detail| {
                    text(detail)
                        .font(theme.scaled_text(FluentTheme::CAPTION))
                        .color(if selected && theme.forced_colors() {
                            ink
                        } else {
                            theme.secondary_text()
                        })
                })),
        )
}

fn search_key<S: 'static>(
    s: &mut S,
    ev: &KeyEvent,
    tx: &mut Tx,
    key: &str,
    binding: &SearchBinding<S>,
) -> bool {
    let SearchBinding {
        edit: access,
        suggestions,
        results,
        choose,
        on_query_change,
    } = *binding;
    if ev.key == Key::Tab && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd {
        suggestions(s).step(SuggestionEvent::Dismiss, &[]);
        return false;
    }
    if !suggestions(s).is_open() || access(s).text.trim().is_empty() {
        let edit = access(s);
        if ev.key == Key::Escape && edit.preedit().is_none() && !edit.text.is_empty() {
            edit.clear();
            if let Some(changed) = on_query_change {
                changed(s, tx);
            }
            return true;
        }
        return false;
    }
    let Some(action) = SearchSuggestions::key_action(access(s), ev, 5) else {
        return false;
    };
    let results = results(s);
    let ids: Vec<_> = results
        .items()
        .iter()
        .map(|result| result.id.as_str())
        .collect();
    let (handled, effects) = suggestions(s).step(
        SuggestionEvent::Key {
            action,
            repeat: tx.key_repeat(),
        },
        &ids,
    );
    for effect in effects {
        match effect {
            SuggestionEffect::Reveal(id) => tx.scroll_into_view(option_key(key, &id)),
            SuggestionEffect::Choose(id) => choose(s, &id, tx),
            SuggestionEffect::Dismissed | SuggestionEffect::SubmitDraft => {}
        }
    }
    handled
}
