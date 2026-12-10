//! Title-bar suggestions keep the active route and text editor mounted.
use super::state::{Page, State};
use hobel::{El, HasPopup, Key, KeyEvent, Tx, col, el, icon, row, text};
use hobel_fluent::{FluentTheme, SearchBox};
use hobel_icons as glyph;
use hobel_kit::headless::{SuggestionEffect, SuggestionEvent};

pub(super) use hobel_kit::headless::SuggestionState as Suggestions;

fn matches(s: &State) -> Vec<usize> {
    let needle = s.query.text.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    s.notes
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            n.name().to_lowercase().contains(&needle)
                || n.body.text.to_lowercase().contains(&needle)
        })
        .map(|(i, _)| i)
        .take(8)
        .collect()
}
fn open_note(s: &mut State, id: &str, tx: &mut Tx) {
    if let Ok(index) = id.parse() {
        s.go(Page::Note(index), tx);
        tx.focus("note-title", true);
    }
}

fn edit(s: &mut State, show: bool) {
    s.suggestions.step(SuggestionEvent::Edit { show }, &[]);
}

fn key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Tab && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd {
        s.suggestions.step(SuggestionEvent::Dismiss, &[]);
        return false;
    }
    if !s.suggestions.is_open() || s.query.text.trim().is_empty() {
        return false;
    }
    let Some(action) = Suggestions::key_action(&s.query, ev, 5) else {
        return false;
    };
    let ids: Vec<_> = matches(s).into_iter().map(|id| id.to_string()).collect();
    let enabled: Vec<_> = ids.iter().map(String::as_str).collect();
    let (handled, effects) = s.suggestions.step(
        SuggestionEvent::Key {
            action,
            repeat: tx.key_repeat(),
        },
        &enabled,
    );
    for effect in effects {
        match effect {
            SuggestionEffect::Reveal(id) => tx.scroll_into_view(format!("match-{id}")),
            SuggestionEffect::Choose(id) => open_note(s, id, tx),
            SuggestionEffect::Dismissed => s.query.clear(),
            SuggestionEffect::SubmitDraft => {}
        }
    }
    handled
}

pub(super) fn build(s: &State, t: &FluentTheme) -> (El, Option<El>) {
    let open = s.suggestions.is_open() && !s.query.text.trim().is_empty();
    let items = if open { matches(s) } else { Vec::new() };
    let ids: Vec<_> = items.iter().map(usize::to_string).collect();
    let enabled: Vec<_> = ids.iter().map(String::as_str).collect();
    let current = s
        .suggestions
        .active(&enabled)
        .and_then(|id| id.parse::<usize>().ok());
    let mut field = SearchBox::with_input(
        "search",
        "Search notes",
        "Clear search",
        &s.query,
        t,
        |s: &mut State| &mut s.query,
        |input| {
            let mut input = input
                .role("combobox")
                .has_popup(HasPopup::Listbox)
                .expanded(open)
                .on_input_change(|s: &mut State, _| {
                    edit(s, !s.query.text.trim().is_empty());
                })
                .on_input_key(key)
                .on_focus_change(|s: &mut State, focused, _| {
                    edit(s, focused && !s.query.text.trim().is_empty());
                });
            if open {
                input = input.controls("suggestions");
            }
            if let Some(id) = current {
                input = input.active_descendant(format!("match-{id}"));
            }
            input
        },
    )
    .key("search-field");
    if open {
        field = field.fill(t.canvas());
        field = field.corners([14.0, 14.0, 0.0, 0.0]);
    }
    let popup = open.then(|| {
        let mut list = col()
            .key("suggestions")
            .role("listbox")
            .label("Matching notes")
            .w_full()
            .gap(4.0)
            .padding(8.0)
            .max_h(320.0)
            .min_h(0.0)
            .shrink()
            .scroll(Default::default());
        if items.is_empty() {
            list = list.child(
                text("No matching notes")
                    .padding(10.0)
                    .color(t.secondary_text()),
            );
        }
        for id in items {
            let option = id.to_string();
            let hovered = option.clone();
            let n = &s.notes[id];
            let selected = current == Some(id);
            let ink = if selected {
                t.selected_text()
            } else {
                t.text()
            };
            let item = row()
                .key(format!("match-{id}"))
                .role("option")
                .focus_selected(current == Some(id))
                .label(n.name())
                .preserve_focus_on_press(true)
                .min_h(60.0)
                .w_full()
                .center_y()
                .gap(12.0)
                .px(12.0)
                .radius(4.0)
                .fill(if current == Some(id) {
                    if t.forced_colors() {
                        t.selected()
                    } else {
                        t.control()
                    }
                } else {
                    t.surface()
                })
                .children((current == Some(id)).then(|| {
                    el().absolute(0.0, 21.0)
                        .w(3.0)
                        .h(18.0)
                        .radius(1.5)
                        .fill(t.accent())
                }))
                .child(icon(&glyph::FILE_TEXT, 18.0).color(ink))
                .child(
                    col()
                        .min_w(0.0)
                        .shrink()
                        .child(text(n.name()).font(FluentTheme::BODY).color(ink).truncate())
                        .child(
                            text(if n.archived { "Archive" } else { "Notebook" })
                                .font(FluentTheme::CAPTION)
                                .color(if selected && t.forced_colors() {
                                    ink
                                } else {
                                    t.secondary_text()
                                }),
                        ),
                )
                .on_hover(move |s: &mut State| {
                    s.suggestions
                        .step(SuggestionEvent::Highlight(&hovered), &[&hovered]);
                })
                .on_press_tx(move |s: &mut State, tx| {
                    if s.query.preedit().is_none()
                        && s.suggestions
                            .step(SuggestionEvent::Choose(&option), &[&option])
                            .0
                    {
                        open_note(s, &option, tx);
                    }
                });
            list = list.child(item);
        }
        let footer = text("Enter to open  ·  Esc to close")
            .font(FluentTheme::CAPTION)
            .px(18.0)
            .py(9.0)
            .color(t.secondary_text());
        SearchBox::suggestions("search-field", list, Some(footer), t).key("search-popup")
    });
    (field, popup)
}
