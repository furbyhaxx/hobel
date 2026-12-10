//! Ergonomic `.mount(&kit, cx)` overlay helpers and `Kit::for_cx` / `Metrics::touch` density.

use hobel::{col, row, text, Cx, El, Env, Key, KeyEvent, Mods, Runtime, TextEdit, TouchPhase};
use hobel_kit::{
    Button, Collapsible, Combobox, ComboboxOption, ComboboxState, ControlSize, Dialog, HoverCard, IconButton, Kit,
    Menu, MenuItem, Popover, PopupItem, PopupList, SegmentedControl, Select, Switch, TextInput, Toast, ToastRegion,
    Tooltip,
};

fn find<S: 'static>(rt: &Runtime<S>, key: &str) -> hobel::runtime::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("no element with key {key:?}"))
}

fn has_key<S: 'static>(rt: &Runtime<S>, key: &str) -> bool {
    rt.elements().into_iter().any(|e| e.key.as_deref() == Some(key))
}

#[derive(Default)]
struct MountApp {
    dialog_open: bool,
    popover_open: bool,
    select_open: bool,
    menu_open: bool,
    tooltip_open: bool,
    hover_card_open: bool,
    popup_list_open: bool,
    toast_open: bool,
    combobox: ComboboxState,
    chosen: Option<String>,
    menu_hits: usize,
}

fn mount_view(s: &MountApp, cx: &mut Cx<MountApp>) -> El {
    let k = Kit::for_cx(true, cx);

    Dialog::new("dlg", "Confirm")
        .open(s.dialog_open)
        .on_close(|s: &mut MountApp| s.dialog_open = false)
        .child(text("Dialog body"))
        .mount(&k, cx);

    let pop = Popover::new("pop")
        .open(s.popover_open)
        .title("Details")
        .trigger(Button::new("Pop").on_press(|s: &mut MountApp| s.popover_open = !s.popover_open).build(&k))
        .on_close(|s: &mut MountApp| s.popover_open = false)
        .child(text("Popover body"))
        .mount(&k, cx);

    let sel = Select::new("sel", &["Alpha", "Beta"])
        .open(s.select_open)
        .placeholder("Pick")
        .on_toggle(|s: &mut MountApp| s.select_open = !s.select_open)
        .on_close(|s: &mut MountApp| s.select_open = false)
        .on_choose(|s: &mut MountApp, v, _| {
            s.chosen = Some(v.to_owned());
            s.select_open = false;
        })
        .mount(&k, cx);

    let menu = Menu::new("mnu")
        .open(s.menu_open)
        .trigger(Button::new("Menu").on_press(|s: &mut MountApp| s.menu_open = !s.menu_open).build(&k))
        .on_close(|s: &mut MountApp| s.menu_open = false)
        .item(MenuItem::new("Action").on_select(|s: &mut MountApp| {
            s.menu_hits += 1;
            s.menu_open = false;
        }))
        .mount(&k, cx);

    let tip = Tooltip::new("tip")
        .text(&k, "Helpful tip")
        .open(s.tooltip_open)
        .trigger(Button::new("Tip").build(&k))
        .mount(&k, cx);

    let hcard = HoverCard::new("hcard")
        .open(s.hover_card_open)
        .trigger(Button::new("Card").build(&k))
        .child(text("Card body"))
        .mount(&k, cx);

    let combo_opts = [ComboboxOption::new("one", "One"), ComboboxOption::new("two", "Two")];
    let combo = Combobox::new("cmb", &s.combobox, &combo_opts, |s: &mut MountApp| &mut s.combobox)
        .label("Choose item")
        .on_choose(|s: &mut MountApp, v, _| s.chosen = Some(v.to_owned()))
        .mount(&k, cx);

    if s.popup_list_open {
        PopupList::<MountApp>::new("plist", "mount-root").items([PopupItem::new("item-1", "Item 1")]).mount(&k, cx);
    }

    if s.toast_open {
        ToastRegion::new().toast(Toast::new("t1", "Saved").build(&k)).mount(&k, cx);
    }

    col()
        .key("mount-root")
        .w_full()
        .h_full()
        .padding(16.0)
        .gap(8.0)
        .child(row().gap(8.0).child(pop).child(sel).child(menu).child(tip).child(hcard))
        .child(combo)
}

#[test]
fn mount_helpers_work_without_layer_plumbing_across_all_overlays() {
    let mut rt = Runtime::new(MountApp::default(), mount_view, (640.0, 480.0), Env::new(true, 1.0));
    rt.frame(0.0);
    // Nothing open -> no overlay wrapper created.
    assert!(!has_key(&rt, "hobel-overlay-root"));

    // Dialog mount + Escape dismiss.
    rt.update(|s, _| s.dialog_open = true);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    assert!(has_key(&rt, "dlg-dialog"));
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.dialog_open);
    assert!(!has_key(&rt, "dlg-dialog"));

    // Popover, Tooltip, HoverCard, PopupList, ToastRegion mount cleanly.
    rt.update(|s, _| {
        s.popover_open = true;
        s.tooltip_open = true;
        s.hover_card_open = true;
        s.popup_list_open = true;
        s.toast_open = true;
    });
    rt.frame(1.0 / 60.0);
    assert!(has_key(&rt, "pop-content"));
    assert!(has_key(&rt, "tip-tooltip"));
    assert!(has_key(&rt, "hcard-card"));
    assert!(has_key(&rt, "plist-content"));
    assert!(has_key(&rt, "toast-region"));

    // Close those, then test Select, Menu, and Combobox.
    rt.update(|s, _| {
        s.popover_open = false;
        s.tooltip_open = false;
        s.hover_card_open = false;
        s.popup_list_open = false;
        s.toast_open = false;
        s.select_open = true;
    });
    rt.frame(1.0 / 60.0);
    assert!(has_key(&rt, "sel-content"));
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.select_open);

    rt.update(|s, _| s.menu_open = true);
    rt.frame(1.0 / 60.0);
    assert!(has_key(&rt, "mnu-menu"));
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.menu_open);

    // Open Combobox via its toggle trigger and verify its popover mounts.
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    let trigger = find(&rt, "cmb-value-trigger");
    let cx_pos = trigger.rect[0] + trigger.rect[2] / 2.0;
    let cy_pos = trigger.rect[1] + trigger.rect[3] / 2.0;
    rt.pointer_down(cx_pos, cy_pos);
    rt.pointer_up(cx_pos, cy_pos);
    rt.frame(1.0 / 60.0);
    assert!(has_key(&rt, "cmb-content"));
}

#[derive(Default)]
struct DensityApp {
    edit: TextEdit,
    dialog_open: bool,
    menu_open: bool,
}

fn density_view(s: &DensityApp, cx: &mut Cx<DensityApp>) -> El {
    let k = Kit::for_cx(true, cx);

    Dialog::new("tdlg", "Touch Dialog")
        .open(s.dialog_open)
        .on_close(|s: &mut DensityApp| s.dialog_open = false)
        .child(text("Body"))
        .mount(&k, cx);

    let menu = Menu::new("tmenu")
        .open(s.menu_open)
        .trigger(Button::new("Menu").build(&k).key("btn-menu"))
        .item(MenuItem::new("First").key("menu-row-0"))
        .mount(&k, cx);

    col()
        .w_full()
        .h_full()
        .padding(16.0)
        .gap(8.0)
        .child(Button::new("Regular").control_size(ControlSize::Regular).build(&k).key("btn-reg"))
        .child(Button::new("Large").control_size(ControlSize::Large).build(&k).key("btn-lg"))
        .child(IconButton::new(k.glyph.close).control_size(ControlSize::Regular).label("Close").build(&k).key("ib-reg"))
        .child(TextInput::new(&s.edit).build(&k).key("text-field"))
        .child(SegmentedControl::new(&["One", "Two"], Some(0)).build(&k).key("seg"))
        .child(Collapsible::new("Section", false).build(&k).key("coll"))
        .child(Switch::new(true).control_size(ControlSize::Regular).build(&k).key("sw-reg"))
        .child(Switch::new(true).standard().build(&k).key("sw-std"))
        .child(menu)
}

#[test]
fn kit_for_cx_preserves_desktop_metrics_on_hover_and_applies_touch_targets_on_touch() {
    let mut rt = Runtime::new(
        DensityApp { dialog_open: true, menu_open: true, ..Default::default() },
        density_view,
        (600.0, 800.0),
        Env::new(true, 1.0),
    );

    // Desktop (PrimaryPointer::Hover) preserves existing defaults.
    rt.frame(0.0);
    assert_eq!(find(&rt, "btn-reg").rect[3], 24.0);
    assert_eq!(find(&rt, "btn-lg").rect[3], 28.0);
    assert_eq!(find(&rt, "ib-reg").rect[3], 24.0);
    assert_eq!(find(&rt, "text-field").rect[3], 28.0);
    assert_eq!(find(&rt, "seg").rect[3], 28.0);
    assert_eq!(find(&rt, "close").rect[3], 20.0);
    assert_eq!(find(&rt, "menu-row-0").rect[3], 28.0);

    // Touch mode via set_touch_controls(true) -> >= 44 pt hit targets.
    rt.set_touch_controls(true);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    assert!(find(&rt, "btn-reg").rect[3] >= 44.0, "regular button >= 44pt, got {:?}", find(&rt, "btn-reg").rect);
    assert!(find(&rt, "btn-lg").rect[3] >= 48.0, "large button >= 48pt");
    assert!(find(&rt, "ib-reg").rect[2] >= 44.0 && find(&rt, "ib-reg").rect[3] >= 44.0, "regular icon button >= 44pt");
    assert!(find(&rt, "text-field").rect[3] >= 44.0, "text field >= 44pt");
    assert!(find(&rt, "seg").rect[3] >= 44.0, "segmented >= 44pt");
    assert!(find(&rt, "close").rect[2] >= 44.0 && find(&rt, "close").rect[3] >= 44.0, "dialog close >= 44pt");
    assert!(find(&rt, "menu-row-0").rect[3] >= 44.0, "popup row >= 44pt");
    assert!(find(&rt, "coll").rect[3] >= 44.0, "disclosure header >= 44pt");
    assert!(find(&rt, "sw-reg").rect[3] >= 36.0, "switch scaled up for touch");
    assert!(find(&rt, "sw-std").rect[3] >= 32.0, "standard switch scaled up for touch");

    // Switching back to mouse/hover restores desktop metrics.
    rt.pointer_move(10.0, 10.0);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    assert_eq!(find(&rt, "btn-reg").rect[3], 24.0);
    assert_eq!(find(&rt, "close").rect[3], 20.0);

    // A live touch event re-activates touch metrics automatically.
    rt.touch(1, TouchPhase::Started, 10.0, 10.0, 0.0);
    rt.touch(1, TouchPhase::Ended, 10.0, 10.0, 0.01);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    assert!(find(&rt, "btn-reg").rect[3] >= 44.0);
}
