use super::*;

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
