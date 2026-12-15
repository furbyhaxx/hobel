//! System spell service supplied by the Android host. No JVM handles enter this crate.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

#[cfg(feature = "hunspell")]
use super::{hunspell, registered};
use super::{MAX_SUGGESTIONS, generation};

pub(super) const OFF_THREAD: bool = true;

type Check = fn(&str, &str) -> Option<String>;
type Span = (usize, usize);
type Matches = HashMap<Span, Vec<String>>;

#[derive(Default)]
struct Backend {
    locales: Vec<String>,
    check: Option<Check>,
    add: Option<fn(&str)>,
    learned: HashSet<String>,
    suggestions: HashMap<String, Vec<String>>,
    generation: u64,
}

static BACKEND: LazyLock<Mutex<Backend>> = LazyLock::new(Mutex::default);

/// Installs the host's current locales, worker-only check and nonblocking dictionary writer.
/// A check returns UTF-16 start, length and ranked replacements separated by tabs, one
/// misspelling per line. `None` means unavailable, not a positive spelling verdict.
pub fn set_system_backend(locales: &str, check: Check, add: fn(&str)) {
    let mut backend = BACKEND.lock().unwrap_or_else(|e| e.into_inner());
    backend.locales = locales.split(',').filter(|s| !s.is_empty()).map(String::from).collect();
    backend.check = Some(check);
    backend.add = Some(add);
    invalidate();
}

/// Discards stale answers when returning from Android spell checker settings.
pub fn invalidate() {
    super::GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub(super) fn preferred() -> Vec<String> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).locales.clone()
}

pub(super) fn available() -> Vec<String> {
    #[cfg(feature = "hunspell")]
    return registered::merge(preferred());
    #[cfg(not(feature = "hunspell"))]
    preferred()
}

fn rank(out: &mut Vec<String>, word: &str, candidate: &str) {
    if out.len() < MAX_SUGGESTIONS && !candidate.is_empty() && candidate.len() <= 256
        && candidate != word && !out.iter().any(|s| s == candidate)
    {
        out.push(candidate.to_owned());
    }
}

fn parse(text: &str, reply: &str) -> Matches {
    let mut found = Matches::new();
    if reply.is_empty() { return found; }
    // A surrogate's interior is not a valid boundary, even for a faulty service.
    let mut offsets = vec![0];
    for (at, ch) in text.char_indices() {
        if ch.len_utf16() == 2 { offsets.push(usize::MAX); }
        offsets.push(at + ch.len_utf8());
    }
    for line in reply.lines() {
        let mut fields = line.split('\t');
        let mut number = || fields.next()?.parse::<usize>().ok();
        let (Some(start), Some(length)) = (number(), number()) else { continue };
        let Some(&a) = offsets.get(start) else { continue };
        let Some(&b) = offsets.get(start.saturating_add(length)) else { continue };
        let Some(word) = text.get(a..b) else { continue };
        if word.is_empty() || word.contains(char::is_whitespace) { continue; }
        let suggestions = found.entry((a, b)).or_default();
        for candidate in fields { rank(suggestions, word, candidate); }
    }
    found
}

fn check(text: &str, active: &[String], service: Option<Check>) -> Matches {
    #[cfg(feature = "hunspell")]
    let (dicts, missing) = registered::partition(active);
    #[cfg(not(feature = "hunspell"))]
    let missing = active;
    let mut answers: Option<Matches> = None;
    if let Some(service) = service {
        for tag in missing.iter() {
            let Some(reply) = service(tag, text) else { continue };
            let mut marks = parse(text, &reply);
            if let Some(previous) = &mut answers {
                previous.retain(|span, ranked| {
                    let Some(other) = marks.remove(span) else { return false };
                    for candidate in other { rank(ranked, &text[span.0..span.1], &candidate); }
                    true
                });
            } else {
                answers = Some(marks);
            }
            if answers.as_ref().is_some_and(HashMap::is_empty) { return Matches::new(); }
        }
    }
    #[cfg(feature = "hunspell")]
    {
        let dicts = if answers.is_none() && !missing.is_empty() {
            let tags = registered::available();
            registered::partition(&super::resolve_languages(&tags, active, &[])).0
        } else { dicts };
        if !dicts.is_empty() {
            let rejected = registered::with_refs(&dicts, |d| hunspell::misspelled(d, text));
            if let Some(marks) = &mut answers {
                marks.retain(|span, _| rejected.binary_search(span).is_ok());
            } else {
                return rejected.into_iter().map(|span| (span, Vec::new())).collect();
            }
        }
    }
    answers.unwrap_or_default()
}

pub(super) fn misspelled(text: &str) -> Vec<Span> {
    let current = generation();
    let service = BACKEND.lock().unwrap_or_else(|e| e.into_inner()).check;
    let active = super::languages();
    let mut ranges = Vec::new();
    let mut offset = 0;
    // Stay below Binder's transaction limit, never splitting a worker word across checks.
    while offset < text.len() {
        let rest = &text[offset..];
        let size = if rest.len() <= 8192 { rest.len() } else {
            let Some(end) = rest.as_bytes()[..8192].iter().rposition(|&c| c == b'\n') else {
                offset += rest.find('\n').map_or(rest.len(), |i| i + 1);
                continue;
            };
            end + 1
        };
        let marks = check(&rest[..size], &active, service);
        let mut backend = BACKEND.lock().unwrap_or_else(|e| e.into_inner());
        if current != generation() { return Vec::new(); }
        if current != backend.generation {
            backend.generation = current;
            backend.suggestions.clear();
        }
        for ((a, b), ranked) in marks {
            let word = &rest[a..b];
            if backend.learned.contains(word) { continue; }
            ranges.push((offset + a, offset + b));
            if !ranked.is_empty() && word.len() <= 256 {
                if backend.suggestions.len() >= super::MAX_WORDS { backend.suggestions.clear(); }
                backend.suggestions.insert(word.to_owned(), ranked);
            }
        }
        offset += size;
    }
    ranges.sort_unstable();
    ranges
}

pub(super) fn suggest(word: &str) -> Vec<String> {
    let cached = {
        let backend = BACKEND.lock().unwrap_or_else(|e| e.into_inner());
        if backend.learned.contains(word) { return Vec::new(); }
        (backend.generation == generation()).then(|| backend.suggestions.get(word).cloned()).flatten()
    };
    #[cfg(feature = "hunspell")]
    {
        let active = super::languages();
        let (mut dicts, missing) = registered::partition(&active);
        if cached.is_none() && !missing.is_empty() {
            let tags = super::resolve_languages(&registered::available(), &active, &[]);
            dicts = registered::partition(&tags).0;
        }
        let mut out = registered::with_refs(&dicts, |d| hunspell::suggest(d, word));
        if let Some(candidates) = cached {
            for candidate in candidates { rank(&mut out, word, &candidate); }
        } else if !missing.is_empty() {
            super::misspelled(word, None);
        }
        out
    }
    #[cfg(not(feature = "hunspell"))]
    cached.unwrap_or_else(|| {
        super::misspelled(word, None);
        Vec::new()
    })
}

pub(super) fn learn(word: &str) {
    let word = word.trim();
    if word.is_empty() || word.len() > 256 || word.contains(char::is_whitespace) { return; }
    #[cfg(feature = "hunspell")]
    registered::learn(word);
    let add = {
        let mut backend = BACKEND.lock().unwrap_or_else(|e| e.into_inner());
        if backend.learned.len() >= 4096 || !backend.learned.insert(word.to_owned()) { return; }
        backend.add
    };
    invalidate();
    if let Some(add) = add { add(word); }
}

pub(super) fn english_name(tag: &str) -> String { tag.to_owned() }
pub(super) fn name_in(_: &str, _: &str) -> Option<String> { None }
pub(super) fn sort_in<T>(_: &mut [(String, T)], _: &str) -> bool { false }

#[cfg(test)]
#[path = "android_tests.rs"]
mod tests;
