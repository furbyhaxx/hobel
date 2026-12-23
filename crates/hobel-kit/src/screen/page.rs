use hobel::{col, icon, row, text, El, ScrollSpec};

use super::{Adaptive, STANDARD_WIDTH};
use crate::{Acts, ControlSize, IconButton, IconButtonVariant, Kit};

/// A scrolling screen: title, optional subtitle, actions and content, with the margins, type sizes
/// and maximum width its room calls for. Put it in a [`Scaffold`](crate::Scaffold).
///
/// ```
/// # use hobel::text;
/// # use hobel_kit::{Adaptive, Brand, Screen, Section};
/// # let k = Brand::new(230.0).kit_for(false, false);
/// # let a = Adaptive::for_width(390.0, true);
/// let today = Screen::new("today", "Today")
///     .subtitle("Wednesday, 23 December")
///     .child(Section::new("Habits").child(text("Read 20 pages")).build(&k))
///     .build(&k, &a);
/// ```
pub struct Screen {
    key: String,
    title: String,
    subtitle: Option<String>,
    back: Option<(String, Acts)>,
    actions: Vec<El>,
    toolbar: Option<El>,
    children: Vec<El>,
    max_width: f32,
    scroll: bool,
}

impl Screen {
    /// Creates a screen. `key` names it for scroll state and must differ between screens.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            subtitle: None,
            back: None,
            actions: Vec::new(),
            toolbar: None,
            children: Vec::new(),
            max_width: STANDARD_WIDTH,
            scroll: true,
        }
    }

    /// A line of secondary text under the title: a date, a count, a status.
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = crate::nonblank(text);
        self
    }

    /// Adds a labelled back button before the title.
    pub fn on_back<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press(f);
        self.back = Some((label.into(), acts));
        self
    }

    /// Adds an action at the title's trailing end. On phones prefer an
    /// [`IconButton`](crate::IconButton) and keep to two.
    pub fn action(mut self, action: El) -> Self {
        self.actions.push(action);
        self
    }

    /// Pins search, filters or segments under the title. They stay put while the content scrolls.
    pub fn toolbar(mut self, toolbar: El) -> Self {
        self.toolbar = Some(toolbar);
        self
    }

    /// Appends content, spaced as a [`Section`](crate::Section).
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    /// Appends several children.
    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(children);
        self
    }

    /// Narrows the content to a comfortable reading and form width (680 pt), for settings,
    /// forms and articles.
    pub fn narrow(mut self) -> Self {
        self.max_width = 680.0;
        self
    }

    /// Lets the content use the whole width, for tables, boards and canvases.
    pub fn wide(mut self) -> Self {
        self.max_width = f32::INFINITY;
        self
    }

    /// Leaves scrolling to the content, which then fills the space under the header: a virtual
    /// list, a chat transcript, a terminal.
    pub fn fixed(mut self) -> Self {
        self.scroll = false;
        self
    }

    /// Builds the screen for the room in `a`.
    pub fn build(self, k: &Kit, a: &Adaptive) -> El {
        let gutter = a.gutter();
        let width = self.max_width;
        let measure = move |e: El| {
            let e = e.w_full().px(gutter);
            let e = if width.is_finite() { e.max_w(width) } else { e };
            col().w_full().items_center().child(e)
        };
        let title_font = if a.is_compact() || self.back.is_none() { k.ty.title() } else { k.ty.heading() };
        let copy = col()
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .child(
                text(self.title.clone())
                    .key("screen-title")
                    .role("heading")
                    .font(title_font)
                    .color(k.c.text_base)
                    .w_full()
                    .wrap(),
            )
            .children(
                self.subtitle.map(|s| text(s).font(k.ty.body).color(k.c.text_muted).w_full().wrap()),
            );
        let back = self.back.map(|(label, acts)| {
            let size = k.icon_button_metrics(ControlSize::Regular);
            let button = row()
                .key("screen-back")
                .size(size.size, size.size)
                .center()
                .radius(size.radius)
                .role("button")
                .label(label)
                .child(icon(&crate::glyphs::CHEVRON_LEFT, size.icon * 1.4).mirror_in_rtl().color(k.c.icon_base).a11y_hidden());
            acts.apply(k.focus_ring(k.interactive(button), 2.0, 0.0), true).ml(-8.0)
        });
        let has_actions = !self.actions.is_empty();
        let header = row()
            .w_full()
            .min_h(44.0)
            .gap(if back.is_some() { 4.0 } else { 12.0 })
            .center_y()
            .children(back)
            .child(copy)
            .children(has_actions.then(|| row().gap(8.0).center_y().children(self.actions)));
        let header = measure(col().gap(16.0).pt(16.0).pb(12.0).child(header).children(self.toolbar));

        let content = col().gap(if a.is_compact() { 24.0 } else { 28.0 }).children(self.children);
        let body = if self.scroll {
            col()
                .key(format!("{}-scroll", self.key))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_margin(crate::controls::text_input::CARET_MARGIN)
                .child(measure(content.pt(8.0).pb(if a.is_compact() { 96.0 } else { 40.0 })))
        } else {
            let content = content.h_full().w_full().px(gutter);
            let content = if width.is_finite() { content.max_w(width) } else { content };
            col().w_full().grow(1.0).min_h(0.0).items_center().child(content)
        };
        col().key(self.key).w_full().h_full().min_h(0.0).child(header).child(body)
    }
}

impl IconButton {
    /// A quiet icon button for a [`Screen`]'s header or a row's trailing end. The label is read by
    /// assistive technology and shown as a tooltip.
    pub fn quiet(icon: &'static hobel::Icon, label: impl Into<String>) -> Self {
        IconButton::new(icon).variant(IconButtonVariant::GhostMuted).label(label)
    }
}
