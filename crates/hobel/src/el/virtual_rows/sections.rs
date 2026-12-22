//! Map a shared virtual row window to section-local indices. Pixel offsets,
//! measured sizes and anchor corrections stay in the existing virtual list.

use std::borrow::Cow;
use std::rc::Rc;

use crate::El;

type RowKey<S> = dyn for<'a> Fn(&'a S, usize) -> Cow<'a, str>;
type Build<S> = dyn Fn(&S, usize) -> El;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Block,
    Header,
    Grid,
    Rows { preceding: usize },
}

/// A lazy part of an [`El::virtual_sections`] stack with window state `S`.
/// Keys must be stable and unique across the whole stack, including blocks.
pub struct ScrollSection<S> {
    count: usize,
    kind: Kind,
    key: Box<RowKey<S>>,
    build: Box<Build<S>>,
}

impl<S> ScrollSection<S> {
    /// One keyed block, such as a banner or footer. The builder runs only
    /// when the virtual window needs the block, just like a single row.
    pub fn block(key: impl Into<String>, build: impl Fn(&S) -> El + 'static) -> Self {
        let key = key.into();
        Self {
            kind: Kind::Block,
            ..Self::rows(1, move |_, _| Cow::Owned(key.clone()), move |s, _| build(s))
        }
    }

    /// One block pinned at the top until the next sticky header pushes it out.
    /// Uses [`El::virtual_sticky_headers`]. Calling that builder afterwards
    /// overrides the generated header indices.
    pub fn sticky_header(key: impl Into<String>, build: impl Fn(&S) -> El + 'static) -> Self {
        Self::header(key, crate::el::SectionHeader::Pinned, build)
    }

    /// A measured header that scrolls away until its bottom `min_height`
    /// points remain pinned. Place persistent controls at the bottom.
    pub fn collapsing_header(
        key: impl Into<String>,
        min_height: f32,
        build: impl Fn(&S) -> El + 'static,
    ) -> Self {
        Self::sticky_header(key, move |s| {
            build(s).sticky_top_showing(min_height.max(0.0))
        })
    }

    /// Like [`Self::collapsing_header`], but reversing the scroll immediately
    /// reveals the header, even far from the start of its section.
    pub fn floating_header(
        key: impl Into<String>,
        min_height: f32,
        build: impl Fn(&S) -> El + 'static,
    ) -> Self {
        Self::header(key, crate::el::SectionHeader::Floating, move |s| {
            build(s).sticky_top_showing(min_height.max(0.0))
        })
    }

    fn header(
        key: impl Into<String>,
        mode: crate::el::SectionHeader,
        build: impl Fn(&S) -> El + 'static,
    ) -> Self {
        Self {
            kind: Kind::Header,
            ..Self::block(key, move |s| {
                let mut el = build(s);
                el.cold_mut()
                    .sticky
                    .get_or_insert_with(Default::default)
                    .section = Some(mode);
                el
            })
        }
    }

    /// A lazy grid with fixed-height rows and equal-width columns. The last
    /// row keeps its empty tracks without building placeholder cells.
    ///
    /// Each row occupies one stack index, keyed `"{name}:row:{row}"` (zero-based).
    /// Use that key with [`crate::Tx::scroll_into_view`] to reveal an unmounted
    /// cell. Cell builders and keys use section-local item indices. Stable cell
    /// keys preserve identity within a row. Moving to another row reparents a cell.
    /// Set an item role such as `"listitem"` on each cell for section-wide
    /// accessibility positions. Explicit [`El::position_in_set`] takes precedence.
    ///
    /// Zero columns and invalid heights fall back to one.
    ///
    /// # Panics
    ///
    /// Panics if the column count exceeds [`u16::MAX`].
    pub fn grid(
        name: impl Into<String>,
        count: usize,
        columns: usize,
        row_height: f32,
        key: impl for<'a> Fn(&'a S, usize) -> Cow<'a, str> + 'static,
        build: impl Fn(&S, usize) -> El + 'static,
    ) -> Self {
        let name = name.into();
        let columns = columns.max(1);
        assert!(
            u16::try_from(columns).is_ok(),
            "too many columns in a virtual grid section"
        );
        let height = if row_height.is_finite() {
            row_height.max(1.0)
        } else {
            1.0
        };
        Self {
            kind: Kind::Grid,
            ..Self::rows(
                count.div_ceil(columns),
                move |_, row| format!("{name}:row:{row}").into(),
                move |s, row| {
                    let start = row * columns;
                    let end = start.saturating_add(columns).min(count);
                    crate::col()
                        .role("group")
                        .w_full()
                        .h(height)
                        .equal_columns(columns)
                        .children((start..end).map(|i| {
                            let cell = build(s, i).key(key(s, i).into_owned());
                            if super::eager_row_kind(&cell) == super::EagerRowKind::Item
                                && cell.cold.a11y.more.as_ref().and_then(|m| m.set).is_none()
                            {
                                cell.position_in_set(i + 1, count)
                            } else {
                                cell
                            }
                        }))
                },
            )
        }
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
            kind: Kind::Rows { preceding: 0 },
            key: Box::new(key),
            build: Box::new(build),
        }
    }
}

struct Sections<S> {
    // Exclusive ends. A section occupies [previous_end, end).
    spans: Vec<(usize, ScrollSection<S>)>,
    count: usize,
    items: usize,
}

impl<S> Sections<S> {
    fn new(sections: impl IntoIterator<Item = ScrollSection<S>>) -> Self {
        let mut count = 0usize;
        let mut items = 0usize;
        let spans = sections
            .into_iter()
            .map(|mut section| {
                count = count
                    .checked_add(section.count)
                    .expect("virtual section row count overflow");
                if let Kind::Rows { preceding } = &mut section.kind {
                    *preceding = items;
                    items += section.count;
                }
                (count, section)
            })
            .collect();
        Self {
            spans,
            count,
            items,
        }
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
    /// Each block, sticky header and packed grid row consumes one row. All sections share one initial height
    /// estimate, measured height index, scroll anchor and overscan budget.
    /// As with [`El::virtual_rows`], key checks can visit all items on a state
    /// change. Use [`El::virtual_rows_version`] if the key order has a revision.
    /// Row APIs such as [`El::virtual_sticky_headers`] and [`El::virtual_row_set_pos`]
    /// take global indices, including blocks. For accessibility, row runs
    /// form one set excluding blocks, headers and grids. Each grid is its own
    /// set. Supply [`El::virtual_row_set_pos`] to override the default mapping.
    ///
    /// ```
    /// use hobel::{GrowthSpec, ScrollSection, ScrollSpec, col, text};
    /// let feed = col().key("feed").growth(GrowthSpec::default()).virtual_sections(48.0, [
    ///     ScrollSection::sticky_header("heading", |_: &()| text("Updates").h(72.0)),
    ///     ScrollSection::grid("photos", 10_000, 3, 64.0,
    ///         |_: &(), i| format!("photo-{i}").into(),
    ///         |_: &(), i| text(format!("Photo {i}")).role("listitem")),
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
        let mut stack = self;
        let mut headers = sections
            .spans
            .iter()
            .filter(|(_, section)| section.kind == Kind::Header)
            .map(|(end, _)| *end - 1)
            .peekable();
        if headers.peek().is_some() {
            let existing = stack.cold.virtual_sticky_headers.clone();
            stack = stack.virtual_sticky_headers(
                headers.chain(existing.iter().flat_map(|v| v.iter().copied())),
            );
        }
        if sections.items != sections.count && stack.cold.virtual_row_set_pos.is_none() {
            let positions = Rc::clone(&sections);
            stack = stack.virtual_row_set_pos(move |i| {
                let (section, local) = positions.locate(i);
                match section.kind {
                    Kind::Rows { preceding } => {
                        Some((preceding + local + 1, Some(positions.items)))
                    }
                    _ => None,
                }
            });
        }
        // Keep empty sections in the index so ordinals match the caller's
        // sequence. Binary search skips duplicate exclusive ends.
        let ends = sections
            .spans
            .iter()
            .map(|(end, _)| *end)
            .collect::<Rc<[_]>>();
        let mut stack = stack.virtual_rows(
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
        );
        let source = stack
            .cold_mut()
            .virtual_rows
            .as_mut()
            .and_then(Rc::get_mut)
            .expect("new virtual row source is unique");
        source.section_ends = Some(ends);
        stack
    }
}

#[cfg(test)]
#[path = "sections_tests.rs"]
mod tests;
