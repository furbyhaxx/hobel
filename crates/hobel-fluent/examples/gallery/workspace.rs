//! Workspace pages composed from the same Fluent row, card, switch and navigation controls.
use super::{
    shade,
    state::{Note, Page, State},
};
use hobel::{Align, Cx, El, GrowthSpec, Icon, TextStyle, Tx, col, el, icon, row, text, text_input};
use hobel_fluent::{
    BreadcrumbBar, BreadcrumbItem, BreadcrumbOverflow, Button, ButtonAppearance, FluentTheme,
    Panel, SettingsRow, Switch,
};
use hobel_icons as g;
use hobel_kit::headless::{self, Disclosure};
use std::rc::Rc;

pub(super) fn page(
    s: &State,
    t: &FluentTheme,
    available: f32,
    cx: &Cx<State>,
    layer: &mut Vec<El>,
) -> El {
    let text_scale = cx.system_text_scale().max(1.0);
    let dark = cx.system_dark();
    let forced = cx.system_contrast().is_some();
    let tight = available < 460.0;
    let gutter = if tight { 14.0 } else { 32.0 };
    let width = (available - 2.0 * gutter).clamp(1.0, 1000.0);
    let (name, body) = match s.page {
        Page::Overview => ("Overview", overview(s, t, width, tight, forced)),
        Page::Notebook => ("Notebook", notebook(s, t, false)),
        Page::Archive => ("Archive", notebook(s, t, true)),
        Page::Preferences => ("Preferences", preferences(s, t, dark)),
        Page::Components => (
            "Components",
            super::catalog::view(
                s,
                t,
                dark,
                width < 880.0 * text_scale,
                hobel_fluent::DrawerViewport::from_context(cx),
                layer,
            ),
        ),
        Page::Note(i) => ("Edit note", editor(s, t, i, tight)),
    };
    let heading = if let Page::Note(i) = s.page {
        let parent = if s.notes[i].archived {
            Page::Archive
        } else {
            Page::Notebook
        };
        let from = if parent == Page::Archive {
            "Archive"
        } else {
            "Notebook"
        };
        let ancestors = vec![
            BreadcrumbItem::new("parent-overview", "Overview", |s: &mut State, tx| {
                s.go(Page::Overview, tx)
            }),
            BreadcrumbItem::new("parent-collection", from, move |s: &mut State, tx| {
                if s.history.last().is_some_and(|(page, _)| *page == parent) {
                    s.back(tx);
                } else {
                    s.go(parent, tx);
                }
            }),
        ];
        let ancestors = BreadcrumbOverflow::new(
            "path-overflow",
            "More locations",
            s.breadcrumb,
            |s: &mut State| &mut s.breadcrumb,
        )
        .build(
            ancestors,
            width < 460.0 * text_scale,
            t,
            &t.kit(dark),
            layer,
        );
        BreadcrumbBar::build(
            "Page path",
            ancestors,
            text(s.notes[i].name())
                .key("page-title")
                .font(if tight {
                    FluentTheme::SUBTITLE
                } else {
                    FluentTheme::TITLE
                })
                .color(t.text()),
            t,
        )
    } else {
        text(name)
            .key("page-title")
            .role("heading")
            .font(if tight {
                TextStyle::new(24.0, 600.0)
            } else {
                FluentTheme::TITLE
            })
            .color(t.text())
    };
    col()
        .key("page")
        .w_full()
        .max_w(1000.0 + 2.0 * gutter)
        .self_center()
        .px(gutter)
        .pt(10.0)
        .pb(36.0)
        .gap(if tight { 12.0 } else { 18.0 })
        .child(heading)
        .child(body)
}
fn small(s: impl Into<String>, t: &FluentTheme) -> El {
    text(s)
        .font(FluentTheme::CAPTION)
        .color(t.secondary_text())
        .wrap()
}
fn label(s: impl Into<String>, t: &FluentTheme) -> El {
    text(s).font(FluentTheme::BODY).color(t.text()).wrap()
}
fn card(t: &FluentTheme) -> El {
    Panel::surface(t).w_full().clip_rounded(8.0)
}
fn rule(t: &FluentTheme) -> El {
    el().h(1.0).w_full().fill(Panel::separator_color(t))
}
fn section(name: &str, content: El, t: &FluentTheme) -> El {
    col()
        .w_full()
        .gap(8.0)
        .child(
            text(name)
                .font(TextStyle::new(14.0, 600.0).lh(20.0))
                .role("heading")
                .color(t.text()),
        )
        .child(content)
}
fn group(name: &str, sub: &str, children: Vec<El>, t: &FluentTheme) -> El {
    let mut panel = card(t).child(
        col()
            .w_full()
            .px(24.0)
            .pt(22.0)
            .pb(20.0)
            .gap(6.0)
            .child(
                text(name)
                    .font(FluentTheme::SUBTITLE)
                    .color(t.text())
                    .role("heading"),
            )
            .child(
                text(sub)
                    .font(FluentTheme::BODY)
                    .color(t.secondary_text())
                    .wrap(),
            ),
    );
    for child in children {
        panel = panel.child(rule(t)).child(child);
    }
    panel
}
fn mark(symbol: &'static Icon, t: &FluentTheme) -> El {
    el().size(56.0, 56.0)
        .center()
        .radius(12.0)
        .fill(t.control())
        .child(icon(symbol, 30.0).color(t.accent()).a11y_hidden())
}
fn summary(name: &str, sub: &str, art: El, action: Option<El>, tight: bool, t: &FluentTheme) -> El {
    let line = row()
        .w_full()
        .min_h(if tight { 48.0 } else { 76.0 })
        .gap(if tight { 10.0 } else { 16.0 })
        .center_y()
        .child(art)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .shrink()
                .child(
                    text(name)
                        .font(TextStyle::new(18.0, 600.0).lh(26.0))
                        .color(t.text())
                        .wrap(),
                )
                .child(
                    text(sub)
                        .font(FluentTheme::BODY)
                        .color(t.secondary_text())
                        .wrap(),
                ),
        );
    if tight {
        col()
            .w_full()
            .gap(4.0)
            .child(line)
            .children(action.map(|a| a.self_end()))
    } else {
        line.children(action)
    }
}
fn new_note(t: &FluentTheme) -> El {
    Button::new("add", "New note")
        .icon(&g::PLUS)
        .appearance(ButtonAppearance::Primary)
        .build(t, |s: &mut State, tx| {
            s.add_note();
            tx.scroll_to_instant("viewport", 0.0, 0.0);
            tx.focus("note-title", true);
        })
}
fn destination(
    key: &str,
    name: &str,
    desc: &str,
    sym: &'static Icon,
    page: Page,
    t: &FluentTheme,
) -> El {
    SettingsRow::new(sym, name, desc).action(key, t, move |s: &mut State, tx| s.go(page, tx))
}
fn note_row(i: usize, n: &Note, compact: bool, brief: bool, t: &FluentTheme) -> El {
    let preview = if compact {
        ""
    } else {
        n.body.text.lines().next().unwrap_or("")
    };
    let preview = if brief {
        preview
            .split_once(". ")
            .map_or(preview, |(sentence, _)| &preview[..sentence.len() + 1])
    } else {
        preview
    };
    let row = SettingsRow::new(&g::FILE_TEXT, n.name(), preview).action(
        format!("note-{i}"),
        t,
        move |s: &mut State, tx| s.go(Page::Note(i), tx),
    );
    row.min_h(if compact { 44.0 } else { 66.0 })
}
fn overview(s: &State, t: &FluentTheme, width: f32, tight: bool, forced: bool) -> El {
    let n = s.notes.iter().filter(|n| !n.archived).count();
    let archived = s.notes.len() - n;
    let book = el()
        .size(
            if tight { 38.0 } else { 60.0 },
            if tight { 46.0 } else { 68.0 },
        )
        .center()
        .radius(6.0)
        .rotate(-0.065)
        .fill(if forced { t.surface() } else { shade(0x79a492) })
        .child(icon(&g::COMPASS, 27.0).color(if forced { t.text() } else { shade(0x254d40) }));
    let intro = summary(
        "Field notebook",
        &format!(
            "{n} active {} · {archived} archived {}",
            plural(n),
            plural(archived)
        ),
        book,
        Some(new_note(t)),
        tight,
        t,
    );
    let mut recent: Vec<_> = s
        .visit_order
        .iter()
        .copied()
        .filter(|&id| !s.notes[id].archived)
        .take(3)
        .map(|id| note_row(id, &s.notes[id], s.compact, true, t))
        .collect();
    if recent.is_empty() {
        recent.push(label("Add a note to get started.", t).padding(16.0));
    }
    let list = group("Recent notes", "Pick up where you left off.", recent, t);
    let reading = group(
        "Reading and editing",
        "Choose how your notes appear.",
        vec![compact_setting(s, t), count_setting(s, t)],
        t,
    );
    let mut tiles = row().w_full().gap(8.0).px(24.0).pb(20.0);
    for (slot, name, count, page) in [
        (0, "Notebook", n, Page::Notebook),
        (1, "Archive", archived, Page::Archive),
    ] {
        let mut art = el().w_full().h(88.0).fill(t.control());
        if let Some(covers) = &s.covers {
            art = art.pixels(covers[slot].pixels());
        }
        let tile = col()
            .key(format!("collection-{slot}"))
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .radius(5.0)
            .clip_rounded(5.0)
            .fill(t.control())
            .hover_fill(t.hover())
            .focus_ring(2.0, -2.0, t.focus())
            .child(art.a11y_hidden())
            .child(
                col()
                    .padding(10.0)
                    .child(label(name, t))
                    .child(small(format!("{count} {}", plural(count)), t)),
            );
        tiles = tiles.child(
            headless::Button::new(tile)
                .label(name)
                .on_press_tx(move |s: &mut State, tx| s.go(page, tx))
                .build(),
        );
    }
    let collections = group(
        "Collections",
        "Browse notes by where they’re kept.",
        vec![],
        t,
    )
    .child(tiles);
    let workspace = group(
        "Workspace",
        "Adjust Field Notes and explore its controls.",
        vec![
            destination(
                "open-preferences",
                "Preferences",
                "",
                &g::SETTINGS,
                Page::Preferences,
                t,
            ),
            destination(
                "open-components",
                "Component gallery",
                "",
                &g::LAYOUT_GRID,
                Page::Components,
                t,
            ),
        ],
        t,
    );
    let left = col().gap(8.0).min_w(0.0).child(list).child(reading);
    let right = col()
        .gap(8.0)
        .min_w(0.0)
        .child(collections)
        .child(workspace);
    let groups = if width >= 680.0 {
        row()
            .w_full()
            .gap(8.0)
            .items_start()
            .child(left.w(0.0).grow(55.0))
            .child(right.w(0.0).grow(45.0))
    } else {
        col()
            .w_full()
            .gap(8.0)
            .child(left.w_full())
            .child(right.w_full())
    };
    col()
        .w_full()
        .gap(if tight { 16.0 } else { 20.0 })
        .child(intro)
        .child(groups)
}
fn plural(n: usize) -> &'static str {
    if n == 1 { "note" } else { "notes" }
}

fn notebook(s: &State, t: &FluentTheme, archive: bool) -> El {
    let indices: Rc<[usize]> = s
        .notes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| (n.archived == archive).then_some(i))
        .collect();
    let count = indices.len();
    let mut page = col().w_full().gap(30.0);
    page = if archive {
        page.child(summary(
            "Archived notes",
            &format!("{count} {} set aside in this workspace.", plural(count)),
            mark(&g::ARCHIVE, t),
            None,
            false,
            t,
        ))
    } else {
        page.child(
            SettingsRow::new(&g::PENCIL, "Start a note", "Capture a new observation.")
                .content(t, new_note(t)),
        )
    };
    let rows = if indices.is_empty() {
        label(
            if archive {
                "The archive is empty."
            } else {
                "Your notebook is empty."
            },
            t,
        )
        .padding(18.0)
    } else {
        let keys = Rc::clone(&indices);
        let theme = *t;
        col()
            .key("note-list")
            .gap(6.0)
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_rows(
                count,
                if s.compact { 44.0 } else { 66.0 },
                move |_: &State, i| format!("note-{}", keys[i]).into(),
                move |s: &State, i| {
                    let id = indices[i];
                    note_row(id, &s.notes[id], s.compact, false, &theme)
                },
            )
    };
    page = page.child(section(
        if archive { "Notes" } else { "Active notes" },
        rows,
        t,
    ));
    if !archive {
        page = page.child(section(
            "Notebook options",
            col()
                .w_full()
                .gap(6.0)
                .child(compact_setting(s, t))
                .child(destination(
                    "open-archive",
                    "Archive",
                    "Browse notes you’ve set aside.",
                    &g::ARCHIVE,
                    Page::Archive,
                    t,
                )),
            t,
        ));
    }
    page
}
fn editor(s: &State, t: &FluentTheme, i: usize, tight: bool) -> El {
    let n = &s.notes[i];
    let source = if n.archived {
        "Archived note"
    } else {
        "Active note"
    };
    let action = Button::new(
        "archive-note",
        if n.archived {
            "Restore note"
        } else {
            "Archive note"
        },
    )
    .icon(&g::ARCHIVE)
    .build(t, move |s: &mut State, tx| {
        let archived = !s.notes[i].archived;
        s.notes[i].archived = archived;
        s.go(
            if archived {
                Page::Archive
            } else {
                Page::Notebook
            },
            tx,
        );
    });
    let style = |field: El| hobel_fluent::TextBox::style(field.w_full(), t);
    let title = style(text_input(&n.title, FluentTheme::BODY))
        .key("note-title")
        .h(38.0)
        .align_y(Align::Center)
        .single_line()
        .label("Title")
        .placeholder("Untitled note", t.field_hint())
        .on_edit(move |s: &mut State| &mut s.notes[i].title);
    let body = style(text_input(&n.body, FluentTheme::BODY))
        .key("note-body")
        .min_h(120.0)
        .py(8.0)
        .label("Note text")
        .placeholder("Write an observation", t.field_hint())
        .on_edit(move |s: &mut State| &mut s.notes[i].body)
        .on_submit(move |s: &mut State, _| s.notes[i].body.insert("\n"));
    let form = card(t)
        .child(
            col()
                .w_full()
                .padding(20.0)
                .gap(8.0)
                .child(label("Title", t))
                .child(title),
        )
        .child(rule(t))
        .child(
            col()
                .w_full()
                .padding(20.0)
                .gap(8.0)
                .child(label("Note text", t))
                .child(body)
                .children(s.word_count.then(|| {
                    small(
                        format!("{} words", n.body.text.split_whitespace().count()),
                        t,
                    )
                })),
        );
    col()
        .w_full()
        .gap(30.0)
        .child(summary(
            source,
            "Available in this session",
            mark(&g::FILE_TEXT, t),
            Some(action),
            tight,
            t,
        ))
        .child(section("Note editor", form, t))
        .child(section("Editor options", count_setting(s, t), t))
}
fn setting(
    key: &str,
    name: &str,
    desc: &str,
    sym: &'static Icon,
    on: bool,
    change: fn(&mut State, bool, &mut Tx),
    t: &FluentTheme,
) -> El {
    let end = row()
        .center_y()
        .gap(8.0)
        .child(label(if on { "On" } else { "Off" }, t).a11y_hidden())
        .child(Switch::new(key, name, on).build(t, change));
    SettingsRow::new(sym, name, desc).content(t, end)
}
fn compact_setting(s: &State, t: &FluentTheme) -> El {
    setting(
        "compact",
        "Compact note list",
        "Show titles without the note preview.",
        &g::LIST,
        s.compact,
        |s, v, _| s.compact = v,
        t,
    )
}
fn count_setting(s: &State, t: &FluentTheme) -> El {
    setting(
        "word-count",
        "Word count",
        "Show a running count in the editor.",
        &g::TYPE,
        s.word_count,
        |s, v, _| s.word_count = v,
        t,
    )
}
fn reset(s: &State, t: &FluentTheme) -> El {
    let defaults = !s.compact && s.word_count;
    let action = Button::new("reset", "Reset")
        .disabled(defaults)
        .build(t, |s: &mut State, _| {
            s.compact = false;
            s.word_count = true;
        });
    SettingsRow::new(
        &g::ROTATE_CCW,
        "Reset reading preferences",
        if defaults {
            "Your list and editor already use the defaults."
        } else {
            "Restore the default list density and word count."
        },
    )
    .unavailable(defaults)
    .content(t, action)
}
fn preferences(s: &State, t: &FluentTheme, dark: bool) -> El {
    let open = s.details.is_open();
    let disclosure = Disclosure::new("session", open)
        .label("Session details")
        .trigger(
            SettingsRow::new(
                &g::INFO,
                "Session details",
                "View this workspace’s storage and note counts.",
            )
            .content(
                t,
                icon(
                    if open {
                        &g::CHEVRON_UP
                    } else {
                        &g::CHEVRON_DOWN
                    },
                    14.0,
                )
                .color(t.text()),
            )
            .hover_fill(t.hover())
            .focus_ring(2.0, -2.0, t.focus()),
        )
        .content_with(|| {
            let n = s.notes.iter().filter(|n| !n.archived).count();
            let mut info = col().w_full().px(24.0).py(12.0).gap(8.0);
            for (key, value) in [
                ("Storage", "In memory".to_string()),
                ("Active notes", n.to_string()),
                ("Archived notes", (s.notes.len() - n).to_string()),
            ] {
                info = info.child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(label(key, t))
                        .child(label(value, t)),
                );
            }
            info
        })
        .on_toggle(|s: &mut State| {
            s.details.toggle();
        })
        .build();
    col()
        .w_full()
        .gap(30.0)
        .child(summary(
            "Workspace preferences",
            "Applies to this session of Field Notes.",
            mark(&g::SETTINGS, t),
            None,
            false,
            t,
        ))
        .child(section("Notebook", compact_setting(s, t), t))
        .child(section("Editor", count_setting(s, t), t))
        .child(section(
            "Appearance",
            SettingsRow::new(&g::PALETTE, "App theme", "Follows the system appearance.")
                .content(t, label(if dark { "Dark" } else { "Light" }, t)),
            t,
        ))
        .child(section(
            "Workspace",
            col()
                .w_full()
                .gap(6.0)
                .child(card(t).child(disclosure))
                .child(reset(s, t)),
            t,
        ))
}
pub(super) fn components(s: &State, t: &FluentTheme) -> El {
    let buttons = col()
        .w_full()
        .gap(6.0)
        .child(
            SettingsRow::new(&g::PLUS, "Primary", "Create a new note in this workspace.")
                .content(t, new_note(t)),
        )
        .child(
            SettingsRow::new(&g::BOOK_OPEN, "Secondary", "Open the active notebook.").content(
                t,
                Button::new("open-notebook", "Open notebook")
                    .build(t, |s: &mut State, tx| s.go(Page::Notebook, tx)),
            ),
        )
        .child(reset(s, t));
    col()
        .w_full()
        .gap(30.0)
        .child(summary(
            "Fluent controls",
            "Try the controls used throughout Field Notes.",
            mark(&g::LAYOUT_GRID, t),
            None,
            false,
            t,
        ))
        .child(section("Buttons", buttons, t))
        .child(section(
            "Switches",
            card(t)
                .child(compact_setting(s, t))
                .child(rule(t))
                .child(count_setting(s, t)),
            t,
        ))
        .child(section(
            "Navigation",
            destination(
                "open-archive",
                "Archive",
                "Open the archived collection.",
                &g::ARCHIVE,
                Page::Archive,
                t,
            ),
            t,
        ))
}
