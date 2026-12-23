//! Virtualized-by-default scrollable list builder (`ListView`) backed directly by
//! [`El::virtual_rows`](hobel::El::virtual_rows).
//!
//! Only the rows intersecting the scroll viewport plus overscan are built and mounted, so a
//! 10,000-row list costs the same per commit and per scroll frame as a 20-row list without
//! requiring app authors to wire `.scroll(...)`, `.growth(...)`, and `.virtual_rows(...)` by hand.

use std::borrow::Cow;

use hobel::{col, El, GrowthSpec, ScrollSpec};

type KeyFn<S> = Box<dyn for<'a> Fn(&'a S, usize) -> Cow<'a, str>>;
type BuildFn<S> = Box<dyn Fn(&S, usize) -> El>;

/// Scrollable, virtualized-by-default vertical list builder.
///
/// ```
/// # use std::borrow::Cow;
/// # use hobel::{El, text};
/// # use hobel_kit::ListView;
/// # struct App { items: Vec<String> }
/// # let s = App { items: vec!["One".into(), "Two".into()] };
/// let list: El = ListView::builder(
///     "feed",
///     s.items.len(),
///     56.0,
///     |s: &App, i| Cow::Borrowed(s.items[i].as_str()),
///     |s: &App, i| text(&s.items[i]),
/// )
/// .gap(8.0)
/// .padding(12.0)
/// .build();
/// # let _ = list;
/// ```
pub struct ListView<S: 'static> {
    key: String,
    count: usize,
    estimated_row_height: f32,
    key_fn: KeyFn<S>,
    build_fn: BuildFn<S>,
    gap: f32,
    padding: [f32; 4],
    stick_bottom: bool,
    overscan: Option<(f32, f32)>,
    version: Option<u64>,
    append_only: bool,
    selected_row: Option<String>,
    grow: bool,
    header: Option<El>,
    footer: Option<El>,
}

impl<S: 'static> ListView<S> {
    /// Creates a virtualized vertical list of `count` rows with `estimated_row_height` (pt).
    ///
    /// `key` returns a stable per-item key for index `i`; `build` runs only for rows inside the
    /// mounted viewport window plus overscan.
    pub fn builder(
        key: impl Into<String>,
        count: usize,
        estimated_row_height: f32,
        key_fn: impl for<'a> Fn(&'a S, usize) -> Cow<'a, str> + 'static,
        build_fn: impl Fn(&S, usize) -> El + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            count,
            estimated_row_height: estimated_row_height.max(1.0),
            key_fn: Box::new(key_fn),
            build_fn: Box::new(build_fn),
            gap: 0.0,
            padding: [0.0; 4],
            stick_bottom: false,
            overscan: None,
            version: None,
            append_only: false,
            selected_row: None,
            grow: true,
            header: None,
            footer: None,
        }
    }

    /// Sets vertical spacing between rows in logical points.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.0);
        self
    }

    /// Sets uniform inner padding around the scrollable content in logical points.
    pub fn padding(mut self, pad: f32) -> Self {
        let p = pad.max(0.0);
        self.padding = [p; 4];
        self
    }

    /// Sets horizontal and vertical inner padding `[x, y]` in logical points.
    pub fn padding_xy(mut self, x: f32, y: f32) -> Self {
        let (x, y) = (x.max(0.0), y.max(0.0));
        self.padding = [y, x, y, x];
        self
    }

    /// Keeps the viewport pinned to the bottom when new rows arrive (e.g. chat/log feeds).
    pub fn stick_bottom(mut self, stick: bool) -> Self {
        self.stick_bottom = stick;
        self
    }

    /// Forwards [`El::virtual_overscan`](hobel::El::virtual_overscan), setting how many viewports
    /// of rows stay mounted on each side (`overscan`, default `2.0`) and how close the viewport
    /// may come to the mounted edge before shifting (`edge`, default `1.75`).
    pub fn overscan(mut self, overscan: f32, edge: f32) -> Self {
        self.overscan = Some((overscan, edge));
        self
    }

    /// Supplies a structural version hash so unchanged list keys skip scanning on `Remount`.
    pub fn version(mut self, version: impl std::hash::Hash) -> Self {
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        version.hash(&mut h);
        self.version = Some(h.finish());
        self
    }

    /// Hints that rows are only appended at the end, enabling an O(new rows) key scan.
    pub fn append_only(mut self) -> Self {
        self.append_only = true;
        self
    }

    /// Names the currently selected row key for `El::virtual_selected_row`.
    pub fn selected_row(mut self, key: impl Into<String>) -> Self {
        self.selected_row = Some(key.into());
        self
    }

    /// Controls whether the outer scroll viewport sets `.grow(1.0)` (default `true`).
    pub fn grow(mut self, grow: bool) -> Self {
        self.grow = grow;
        self
    }

    /// Optional header element scrolled above the virtualized rows.
    pub fn header(mut self, header: El) -> Self {
        self.header = Some(header);
        self
    }

    /// Optional footer element scrolled below the virtualized rows.
    pub fn footer(mut self, footer: El) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Builds the scrollable, virtualized list element.
    pub fn build(self) -> El {
        let key_fn = self.key_fn;
        let build_fn = self.build_fn;
        let mut rows =
            col().key(format!("{}-rows", self.key)).w_full().gap(self.gap).growth(GrowthSpec::default()).virtual_rows(
                self.count,
                self.estimated_row_height,
                move |s: &S, i| key_fn(s, i),
                move |s: &S, i| build_fn(s, i),
            );
        if let Some((overscan, edge)) = self.overscan {
            rows = rows.virtual_overscan(overscan, edge);
        }
        if let Some(version) = self.version {
            rows = rows.virtual_rows_version(version);
        }
        if self.append_only {
            rows = rows.virtual_rows_append_only();
        }
        if let Some(selected) = self.selected_row {
            rows = rows.virtual_selected_row(Some(selected.as_str()));
        }

        let mut content = col()
            .key(format!("{}-content", self.key))
            .w_full()
            .pt(self.padding[0])
            .pr(self.padding[1])
            .pb(self.padding[2])
            .pl(self.padding[3]);
        if let Some(header) = self.header {
            content = content.child(header);
        }
        content = content.child(rows);
        if let Some(footer) = self.footer {
            content = content.child(footer);
        }

        let mut viewport = col()
            .key(self.key)
            .role("list")
            .w_full()
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: self.stick_bottom })
            .child(content);
        if self.grow {
            viewport = viewport.grow(1.0);
        }
        viewport
    }
}
