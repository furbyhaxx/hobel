use super::{State, card};
use hobel::{El, TextEdit, col, row, text};
use hobel_fluent::{FluentTheme, controls::*};
use hobel_kit::Kit;

pub(super) struct Editors {
    color: Hsv,
    hex: TextEdit,
    time: TimeFieldState,
    count: NumberFieldState,
}

impl Default for Editors {
    fn default() -> Self {
        let color = Hsv::new(200.0, 0.75, 0.9);
        Self {
            color,
            hex: TextEdit::new(color.hex()),
            time: TimeFieldState::default(),
            count: NumberFieldState::new(Some(2.0)),
        }
    }
}

pub(super) fn view(s: &State, theme: &FluentTheme, k: &Kit) -> El {
    let editors = &s.catalog.editors;
    let color = ColorPicker::new(editors.color)
        .label("Marker color")
        .size(220.0, 112.0)
        .swatches([Hsv::new(200.0, 0.75, 0.9), Hsv::new(120.0, 0.6, 0.7)])
        .hex_field(&editors.hex, |s: &mut State| &mut s.catalog.editors.hex)
        .on_change(|s: &mut State, value, _| {
            s.catalog.editors.color = value;
        })
        .build(k);
    let count = NumberField::new(&editors.count)
        .label("Team size")
        .range(1.0..=20.0)
        .step(1.0)
        .stepper(true)
        .on_edit(|s: &mut State| &mut s.catalog.editors.count)
        .build(k);
    let time = TimeField::new(&editors.time)
        .key("departure-time")
        .label("Departure time")
        .on_edit(|s: &mut State| &mut s.catalog.editors.time)
        .build(k);
    let group = if editors.count.as_i64() == Some(1) {
        "Solo outing"
    } else {
        "Group outing"
    };
    let label = |name: &str| text(name).font(FluentTheme::BODY).color(theme.text());
    col().w_full().gap(8.0).child(
        card("Outing details", theme)
            .child(label("Team size"))
            .child(
                row()
                    .center_y()
                    .gap(12.0)
                    .child(count)
                    .child(Badge::new(group).variant(BadgeVariant::Accent).build(k)),
            )
            .child(label("Departure time"))
            .child(time)
            .child(Divider::horizontal().build(k))
            .child(color),
    )
}
