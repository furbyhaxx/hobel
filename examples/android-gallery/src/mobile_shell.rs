use rune::{col, row, text, AppSpec, Cx, El, TextEdit, WindowSpec};
use rune_kit::{
    glyphs, Avatar, BottomSheet, BottomSheetState, Button, Chip, ChipVariant, EmptyState,
    FloatingActionButton, Kit, ListTile, NavDestination, NavigationBar, Scaffold, SheetDetent,
    TextInput, TopAppBar,
};

#[derive(Default)]
struct State {
    settings: bool,
    downloaded: bool,
    sheet: BottomSheetState,
    note: TextEdit,
}

pub(crate) fn open() {
    rune::open_window(WindowSpec::new(
        "mobile-shell",
        AppSpec::new("Mobile shell", (390.0, 844.0), State::default, view),
    ));
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let edit = TextInput::new(&s.note)
        .label("Note")
        .placeholder("Write a note")
        .on_edit(|s: &mut State| &mut s.note)
        .build(&k)
        .w_full();
    BottomSheet::new("edit-note", &s.sheet)
        .title("Edit note")
        .bind(|s: &mut State| &mut s.sheet)
        .max_width(640.0)
        .child(col().w_full().padding(16.0).child(edit))
        .mount(&k, cx);
    let body = if s.settings {
        EmptyState::new("Nothing saved")
            .description("Add a note to get started.")
            .icon(&glyphs::COPY)
            .action("Add note", |s: &mut State| s.sheet.open(SheetDetent::Half))
            .build(&k)
    } else {
        col()
            .w_full()
            .gap(12.0)
            .child(
                row().px(16.0).pt(16.0).child(
                    Chip::new("Downloaded")
                        .variant(ChipVariant::Filter)
                        .selected(s.downloaded)
                        .on_press(|s: &mut State| s.downloaded = !s.downloaded)
                        .build(&k),
                ),
            )
            .child(
                ListTile::new("The Library")
                    .subtitle("Chapter 1")
                    .leading(Avatar::new("The Library").squircle().build(&k))
                    .on_press(|s: &mut State| s.sheet.open(SheetDetent::Half))
                    .build(&k),
            )
    };
    Scaffold::new(body)
        .top_app_bar(TopAppBar::new("My library"))
        .navigation(
            NavigationBar::new("Sections", if s.settings { "notes" } else { "library" })
                .destination(NavDestination::new("library", "Library", &glyphs::SEARCH))
                .destination(NavDestination::new("notes", "Notes", &glyphs::COPY))
                .on_select(|s: &mut State, key| s.settings = key == "notes"),
        )
        .bottom_bar(
            row()
                .min_h(52.0)
                .center_y()
                .px(16.0)
                .gap(12.0)
                .fill(k.c.layer_02)
                .child(
                    text("The Library · Chapter 1")
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    Button::new("Open")
                        .on_press(|s: &mut State| s.sheet.open(SheetDetent::Half))
                        .build(&k),
                ),
        )
        .floating_action(
            FloatingActionButton::new(&glyphs::PLUS, "Add note")
                .extended()
                .on_press(|s: &mut State| s.sheet.open(SheetDetent::Half)),
        )
        .build(&k, cx)
}
