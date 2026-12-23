use hobel::test::{By, TestApp};
use hobel::{Cx, El, Key, Mods, TextEdit};

use super::Adaptive;
use crate::{
    Brand, Button, Checkbox, EmptyState, Field, Kit, ListDetail, ListGroup, ListTile, Modal, NavDestination, NavigationBar, Scaffold,
    Screen, StatTile, TextArea, TextInput,
};

const BRAND: Brand = Brand::new(162.0);
const CUE: &str = "Right after I get out of bed and long before I look at my phone";

#[derive(Default)]
struct App {
    open: Option<usize>,
    adding: bool,
    saved: Vec<String>,
    title: TextEdit,
    note: TextEdit,
    error: Option<&'static str>,
    query: TextEdit,
}

impl App {
    fn save(&mut self) {
        if self.title.text.is_empty() {
            self.error = Some("Give it a name.");
            return;
        }
        self.saved.push(self.title.text.clone());
        self.adding = false;
    }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let k = BRAND.kit(cx.system_dark(), cx);
    let a = Adaptive::of(cx);
    let split = ListDetail::splits(&a);
    let list = |a: &Adaptive| {
        let rows = (0..14).map(|i| {
            let tick = |label: &str| Checkbox::new(false).label(format!("{label} {i}")).hide_label().on_toggle(|_: &mut App| {});
            ListTile::new(format!("Row {i}"))
                .subtitle(CUE)
                .control(tick("Done").build(&k))
                .trailing(tick("Pin").build(&k).key(format!("pin-{i}")))
                .selected(split && s.open == Some(i))
                .on_press(move |s: &mut App| s.open = Some(i))
                .build(&k)
                .key(format!("row-{i}"))
        });
        let search = TextInput::new(&s.query).label("Search").on_edit(|s: &mut App| &mut s.query).clear_button().build(&k);
        let tiles = ["Open", "Done", "This week"].map(|l| {
            StatTile::new(l, "12").icon(&crate::glyphs::SEARCH).on_press(|s: &mut App| s.open = Some(0))
        });
        Screen::new("list", "List").toolbar(search).child(a.tiles(&k, tiles)).child(ListGroup::new().rows(rows).build(&k)).build(&k, a)
    };
    let detail = |a: &Adaptive| {
        let screen = Screen::new("detail", format!("Detail {}", s.open.unwrap_or_default()));
        let screen = if split { screen } else { screen.on_back("Back to list", |s: &mut App| s.open = None) };
        screen.build(&k, a)
    };
    let body = ListDetail::new(s.open.is_some(), list, detail).placeholder(EmptyState::new("Pick a row")).build(&k, &a);
    let title = TextInput::new(&s.title).label("Name").on_edit(|s: &mut App| &mut s.title).build(&k);
    let note = TextArea::new(&s.note).label("Note").on_edit(|s: &mut App| &mut s.note).build(&k);
    Modal::new("add", "Add a row")
        .open(s.adding)
        .on_close(|s: &mut App| s.adding = false)
        .child(Field::new().label("Name").error(s.error).control(title).build(&k))
        .child(Field::new().label("Note").control(note).build(&k))
        .secondary(Button::new("Cancel").on_press(|s: &mut App| s.adding = false))
        .primary("Save", true, App::save)
        .mount(&k, cx);
    Scaffold::new(body)
        .navigation(
            NavigationBar::new("Main", "list")
                .docked()
                .destination(NavDestination::new("list", "List", &crate::glyphs::SEARCH).badge("3"))
                .on_select(|_: &mut App, _| {}),
        )
        .primary_action("Add a row", &crate::glyphs::SEARCH, |s: &mut App| s.adding = true)
        .build(&k, cx)
}

#[test]
fn a_phone_shows_one_pane_and_a_way_back_where_a_desktop_shows_both() {
    let mut phone = TestApp::phone(App::default(), view);
    phone.click(By::role_and_name("button", "Row 1"));
    phone.settle();
    assert!(phone.find_text("Detail 1").is_some() && phone.find_text("Row 1").is_none());
    phone.click(By::role_and_name("button", "Back to list"));
    phone.settle();
    assert!(phone.find_text("Row 1").is_some() && phone.find_text("Detail 1").is_none());

    let mut desktop = TestApp::new((1280.0, 800.0), App::default(), view);
    assert!(desktop.find_text("Pick a row").is_some());
    desktop.click(By::role_and_name("button", "Row 1"));
    desktop.settle();
    assert!(desktop.find_text("Detail 1").is_some() && desktop.find_text("Row 1").is_some());
    assert!(desktop.find_text("Back to list").is_none());
}

#[test]
fn a_modal_is_a_sheet_on_phones_and_centred_on_desktops() {
    let place = |mut app: TestApp<App>, height: f32| {
        app.click(By::role_and_name("button", "Add a row"));
        app.settle();
        let [_, y, _, h] = app.find_key("add-dialog").unwrap().rect;
        (y, height - y - h)
    };
    let (above, below) = place(TestApp::phone(App::default(), view), 844.0);
    assert!(below < 60.0 && above > below * 2.0, "sheet: {above} above, {below} below");
    let (above, below) = place(TestApp::new((1280.0, 800.0), App::default(), view), 800.0);
    assert!((above - below).abs() < 2.0, "dialog: {above} above, {below} below");
}

#[test]
fn a_form_reports_its_error_then_saves() {
    let mut app = TestApp::phone(App::default(), view);
    app.click(By::role_and_name("button", "Add a row"));
    app.settle();
    app.click(By::role_and_name("button", "Save"));
    app.settle();
    assert!(app.find_text("Give it a name.").is_some());
    app.click(By::role_and_name("textbox", "Name"));
    app.type_text("Rent");
    app.click(By::role_and_name("button", "Save"));
    app.settle();
    assert_eq!(app.state().saved, ["Rent"]);
    assert!(app.find_key("add-dialog").is_none());
}

#[test]
fn a_form_is_filled_in_and_saved_from_the_keyboard() {
    let mut app = TestApp::new((1280.0, 800.0), App::default(), view);
    app.click(By::role_and_name("button", "Add a row"));
    app.settle();
    app.type_text("Rent");
    app.press_key(Key::Tab);
    app.type_text("Due");
    app.press_key(Key::Enter);
    app.type_text("monthly");
    assert!(app.state().saved.is_empty());
    assert_eq!(app.state().note.text, "Due\nmonthly");
    app.press_key_with_mods(Key::Tab, Mods { shift: true, ..Mods::default() });
    app.press_key(Key::Enter);
    app.settle();
    assert_eq!(app.state().saved, ["Rent"]);
}

#[test]
fn a_form_on_a_phone_opens_with_the_keyboard_down() {
    let mut app = TestApp::phone(App::default(), view);
    app.click(By::role_and_name("button", "Add a row"));
    app.settle();
    assert!(!app.state().title.focused);
}

#[test]
fn a_form_stays_usable_on_a_phone_on_its_side_with_the_keyboard_up() {
    let mut app = TestApp::new((915.0, 412.0), App::default(), view).touch(true).safe_area([24.0, 0.0, 24.0, 0.0]);
    app.click(By::role_and_name("button", "Add a row"));
    app.settle();
    app.click(By::role_and_name("textbox", "Name"));
    app.set_keyboard_inset(260.0);
    app.settle();
    let [_, top, _, h] = app.find_key("add-dialog").unwrap().rect;
    assert!(top >= 24.0 && top + h <= 412.0 - 260.0, "dialog from {top} to {}", top + h);
    let field = app.find_role("textbox").into_iter().find(|e| e.focused).unwrap().rect;
    assert!(field[1] >= top && field[1] + field[3] <= top + h, "field {field:?} outside {top}..{}", top + h);
    app.type_text("Rent");
    app.press_key(Key::Enter);
    app.settle();
    assert_eq!(app.state().saved, ["Rent"]);
}

#[test]
fn return_leaves_a_destructive_answer_alone() {
    fn ask(_: &bool, cx: &mut Cx<bool>) -> El {
        let k = BRAND.kit(false, cx);
        Modal::new("ask", "Delete plan?")
            .open(true)
            .on_close(|_: &mut bool| {})
            .destructive("Delete plan", |deleted: &mut bool| *deleted = true)
            .mount(&k, cx);
        hobel::col()
    }
    let mut app = TestApp::new((1280.0, 800.0), false, ask);
    app.press_key(Key::Enter);
    assert!(!app.state());
    app.click(By::role_and_name("button", "Delete plan"));
    assert!(app.state());
}

#[test]
fn every_block_meets_touch_targets_on_phones_and_tablets() {
    for adding in [false, true] {
        let state = || App { adding, query: TextEdit::new("rent"), ..App::default() };
        for mut app in [TestApp::phone(state(), view), TestApp::tablet(state(), view)] {
            app.settle();
            let issues = app.a11y_issues();
            assert!(issues.is_empty(), "adding {adding}: {issues:#?}");
        }
    }
}

#[test]
fn a_long_row_ends_before_its_trailing_control() {
    for app in [TestApp::phone(App::default(), view), TestApp::new((1280.0, 800.0), App::default(), view)] {
        let [x, _, w, _] = app.find_text(CUE).unwrap().rect;
        let pin = app.find_key("pin-0").unwrap().rect[0];
        assert!(w > 80.0 && x + w <= pin, "text ends at {}, control starts at {pin}", x + w);
    }
}

#[test]
fn tiles_in_a_row_share_one_layout() {
    for app in [
        TestApp::phone(App::default(), view),
        TestApp::tablet(App::default(), view),
        TestApp::new((1280.0, 800.0), App::default(), view),
    ] {
        let buttons = app.find_role("button");
        let heights = ["Open: 12", "Done: 12", "This week: 12"].map(|label| {
            buttons.iter().find(|b| b.label.as_deref() == Some(label)).unwrap().rect[3]
        });
        assert!(heights.iter().all(|h| (h - heights[0]).abs() < 0.5), "{heights:?}");
    }
}

#[test]
fn stat_values_fit_before_icons_go_beside_them() {
    const VALUES: [&str; 3] = ["$2,819.09", "$93.96", "2 h 35 min"];
    fn stats(_: &(), cx: &mut Cx<()>) -> El {
        let k = BRAND.kit(false, cx);
        let a = Adaptive::full(cx);
        let tiles = VALUES.map(|v| StatTile::new("Total", v).icon(&crate::glyphs::SEARCH));
        hobel::col().w_full().px(a.gutter()).child(a.tiles(&k, tiles))
    }
    for app in [TestApp::phone((), stats), TestApp::tablet((), stats), TestApp::new((1280.0, 800.0), (), stats)] {
        for value in VALUES {
            let info = app.find_text(value).unwrap();
            let font = BRAND.kit_for(false, true).ty.title();
            assert!(!info.text_cut && info.rect[2] >= hobel::text::measure(value, &[], font, None).0, "{value}: {:?}", info.rect);
        }
    }
}

#[test]
fn switches_have_touch_targets_with_and_without_visible_labels() {
    fn switches(_: &bool, cx: &mut Cx<bool>) -> El {
        let k = BRAND.kit(false, cx);
        let toggle = |name| crate::Switch::new(false).label(name).on_toggle(|s: &mut bool| *s = !*s);
        hobel::col().child(toggle("Favourite").build(&k)).child(toggle("Mute").hide_label().build(&k))
    }
    let app = TestApp::phone(false, switches);
    assert!(app.a11y_issues().is_empty(), "{:?}", app.a11y_issues());
}

#[test]
fn selected_navigation_text_reads_in_every_hue() {
    use crate::tokens::palette::contrast;
    for hue in (0..360).step_by(20) {
        for dark in [false, true] {
            let k: Kit = Brand::new(hue as f32).kit_for(dark, true);
            let badge = k.alpha(k.c.bg_accent, 0.16);
            let pill = crate::over(k.c.layer_03, k.c.layer_01);
            for under in [k.c.page, k.c.surface_raised] {
                let ratio = contrast(k.c.text_muted, crate::over(k.c.layer_03, under));
                assert!(ratio >= 4.5, "subtle badge hue {hue} dark {dark}: {ratio}");
            }
            for (fill, under) in [(k.c.layer_03, k.c.layer_01), (badge, k.c.layer_01), (badge, pill)] {
                let ink = crate::mobile::accent_text(&k, fill, under);
                let ratio = contrast(ink, crate::over(fill, under));
                assert!(ratio >= 4.5, "hue {hue} dark {dark}: {ratio}");
            }
        }
    }
}
