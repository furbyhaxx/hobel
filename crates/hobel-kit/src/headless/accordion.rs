//! App-owned expansion state shared by skinnable accordion components.

use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Open {
    Single(Option<String>),
    Multiple(BTreeSet<String>),
}

/// Tracks expanded panels by stable IDs, so reordering a collection preserves its expansion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccordionState {
    open: Open,
}

impl Default for AccordionState {
    fn default() -> Self {
        Self::single()
    }
}

impl AccordionState {
    /// Open at most one panel at a time, and allow all panels to close.
    pub fn single() -> Self {
        Self { open: Open::Single(None) }
    }

    /// Allow multiple panels to open independently.
    pub fn multiple() -> Self {
        Self { open: Open::Multiple(BTreeSet::new()) }
    }

    pub fn is_open(&self, id: &str) -> bool {
        match &self.open {
            Open::Single(open) => open.as_deref() == Some(id),
            Open::Multiple(open) => open.contains(id),
        }
    }

    /// Returns whether the requested change altered expansion.
    pub fn set_open(&mut self, id: &str, expand: bool) -> bool {
        if self.is_open(id) == expand {
            return false;
        }
        match &mut self.open {
            Open::Single(open) => *open = expand.then(|| id.to_owned()),
            Open::Multiple(open) if expand => {
                open.insert(id.to_owned());
            }
            Open::Multiple(open) => {
                open.remove(id);
            }
        }
        true
    }

    /// Toggle a panel, returning its new expanded state.
    pub fn toggle(&mut self, id: &str) -> bool {
        let open = !self.is_open(id);
        self.set_open(id, open);
        open
    }
}
