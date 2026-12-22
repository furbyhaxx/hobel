//! Only an authenticated app using the full reload callback can consume literal updates.
use super::{BTreeMap, Ordering, TokenServer};
use crate::guard::literals::{self, Edit};
use crate::watch::Snapshot;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Mutex, atomic::AtomicBool};

#[derive(Default)]
pub(super) struct Overrides {
    pub(super) connected: AtomicBool,
    pub(super) snapshot: Mutex<Patch>,
}

#[derive(Default)]
pub(super) struct Patch {
    pub(super) values: BTreeMap<String, String>,
    pub(super) error: Option<String>,
}

impl TokenServer {
    pub(in crate::dev) fn registers_literals(&self) -> bool {
        !self.sources.literals.is_empty()
    }

    pub(in crate::dev) fn keep_running(
        &self,
        cfg: &crate::config::ResolvedRunConfig,
        hot: bool,
        sources: &[(String, PathBuf)],
        baseline: &Snapshot,
        current: &Snapshot,
    ) -> bool {
        if self.try_literals(sources, baseline, current) {
            return true;
        }
        if !self.overrides.connected.load(Ordering::Acquire)
            || !crate::watch::diff_snapshots(baseline, current)
                .all_changed()
                .iter()
                .all(|key| key.ends_with(".rs"))
        {
            return false;
        }
        let diagnostic = match super::preflight::check(cfg, hot) {
            Ok(message) => message,
            Err(err) => Some(format!("Could not run cargo check: {err}")),
        };
        let Ok(mut active) = self.overrides.snapshot.lock() else {
            return false;
        };
        if let Some(error) = diagnostic {
            active.error = Some(error);
        } else {
            *active = Patch::default();
        }
        let keep = active.error.is_some();
        drop(active);
        let _ = self.wake.try_send(());
        keep
    }

    pub(in crate::dev) fn try_literals(
        &self,
        sources: &[(String, PathBuf)],
        baseline: &Snapshot,
        current: &Snapshot,
    ) -> bool {
        if !self.overrides.connected.load(Ordering::Acquire) {
            return false;
        }
        let keys: BTreeSet<_> = sources
            .iter()
            .filter(|(_, path)| self.sources.literals.contains(path))
            .map(|(key, _)| key.clone())
            .collect();
        if keys.len() != self.sources.literals.len() {
            return false;
        }
        let edit = literals::classify(&keys, baseline, current);
        let Ok(mut active) = self.overrides.snapshot.lock() else {
            return false;
        };
        let handled = match edit {
            Edit::Values(values) => {
                active.values = values;
                active.error = None;
                true
            }
            Edit::Syntax(message) => {
                active.error = Some(message.chars().take(240).collect());
                true
            }
            Edit::Compile => return false,
        };
        drop(active);
        let _ = self.wake.try_send(());
        handled
    }
}
