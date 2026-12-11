use crate::{FluentTheme, FluentTransition};
use hobel::{Cursor, El, TextStyle, Tx, el, icon, row, text};
use hobel_kit::{Kit, Menu, MenuItem, OverflowGroup, fit_overflow, headless};

type Navigate<S> = Box<dyn Fn(&mut S, &mut Tx)>;

/// An actionable ancestor in a breadcrumb. Render the current location as a heading.
pub fn breadcrumb_link<S: 'static>(
    key: &str,
    label: &str,
    theme: &FluentTheme,
    go: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    styled_link(key, label, FluentTheme::TITLE, theme, go)
}

fn styled_link<S: 'static>(
    key: &str,
    label: &str,
    style: TextStyle,
    theme: &FluentTheme,
    go: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    headless::Button::new(
        row()
            .key(key)
            .center_y()
            .min_h(32.0)
            .min_w(0.0)
            .max_w_frac(0.42)
            .shrink()
            .radius(4.0)
            .cursor(hobel::Cursor::Pointer)
            .hover_fill(theme.hover())
            .press_fill(theme.pressed)
            .hover_group_pointer()
            .focus_ring(2.0, 0.0, theme.focus())
            .child(
                text(label)
                    .font(style)
                    .color(theme.secondary_text())
                    .min_w(0.0)
                    .shrink()
                    .truncate()
                    .help_when_truncated(label)
                    .group_color(if theme.forced_colors() {
                        theme.selected_text()
                    } else {
                        theme.text()
                    }),
            ),
    )
    .label(label)
    .on_press_tx(go)
    .build()
}

/// A named breadcrumb destination that can appear in the strip or in its overflow menu.
pub struct BreadcrumbItem<S> {
    key: String,
    label: String,
    navigate: Navigate<S>,
}

impl<S: 'static> BreadcrumbItem<S> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        navigate: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            navigate: Box::new(navigate),
        }
    }

    fn link(self, theme: &FluentTheme, style: TextStyle) -> El {
        styled_link(&self.key, &self.label, style, theme, self.navigate)
    }
}

/// Overflow for a breadcrumb with several ancestors. The open menu keeps its anchor on resize.
pub struct BreadcrumbOverflow<S> {
    key: String,
    label: String,
    state: headless::DisclosureState,
    access: fn(&mut S) -> &mut headless::DisclosureState,
}

impl<S: 'static> BreadcrumbOverflow<S> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        state: headless::DisclosureState,
        access: fn(&mut S) -> &mut headless::DisclosureState,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            state,
            access,
        }
    }

    /// When space is limited, keep the first ancestor and put the rest in the menu.
    /// Supply a localized overflow label, optionally including the hidden item count.
    /// Mount any emitted overlay children at the window root.
    pub fn build(
        self,
        ancestors: Vec<BreadcrumbItem<S>>,
        collapse: bool,
        theme: &FluentTheme,
        kit: &Kit,
        layer: &mut Vec<El>,
    ) -> Vec<El> {
        let mut visible = vec![true; ancestors.len()];
        if ancestors.len() >= 2 && (collapse || self.state.is_open()) {
            visible[1..].fill(false);
        }
        self.build_fitted(ancestors, visible, theme, kit, layer)
    }

    /// Fit ancestor labels in the available width after reserving the current heading.
    pub fn build_with_width(
        self,
        ancestors: Vec<BreadcrumbItem<S>>,
        available: f32,
        text_scale: f32,
        theme: &FluentTheme,
        kit: &Kit,
        layer: &mut Vec<El>,
    ) -> Vec<El> {
        let groups: Vec<_> = ancestors
            .iter()
            .enumerate()
            .map(|(index, item)| OverflowGroup {
                width: hobel::text::measure(&item.label, &[], FluentTheme::TITLE, None).0
                    * text_scale.max(1.0)
                    + 24.0,
                priority: 0,
                pinned: index == 0,
            })
            .collect();
        let mut visible = fit_overflow(&groups, available, 4.0, 32.0, self.state.is_open());
        if self.state.is_open() && visible.iter().all(|show| *show) {
            if let Some(last) = visible.last_mut() {
                *last = false;
            }
        }
        self.build_fitted(ancestors, visible, theme, kit, layer)
    }

    fn build_fitted(
        self,
        ancestors: Vec<BreadcrumbItem<S>>,
        visible_mask: Vec<bool>,
        theme: &FluentTheme,
        kit: &Kit,
        layer: &mut Vec<El>,
    ) -> Vec<El> {
        if visible_mask.iter().all(|show| *show) {
            return ancestors
                .into_iter()
                .map(|item| item.link(theme, FluentTheme::TITLE))
                .collect();
        }
        let (shown, hidden): (Vec<_>, Vec<_>) = ancestors
            .into_iter()
            .zip(visible_mask)
            .partition(|(_, show)| *show);
        let mut visible: Vec<_> = shown
            .into_iter()
            .map(|(item, _)| item.link(theme, FluentTheme::BODY))
            .collect();
        let access = self.access;
        let trigger_key = format!("{}-button", self.key);
        let trigger = headless::Button::new(
            el().key(trigger_key.clone())
                .size(32.0, 32.0)
                .center()
                .radius(4.0)
                .cursor(Cursor::Pointer)
                .hover_fill(theme.hover())
                .press_fill(theme.pressed)
                .focus_ring(2.0, -1.0, theme.focus())
                .help(self.label.clone())
                .child(
                    icon(&hobel_icons::MORE_HORIZONTAL, 16.0)
                        .color(theme.text())
                        .a11y_hidden(),
                ),
        )
        .label(self.label.clone())
        .on_press_tx(move |s: &mut S, _| {
            access(s).toggle();
        })
        .build();
        let mut menu = Menu::new(self.key)
            .presence(Some(theme.transition(FluentTransition::Overlay)))
            .label(self.label)
            .trigger(trigger)
            .open(self.state.is_open())
            .on_close_tx(move |s: &mut S, tx| {
                access(s).close();
                tx.focus(&trigger_key, true);
            });
        for (item, _) in hidden {
            menu = menu.item(MenuItem::new(item.label).key(item.key).on_select_tx(
                move |s: &mut S, tx| {
                    access(s).close();
                    (item.navigate)(s, tx);
                },
            ));
        }
        visible.push(menu.build(kit, layer));
        visible
    }
}

/// A page path with actionable ancestors and a current-page heading.
pub struct BreadcrumbBar;

impl BreadcrumbBar {
    /// Pass ancestors in reading order and a localized name for the navigation landmark.
    pub fn build(
        name: &str,
        ancestors: impl IntoIterator<Item = El>,
        heading: El,
        theme: &FluentTheme,
    ) -> El {
        let mut bar = row()
            .role("navigation")
            .label(name)
            .w_full()
            .center_y()
            .gap(12.0);
        for ancestor in ancestors {
            bar = bar.child(ancestor).child(
                hobel::icon(&hobel_icons::CHEVRON_RIGHT, 17.0)
                    .mirror_in_rtl()
                    .color(theme.secondary_text())
                    .a11y_hidden(),
            );
        }
        bar.child(
            heading
                .role("heading")
                .current(hobel::Current::Page)
                .min_w(0.0)
                .grow(1.0)
                .truncate(),
        )
    }
}
