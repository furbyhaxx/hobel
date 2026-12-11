//! Exercise shared commands through each Fluent surface and the window key route.

use hobel::accesskit::{Action, Role, Toggled};
use hobel::{Chord, ChordKey, ChordMod, Cx, Direction, El, Env, Key, KeyEvent, Mods, Runtime, col};
use hobel_fluent::{
    BreadcrumbBar, BreadcrumbItem, BreadcrumbOverflow, Command, CommandBar, CommandMenuItem,
    CommandSet, CommandState, FluentTheme, MenuBar, MenuBarState, MenuGroup, Ribbon, RibbonGroup,
    RibbonTab, Toolbar,
};

struct State {
    direction: Direction,
    commands: CommandSet<State>,
    menu: MenuBarState,
    open: bool,
    tools_open: bool,
    tab: usize,
    checked: bool,
    changes: usize,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    use CommandMenuItem::{Command as Item, Submenu};

    let theme = FluentTheme::for_window(cx);
    let mut layer = Vec::new();
    let menu = MenuBar::new("menus", "File menus", &s.commands)
        .group(MenuGroup::new("file", "File", [Item("new")]))
        .group(MenuGroup::new(
            "view",
            "View",
            [Submenu {
                id: "display",
                label: "Display",
                items: vec![Item("toggle")],
            }],
        ))
        .group(MenuGroup::new("tools", "Tools", [Item("share")]))
        .build(s, cx, &theme, &mut layer, &s.menu, |s: &mut State| {
            &mut s.menu
        });
    let bar = CommandBar::new("bar", "Document commands", &s.commands)
        .primary(&["new", "archive", "settings", "share", "toggle", "disabled"])
        .open(s.open)
        .build(s, cx, &theme, &mut layer, |s, open, _| s.open = open);
    let toolbar = Toolbar::new("tools", "Preview toolbar", &s.commands)
        .items(&["toggle", "share"])
        .open(s.tools_open)
        .build(s, cx, &theme, &mut layer, |s, open, _| s.tools_open = open);
    let ribbon = Ribbon::new("ribbon", "Document ribbon", &s.commands, s.tab)
        .tab(
            RibbonTab::new("file", "File")
                .group(RibbonGroup::new("Preview", &["toggle", "disabled"])),
        )
        .tab(RibbonTab::new("view", "View").group(RibbonGroup::new("Locations", &["archive"])))
        .build(s, &theme, |s, index, _, _| s.tab = index);
    col()
        .dir(s.direction)
        .w_full()
        .h_full()
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(6.0)
                .child(menu)
                .child(bar)
                .child(toolbar)
                .child(ribbon),
        )
        .children(layer)
        .on_key(|s: &mut State, event, tx| s.commands.clone().handle_shortcut(s, event, tx))
}

fn mount() -> Runtime<State> {
    mount_in(Direction::Ltr)
}

fn mount_in(direction: Direction) -> Runtime<State> {
    let commands = CommandSet::new([
        Command::new("new", "New", |_: &mut State, _| {}).icon(&hobel_icons::PLUS),
        Command::new("archive", "Archive", |_: &mut State, _| {}).icon(&hobel_icons::ARCHIVE),
        Command::new("settings", "Settings", |_: &mut State, _| {}).icon(&hobel_icons::SETTINGS),
        Command::new("share", "Share", |_: &mut State, _| {}).icon(&hobel_icons::COPY),
        Command::new("toggle", "Include archived", |s: &mut State, _| {
            s.checked = !s.checked;
            s.changes += 1;
        })
        .icon(&hobel_icons::EYE)
        .state(|s| CommandState::toggle(s.checked))
        .shortcut(Chord::new(ChordKey::Char('i')).with(ChordMod::Primary)),
        Command::new("disabled", "Open note", |_: &mut State, _| {
            panic!("disabled command ran")
        })
        .icon(&hobel_icons::EDIT_3)
        .state(|_| CommandState::action().disabled(true)),
    ]);
    let mut rt = Runtime::new(
        State {
            direction,
            commands,
            menu: MenuBarState::Closed,
            open: false,
            tools_open: false,
            tab: 0,
            checked: false,
            changes: 0,
        },
        view,
        (480.0, 460.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn key(rt: &mut Runtime<State>, value: Key) {
    rt.key(KeyEvent {
        key: value,
        mods: Default::default(),
    });
    rt.frame(0.016);
}

fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let [x, y, w, h] = rect(rt, key);
    let (x, y) = (x + w * 0.5, y + h * 0.5);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

fn has_focus(rt: &Runtime<State>, key: &str) -> bool {
    rt.elements()
        .iter()
        .any(|n| n.key.as_deref() == Some(key) && n.focused)
}

#[test]
fn menu_bar_switches_headers_and_escape_closes_one_level() {
    let mut rt = mount();
    key(&mut rt, Key::Tab);
    assert!(has_focus(&rt, "menus-header-file"));
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.menu.opened(), Some("file"));
    assert!(has_focus(&rt, "menus-popup-file-menu-new"));
    key(&mut rt, Key::Right);
    assert_eq!(rt.state.menu.opened(), Some("view"));
    assert!(has_focus(&rt, "menus-popup-view-menu-display"));
    key(&mut rt, Key::Right);
    assert!(has_focus(&rt, "menus-popup-view-menu-display-toggle"));
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.menu.opened(), Some("view"));
    assert!(has_focus(&rt, "menus-popup-view-menu-display"));
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.menu.opened(), None);
    assert!(has_focus(&rt, "menus-header-view"));
}

#[test]
fn menu_bar_headers_remain_reachable_by_pointer_until_dismissed() {
    let mut rt = mount();
    click(&mut rt, "menus-header-file");
    assert_eq!(rt.state.menu.opened(), Some("file"));
    let [x, y, w, h] = rect(&rt, "menus-header-tools");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    rt.frame(0.016);
    assert_eq!(rt.state.menu.opened(), Some("tools"));
    rt.pointer_down(420.0, 420.0);
    rt.pointer_up(420.0, 420.0);
    rt.frame(0.016);
    assert_eq!(rt.state.menu.opened(), None);
}

#[test]
fn resizing_moves_commands_to_overflow_with_their_live_state() {
    let mut rt = mount();
    click(&mut rt, "ribbon-file-0-toggle");
    assert!(rt.state.checked);
    let tree = rt.accessibility_tree();
    let (_, ribbon_toggle) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("ribbon-file-0-toggle"))
        .unwrap_or_else(|| panic!("missing ribbon toggle"));
    assert_eq!(ribbon_toggle.toggled(), Some(Toggled::True));
    let (_, ribbon_disabled) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("ribbon-file-0-disabled"))
        .unwrap_or_else(|| panic!("missing disabled ribbon command"));
    assert!(ribbon_disabled.is_disabled());
    assert!(
        rt.elements()
            .iter()
            .all(|el| el.key.as_deref() != Some("bar-more"))
    );
    rt.update(|_, tx| tx.focus("bar-toggle", true));
    rt.frame(0.016);
    assert!(has_focus(&rt, "bar-toggle"));
    rt.set_viewport((188.0, 460.0), 1.0);
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert!(
        rt.elements()
            .iter()
            .all(|el| el.key.as_deref() != Some("bar-toggle") || el.exiting)
    );
    assert!(has_focus(&rt, "bar-more"));
    key(&mut rt, Key::Enter);
    let tree = rt.accessibility_tree();
    let (_, toggle) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("bar-overflow-toggle"))
        .unwrap_or_else(|| panic!("missing overflow toggle"));
    assert_eq!(toggle.role(), Role::MenuItemCheckBox);
    assert_eq!(toggle.toggled(), Some(Toggled::True));
    let (_, disabled) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.author_id() == Some("bar-overflow-disabled"))
        .unwrap_or_else(|| panic!("missing disabled overflow entry"));
    assert!(disabled.is_disabled());
    assert!(!rt.accessibility_action("bar-overflow-disabled", Action::Click, None));
    click(&mut rt, "bar-overflow-toggle");
    assert!(!rt.state.checked);
    assert_eq!(rt.state.changes, 2);
    assert!(!rt.state.open);
    click(&mut rt, "ribbon-tab-1");
    assert_eq!(rt.state.tab, 1);
    rect(&rt, "ribbon-view-0-archive");
    click(&mut rt, "bar-more");
    rt.set_viewport((480.0, 460.0), 1.0);
    for _ in 0..3 {
        rt.frame(0.016);
    }
    assert!(!rt.state.open);
    assert!(has_focus(&rt, "bar-new"));
}

#[test]
fn one_window_accelerator_uses_the_shared_command_and_consumes_key_repeat() {
    let mut rt = mount();
    click(&mut rt, "tools-share");
    let event = KeyEvent {
        key: Key::Command('i'),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    };
    rt.key(event.clone());
    rt.repeat_key(event);
    rt.frame(0.016);
    assert_eq!(rt.state.changes, 1);
    assert!(rt.state.checked);
    click(&mut rt, "tools-toggle");
    assert_eq!(rt.state.changes, 2);
    assert!(!rt.state.checked);
}

#[test]
fn command_overflow_stays_stable_when_crossing_exact_fit_in_rtl() {
    let mut rt = mount_in(Direction::Rtl);
    let has_more = |rt: &Runtime<State>| {
        rt.elements()
            .iter()
            .any(|el| !el.exiting && el.key.as_deref() == Some("bar-more"))
    };
    // Six 34-point controls and five 4-point gaps, plus 12 points of padding on each side.
    for width in [248.0, 247.0, 248.0, 247.0, 248.0] {
        rt.set_viewport((width, 460.0), 1.0);
        for _ in 0..12 {
            rt.frame(0.016);
        }
        let overflow = width == 247.0;
        for _ in 0..8 {
            rt.frame(0.016);
            assert_eq!(has_more(&rt), overflow, "viewport width {width}");
        }
        assert!(rect(&rt, "bar-new")[0] > rect(&rt, "bar-archive")[0]);
        if overflow {
            click(&mut rt, "bar-more");
            let tree = rt.accessibility_tree();
            assert!(tree.nodes.iter().any(|(_, node)| {
                node.author_id() == Some("bar-overflow-disabled")
                    && node.label() == Some("Open note")
            }));
        } else {
            assert!(!rt.state.open);
        }
    }
}

#[test]
fn a_deep_breadcrumb_preserves_full_ancestor_names_in_overflow() {
    const LONG: &str = "Observation notebooks from the northern watershed";
    struct Trail {
        disclosure: hobel_kit::headless::DisclosureState,
        destination: Option<usize>,
    }
    let mut rt = Runtime::new(
        Trail {
            disclosure: Default::default(),
            destination: None,
        },
        |state, cx| {
            let theme = FluentTheme::for_window(cx);
            let mut layer = Vec::new();
            let ancestors = ["Overview", LONG, "Wetlands", "December"]
                .into_iter()
                .enumerate()
                .map(|(index, label)| {
                    BreadcrumbItem::new(
                        format!("location-{index}"),
                        label,
                        move |s: &mut Trail, _| {
                            s.destination = Some(index);
                        },
                    )
                })
                .collect();
            let fitted = BreadcrumbOverflow::new(
                "trail",
                "More locations",
                state.disclosure,
                |s: &mut Trail| &mut s.disclosure,
            )
            .build_with_width(
                ancestors,
                34.0,
                1.0,
                &theme,
                &theme.kit(true),
                &mut layer,
            );
            col()
                .child(BreadcrumbBar::build(
                    "Page path",
                    fitted,
                    hobel::text("Field note"),
                    &theme,
                ))
                .children(layer)
        },
        (220.0, 350.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert!(rt.accessibility_action("trail-button", Action::Click, None));
    rt.frame(0.016);
    let tree = rt.accessibility_tree();
    for (index, label) in ["Overview", LONG, "Wetlands", "December"]
        .into_iter()
        .enumerate()
    {
        let key = format!("location-{index}");
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.author_id() == Some(key.as_str()) && node.label() == Some(label)
        }));
    }
    assert!(rt.accessibility_action("location-1", Action::Click, None));
    rt.frame(0.016);
    assert_eq!(rt.state.destination, Some(1));
    assert!(!rt.state.disclosure.is_open());
}
