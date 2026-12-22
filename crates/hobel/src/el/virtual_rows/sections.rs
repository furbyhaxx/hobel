//! Map a shared virtual row window to section-local indices. Pixel offsets,
//! measured sizes and anchor corrections stay in the existing virtual list.

use std::borrow::Cow;
use std::rc::Rc;

use crate::El;

type RowKey<S> = dyn for<'a> Fn(&'a S, usize) -> Cow<'a, str>;
type Build<S> = dyn Fn(&S, usize) -> El;

/// A lazy part of an [`El::virtual_sections`] stack with window state `S`.
/// Keys must be stable and unique across the whole stack, including blocks.
pub struct ScrollSection<S> {
    count: usize,
    key: Box<RowKey<S>>,
    build: Box<Build<S>>,
}

impl<S> ScrollSection<S> {
    /// One keyed block, such as a banner or footer. The builder runs only
    /// when the virtual window needs the block, just like a single row.
    pub fn block(key: impl Into<String>, build: impl Fn(&S) -> El + 'static) -> Self {
        let key = key.into();
        Self::rows(1, move |_, _| Cow::Owned(key.clone()), move |s, _| build(s))
    }

    /// A run of measured rows. Both callbacks receive a zero-based index
    /// local to this section. Empty runs occupy no space or indices.
    pub fn rows(
        count: usize,
        key: impl for<'a> Fn(&'a S, usize) -> Cow<'a, str> + 'static,
        build: impl Fn(&S, usize) -> El + 'static,
    ) -> Self {
        Self {
            count,
            key: Box::new(key),
            build: Box::new(build),
        }
    }
}

struct Sections<S> {
    // Exclusive ends. A section occupies [previous_end, end).
    spans: Vec<(usize, ScrollSection<S>)>,
    count: usize,
}

impl<S> Sections<S> {
    fn new(sections: impl IntoIterator<Item = ScrollSection<S>>) -> Self {
        let mut count = 0usize;
        let spans = sections
            .into_iter()
            .filter(|section| section.count != 0)
            .map(|section| {
                count = count
                    .checked_add(section.count)
                    .expect("virtual section row count overflow");
                (count, section)
            })
            .collect();
        Self { spans, count }
    }

    fn locate(&self, index: usize) -> (&ScrollSection<S>, usize) {
        let n = self.spans.partition_point(|(end, _)| *end <= index);
        let (end, section) = &self.spans[n];
        (section, index - (end - section.count))
    }
}

impl El {
    /// Window mixed blocks and variable-height rows together in one vertical
    /// [growth stack](El::growth) inside a [scroll viewport](El::scroll).
    ///
    /// Each block consumes one row. All sections share one initial height
    /// estimate, measured height index, scroll anchor and overscan budget.
    /// As with [`El::virtual_rows`], key checks can visit all items on a state
    /// change. Use [`El::virtual_rows_version`] if the key order has a revision.
    /// Row APIs such as [`El::virtual_sticky_headers`] and [`El::virtual_row_set_pos`]
    /// take global indices, including blocks.
    ///
    /// ```
    /// use hobel::{GrowthSpec, ScrollSection, ScrollSpec, col, text};
    /// let feed = col().key("feed").growth(GrowthSpec::default()).virtual_sections(48.0, [
    ///     ScrollSection::block("heading", |_: &()| text("Updates").h(72.0)),
    ///     ScrollSection::rows(100_000, |_: &(), i| format!("post-{i}").into(),
    ///         |_, i| text(format!("Post {i}")).h(48.0)),
    ///     ScrollSection::block("end", |_| text("End of feed")),
    /// ]);
    /// let page = col().h_full().scroll(ScrollSpec { stick_bottom: false }).child(feed);
    /// ```
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn virtual_sections<S: 'static>(
        self,
        estimated_row_height: f32,
        sections: impl IntoIterator<Item = ScrollSection<S>>,
    ) -> Self {
        let sections = Rc::new(Sections::new(sections));
        let keys = Rc::clone(&sections);
        self.virtual_rows(
            sections.count,
            estimated_row_height,
            move |s: &S, index| {
                let (section, local) = keys.locate(index);
                (section.key)(s, local)
            },
            move |s: &S, index| {
                let (section, local) = sections.locate(index);
                (section.build)(s, local)
            },
        )
    }
}

#[cfg(test)]
#[path = "sections_tests.rs"]
mod tests;
