use super::{hunspell, registered};

pub(super) const OFF_THREAD: bool = false;

pub(super) use registered::available;
pub(super) use registered::learn;

pub(super) fn preferred() -> Vec<String> {
    Vec::new()
}

pub(super) fn misspelled(text: &str) -> Vec<(usize, usize)> {
    let (dicts, _) = registered::partition(&super::languages());
    registered::with_refs(&dicts, |d| hunspell::misspelled(d, text))
}

pub(super) fn suggest(word: &str) -> Vec<String> {
    let (dicts, _) = registered::partition(&super::languages());
    registered::with_refs(&dicts, |d| hunspell::suggest(d, word))
}

pub(super) fn english_name(tag: &str) -> String {
    tag.to_owned()
}
pub(super) fn name_in(_: &str, _: &str) -> Option<String> {
    None
}
pub(super) fn sort_in<T>(_: &mut [(String, T)], _: &str) -> bool {
    false
}
