//! Responsive view builder for [`FilePicker`].

use std::borrow::Cow;
use std::rc::Rc;

use hobel::{
    El, GrowthSpec, Icon, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, icon, row, spacer, text,
};

use super::{
    EntryKind, FILTER_INPUT_KEY, FilePickerEvent, FilePickerState, LIST_KEY, ListingState,
    NEW_FOLDER_INPUT_KEY, NewFolderState, PATH_INPUT_KEY, PathBarMode, PathSuggest, PickMode,
    Place, PlaceIcon, breadcrumbs, display_path, format_bytes, normalize_path,
};
use crate::{
    Badge, BadgeVariant, Button, ButtonVariant, ControlSize, Divider, IconButton,
    IconButtonVariant, Kit, SortDir, Spinner, TextInput, file_icon, glyphs,
};

const NARROW_BREAKPOINT: f32 = 560.0;
const SIDEBAR_WIDTH: f32 = 176.0;
const ROW_HEIGHT: f32 = 30.0;

static ICON_ARROW_LEFT: Icon = Icon {
    name: "fp-arrow-left",
    view: 16.0,
    body: r#"<path d="M10.5 3.5L6 8L10.5 12.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
static ICON_ARROW_UP: Icon = Icon {
    name: "fp-arrow-up",
    view: 16.0,
    body: r#"<path d="M8 12.5V3.5M4 7.5L8 3.5L12 7.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
static ICON_REFRESH: Icon = Icon {
    name: "fp-refresh",
    view: 16.0,
    body: r#"<path d="M13 8A5 5 0 1 1 11.5 4.5M13 2.5V5.5H10" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
static ICON_FOLDER_PLUS: Icon = Icon {
    name: "fp-folder-plus",
    view: 16.0,
    body: r#"<path d="M2 4.5C2 3.7 2.7 3 3.5 3H6.5L8 4.5H12.5C13.3 4.5 14 5.2 14 6V11.5C14 12.3 13.3 13 12.5 13H3.5C2.7 13 2 12.3 2 11.5V4.5Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><path d="M8 7V10.5M6.25 8.75H9.75" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
};
static ICON_EDIT: Icon = Icon {
    name: "fp-edit",
    view: 16.0,
    body: r#"<path d="M11 2.5L13.5 5L5.5 13H3V10.5L11 2.5Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/>"#,
};
static ICON_HOME: Icon = Icon {
    name: "fp-home",
    view: 16.0,
    body: r#"<path d="M2.5 7.5L8 2.5L13.5 7.5M4 6.5V13H7V9.5H9V13H12V6.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
static ICON_DRIVE: Icon = Icon {
    name: "fp-drive",
    view: 16.0,
    body: r#"<rect x="2.5" y="4" width="11" height="8" rx="1.5" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M2.5 9H13.5" stroke="currentColor" stroke-width="1.3"/><circle cx="10.8" cy="10.5" r="0.7" fill="currentColor"/>"#,
};
static ICON_SYMLINK: Icon = Icon {
    name: "fp-symlink",
    view: 16.0,
    body: r#"<path d="M6.5 9.5L12.5 3.5M8.5 3.5H12.5V7.5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M10.5 9.5V12.5H3.5V5.5H6.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
static ICON_ALERT: Icon = Icon {
    name: "fp-alert",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.4" fill="none"/><path d="M8 4.8V8.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/><circle cx="8" cy="11.2" r="0.8" fill="currentColor"/>"#,
};
static ICON_BOOKMARK: Icon = Icon {
    name: "fp-bookmark",
    view: 16.0,
    body: r#"<path d="M4 2.5H12V13.5L8 10.5L4 13.5V2.5Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/>"#,
};

type EventCb<S> = Rc<dyn Fn(&mut S, FilePickerEvent, &mut Tx)>;
type EditCb<S> = Rc<dyn for<'b> Fn(&'b mut S) -> &'b mut TextEdit>;

/// Owned snapshot of one visible row, captured by `virtual_rows` closures.
#[derive(Clone, Hash)]
struct RowView {
    name: String,
    path: String,
    kind: EntryKind,
    size: Option<u64>,
    badge: Option<String>,
    selected: bool,
    cursor: bool,
    muted: bool,
}

/// Responsive file and folder browser builder.
pub struct FilePicker<'a, S: 'static> {
    state: &'a FilePickerState,
    on_event: Option<EventCb<S>>,
    on_path_edit: Option<EditCb<S>>,
    on_filter_edit: Option<EditCb<S>>,
    on_new_folder_edit: Option<EditCb<S>>,
    width: Option<f32>,
    height: Option<f32>,
}

impl<'a, S: 'static> FilePicker<'a, S> {
    /// Creates a new file picker view bound to `state`.
    #[must_use]
    pub fn new(state: &'a FilePickerState) -> Self {
        Self {
            state,
            on_event: None,
            on_path_edit: None,
            on_filter_edit: None,
            on_new_folder_edit: None,
            width: None,
            height: None,
        }
    }

    /// Dispatches state machine events back to the application.
    #[must_use]
    pub fn on_event(mut self, f: impl Fn(&mut S, FilePickerEvent, &mut Tx) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Mutable lens to the path bar's [`TextEdit`].
    #[must_use]
    pub fn on_path_edit(mut self, f: impl for<'b> Fn(&'b mut S) -> &'b mut TextEdit + 'static) -> Self {
        self.on_path_edit = Some(Rc::new(f));
        self
    }

    /// Mutable lens to the search/filter [`TextEdit`].
    #[must_use]
    pub fn on_filter_edit(mut self, f: impl for<'b> Fn(&'b mut S) -> &'b mut TextEdit + 'static) -> Self {
        self.on_filter_edit = Some(Rc::new(f));
        self
    }

    /// Mutable lens to the inline new-folder [`TextEdit`].
    #[must_use]
    pub fn on_new_folder_edit(mut self, f: impl for<'b> Fn(&'b mut S) -> &'b mut TextEdit + 'static) -> Self {
        self.on_new_folder_edit = Some(Rc::new(f));
        self
    }

    /// Optional explicit width in points. Below `560.0`, Places switches from a left sidebar to a
    /// horizontal wrapping strip above the listing.
    #[must_use]
    pub const fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Optional explicit height in points.
    #[must_use]
    pub const fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Builds the complete picker element tree using semantic tokens from `k`.
    #[must_use]
    pub fn build(self, k: &Kit) -> El {
        let narrow = self.width.is_some_and(|w| w < NARROW_BREAKPOINT);
        let mut root = col().key("file-picker").fill(k.c.bg_base).radius(k.radius.lg).border(1.0, k.c.border_base).clip_rounded(k.radius.lg);
        root = match self.width { Some(w) => root.w(w), None => root.w_full() };
        root = match self.height { Some(h) => root.h(h), None => root.h_full() };
        root = root.shrink().min_h(0.0);

        root = root
            .child(self.build_header(k))
            .child(Divider::horizontal().build(k))
            .child(self.build_toolbar(k));

        if let Some(suggestions) = self.build_suggestions(k) {
            root = root.child(suggestions);
        }
        if let Some(new_folder_bar) = self.build_new_folder_bar(k) {
            root = root.child(new_folder_bar);
        }

        root = root
            .child(self.build_filter_row(k))
            .child(Divider::horizontal().build(k))
            .child(self.build_body(k, narrow))
            .child(Divider::horizontal().build(k))
            .child(self.build_footer(k));

        if let Some(cb) = self.on_event {
            root = root.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                cb(s, FilePickerEvent::Key(ev.clone()), tx);
                true
            });
        }
        root
    }

    fn emit(&self, event: FilePickerEvent) -> impl Fn(&mut S, &mut Tx) + 'static {
        let cb = self.on_event.clone();
        move |s: &mut S, tx: &mut Tx| {
            if let Some(f) = &cb {
                f(s, event.clone(), tx);
            }
        }
    }

    fn tool_btn(&self, k: &Kit, glyph: &'static Icon, label: &str, disabled: bool, event: FilePickerEvent) -> El {
        IconButton::new(glyph)
            .variant(IconButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .label(label)
            .disabled(disabled)
            .on_press_tx(self.emit(event))
            .build(k)
    }

    fn build_header(&self, k: &Kit) -> El {
        let mut titles = col().grow(1.0).shrink().min_w(0.0).gap(2.0).child(
            text(&self.state.config.title).font(k.ty.body_medium).color(k.c.text_base).truncate(),
        );
        if let Some(sub) = &self.state.config.subtitle {
            titles = titles.child(text(sub).font(k.ty.caption()).color(k.c.text_muted).truncate());
        }
        let close = self.tool_btn(k, k.glyph.close, "Close", false, FilePickerEvent::Cancel);
        row().key("fp-header").w_full().px(14.0).py(10.0).gap(8.0).center_y().child(titles).child(close)
    }

    fn build_toolbar(&self, k: &Kit) -> El {
        let hidden_icon = if self.state.show_hidden { &glyphs::EYE } else { &glyphs::EYE_OFF };
        let hidden_label = if self.state.show_hidden { "Hide hidden files" } else { "Show hidden files" };
        let hidden = IconButton::new(hidden_icon)
            .variant(IconButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .label(hidden_label)
            .pressed(self.state.show_hidden)
            .on_press_tx(self.emit(FilePickerEvent::ToggleHidden))
            .build(k);

        let mut bar = row()
            .key("fp-toolbar")
            .w_full()
            .px(10.0)
            .py(6.0)
            .gap(4.0)
            .center_y()
            .child(self.tool_btn(k, &ICON_ARROW_LEFT, "Back", !self.state.can_go_back(), FilePickerEvent::GoBack))
            .child(self.tool_btn(k, &glyphs::ARROW_RIGHT, "Forward", !self.state.can_go_forward(), FilePickerEvent::GoForward))
            .child(self.tool_btn(k, &ICON_ARROW_UP, "Parent folder", !self.state.can_go_parent(), FilePickerEvent::GoParent))
            .child(self.tool_btn(k, &ICON_REFRESH, "Refresh", false, FilePickerEvent::Refresh))
            .child(self.build_path_bar(k))
            .child(hidden);

        if self.state.config.allow_create_dir {
            let new_dir = IconButton::new(&ICON_FOLDER_PLUS)
                .variant(IconButtonVariant::GhostMuted)
                .control_size(ControlSize::Small)
                .label("New folder")
                .pressed(self.state.is_creating_folder())
                .on_press_tx(self.emit(FilePickerEvent::OpenNewFolder))
                .build(k);
            bar = bar.child(new_dir);
        }
        bar
    }

    fn build_path_bar(&self, k: &Kit) -> El {
        match &self.state.path_bar {
            PathBarMode::Breadcrumbs => {
                let crumbs = breadcrumbs(&self.state.path, self.state.home.as_deref());
                let last_idx = crumbs.len().saturating_sub(1);
                let mut trail = row().key("fp-crumbs").grow(1.0).shrink().min_w(0.0).gap(2.0).center_y().clip_rounded(0.0);
                for (i, (label, target)) in crumbs.into_iter().enumerate() {
                    if i > 0 {
                        trail = trail.child(icon(&glyphs::CHEVRON_RIGHT, 12.0).color(k.c.icon_faint).a11y_hidden());
                    }
                    let fg = if i == last_idx { k.c.text_base } else { k.c.text_muted };
                    let chip = k
                        .interactive(
                            row().key(format!("crumb-{i}")).role("button").px(5.0).h(22.0).center_y().radius(k.radius.xs).hit()
                                .child(text(label).font(k.ty.ui_compact).color(fg).nowrap()),
                        )
                        .on_press_tx(self.emit(FilePickerEvent::Navigate(target)));
                    trail = trail.child(chip);
                }
                trail = trail.child(
                    el().key("fp-crumb-fill").grow(1.0).h(22.0).hit().on_press_tx(self.emit(FilePickerEvent::StartPathEdit)),
                );
                let edit_btn = IconButton::new(&ICON_EDIT)
                    .variant(IconButtonVariant::GhostMuted)
                    .control_size(ControlSize::Mini)
                    .label("Edit path")
                    .shortcut("cmd+l")
                    .on_press_tx(self.emit(FilePickerEvent::StartPathEdit))
                    .build(k);

                row()
                    .key("fp-path-bar")
                    .grow(1.0).shrink().min_w(0.0).h(28.0).px(6.0).gap(4.0).center_y()
                    .fill(k.c.layer_01).border(1.0, k.c.border_base).radius(k.radius.sm)
                    .child(trail)
                    .child(edit_btn)
            }
            PathBarMode::Editing { input, .. } => {
                let mut field = TextInput::new(input)
                    .width(None).height(28.0).placeholder("Enter path…").label("Path")
                    .on_change(self.emit(FilePickerEvent::PathInputChanged))
                    .on_submit(self.emit(FilePickerEvent::CommitPathEdit));
                if let Some(lens) = self.on_path_edit.clone() {
                    field = field.on_edit(move |s: &mut S| lens(s));
                }
                if let Some(cb) = self.on_event.clone() {
                    field = field.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                        if matches!(ev.key, Key::Escape | Key::Up | Key::Down) {
                            cb(s, FilePickerEvent::Key(ev.clone()), tx);
                            true
                        } else {
                            false
                        }
                    });
                }
                row().key("fp-path-edit-wrap").grow(1.0).shrink().min_w(0.0).child(field.build(k).key(PATH_INPUT_KEY))
            }
        }
    }

    fn build_suggestions(&self, k: &Kit) -> Option<El> {
        let PathBarMode::Editing { suggest: PathSuggest::Shown { items, active }, .. } = &self.state.path_bar else {
            return None;
        };
        if items.is_empty() {
            return None;
        }
        let mut box_el = col().w_full().px(4.0).py(4.0).gap(2.0).fill(k.c.layer_02).border(1.0, k.c.border_base).radius(k.radius.sm);
        for (i, item) in items.iter().take(6).enumerate() {
            let is_active = *active == Some(i);
            let mut r = row()
                .key(format!("sug-{i}")).role("option").w_full().h(24.0).px(8.0).center_y().radius(k.radius.xs).hit()
                .child(
                    text(display_path(item, self.state.home.as_deref()))
                        .font(k.ty.mono)
                        .color(if is_active { k.c.text_base } else { k.c.text_muted })
                        .truncate(),
                );
            r = if is_active { r.fill(k.c.layer_03) } else { k.interactive(r) };
            box_el = box_el.child(r.on_press_tx(self.emit(FilePickerEvent::PickSuggestion(item.clone()))));
        }
        Some(col().key("fp-suggestions").w_full().px(10.0).pb(6.0).child(box_el))
    }

    fn build_new_folder_bar(&self, k: &Kit) -> Option<El> {
        let (input_opt, error_opt, creating) = match &self.state.new_folder {
            NewFolderState::Closed => return None,
            NewFolderState::Editing { input, error } => (Some(input.as_ref()), error.as_deref(), false),
            NewFolderState::Creating { .. } => (None, None, true),
        };
        let mut inner = row().w_full().gap(6.0).center_y().child(icon(&ICON_FOLDER_PLUS, 16.0).color(k.c.icon_muted).a11y_hidden());
        if let Some(input) = input_opt {
            let mut field = TextInput::new(input)
                .width(None).height(26.0).placeholder("New folder name…").label("New folder name")
                .invalid(error_opt.is_some())
                .on_submit(self.emit(FilePickerEvent::SubmitNewFolder));
            if let Some(lens) = self.on_new_folder_edit.clone() {
                field = field.on_edit(move |s: &mut S| lens(s));
            }
            if let Some(cb) = self.on_event.clone() {
                field = field.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    if matches!(ev.key, Key::Escape) {
                        cb(s, FilePickerEvent::CancelNewFolder, tx);
                        true
                    } else {
                        false
                    }
                });
            }
            inner = inner.child(row().grow(1.0).shrink().min_w(0.0).child(field.build(k).key(NEW_FOLDER_INPUT_KEY)));
        } else {
            inner = inner.child(
                row().grow(1.0).gap(6.0).center_y()
                    .child(Spinner::new().size(14.0).color(k.c.icon_muted).build(k))
                    .child(text("Creating folder…").font(k.ty.ui_compact).color(k.c.text_muted)),
            );
        }
        inner = inner
            .child(Button::new("Create").variant(ButtonVariant::Contrast).control_size(ControlSize::Small).disabled(creating).on_press_tx(self.emit(FilePickerEvent::SubmitNewFolder)).build(k))
            .child(Button::new("Cancel").variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).disabled(creating).on_press_tx(self.emit(FilePickerEvent::CancelNewFolder)).build(k));

        let mut wrap = col().key("fp-new-folder").w_full().px(10.0).py(6.0).gap(4.0).fill(k.c.layer_01).child(inner);
        if let Some(err) = error_opt {
            wrap = wrap.child(text(err).font(k.ty.caption()).color(k.c.danger.fg).wrap());
        }
        Some(wrap)
    }

    fn build_filter_row(&self, k: &Kit) -> El {
        let mut search = TextInput::new(&self.state.filter)
            .width(None).height(26.0).leading_icon(&glyphs::SEARCH).leading_icon_size(14.0)
            .placeholder("Filter…").label("Filter entries")
            .on_change(self.emit(FilePickerEvent::FilterChanged));
        if !self.state.filter.text.is_empty() {
            search = search.clear_button().on_action(self.emit(FilePickerEvent::ClearFilter));
        }
        if let Some(lens) = self.on_filter_edit.clone() {
            search = search.on_edit(move |s: &mut S| lens(s));
        }

        let count_label = match &self.state.listing {
            ListingState::Loaded { entries, .. } => {
                let shown = self.state.visible_entries().len();
                if shown == entries.len() { format!("{shown} items") } else { format!("{shown} / {}", entries.len()) }
            }
            ListingState::Loading { .. } => "Loading…".to_owned(),
            ListingState::Idle | ListingState::Error { .. } => "0 items".to_owned(),
        };
        let dir_icon = match self.state.sort_dir {
            SortDir::Ascending => &glyphs::CHEVRON_UP,
            SortDir::Descending => &glyphs::CHEVRON_DOWN,
        };
        let next_sort = self.state.sort_key.next();

        row()
            .key("fp-filter-row").w_full().px(10.0).py(6.0).gap(6.0).center_y()
            .child(row().grow(1.0).shrink().min_w(0.0).child(search.build(k).key(FILTER_INPUT_KEY)))
            .child(Badge::new(count_label).variant(BadgeVariant::Subtle).build(k))
            .child(Button::new(self.state.sort_key.label()).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).icon(dir_icon).help("Flip sort order").on_press_tx(self.emit(FilePickerEvent::SetSort(self.state.sort_key))).build(k))
            .child(Button::new(next_sort.label()).variant(ButtonVariant::GhostFaint).control_size(ControlSize::Small).help("Switch sort field").on_press_tx(self.emit(FilePickerEvent::SetSort(next_sort))).build(k))
    }

    fn build_body(&self, k: &Kit, narrow: bool) -> El {
        let listing = self.build_listing(k);
        if self.state.places.is_empty() {
            return col().key("fp-body").w_full().grow(1.0).min_h(0.0).child(listing);
        }
        if narrow {
            col().key("fp-body").w_full().grow(1.0).min_h(0.0)
                .child(self.build_places_strip(k))
                .child(Divider::horizontal().build(k))
                .child(listing)
        } else {
            row().key("fp-body").w_full().grow(1.0).min_h(0.0)
                .child(self.build_places_sidebar(k))
                .child(Divider::vertical().build(k))
                .child(listing)
        }
    }

    fn build_places_sidebar(&self, k: &Kit) -> El {
        let mut items = col().w_full().px(6.0).py(6.0).gap(2.0);
        for (i, place) in self.state.places.iter().enumerate() {
            items = items.child(self.build_place_row(k, i, place, false));
        }
        col().key("fp-places-sidebar").w(SIDEBAR_WIDTH).h_full().min_h(0.0).fill(k.c.layer_01).scroll(ScrollSpec { stick_bottom: false }).child(items)
    }

    fn build_places_strip(&self, k: &Kit) -> El {
        let mut strip = row().key("fp-places-strip").w_full().px(10.0).py(6.0).gap(4.0).flex_wrap().fill(k.c.layer_01);
        for (i, place) in self.state.places.iter().enumerate() {
            strip = strip.child(self.build_place_row(k, i, place, true));
        }
        strip
    }

    fn build_place_row(&self, k: &Kit, index: usize, place: &Place, compact: bool) -> El {
        let active = normalize_path(&place.path) == self.state.path;
        let icon_color = if active { k.c.icon_accent } else { k.c.icon_muted };
        let fg = if active { k.c.text_base } else { k.c.text_muted };

        let mut content = row()
            .key(format!("place-{index}")).role("button").gap(6.0).px(8.0)
            .h(if compact { 24.0 } else { 28.0 }).center_y().radius(k.radius.sm).hit()
            .child(icon(place_icon(place.icon), 14.0).color(icon_color).a11y_hidden());
        if !compact {
            content = content.w_full();
        }
        let mut label_col = col().shrink().min_w(0.0).child(
            text(&place.label).font(if active { k.ty.ui_medium } else { k.ty.ui_compact }).color(fg).truncate(),
        );
        if !compact && let Some(sub) = &place.subtitle {
            label_col = label_col.child(text(sub).font(k.ty.caption()).color(k.c.text_faint).truncate());
        }
        let styled = if active { content.child(label_col).fill(k.c.layer_03) } else { k.interactive(content.child(label_col)) };
        styled.on_press_tx(self.emit(FilePickerEvent::Navigate(place.path.clone())))
    }

    fn build_listing(&self, k: &Kit) -> El {
        let container = col().key(LIST_KEY).grow(1.0).shrink().min_w(0.0).min_h(0.0).h_full();
        match &self.state.listing {
            ListingState::Idle | ListingState::Loading { .. } => container.center().child(
                row().gap(8.0).center_y()
                    .child(Spinner::new().size(18.0).color(k.c.icon_muted).build(k))
                    .child(text("Loading…").font(k.ty.ui).color(k.c.text_muted)),
            ),
            ListingState::Error { message, .. } => {
                let callout = col()
                    .key("fp-error").w_full().max_w(440.0).px(12.0).py(12.0).gap(10.0)
                    .fill(k.c.danger.bg).border(1.0, k.c.danger.border).radius(k.radius.md).clip_soft(0.0)
                    .child(
                        row().w_full().min_w(0.0).gap(8.0)
                            .child(icon(&ICON_ALERT, 16.0).color(k.c.danger.icon).a11y_hidden())
                            .child(
                                text(message).font(k.ty.ui_compact).color(k.c.danger.fg)
                                    .selectable(true).selection_color(k.selection()).wrap().grow(1.0).shrink().min_w(0.0),
                            ),
                    )
                    .child(
                        row().gap(6.0)
                            .child(Button::new("Copy").variant(ButtonVariant::Outline).control_size(ControlSize::Small).icon(&glyphs::COPY).on_press_tx(self.emit(FilePickerEvent::CopyText(message.clone()))).build(k))
                            .child(Button::new("Retry").variant(ButtonVariant::Neutral).control_size(ControlSize::Small).icon(&ICON_REFRESH).on_press_tx(self.emit(FilePickerEvent::Refresh)).build(k)),
                    );
                container.center().px(16.0).py(16.0).child(callout)
            }
            ListingState::Loaded { .. } => {
                let visible = self.state.visible_entries();
                if visible.is_empty() {
                    let filtered = !self.state.filter.text.trim().is_empty();
                    let msg = if filtered { "No matching items" } else { "This folder is empty" };
                    let mut empty = col().key("fp-empty").center().gap(8.0).child(text(msg).font(k.ty.ui).color(k.c.text_muted));
                    if filtered {
                        empty = empty.child(Button::new("Clear filter").variant(ButtonVariant::Outline).control_size(ControlSize::Small).on_press_tx(self.emit(FilePickerEvent::ClearFilter)).build(k));
                    }
                    return container.center().px(16.0).py(16.0).child(empty);
                }

                let rows_data: Rc<Vec<RowView>> = Rc::new(
                    visible.iter().enumerate().map(|(i, e)| RowView {
                        name: e.name.clone(),
                        path: e.path.clone(),
                        kind: e.kind,
                        size: e.size,
                        badge: e.badge.clone(),
                        selected: self.state.selected.contains(&e.path),
                        cursor: self.state.cursor == Some(i),
                        muted: self.state.config.mode == PickMode::Folder && !e.is_dir(),
                    }).collect(),
                );
                let count = rows_data.len();
                let kit = Rc::new(k.clone());
                let cb = self.on_event.clone();
                let (keys_data, build_data) = (Rc::clone(&rows_data), Rc::clone(&rows_data));
                let version = (
                    self.state.path.clone(),
                    self.state.sort_key,
                    self.state.sort_dir,
                    self.state.show_hidden,
                    self.state.cursor,
                    self.state.selected.clone(),
                    count,
                );

                let vrows = col()
                    .key("fp-rows").w_full().growth(GrowthSpec::default())
                    .virtual_rows(
                        count,
                        ROW_HEIGHT,
                        move |_: &S, i| Cow::Owned(keys_data.get(i).map_or_else(|| format!("row-{i}"), |r| r.path.clone())),
                        move |_: &S, i| build_data.get(i).map_or_else(|| el().h(ROW_HEIGHT), |rv| build_entry_row(&kit, i, rv, cb.clone())),
                    )
                    .virtual_rows_version(version);
                container.scroll(ScrollSpec { stick_bottom: false }).child(vrows)
            }
        }
    }

    fn build_footer(&self, k: &Kit) -> El {
        let targets = self.state.confirm_targets();
        let summary = match targets.len() {
            0 => display_path(&self.state.path, self.state.home.as_deref()),
            1 => display_path(&targets[0], self.state.home.as_deref()),
            n => format!("{n} files selected"),
        };
        let confirm_text = self.state.config.confirm_label.clone().unwrap_or_else(|| match self.state.config.mode {
            PickMode::Folder => "Select folder".to_owned(),
            PickMode::File => "Open".to_owned(),
            PickMode::Files if targets.len() > 1 => format!("Open {} files", targets.len()),
            PickMode::Files => "Open".to_owned(),
        });
        let cancel_text = self.state.config.cancel_label.clone().unwrap_or_else(|| "Cancel".to_owned());

        let summary_el = text(summary).font(k.ty.mono).color(k.c.text_muted)
            .selectable(true).selection_color(k.selection()).truncate().grow(1.0).shrink().min_w(0.0);

        row()
            .key("fp-footer").w_full().px(12.0).py(10.0).gap(8.0).center_y()
            .child(summary_el)
            .child(Button::new(cancel_text).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press_tx(self.emit(FilePickerEvent::Cancel)).build(k))
            .child(Button::new(confirm_text).variant(ButtonVariant::Contrast).control_size(ControlSize::Regular).disabled(!self.state.can_confirm()).on_press_tx(self.emit(FilePickerEvent::Confirm)).build(k))
    }
}

fn build_entry_row<S: 'static>(k: &Kit, index: usize, item: &RowView, on_event: Option<EventCb<S>>) -> El {
    let icon_color = if item.selected {
        k.c.icon_accent
    } else if item.kind == EntryKind::Dir {
        k.c.icon_base
    } else if item.muted {
        k.c.icon_faint
    } else {
        k.c.icon_muted
    };
    let text_color = if item.muted { k.c.text_faint } else { k.c.text_base };

    let mut r = row()
        .key(format!("fp-row-{}", item.path))
        .role("option").focus_selected(item.selected).w_full().h(ROW_HEIGHT).px(10.0).gap(8.0).center_y().hit()
        .child(icon(entry_icon(item), 16.0).color(icon_color).a11y_hidden())
        .child(
            text(&item.name)
                .font(if item.kind == EntryKind::Dir { k.ty.ui_medium } else { k.ty.ui_compact })
                .color(text_color).truncate().shrink().min_w(0.0),
        );
    if let Some(badge) = &item.badge {
        r = r.child(Badge::new(badge).variant(BadgeVariant::Neutral).build(k));
    }
    r = r.child(spacer());
    if let Some(size) = item.size {
        r = r.child(
            text(format_bytes(size)).font(k.ty.mono).color(if item.muted { k.c.text_faint } else { k.c.text_muted }).nowrap(),
        );
    }
    if item.kind == EntryKind::Dir && let Some(cb) = &on_event {
        let cb_open = Rc::clone(cb);
        r = r.child(
            IconButton::new(&glyphs::CHEVRON_RIGHT)
                .variant(IconButtonVariant::Ghost)
                .control_size(ControlSize::Mini)
                .label(format!("Open {}", item.name))
                .help("Open folder")
                .on_press_tx(move |s: &mut S, tx: &mut Tx| cb_open(s, FilePickerEvent::ActivateIndex(index), tx))
                .build(k),
        );
    }
    r = if item.selected { r.fill(k.c.layer_03) } else { k.interactive(r) };
    if item.cursor {
        r = r.outline(1.0, -1.0, k.c.border_focus);
    }
    if let Some(cb) = on_event {
        let cb_press = Rc::clone(&cb);
        r = r
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                let mods = tx.mods();
                cb_press(s, FilePickerEvent::SelectIndex { index, toggle: mods.cmd || mods.ctrl, range: mods.shift }, tx);
            })
            .on_double_press_tx(move |s: &mut S, tx: &mut Tx| cb(s, FilePickerEvent::ActivateIndex(index), tx));
    }
    r
}

fn entry_icon(item: &RowView) -> &'static Icon {
    match item.kind {
        EntryKind::Dir => &glyphs::FOLDER,
        EntryKind::Symlink => &ICON_SYMLINK,
        EntryKind::File => file_icon(&item.name),
    }
}

fn place_icon(icon_kind: PlaceIcon) -> &'static Icon {
    match icon_kind {
        PlaceIcon::Home => &ICON_HOME,
        PlaceIcon::Root | PlaceIcon::Drive => &ICON_DRIVE,
        PlaceIcon::Folder => &glyphs::FOLDER,
        PlaceIcon::Recent => &glyphs::CLOCK,
        PlaceIcon::Bookmark => &ICON_BOOKMARK,
    }
}
