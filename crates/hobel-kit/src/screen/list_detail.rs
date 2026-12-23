use hobel::{col, row, El, Transition};

use super::Adaptive;
use crate::{EmptyState, Kit};

type Pane<'a> = Box<dyn FnOnce(&Adaptive) -> El + 'a>;

/// A list and the item opened from it: side by side where both fit, one at a time where they don't.
///
/// `open` says whether an item is selected. Give the detail screen a back button when its
/// [`Adaptive`] came from a single pane, which [`ListDetail::splits`] tells.
///
/// ```
/// # use hobel_kit::{Adaptive, Brand, ListDetail, Screen};
/// # struct App { open: Option<usize> }
/// # let s = App { open: None };
/// # let k = Brand::new(230.0).kit_for(false, false);
/// # let a = Adaptive::for_width(1040.0, false);
/// let split = ListDetail::splits(&a);
/// let mail = ListDetail::new(
///     s.open.is_some(),
///     |a| Screen::new("inbox", "Inbox").build(&k, a),
///     |a| {
///         let screen = Screen::new("message", "Re: Friday");
///         let screen = if split { screen } else { screen.on_back("Inbox", |s: &mut App| s.open = None) };
///         screen.build(&k, a)
///     },
/// )
/// .build(&k, &a);
/// ```
pub struct ListDetail<'a> {
    open: bool,
    list: Pane<'a>,
    detail: Pane<'a>,
    placeholder: Option<EmptyState>,
    list_width: f32,
}

impl<'a> ListDetail<'a> {
    /// Creates the pair. Each closure gets the room of its own pane.
    pub fn new(
        open: bool,
        list: impl FnOnce(&Adaptive) -> El + 'a,
        detail: impl FnOnce(&Adaptive) -> El + 'a,
    ) -> Self {
        Self { open, list: Box::new(list), detail: Box::new(detail), placeholder: None, list_width: 340.0 }
    }

    /// Whether `a` has room for both panes.
    pub fn splits(a: &Adaptive) -> bool {
        a.width >= 760.0
    }

    /// What the detail pane shows while nothing is selected.
    pub fn placeholder(mut self, state: EmptyState) -> Self {
        self.placeholder = Some(state);
        self
    }

    /// The list pane's width when split. The default is 340.
    pub fn list_width(mut self, width: f32) -> Self {
        self.list_width = width;
        self
    }

    /// Builds the pair for the room in `a`.
    pub fn build(self, k: &Kit, a: &Adaptive) -> El {
        if !Self::splits(a) {
            let pane = |key: &str, e: El| {
                col().key(key).w_full().h_full().min_h(0.0).child(e).transition(Transition::opacity())
            };
            return if self.open { pane("detail-pane", (self.detail)(a)) } else { pane("list-pane", (self.list)(a)) };
        }
        let list = (self.list)(&Adaptive { width: self.list_width, ..*a });
        let detail = if self.open {
            (self.detail)(&Adaptive { width: a.width - self.list_width, ..*a })
        } else {
            let empty = self.placeholder.unwrap_or_else(|| EmptyState::new("Nothing selected"));
            col().w_full().h_full().center().child(empty.build(k))
        };
        row()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(
                col()
                    .key("list-pane")
                    .w(self.list_width)
                    .h_full()
                    .min_h(0.0)
                    .border_sides([0.0, 1.0, 0.0, 0.0], k.c.border_muted)
                    .child(list),
            )
            .child(col().key("detail-pane").grow(1.0).min_w(0.0).h_full().min_h(0.0).child(detail))
    }
}
