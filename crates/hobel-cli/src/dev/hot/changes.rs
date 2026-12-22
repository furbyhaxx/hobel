//! Native notifications are hints. The guarded mirror still consumes stable snapshots.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

use crate::dev::mirror::ProjectLayout;
use crate::watch::{FileCache, SKIP_DIRS, Snapshot, is_ignored_file, scan_sources};

// Bound the wait for child exit independently of the slower reconciliation scan.
const POLL: Duration = Duration::from_millis(120);
const RECONCILE: Duration = Duration::from_secs(1);
const SETTLE: Duration = Duration::from_millis(8);
const CAPACITY: usize = 128;

enum Backend {
    Native {
        _watcher: RecommendedWatcher,
        events: Receiver<notify::Result<Event>>,
    },
    Poll,
}

enum Batch {
    Idle,
    Paths(BTreeSet<PathBuf>),
    Reconcile,
    Rescan,
}

pub(super) struct SourceWatch {
    backend: Backend,
    keys: BTreeMap<PathBuf, String>,
    reconcile_at: Instant,
}

fn relevant(path: &Path) -> bool {
    !is_ignored_file(path)
        && !SKIP_DIRS
            .iter()
            .any(|skip| path.file_name().is_some_and(|name| name == *skip))
}

fn native(keys: &BTreeMap<PathBuf, String>) -> notify::Result<Backend> {
    let (tx, events) = mpsc::sync_channel(CAPACITY);
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
        if let Ok(event) = &result
            && !event.need_rescan()
            && (event.kind.is_access()
                || (!event.paths.is_empty() && !event.paths.iter().any(|p| relevant(p))))
        {
            return;
        }
        // Never block the OS callback during shutdown. A full batch implies a rescan.
        let _ = tx.try_send(result);
    })?;
    // Parent directories survive atomic replacement. Avoid subscribing recursively to
    // build output, dependency caches and unrelated siblings in the workspace.
    let dirs: BTreeSet<_> = keys.keys().filter_map(|path| path.parent()).collect();
    for dir in dirs {
        watcher.watch(dir, RecursiveMode::NonRecursive)?;
    }
    Ok(Backend::Native {
        _watcher: watcher,
        events,
    })
}

fn collect(first: notify::Result<Event>, events: &Receiver<notify::Result<Event>>) -> Batch {
    let mut paths = BTreeSet::new();
    for (index, result) in std::iter::once(first).chain(events.try_iter()).enumerate() {
        let Ok(event) = result else {
            return Batch::Rescan;
        };
        if index + 1 >= CAPACITY || event.need_rescan() || event.paths.is_empty() {
            return Batch::Rescan;
        }
        paths.extend(event.paths.into_iter().filter(|p| relevant(p)));
    }
    Batch::Paths(paths)
}

impl SourceWatch {
    pub(super) fn new(sources: &[(String, PathBuf)]) -> Self {
        let keys = sources
            .iter()
            .map(|(key, path)| (path.clone(), key.clone()))
            .collect();
        let backend = native(&keys).unwrap_or_else(|err| {
            eprintln!("hobel run: native source watcher unavailable ({err}), using polling");
            Backend::Poll
        });
        Self {
            backend,
            keys,
            reconcile_at: Instant::now() + RECONCILE,
        }
    }

    fn wait(&mut self) -> Batch {
        let Backend::Native { events, .. } = &self.backend else {
            thread::sleep(POLL);
            return Batch::Reconcile;
        };
        let remaining = self.reconcile_at.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Batch::Reconcile;
        }
        match events.recv_timeout(POLL.min(remaining)) {
            Ok(first) => {
                // One fixed window prevents continuous writes from starving the child check.
                thread::sleep(SETTLE);
                collect(first, events)
            }
            Err(RecvTimeoutError::Timeout) => Batch::Idle,
            Err(RecvTimeoutError::Disconnected) => {
                self.backend = Backend::Poll;
                Batch::Rescan
            }
        }
    }

    pub(super) fn refresh(
        &mut self,
        layout: &ProjectLayout,
        cache: &mut FileCache,
        current: &mut Snapshot,
    ) -> bool {
        match self.wait() {
            Batch::Idle => return false,
            Batch::Paths(paths) => {
                if let Some(changed) = self.update(paths, cache, current) {
                    return changed;
                }
            }
            Batch::Reconcile => {}
            // A dropped notification can conceal even a same-stamp replacement.
            Batch::Rescan => *cache = FileCache::default(),
        }
        self.reconcile_at = Instant::now() + RECONCILE;
        let Ok(mut next) = scan_sources(cache, &layout.source_entries()) else {
            return false;
        };
        if current.keys().ne(next.keys()) {
            // Confirm additions and deletions after the editor has renamed its temporary file.
            thread::sleep(POLL);
            let Ok(retry) = scan_sources(cache, &layout.source_entries()) else {
                return false;
            };
            next = retry;
        }
        if next == *current {
            return false;
        }
        *current = next;
        true
    }

    // Unknown additions, disappearing files and unstable reads use the authoritative walk.
    fn update(
        &self,
        paths: BTreeSet<PathBuf>,
        cache: &mut FileCache,
        current: &mut Snapshot,
    ) -> Option<bool> {
        // Invalidate all notified keys before a mixed batch falls back to a full scan.
        for key in paths.iter().filter_map(|path| self.keys.get(path)) {
            cache.invalidate(key);
        }
        let mut sources = Vec::new();
        for path in paths {
            let Some(key) = self.keys.get(&path) else {
                if path.exists() {
                    return None;
                }
                continue;
            };
            if !path.symlink_metadata().ok()?.is_file() {
                return None;
            }
            sources.push((key.clone(), path));
        }
        let edits = scan_sources(&mut FileCache::default(), &sources).ok()?;
        if edits.len() != sources.len() {
            return None;
        }
        let mut changed = false;
        for (key, bytes) in edits {
            if current.get(&key) != Some(&bytes) {
                current.insert(key, bytes);
                changed = true;
            }
        }
        Some(changed)
    }
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod tests;
