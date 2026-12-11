use super::*;
use hobel::{Cx, Env, KeyEvent, Runtime};

#[test]
fn previous_query_results_cannot_appear_after_edit_or_clear() {
    let answer = QuerySearchResults {
        query: "ridge".into(),
        results: SearchResults::Ready(vec![SearchResult {
            id: "ridge-1".into(),
            label: "Ridge trail".into(),
            detail: None,
            icon: None,
        }]),
    };
    assert_eq!(
        answer.for_query("ridge", "Loading").items()[0].id,
        "ridge-1"
    );
    assert!(matches!(
        answer.for_query("river", "Loading"),
        SearchResults::Loading(_)
    ));
    assert!(
        matches!(answer.for_query("", "Loading"), SearchResults::Ready(items) if items.is_empty())
    );
}

#[derive(Default)]
struct AsyncSearch {
    edit: TextEdit,
    suggestions: SearchSuggestions,
    answer: Option<QuerySearchResults>,
    requested: Vec<String>,
}

fn view(state: &AsyncSearch, cx: &mut Cx<AsyncSearch>) -> El {
    let theme = FluentTheme::for_window(cx);
    let (field, popup) = SuggestingSearchBox {
        key: "lookup",
        placeholder: "Find an answer",
        clear_label: "Clear search",
        results_label: "Matching answers",
        empty_label: "No answers",
        footer: None,
    }
    .build(
        state,
        &state.edit,
        &state.suggestions,
        SearchBinding {
            edit: |s| &mut s.edit,
            suggestions: |s| &mut s.suggestions,
            results: |s| match &s.answer {
                Some(answer) => answer.for_query(&s.edit.text, "Searching"),
                None => SearchResults::Loading("Searching".into()),
            },
            choose: |_, _, _| {},
            on_query_change: Some(|s, _| s.requested.push(s.edit.text.clone())),
        },
        &theme,
    );
    col().child(field).children(popup)
}

#[test]
fn error_for_an_old_query_stays_hidden_and_clearing_notifies_the_request_owner() {
    let mut app = Runtime::new(
        AsyncSearch::default(),
        view,
        (420.0, 280.0),
        Env::new(false, 1.0),
    );
    app.frame(0.0);
    app.update(|_, tx| tx.focus("lookup", true));
    app.frame(0.016);
    app.key(KeyEvent {
        key: Key::Text("river".into()),
        mods: Default::default(),
    });
    app.frame(0.016);
    assert_eq!(app.state.requested, ["river"]);
    app.update(|s, _| {
        s.answer = Some(QuerySearchResults {
            query: "ridge".into(),
            results: SearchResults::Failed("Ridge request failed".into()),
        });
    });
    app.frame(0.016);
    assert!(
        app.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("Searching"))
    );
    assert!(
        !app.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("Ridge request failed"))
    );
    app.update(|s, _| {
        s.answer = Some(QuerySearchResults {
            query: "river".into(),
            results: SearchResults::Failed("River request failed".into()),
        });
    });
    app.frame(0.016);
    assert!(
        app.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("River request failed"))
    );
    for _ in 0..2 {
        app.key(KeyEvent {
            key: Key::Escape,
            mods: Default::default(),
        });
        app.frame(0.016);
    }
    assert_eq!(app.state.requested, ["river", ""]);
}
