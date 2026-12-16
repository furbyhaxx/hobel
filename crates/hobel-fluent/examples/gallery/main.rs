//! Field Notes, a session workspace built with Hobel Fluent.
mod archive;
mod catalog;
mod search;
mod state;
#[cfg(test)]
mod tests;
mod workspace;

use hobel::{
    App, AppSpec, Color, ColorScheme, Cx, El, ImageCache, PrewarmEffects, WindowBackdrop,
    WindowOptions, col, el, icon, row, text,
};
use hobel_fluent::{
    Button, ButtonAppearance, FluentTheme, NavigationItem, NavigationView, PaneMode, TitleBar,
};
use hobel_icons as glyph;
use hobel_kit::headless::{self, DisclosureEvent};
use state::{Page, State};

fn shade(rgb: u32) -> Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    let channel = |value: u8| hobel::color::srgb_decode(f32::from(value) / 255.0);
    Color {
        r: channel(r),
        g: channel(g),
        b: channel(b),
        a: 1.0,
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    if s.audit_reduce_motion {
        cx.reduced_motion(true);
    }
    let forced = cx.system_contrast().is_some();
    let theme = FluentTheme::for_window(cx);
    theme.apply_caption(cx, s.focused);
    let canvas = if s.focused
        && cx.window_backdrop() == WindowBackdrop::Mica
        && !forced
        && !cx.system_reduced_transparency()
    {
        Color::TRANSPARENT
    } else {
        theme.canvas()
    };
    let width = cx.window_size().0;
    let text_scale = cx.system_text_scale().max(1.0);
    let mode = PaneMode::at(width / text_scale);
    let nav = NavigationView::new(mode);
    let (search, popup) = search::build(s, &theme);
    let lead = if mode == PaneMode::Menu {
        Button::new("menu", "Menu")
            .icon(&glyph::MENU)
            .appearance(ButtonAppearance::Subtle)
            .build(&theme, |s: &mut State, tx| {
                s.menu.toggle();
                tx.focus("overview", true);
            })
            .expanded(s.menu.is_open())
    } else {
        headless::Button::new(
            el().key("back")
                .size(28.0, 32.0)
                .center()
                .radius(4.0)
                .focus_ring(2.0, -1.0, theme.focus())
                .child(
                    icon(&glyph::ARROW_LEFT, 16.0).color(if s.history.is_empty() {
                        theme.disabled_text()
                    } else {
                        theme.text()
                    }),
                ),
        )
        .label("Back")
        .disabled(s.history.is_empty())
        .on_press_tx(|s: &mut State, tx| s.back(tx))
        .build()
    };
    let header = TitleBar::new("header", "Field Notes")
        .leading(lead)
        .fill(canvas)
        .centered_slot(search, 480.0, 148.0, 12.0)
        .slot_below(mode == PaneMode::Menu)
        .build(cx, &theme);
    let offset = s.offset.clone();
    let mut layer = Vec::new();
    let page = workspace::page(
        s,
        &theme,
        width - mode.width(),
        cx,
        &mut layer,
    );
    let mut root = col()
        .key("field-notes")
        .w_full()
        .h_full()
        .fill(canvas)
        .child(header)
        .child(
            nav.workspace(navigation(s, &theme, mode, forced), page, |viewport| {
                viewport.on_scroll_offset(move |pos| {
                    offset.set(pos.offset[1]);
                })
            }),
        )
        .children(popup)
        .children(layer)
        .child(catalog::toaster(s, &theme, cx));
    if mode == PaneMode::Menu && s.menu.is_open() {
        let dismiss = |s: &mut State, tx: &mut hobel::Tx| {
            s.menu.step(DisclosureEvent::OutsidePress);
            tx.focus("menu", true);
        };
        root = root
            .child(headless::outside_dismiss_tx("menu-scrim", dismiss))
            .child(
                navigation(s, &theme, PaneMode::Expanded, forced)
                    .key("menu-pane")
                    .w(width.min(292.0))
                    .absolute(0.0, 44.0)
                    .fill(theme.surface())
                    .radius(6.0)
                    .modal_tx(true, dismiss),
            );
    }
    root
}

fn navigation(s: &State, t: &FluentTheme, mode: PaneMode, forced: bool) -> El {
    let rail = mode == PaneMode::Rail;
    let avatar = el()
        .size(
            if rail { 42.0 } else { 55.0 },
            if rail { 42.0 } else { 55.0 },
        )
        .center()
        .radius(28.0)
        .fill(if forced { t.surface() } else { shade(0x486458) })
        .child(text("FN").font(FluentTheme::SUBTITLE).color(if forced {
            t.text()
        } else {
            Color::WHITE
        }));
    let identity = row()
        .h(66.0)
        .gap(12.0)
        .center_y()
        .child(avatar)
        .children((!rail).then(|| {
            col()
                .child(
                    text("Local workspace")
                        .font(hobel::TextStyle::new(14.0, 600.0))
                        .color(t.text()),
                )
                .child(
                    text("Field Notes")
                        .font(FluentTheme::CAPTION)
                        .color(t.secondary_text()),
                )
        }));
    let nav = NavigationView::new(mode);
    let mut pane = nav.pane("Workspace").child(identity).child(el().h(12.0));
    for (page, key, label, glyph, symbol, tint) in [
        (
            Page::Overview,
            "overview",
            "Overview",
            &glyph::HOME,
            "home_20",
            0xe0b575,
        ),
        (
            Page::Notebook,
            "notebook",
            "Notebook",
            &glyph::NOTEBOOK,
            "notebook_20",
            0x83bfab,
        ),
        (
            Page::Archive,
            "archive",
            "Archive",
            &glyph::ARCHIVE,
            "archive_20",
            0xc6a4df,
        ),
        (
            Page::Preferences,
            "preferences",
            "Preferences",
            &glyph::SETTINGS,
            "settings_20",
            0x89b6d4,
        ),
        (
            Page::Components,
            "components",
            "Components",
            &glyph::LAYOUT_GRID,
            "grid_20",
            0xdbac92,
        ),
    ] {
        if page == Page::Preferences {
            pane = pane.child(el().h(1.0).my(10.0).fill(t.text().alpha(0.1)));
        }
        pane = pane.child(
            nav.item(
                NavigationItem::new(key, label, glyph)
                    .fluent_icon(
                        if s.section() == page {
                            hobel_fluent::icons::IconSet::Filled
                        } else {
                            hobel_fluent::icons::IconSet::Regular
                        },
                        symbol,
                    )
                    .current(s.section() == page)
                    .icon_color(shade(tint)),
                t,
                move |s: &mut State, tx| s.go(page, tx),
            ),
        );
    }
    pane
}

fn main() {
    let mut app = App::new(AppSpec {
        fonts: hobel_fluent::icons::ICON_FONTS,
        families: ("Segoe UI Variable Text, Segoe UI, Inter", "ui-monospace"),
        min_size: Some((330.0, 320.0)),
        setup: Some(|s: &mut State, waker| {
            let cache = ImageCache::new(waker);
            s.catalog.prepare_media(&cache);
            s.covers = Some([
                cache.load(&include_bytes!("art/river.png")[..]),
                cache.load(&include_bytes!("art/ridge.png")[..]),
            ]);
        }),
        scenes: &[
            ("overview", |_| {}),
            ("notebook", |s: &mut State| s.open(Page::Notebook)),
            ("archive", |s: &mut State| s.open(Page::Archive)),
            ("editor", |s: &mut State| {
                s.open(Page::Notebook);
                s.open(Page::Note(0));
            }),
            ("preferences", |s: &mut State| s.open(Page::Preferences)),
            ("components", |s: &mut State| s.open(Page::Components)),
            ("identity", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.open_identity_exhibit();
            }),
            ("surfaces", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.open_surfaces_exhibit();
            }),
            ("loading", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Media;
                s.catalog.open_loading_exhibit();
            }),
            ("loading-reduced-motion", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Media;
                s.catalog.open_loading_exhibit();
                s.audit_reduce_motion = true;
            }),
            ("media", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Media;
            }),
            ("notifications", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Notifications;
            }),
            ("commands", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Commands;
                s.catalog.open_command_exhibit();
            }),
            ("ratings", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Inputs;
            }),
            ("choices", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Editors;
            }),
            ("pickers", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Editors;
                s.catalog.open_picker_exhibit();
            }),
            ("collections", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Library;
                s.catalog.open_collections_exhibit();
            }),
            ("overlays", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Commands;
                s.catalog.open_overlay_exhibit();
            }),
            ("overlays-reduced-motion", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Commands;
                s.catalog.open_overlay_exhibit();
                s.audit_reduce_motion = true;
            }),
            ("fields", |s: &mut State| {
                s.open(Page::Components);
                s.catalog.exhibit = catalog::Exhibit::Fields;
            }),
            ("search", |s: &mut State| {
                s.open(Page::Preferences);
                s.query.insert("river");
                s.suggestions = search::Suggestions::Open { highlight: None };
            }),
        ],
        poll: Some(catalog::poll),
        ..AppSpec::new("Field Notes", (1280.0, 800.0), State::default, view)
    })
    .settle_ready(std::time::Duration::from_secs(4), |s| {
        s.covers.as_ref().is_some_and(|covers| {
            covers
                .iter()
                .all(|image| image.size().is_some() || image.error().is_some())
        })
    })
    .color_scheme(ColorScheme::System)
    .titlebar(TitleBar::chrome())
    .prewarm_effects(PrewarmEffects::ISOLATION)
    .on_key_capture(catalog::command_shortcut)
    .on_focus(|s, f, _| s.focused = f);
    if hobel::extra_args().iter().any(|a| a == "--mica") {
        app = app
            .window_options(WindowOptions {
                transparent: true,
                ..Default::default()
            })
            .window_backdrop(WindowBackdrop::Mica);
    }
    app.run();
}
