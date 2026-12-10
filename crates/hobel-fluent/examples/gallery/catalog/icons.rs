use super::*;
use hobel::text_input;
use hobel_fluent::{TextBox, icons::IconSet};

const PAGE_SIZE: usize = 12;

pub(super) fn view(s: &State, t: &FluentTheme) -> El {
    let c = &s.catalog;
    let face = c.face;
    let field = TextBox::search(
        text_input(&c.filter, FluentTheme::BODY)
            .key("icon-search")
            .label("Find an icon")
            .placeholder("Find an icon", t.field_hint())
            .on_edit(|s: &mut State| &mut s.catalog.filter)
            .on_input_change(|s: &mut State, _| s.catalog.offset = 0),
        t,
    )
    .max_w(280.0);
    let mut styles = row().gap(6.0);
    for (label, style) in [("Regular", IconSet::Regular), ("Filled", IconSet::Filled)] {
        styles = styles.child(
            Button::new(format!("face-{label}"), label)
                .appearance(if face == style {
                    ButtonAppearance::Primary
                } else {
                    ButtonAppearance::Secondary
                })
                .build(t, move |s: &mut State, _| {
                    s.catalog.face = style;
                    s.catalog.offset = 0;
                }),
        );
    }
    let query = c.filter.text.trim().to_lowercase().replace([' ', '-'], "_");
    let mut hits = 0;
    let mut grid = row().w_full().flex_wrap().gap(6.0);
    for &(name, glyph) in face
        .entries()
        .iter()
        .filter(|(name, _)| name.contains(&query))
    {
        if (c.offset..c.offset + PAGE_SIZE).contains(&hits) {
            grid = grid.child(
                col()
                    .w(145.0)
                    .min_h(82.0)
                    .padding(10.0)
                    .gap(5.0)
                    .radius(4.0)
                    .fill(t.control())
                    .child(face.symbol(glyph, 24.0, t.text()))
                    .child(
                        text(name)
                            .font(FluentTheme::CAPTION)
                            .color(t.secondary_text())
                            .wrap_anywhere(),
                    ),
            );
        }
        hits += 1;
    }
    let back = Button::new("icons-prev", "Previous")
        .disabled(c.offset == 0)
        .build(t, |s: &mut State, _| {
            s.catalog.offset = s.catalog.offset.saturating_sub(PAGE_SIZE)
        });
    let next = Button::new("icons-next", "Next")
        .disabled(c.offset + PAGE_SIZE >= hits)
        .build(t, |s: &mut State, _| s.catalog.offset += PAGE_SIZE);
    let count = if hits == 0 {
        "No matching icons".to_string()
    } else {
        format!(
            "{}–{} of {hits}",
            c.offset + 1,
            (c.offset + PAGE_SIZE).min(hits)
        )
    };
    card("Fluent System Icons", t)
        .child(styles)
        .child(field)
        .child(text(count).color(t.secondary_text()))
        .child(grid)
        .child(row().gap(6.0).child(back).child(next))
}
