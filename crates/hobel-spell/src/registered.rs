use std::sync::{Arc, Mutex, RwLock};

use spellbook::Dictionary;

use super::{hunspell, tags_match};

const MAX_DICTIONARIES: usize = 8;
const MAX_SOURCE_BYTES: usize = 32 * 1024 * 1024;

pub(super) type Handle = Arc<RwLock<Dictionary>>;

struct Entry {
    tag: String,
    bytes: usize,
    dict: Handle,
}

struct Registry {
    entries: Vec<Entry>,
    learned: Vec<String>,
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry {
    entries: Vec::new(),
    learned: Vec::new(),
});

pub(super) fn insert(tag: &str, aff: &str, dic: &str) -> bool {
    let Some(tag) = hunspell::normalize_tag(tag) else {
        return false;
    };
    let bytes = aff.len().saturating_add(dic.len());
    if bytes > MAX_SOURCE_BYTES || dic.trim().is_empty() {
        return false;
    }
    let Ok(mut dict) = Dictionary::new(
        aff.trim_start_matches('\u{feff}'),
        dic.trim_start_matches('\u{feff}'),
    ) else {
        return false;
    };
    let mut registry = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    let old = registry
        .entries
        .iter()
        .position(|entry| tags_match(&tag, &entry.tag));
    if old.is_none() && registry.entries.len() >= MAX_DICTIONARIES {
        return false;
    }
    let used: usize = registry
        .entries
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != old)
        .map(|(_, e)| e.bytes)
        .sum();
    if used + bytes > MAX_SOURCE_BYTES {
        return false;
    }
    for word in &registry.learned {
        dict.add(&hunspell::escape_dic_word(word)).ok();
    }
    let entry = Entry {
        tag,
        bytes,
        dict: Arc::new(RwLock::new(dict)),
    };
    let replaced = if let Some(index) = old {
        Some(std::mem::replace(&mut registry.entries[index], entry))
    } else {
        registry.entries.push(entry);
        None
    };
    drop(registry);
    drop(replaced);
    true
}

pub(super) fn available() -> Vec<String> {
    REGISTRY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entries
        .iter()
        .map(|e| e.tag.clone())
        .collect()
}

#[cfg(not(target_os = "android"))]
pub(super) fn merge(tags: Vec<String>) -> Vec<String> {
    let mut all = available();
    for tag in tags {
        if !all.iter().any(|t| tags_match(t, &tag)) {
            all.push(tag);
        }
    }
    all
}

pub(super) fn partition(tags: &[String]) -> (Vec<Handle>, Vec<String>) {
    let registry = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for tag in tags {
        match registry.entries.iter().find(|e| tags_match(tag, &e.tag)) {
            Some(entry) => found.push(entry.dict.clone()),
            None => missing.push(tag.clone()),
        }
    }
    (found, missing)
}

pub(super) fn with_refs<R>(dicts: &[Handle], f: impl FnOnce(&[&Dictionary]) -> R) -> R {
    let guards: Vec<_> = dicts
        .iter()
        .map(|d| d.read().unwrap_or_else(|e| e.into_inner()))
        .collect();
    let refs: Vec<_> = guards.iter().map(|g| &**g).collect();
    f(&refs)
}

pub(super) fn learn(word: &str) {
    let word = word.trim();
    if word.is_empty() || word.len() > 256 || word.contains(['\r', '\n']) {
        return;
    }
    let mut registry = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    if registry.learned.len() >= 4096 || registry.learned.iter().any(|w| w == word) {
        return;
    }
    registry.learned.push(word.to_owned());
    for entry in &registry.entries {
        entry
            .dict
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .add(&hunspell::escape_dic_word(word))
            .ok();
    }
}
