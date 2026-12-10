//! Live cards and accordions using the notebook's notes and display settings.

use hobel::{El, col, el, row, text};
use hobel_fluent::{
    Accordion, AccordionItem, AccordionState, Button, Card, Divider, FluentTheme, Switch,
};
use hobel_icons as glyphs;

use super::{Page, State};

pub(super) struct Showcase {
    single: AccordionState,
    multiple: AccordionState,
    pub(super) promote: bool,
}

impl Default for Showcase {
    fn default() -> Self {
        let mut single = AccordionState::single();
        single.set_open("active", true);
        let mut multiple = AccordionState::multiple();
        multiple.set_open("density", true);
        Self {
            single,
            multiple,
            promote: false,
        }
    }
}

pub(super) fn view(s: &State, theme: &FluentTheme, compact: bool) -> El {
    let demo = &s.catalog.surfaces;
    let active = s.notes.iter().filter(|note| !note.archived).count();
    let archived = s.notes.len() - active;
    let collections = Accordion::new("collection-details", "Collection details")
        .item(
            AccordionItem::new("active", "Active notes", || {
                collection_content(
                    active,
                    "Open notebook",
                    "surfaces-open-notebook",
                    Page::Notebook,
                    theme,
                )
            })
            .description("Browse the notes available for editing.")
            .icon(&glyphs::NOTEBOOK),
        )
        .item(
            AccordionItem::new("archived", "Archived notes", || {
                collection_content(
                    archived,
                    "Open archive",
                    "surfaces-open-archive",
                    Page::Archive,
                    theme,
                )
            })
            .description("Review saved material from previous outings.")
            .icon(&glyphs::ARCHIVE),
        )
        .build(&demo.single, theme, |s: &mut State| {
            &mut s.catalog.surfaces.single
        });
    let display = Accordion::new("display-details", "Display details")
        .item(
            AccordionItem::new("density", "Notebook density", || {
                setting(
                    "Compact rows",
                    theme,
                    Switch::new("surfaces-density", "Compact rows", s.compact)
                        .build(theme, |s: &mut State, compact, _| s.compact = compact),
                )
            })
            .description("Use shorter notebook rows.")
            .icon(&glyphs::LAYOUT_GRID),
        )
        .item(
            AccordionItem::new("word-count", "Editor detail", || {
                setting(
                    "Word count",
                    theme,
                    Switch::new("surfaces-word-count", "Word count", s.word_count)
                        .build(theme, |s: &mut State, word_count, _| {
                            s.word_count = word_count
                        }),
                )
            })
            .description("Show the number of words as you write.")
            .icon(&glyphs::FILE_TEXT),
        )
        .build(&demo.multiple, theme, |s: &mut State| {
            &mut s.catalog.surfaces.multiple
        });
    let cards = [
        Card::new("river-cover", "Open river walk observations")
            .preview(cover(s, theme))
            .header(heading("River walk observations", theme))
            .body(copy("Follow the eastern bank from the footbridge.", theme))
            .build_action(theme, |s: &mut State, tx| s.go(Page::Note(0), tx)),
        Card::new("collections-card", "Workspace collections")
            .header(heading("Workspace collections", theme))
            .body(
                row()
                    .h(24.0)
                    .items_center()
                    .gap(8.0)
                    .child(copy(&format!("{active} active"), theme))
                    .child(Divider::vertical().inset(4.0).build(theme))
                    .child(copy(&format!("{archived} archived"), theme)),
            )
            .footer(
                row()
                    .flex_wrap()
                    .gap(8.0)
                    .child(
                        Button::new("collections-notebook", "Notebook")
                            .build(theme, |s: &mut State, tx| s.go(Page::Notebook, tx)),
                    )
                    .child(
                        Button::new("collections-archive", "Archive")
                            .build(theme, |s: &mut State, tx| s.go(Page::Archive, tx)),
                    ),
            )
            .build(theme),
    ];
    let cards = if compact { col() } else { row() }
        .w_full()
        .gap(8.0)
        .children(
            cards
                .into_iter()
                .map(|card| if compact { card } else { card.w(0.0).grow(1.0) }),
        );
    col()
        .w_full()
        .gap(12.0)
        .child(heading("Field notebook", theme))
        .child(cards)
        .child(Divider::horizontal().inset(16.0).build(theme))
        .child(heading("Collection details", theme))
        .child(collections)
        .child(heading("Display details", theme))
        .child(display)
}

fn collection_content(count: usize, title: &str, key: &str, page: Page, theme: &FluentTheme) -> El {
    col()
        .w_full()
        .items_start()
        .gap(6.0)
        .child(copy(
            &format!("{count} {}", if count == 1 { "note" } else { "notes" }),
            theme,
        ))
        .child(Button::new(key, title).build(theme, move |s: &mut State, tx| s.go(page, tx)))
}

fn setting(title: &str, theme: &FluentTheme, control: El) -> El {
    row()
        .w_full()
        .min_w(0.0)
        .justify_between()
        .items_center()
        .child(copy(title, theme))
        .child(control)
}

fn cover(s: &State, theme: &FluentTheme) -> El {
    let mut cover = el()
        .w_full()
        .h(108.0)
        .radius(6.0)
        .clip_rounded(6.0)
        .fill(theme.control())
        .a11y_hidden();
    if let Some(images) = &s.covers {
        cover = cover.pixels(images[0].pixels());
    }
    cover
}

fn copy(value: &str, theme: &FluentTheme) -> El {
    text(value)
        .font(FluentTheme::BODY)
        .color(theme.text())
        .wrap()
}

fn heading(value: &str, theme: &FluentTheme) -> El {
    text(value)
        .role("heading")
        .level(2)
        .font(FluentTheme::SUBTITLE)
        .color(theme.text())
        .wrap()
}
