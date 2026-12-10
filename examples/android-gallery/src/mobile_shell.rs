use hobel::{col, row, text, AppSpec, Cx, El, TextEdit, WindowSpec};
use hobel_kit::{
    glyphs, Avatar, BottomSheet, BottomSheetState, Button, Chip, ChipVariant, EmptyState,
    FloatingActionButton, Kit, ListTile, NavDestination, NavigationBar, ProgressButton, Scaffold,
    SheetDetent, TextInput, TopAppBar,
};

#[derive(Default)]
struct State {
    settings: bool,
    downloaded: bool,
    playing: bool,
    sheet: BottomSheetState,
    note: TextEdit,
}

pub(crate) fn open() {
    hobel::open_window(WindowSpec::new(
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
                row().px(16.0).pt(12.0).gap(8.0).child(
                    Chip::new("Downloaded")
                        .variant(ChipVariant::Filter)
                        .selected(s.downloaded)
                        .on_press(|s: &mut State| s.downloaded = !s.downloaded)
                        .build(&k),
                ),
            )
            .child(
                col().w_full().px(16.0).child(
                    ProgressButton::new(if s.playing {
                        "Pause · 32 min left"
                    } else {
                        "Resume · 32 min left"
                    })
                    .icon(&glyphs::CARET_RIGHT)
                    .progress(0.36)
                    .on_press(|s: &mut State| s.playing = !s.playing)
                    .build(&k),
                ),
            )
            .child(
                ListTile::new("The Library")
                    .subtitle("Chapter 1 · 18 min left")
                    .leading(Avatar::new("The Library").squircle().build(&k))
                    .divider(true)
                    .on_press(|s: &mut State| s.sheet.open(SheetDetent::Half))
                    .build(&k),
            )
            .child(
                ListTile::new("Field Notes")
                    .subtitle("Chapter 4 · Downloaded")
                    .leading(Avatar::new("Field Notes").squircle().build(&k))
                    .on_press(|s: &mut State| s.sheet.open(SheetDetent::Half))
                    .build(&k),
            )
    };
    let reduced = cx.system_reduced_transparency();
    let mut mini = row()
        .min_h(54.0)
        .center_y()
        .px(14.0)
        .gap(12.0)
        .radius(999.0)
        .continuous_corners()
        .fill(k.c.layer_01.alpha(if reduced {
            1.0
        } else if k.dark {
            0.86
        } else {
            0.90
        }))
        .border(
            0.5,
            if k.dark {
                k.c.white.alpha(0.11)
            } else {
                k.c.black.alpha(0.08)
            },
        )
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
        );
    if !reduced {
        mini = mini.backdrop_blur(18.0);
    }
    Scaffold::new(body)
        .top_app_bar(TopAppBar::new("My library").large())
        .navigation(
            NavigationBar::new("Sections", if s.settings { "notes" } else { "library" })
                .destination(NavDestination::new("library", "Library", &glyphs::SEARCH))
                .destination(NavDestination::new("notes", "Notes", &glyphs::COPY))
                .on_select(|s: &mut State, key| s.settings = key == "notes"),
        )
        .bottom_bar(k.elevate(mini, &k.elevation.floating))
        .floating_action(
            FloatingActionButton::new(&glyphs::PLUS, "Add note")
                .extended()
                .on_press(|s: &mut State| s.sheet.open(SheetDetent::Half)),
        )
        .build(&k, cx)
}
