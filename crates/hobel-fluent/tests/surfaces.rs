//! Shared expansion state and focus through Fluent surface slots.

use hobel::accesskit::{Orientation as A11yOrientation, Role};
use hobel::{Cursor, Cx, El, Env, Key, KeyEvent, Runtime, col, row, text};
use hobel_fluent::{Accordion, AccordionItem, AccordionState, Button, Card, Divider, FluentTheme};

struct State {
    accordion: AccordionState,
    nested_presses: usize,
    card_presses: usize,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = FluentTheme::for_window(cx);
    let collapsible = Accordion::new("sections", "Note settings")
        .item(
            AccordionItem::new("first", "Display", || {
                Button::new("nested-action", "Use default display")
                    .build(&theme, |s: &mut State, _| s.nested_presses += 1)
            })
            .description("Choose how the note is presented."),
        )
        .item(AccordionItem::new("second", "Export", || {
            text("Export options")
        }))
        .item(AccordionItem::new("disabled", "Sync", || text("Sync options")).disabled(true))
        .build(&s.accordion, &theme, |s: &mut State| &mut s.accordion);
    let sections = row()
        .w_full()
        .h(48.0)
        .gap(8.0)
        .child(text("Draft"))
        .child(Divider::vertical().inset(3.0).build(&theme))
        .child(text("Three sections"));
    let passive = Card::new("passive", "Current draft")
        .header(text("Current draft"))
        .body(sections)
        .footer(
            row().child(
                Button::new("view-entry", "View entry")
                    .build(&theme, |s: &mut State, _| s.nested_presses += 1),
            ),
        )
        .build(&theme);
    let action = Card::new("clickable", "Open draft")
        .header(text("Open draft"))
        .build_action(&theme, |s: &mut State, _| s.card_presses += 1);
    col()
        .w_full()
        .h_full()
        .gap(10.0)
        .child(collapsible)
        .child(Divider::horizontal().inset(8.0).build(&theme).key("rule"))
        .child(passive)
        .child(action)
}

fn mount(accordion: AccordionState) -> Runtime<State> {
    let mut rt = Runtime::new(
        State {
            accordion,
            nested_presses: 0,
            card_presses: 0,
        },
        view,
        (540.0, 740.0),
        Env::new(true, 1.0),
    );
    rt.set_tab_visits_controls(true);
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Default::default(),
    });
    rt.frame(0.016);
    rt.settle_all();
    rt.frame(0.016);
}

fn focus(rt: &mut Runtime<State>, key: &str) {
    rt.update(|_, tx| tx.focus(key, true));
    rt.frame(0.016);
}

fn focused(rt: &Runtime<State>, key: &str) -> bool {
    rt.elements()
        .iter()
        .any(|el| el.key.as_deref() == Some(key) && el.focused)
}

fn pointer(rt: &mut Runtime<State>, key: &str, click: bool) {
    rt.settle_all();
    rt.frame(0.016);
    let [x, y, w, h] = rt
        .elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some(key) && !el.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect;
    let (x, y) = (x + w * 0.5, y + h * 0.5);
    rt.pointer_move(x, y);
    if click {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
    }
    rt.frame(0.016);
}

#[test]
fn single_section_preserves_heading_and_keyboard_panel_order() {
    let mut rt = mount(AccordionState::single());
    press(&mut rt, Key::Tab);
    assert!(focused(&rt, "sections-first-trigger"));
    press(&mut rt, Key::Enter);
    assert!(focused(&rt, "sections-first-trigger"));
    let tree = rt.accessibility_tree();
    let (header_id, header) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("sections-first-trigger"))
        .expect("header");
    let (panel_id, panel) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("sections-first-content"))
        .expect("panel");
    assert_eq!(header.role(), Role::Button);
    assert_eq!(header.is_expanded(), Some(true));
    assert!(header.controls().contains(panel_id));
    assert_eq!(panel.role(), Role::Region);
    assert_eq!(panel.label(), header.label());
    assert!(
        tree.nodes
            .iter()
            .any(|(_, node)| node.role() == Role::Heading && node.children().contains(header_id))
    );
    press(&mut rt, Key::Tab);
    assert!(focused(&rt, "nested-action"));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.nested_presses, 1);
    assert!(rt.state.accordion.is_open("first"));
    press(&mut rt, Key::Tab);
    assert!(focused(&rt, "sections-second-trigger"));
    press(&mut rt, Key::Text(" ".into()));
    assert!(!rt.state.accordion.is_open("first"));
    assert!(rt.state.accordion.is_open("second"));
    press(&mut rt, Key::Enter);
    assert!(!rt.state.accordion.is_open("second"));
    press(&mut rt, Key::Tab);
    assert!(
        focused(&rt, "view-entry"),
        "skip the disabled section header"
    );
}

#[test]
fn multiple_sections_open_independently() {
    let mut rt = mount(AccordionState::multiple());
    focus(&mut rt, "sections-first-trigger");
    press(&mut rt, Key::Enter);
    focus(&mut rt, "sections-second-trigger");
    press(&mut rt, Key::Text(" ".into()));
    assert!(rt.state.accordion.is_open("first"));
    assert!(rt.state.accordion.is_open("second"));
    press(&mut rt, Key::Enter);
    assert!(rt.state.accordion.is_open("first"));
    assert!(!rt.state.accordion.is_open("second"));
}

#[test]
fn a_card_has_one_action_or_independent_controls_and_separators() {
    let mut rt = mount(AccordionState::single());
    pointer(&mut rt, "passive", false);
    assert_ne!(rt.cursor(), Cursor::Pointer);
    pointer(&mut rt, "view-entry", true);
    assert_eq!(rt.cursor(), Cursor::Pointer);
    assert_eq!(rt.state.nested_presses, 1);
    assert_eq!(rt.state.card_presses, 0);
    press(&mut rt, Key::Tab);
    assert!(focused(&rt, "clickable"));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.card_presses, 1);
    assert_eq!(rt.state.nested_presses, 1);
    let tree = rt.accessibility_tree();
    assert!(
        tree.nodes.iter().any(|(_, n)| n.role() == Role::Splitter
            && n.orientation() == Some(A11yOrientation::Vertical))
    );
    assert!(tree.nodes.iter().any(|(_, n)| n.role() == Role::Splitter
        && n.orientation() == Some(A11yOrientation::Horizontal)));
}
