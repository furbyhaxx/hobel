//! Title-bar suggestions keep the active route and text editor mounted.
use super::state::{Page, State};
use rune::machine::Effects;
use rune::{El, HasPopup, Key, KeyEvent, Tx, col, el, icon, row, text};
use rune_fluent::{FluentTheme, SearchBox};
use rune_icons as glyph;

#[derive(Clone, Copy, Default)]
pub(super) enum Suggestions {
    #[default]
    Closed,
    Open {
        active: usize,
    },
}
enum Event {
    Edit(bool),
    Highlight(usize),
    Dismiss,
    Choose(usize),
}
fn step(phase: &mut Suggestions, event: Event) -> Effects<usize> {
    match event {
        Event::Edit(true) => *phase = Suggestions::Open { active: 0 },
        Event::Highlight(i) if matches!(phase, Suggestions::Open { .. }) => {
            *phase = Suggestions::Open { active: i }
        }
        Event::Choose(index) if matches!(phase, Suggestions::Open { .. }) => {
            *phase = Suggestions::Closed;
            return Effects::one(index);
        }
        Event::Edit(false) | Event::Dismiss => *phase = Suggestions::Closed,
        _ => {}
    }
    Effects::none()
}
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
fn choose(s: &mut State, index: usize, tx: &mut Tx) {
    for i in step(&mut s.suggestions, Event::Choose(index)) {
        s.go(Page::Note(i), tx);
        tx.focus("note-title", true);
    }
}
fn key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Tab && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd {
        step(&mut s.suggestions, Event::Dismiss);
        return false;
    }
    if s.query.preedit().is_some() || ev.mods != Default::default() {
        return false;
    }
    let Suggestions::Open { active } = s.suggestions else {
        return false;
    };
    match ev.key {
        Key::Escape => {
            s.query.clear();
            step(&mut s.suggestions, Event::Dismiss);
        }
        Key::Up | Key::Down | Key::Enter => {
            let items = matches(s);
            if !items.is_empty() {
                let i = active.min(items.len() - 1);
                if ev.key == Key::Enter {
                    if !tx.key_repeat() {
                        choose(s, items[i], tx);
                    }
                } else {
                    let next = if ev.key == Key::Down {
                        (i + 1) % items.len()
                    } else {
                        (i + items.len() - 1) % items.len()
                    };
                    step(&mut s.suggestions, Event::Highlight(next));
                    tx.scroll_into_view(format!("match-{}", items[next]));
                }
            }
        }
        _ => return false,
    }
    true
}

pub(super) fn build(s: &State, t: &FluentTheme) -> (El, Option<El>) {
    let active = match s.suggestions {
        Suggestions::Open { active } if !s.query.text.trim().is_empty() => Some(active),
        _ => None,
    };
    let items = if active.is_some() {
        matches(s)
    } else {
        Vec::new()
    };
    let current = active.and_then(|i| items.get(i).copied());
    let open = active.is_some();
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
                    step(
                        &mut s.suggestions,
                        Event::Edit(!s.query.text.trim().is_empty()),
                    );
                })
                .on_input_key(key)
                .on_focus_change(|s: &mut State, focused, _| {
                    step(
                        &mut s.suggestions,
                        if focused {
                            Event::Edit(!s.query.text.trim().is_empty())
                        } else {
                            Event::Dismiss
                        },
                    );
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
        if !t.forced_colors() {
            field = field.no_focus_ring();
        }
        field = field.corners([14.0, 14.0, 0.0, 0.0]).child(
            el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                .h(2.0)
                .fill(t.accent()),
        );
    }
    let popup = active.map(|_| {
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
        for (position, id) in items.into_iter().enumerate() {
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
                    step(&mut s.suggestions, Event::Highlight(position));
                })
                .on_press_tx(move |s: &mut State, tx| choose(s, id, tx));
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
