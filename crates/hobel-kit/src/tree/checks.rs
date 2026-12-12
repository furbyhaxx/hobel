//! Check state for the tree's own topology, independent of expansion and selection.

/// The checkbox state of a tree item. Parents summarize their immediate children.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TreeCheckState {
    #[default]
    Unchecked,
    Mixed,
    Checked,
}

impl TreeCheckState {
    pub fn checkbox_value(self) -> Option<bool> {
        match self {
            Self::Unchecked => Some(false),
            Self::Mixed => None,
            Self::Checked => Some(true),
        }
    }
}

impl From<bool> for TreeCheckState {
    fn from(value: bool) -> Self {
        if value { Self::Checked } else { Self::Unchecked }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct CheckCount {
    pub(super) state: TreeCheckState,
    checked: usize,
    mixed: usize,
}

impl CheckCount {
    pub(super) fn uniform(state: TreeCheckState, children: usize) -> Self {
        Self { state, checked: if state == TreeCheckState::Checked { children } else { 0 }, mixed: 0 }
    }

    pub(super) fn added(&mut self, child: TreeCheckState) {
        self.checked += usize::from(child == TreeCheckState::Checked);
        self.mixed += usize::from(child == TreeCheckState::Mixed);
    }

    pub(super) fn changed(&mut self, from: TreeCheckState, to: TreeCheckState, children: usize) {
        self.checked -= usize::from(from == TreeCheckState::Checked);
        self.mixed -= usize::from(from == TreeCheckState::Mixed);
        self.added(to);
        self.state = if self.checked == children {
            TreeCheckState::Checked
        } else if self.checked == 0 && self.mixed == 0 {
            TreeCheckState::Unchecked
        } else {
            TreeCheckState::Mixed
        };
    }
}
