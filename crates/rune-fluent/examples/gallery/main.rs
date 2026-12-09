//! Run with `cargo run -p rune-fluent --example gallery`.

mod state;
mod workspace;

use rune::{
    App, AppSpec, Color, ColorScheme, Cx, El, ScrollSpec, WindowBackdrop, WindowOptions, col, icon,
    row, text,
};
use rune_fluent::{FluentTheme, NavigationItem, SearchBox, TitleBar};
use rune_icons as glyph;

use state::{Page, State};

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let theme = FluentTheme::from_context(cx);
    let forced = cx.system_contrast().is_some();
    let canvas = if state.focused
        && cx.window_backdrop() == WindowBackdrop::Mica
        && !forced
        && !cx.system_reduced_transparency()
    {
        Color::TRANSPARENT
    } else {
        theme.canvas()
    };
    let width = cx.window_size().0;
    let wide = width >= 720.0;
    let search = SearchBox::field(
        "search",
        "Search notes",
        "Clear search",
        &state.query,
        &theme,
        |s: &mut State| &mut s.query,
    );
    let mut header = TitleBar::new("header", "Field Notes").fill(canvas).leading(
        icon(&glyph::NOTEBOOK_PEN, 18.0)
            .color(theme.accent())
            .a11y_hidden(),
    );
    let narrow_search = if wide {
        header = header.center(
            row()
                .w((width * 0.34).min(400.0))
                .min_w(0.0)
                .shrink()
                .child(search),
        );
        None
    } else {
        Some(col().key("compact-search").w_full().px(16.0).child(search))
    };
    let navigation = navigation(state, &theme, wide);
    let content = col()
        .key("viewport")
        .min_h(0.0)
        .min_w(0.0)
        .grow(1.0)
        .shrink()
        .w_full()
        .scroll(ScrollSpec::default())
        .child(workspace::page(state, &theme, width, forced));
    let content = if wide {
        row()
            .key("workspace")
            .w_full()
            .min_h(0.0)
            .grow(1.0)
            .child(navigation)
            .child(content)
    } else {
        col()
            .key("workspace")
            .w_full()
            .min_h(0.0)
            .grow(1.0)
            .child(navigation)
            .child(content)
    };
    col()
        .key("field-notes")
        .w_full()
        .h_full()
        .fill(canvas)
        .child(header.build(cx, &theme))
        .children(narrow_search)
        .child(content)
}

fn navigation(state: &State, theme: &FluentTheme, wide: bool) -> El {
    let entries = [
        (Page::Overview, "overview", "Overview", &glyph::LAYOUT_GRID),
        (Page::Notebook, "notebook", "Notebook", &glyph::BOOK_OPEN),
        (Page::Archive, "archive", "Archive", &glyph::ARCHIVE),
        (
            Page::Preferences,
            "preferences",
            "Preferences",
            &glyph::SETTINGS,
        ),
        (
            Page::Components,
            "components",
            "Components",
            &glyph::CHECK_SQUARE,
        ),
    ];
    let entries = entries.into_iter().map(|(page, key, label, icon)| {
        NavigationItem::new(key, label, icon)
            .current(state.query.text.trim().is_empty() && state.section() == page)
            .compact(!wide)
            .build(theme, move |state: &mut State, tx| {
                state.open(page);
                tx.scroll_to_instant("viewport", 0.0, 0.0);
            })
    });
    if wide {
        col()
            .key("navigation")
            .role("navigation")
            .label("Workspace")
            .w(208.0)
            .min_w(208.0)
            .pt(26.0)
            .px(14.0)
            .gap(4.0)
            .child(
                text("Workspace")
                    .font(FluentTheme::CAPTION)
                    .color(theme.secondary_text())
                    .pl(10.0)
                    .pb(8.0),
            )
            .children(entries)
    } else {
        row()
            .key("navigation")
            .role("navigation")
            .label("Workspace")
            .w_full()
            .px(16.0)
            .py(8.0)
            .gap(5.0)
            .children(entries)
    }
}

fn main() {
    let mut app = App::new(AppSpec {
        scenes: &[
            ("overview", |_| {}),
            ("notebook", |state: &mut State| state.open(Page::Notebook)),
            ("archive", |state: &mut State| state.open(Page::Archive)),
            ("editor", |state: &mut State| state.open(Page::Note(0))),
            ("preferences", |state: &mut State| {
                state.open(Page::Preferences)
            }),
            ("components", |state: &mut State| {
                state.open(Page::Components)
            }),
            ("search", |state: &mut State| state.query.insert("river")),
        ],
        ..AppSpec::new("Field Notes", (1120.0, 760.0), State::default, view)
    })
    .color_scheme(ColorScheme::System)
    .titlebar(TitleBar::chrome())
    .on_focus(|state, focused, _| state.focused = focused);
    if rune::extra_args().iter().any(|arg| arg == "--mica") {
        app = app
            .window_options(WindowOptions {
                transparent: true,
                ..WindowOptions::default()
            })
            .window_backdrop(WindowBackdrop::Mica);
    }
    app.run();
}
