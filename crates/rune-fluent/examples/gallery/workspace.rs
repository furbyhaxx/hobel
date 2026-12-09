//! The original Field Notes pages built from reusable Fluent components.

use std::rc::Rc;

use rune::{Align, El, GrowthSpec, Icon, Tx, col, el, icon, row, text, text_input};
use rune_fluent::{Button, ButtonAppearance, FluentTheme, Panel, Switch};
use rune_icons as glyph;

use super::state::{Note, Page, State};

pub(super) fn page(state: &State, theme: &FluentTheme, width: f32, forced: bool) -> El {
    let query = state.query.text.trim();
    let (heading, body) = if query.is_empty() {
        match state.page {
            Page::Overview => ("Overview", overview(state, theme, width >= 1000.0, forced)),
            Page::Notebook => ("Notebook", notebook(state, theme, false)),
            Page::Archive => ("Archive", notebook(state, theme, true)),
            Page::Preferences => ("Preferences", preferences(state, theme)),
            Page::Components => ("Components", components(state, theme)),
            Page::Note(index) => (
                "Edit note",
                editor(index, &state.notes[index], state.word_count, theme),
            ),
        }
    } else {
        ("Search results", results(state, query, theme))
    };
    col()
        .key("page")
        .w_full()
        .max_w(1120.0)
        .self_center()
        .px(if width >= 720.0 { 30.0 } else { 16.0 })
        .pt(if width >= 720.0 { 24.0 } else { 8.0 })
        .pb(28.0)
        .gap(18.0)
        .child(
            text(heading)
                .key("page-title")
                .role("heading")
                .font(FluentTheme::TITLE)
                .color(theme.text()),
        )
        .child(body)
}

fn heading(label: &str, theme: &FluentTheme) -> El {
    text(label)
        .role("heading")
        .font(FluentTheme::SUBTITLE)
        .color(theme.text())
}

fn copy(label: impl Into<String>, theme: &FluentTheme) -> El {
    text(label)
        .font(FluentTheme::BODY)
        .color(theme.secondary_text())
        .wrap()
}

fn go(state: &mut State, tx: &mut Tx, page: Page) {
    state.open(page);
    tx.scroll_to_instant("viewport", 0.0, 0.0);
}

fn new_note(theme: &FluentTheme) -> El {
    Button::new("add", "New note")
        .icon(&glyph::PLUS)
        .appearance(ButtonAppearance::Primary)
        .build(theme, |state: &mut State, tx| {
            state.add_note();
            tx.scroll_to_instant("viewport", 0.0, 0.0);
            tx.focus("note-title", true);
        })
}

fn overview(state: &State, theme: &FluentTheme, split: bool, forced: bool) -> El {
    let active = state.notes.iter().filter(|note| !note.archived).count();
    let hero = Panel::surface(theme)
        .key("summary")
        .w_full()
        .padding(22.0)
        .gap(12.0)
        .items_start();
    let hero = if forced {
        hero
    } else {
        hero.gradient(theme.surface().mix(theme.accent(), 0.09), theme.surface())
    };
    let hero = hero
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    el().size(34.0, 34.0)
                        .center()
                        .radius(8.0)
                        .fill(theme.surface())
                        .child(
                            icon(&glyph::COMPASS, 20.0)
                                .color(theme.accent())
                                .a11y_hidden(),
                        ),
                )
                .child(heading("Field notebook", theme)),
        )
        .child(copy(
            "Capture observations and keep your next outing organized.",
            theme,
        ))
        .child(
            row().gap(10.0).center_y().child(new_note(theme)).child(
                text(format!("{active} active notes"))
                    .font(FluentTheme::CAPTION)
                    .color(theme.secondary_text()),
            ),
        );
    let latest = state
        .notes
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, note)| !note.archived)
        .take(4);
    let list = Panel::surface(theme)
        .key("recent")
        .padding(16.0)
        .gap(6.0)
        .min_w(0.0)
        .child(heading("Recent notes", theme))
        .children((active == 0).then(|| copy("Add a note to get started.", theme)))
        .children(latest.map(|(index, note)| note_row(index, note, theme, state.compact)));
    let actions = Panel::surface(theme)
        .key("tools")
        .padding(16.0)
        .gap(8.0)
        .min_w(0.0)
        .items_start()
        .child(heading("Quick access", theme))
        .child(destination(
            "open-archive",
            "Archived notes",
            &glyph::ARCHIVE,
            Page::Archive,
            theme,
        ))
        .child(destination(
            "open-preferences",
            "Workspace preferences",
            &glyph::SETTINGS,
            Page::Preferences,
            theme,
        ))
        .child(destination(
            "open-components",
            "Component gallery",
            &glyph::LAYOUT_GRID,
            Page::Components,
            theme,
        ));
    let quick_preferences = Panel::surface(theme)
        .key("quick-preferences")
        .w_full()
        .padding(16.0)
        .gap(4.0)
        .child(heading("Reading", theme))
        .child(compact_setting(state, theme));
    let sidebar = col()
        .key("overview-tools")
        .gap(14.0)
        .child(actions)
        .child(quick_preferences);
    let groups = if split {
        row()
            .w_full()
            .gap(14.0)
            .items_start()
            .child(list.grow(1.0))
            .child(sidebar.w(278.0))
    } else {
        col().w_full().gap(14.0).child(list).child(sidebar)
    };
    col().w_full().gap(14.0).child(hero).child(groups)
}

fn destination(
    key: &str,
    label: &str,
    glyph: &'static Icon,
    page: Page,
    theme: &FluentTheme,
) -> El {
    Button::new(key, label)
        .icon(glyph)
        .appearance(ButtonAppearance::Subtle)
        .build(theme, move |state: &mut State, tx| go(state, tx, page))
}

fn notebook(state: &State, theme: &FluentTheme, archive: bool) -> El {
    let notes = state
        .notes
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(index, note)| (note.archived == archive).then_some(index))
        .collect();
    let info = if archive {
        "Archived notes are available to read or restore."
    } else {
        "Open a note to edit its title or text."
    };
    col()
        .w_full()
        .gap(14.0)
        .items_start()
        .child(copy(info, theme))
        .children((!archive).then(|| new_note(theme)))
        .child(note_list(
            notes,
            if archive {
                "The archive is empty."
            } else {
                "Your notebook is empty."
            },
            state.compact,
            theme,
        ))
}

fn note_row(index: usize, note: &Note, theme: &FluentTheme, compact: bool) -> El {
    let label = note.name().to_owned();
    let preview = note
        .body
        .text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("Empty note");
    let icon = if note.archived {
        &glyph::ARCHIVE
    } else {
        &glyph::FILE_TEXT
    };
    let base = row()
        .key(format!("note-{index}"))
        .w_full()
        .min_h(if compact { 40.0 } else { 57.0 })
        .px(10.0)
        .gap(12.0)
        .center_y()
        .radius(6.0)
        .hover(theme.text().alpha(0.08))
        .press(theme.text().alpha(0.12))
        .focus_ring(2.0, -1.0, theme.accent());
    base.child(rune::icon(icon, 17.0).color(theme.accent()).a11y_hidden())
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .shrink()
                .child(
                    text(label.clone())
                        .font(FluentTheme::BODY)
                        .color(theme.text())
                        .truncate()
                        .a11y_hidden(),
                )
                .children((!compact).then(|| {
                    text(preview)
                        .font(FluentTheme::CAPTION)
                        .color(theme.secondary_text())
                        .truncate()
                        .a11y_hidden()
                })),
        )
        .child(
            rune::icon(&glyph::CHEVRON_RIGHT, 15.0)
                .color(theme.secondary_text())
                .a11y_hidden(),
        )
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press_tx(move |state: &mut State, tx| go(state, tx, Page::Note(index)))
}

fn results(state: &State, query: &str, theme: &FluentTheme) -> El {
    let needle = query.to_lowercase();
    let matches = state
        .notes
        .iter()
        .enumerate()
        .filter_map(|(index, note)| {
            (note.name().to_lowercase().contains(&needle)
                || note.body.text.to_lowercase().contains(&needle))
            .then_some(index)
        })
        .collect();
    note_list(matches, "No notes match your search.", state.compact, theme)
}

fn note_list(indices: Vec<usize>, empty_label: &str, compact: bool, theme: &FluentTheme) -> El {
    let panel = Panel::surface(theme).w_full().padding(12.0);
    if indices.is_empty() {
        return panel.child(copy(empty_label, theme).role("status"));
    }
    let indices: Rc<[usize]> = indices.into();
    let keys = Rc::clone(&indices);
    let theme = *theme;
    panel.child(
        col()
            .key("note-list")
            .w_full()
            .gap(5.0)
            .growth(GrowthSpec::default())
            .virtual_rows(
                indices.len(),
                if compact { 40.0 } else { 57.0 },
                move |_: &State, i| format!("note-{}", keys[i]).into(),
                move |state: &State, i| {
                    let index = indices[i];
                    note_row(index, &state.notes[index], &theme, state.compact)
                },
            ),
    )
}

fn editor(index: usize, note: &Note, word_count: bool, theme: &FluentTheme) -> El {
    let source = if note.archived {
        Page::Archive
    } else {
        Page::Notebook
    };
    let status = if note.archived {
        "Restore note"
    } else {
        "Archive note"
    };
    let action = Button::new("archive-note", status)
        .appearance(ButtonAppearance::Outline)
        .build(theme, move |state: &mut State, tx| {
            let note = &mut state.notes[index];
            note.archived = !note.archived;
            let destination = if note.archived {
                Page::Archive
            } else {
                Page::Notebook
            };
            go(state, tx, destination);
        });
    let input = |field: El| {
        field
            .w_full()
            .px(10.0)
            .radius(6.0)
            .fill(theme.canvas())
            .outline(1.0, -1.0, Panel::separator_color(theme))
            .focus_ring(2.0, -1.0, theme.accent())
            .color(theme.text())
            .caret_color(theme.text())
    };
    let title = input(text_input(&note.title, FluentTheme::SUBTITLE))
        .key("note-title")
        .h(44.0)
        .align_y(Align::Center)
        .single_line()
        .label("Title")
        .placeholder("Untitled note", theme.secondary_text())
        .on_edit(move |state: &mut State| &mut state.notes[index].title);
    let body = input(text_input(&note.body, FluentTheme::BODY))
        .key("note-body")
        .min_h(190.0)
        .py(10.0)
        .label("Note text")
        .placeholder("Write an observation", theme.secondary_text())
        .on_edit(move |state: &mut State| &mut state.notes[index].body)
        .on_submit(move |state: &mut State, _| {
            state.notes[index].body.insert("\n");
        });
    col()
        .w_full()
        .gap(14.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .justify_between()
                .child(destination(
                    "back",
                    "Back",
                    &glyph::ARROW_LEFT,
                    source,
                    theme,
                ))
                .child(action),
        )
        .child(
            Panel::surface(theme)
                .w_full()
                .padding(16.0)
                .gap(12.0)
                .child(title)
                .child(body)
                .children(word_count.then(|| {
                    copy(
                        format!("{} words", note.body.text.split_whitespace().count()),
                        theme,
                    )
                })),
        )
}

fn preferences(state: &State, theme: &FluentTheme) -> El {
    Panel::surface(theme)
        .w_full()
        .padding(16.0)
        .gap(4.0)
        .child(heading("Reading and editing", theme))
        .child(compact_setting(state, theme))
        .child(el().w_full().h(1.0).fill(Panel::separator_color(theme)))
        .child(word_count_setting(state, theme))
}

fn compact_setting(state: &State, theme: &FluentTheme) -> El {
    preference(
        "Compact note list",
        "Show titles without the note preview.",
        Switch::new("compact", "Compact note list", state.compact)
            .build(theme, |s: &mut State, on, _| s.compact = on),
        theme,
    )
}

fn word_count_setting(state: &State, theme: &FluentTheme) -> El {
    preference(
        "Word count",
        "Show a running count in the note editor.",
        Switch::new("word-count", "Word count", state.word_count)
            .build(theme, |s: &mut State, on, _| s.word_count = on),
        theme,
    )
}

fn preference(title: &str, description: &str, control: El, theme: &FluentTheme) -> El {
    row()
        .w_full()
        .min_h(60.0)
        .gap(12.0)
        .center_y()
        .py(8.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title)
                        .font(FluentTheme::BODY)
                        .color(theme.text())
                        .wrap(),
                )
                .child(copy(description, theme)),
        )
        .child(control)
}

fn components(state: &State, theme: &FluentTheme) -> El {
    let appearances = [
        (
            "primary",
            "Primary",
            "Use for the main action on a surface.",
            ButtonAppearance::Primary,
            false,
        ),
        (
            "secondary",
            "Secondary",
            "Use alongside the main action.",
            ButtonAppearance::Secondary,
            false,
        ),
        (
            "outline",
            "Outline",
            "Use when the action needs a visible boundary.",
            ButtonAppearance::Outline,
            false,
        ),
        (
            "subtle",
            "Subtle",
            "Use for less prominent commands.",
            ButtonAppearance::Subtle,
            false,
        ),
        (
            "transparent",
            "Transparent",
            "Use for quiet actions in a toolbar.",
            ButtonAppearance::Transparent,
            false,
        ),
        (
            "disabled",
            "Disabled",
            "Shows an action that is currently unavailable.",
            ButtonAppearance::Secondary,
            true,
        ),
    ];
    let buttons =
        Panel::surface(theme)
            .w_full()
            .padding(16.0)
            .gap(4.0)
            .child(heading("Action buttons", theme))
            .children(appearances.into_iter().map(
                |(key, label, description, appearance, disabled)| {
                    let button = Button::new(key, label)
                        .appearance(appearance)
                        .disabled(disabled)
                        .build(theme, move |s: &mut State, _| s.last_action = Some(label));
                    row()
                        .w_full()
                        .min_h(44.0)
                        .gap(10.0)
                        .center_y()
                        .py(4.0)
                        .child(copy(description, theme).min_w(0.0).grow(1.0))
                        .child(button)
                },
            ))
            .children(
                state
                    .last_action
                    .map(|label| copy(format!("Activated {label}"), theme).role("status")),
            );
    let switches = Panel::surface(theme)
        .w_full()
        .padding(16.0)
        .gap(4.0)
        .child(heading("Switches", theme))
        .child(compact_setting(state, theme))
        .child(el().w_full().h(1.0).fill(Panel::separator_color(theme)))
        .child(word_count_setting(state, theme));
    col().w_full().gap(14.0).child(buttons).child(switches)
}
