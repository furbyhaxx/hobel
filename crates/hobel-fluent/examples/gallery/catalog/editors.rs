//! Outing schedule and marker colors using the public calendar, time and color pickers.

use std::ops::RangeInclusive;

use hobel::{El, col, row, text};
use hobel_fluent::{
    CalendarView, ColorEntryMode, ColorPicker, ColorPickerState, FluentTheme, TabBar, TabItem,
    TimePicker, TimePickerState,
    controls::{
        Badge, BadgeVariant, DatePicker, DatePickerState, DateValue, Hsv, NumberField,
        NumberFieldState, TimeValue,
    },
};
use hobel_kit::{HourCycle, Kit, TimePickerEvent, Weekday};

use super::{State, card};

const OUTING_DATES: RangeInclusive<DateValue> =
    match (DateValue::new(2028, 2, 21), DateValue::new(2028, 3, 12)) {
        (Some(first), Some(last)) => first..=last,
        _ => panic!("outings use valid civil dates"),
    };

pub(super) struct Editors {
    calendar: DatePickerState,
    departure: TimePickerState,
    check_in: TimePickerState,
    color: ColorPickerState,
    color_mode: ColorEntryMode,
    count: NumberFieldState,
    pub(super) promote: bool,
}

impl Default for Editors {
    fn default() -> Self {
        Self {
            calendar: DatePickerState::new(DateValue::new(2028, 2, 28)),
            departure: TimePickerState::new(TimeValue::hm(8, 30)),
            check_in: TimePickerState::new(TimeValue::hm(18, 15)),
            color: ColorPickerState::new(Hsv::new(200.0, 0.75, 0.9).to_color()),
            color_mode: ColorEntryMode::Rgb,
            count: NumberFieldState::new(Some(2.0)),
            promote: false,
        }
    }
}

impl Editors {
    pub(super) fn dismiss(&mut self) {
        self.departure.step(TimePickerEvent::Cancel);
        self.check_in.step(TimePickerEvent::Cancel);
    }
}

pub(super) fn view(s: &State, theme: &FluentTheme, k: &Kit, layer: &mut Vec<El>) -> El {
    let editors = &s.catalog.editors;
    let calendar = CalendarView::build(
        DatePicker::new(&editors.calendar)
            .key("outing-calendar")
            .label("Outing calendar")
            .first_day_of_week(Weekday::Monday)
            .range(OUTING_DATES)
            .on_edit(|s: &mut State| &mut s.catalog.editors.calendar),
        k,
    );
    let departure = TimePicker::new("departure-time", "Departure time", &editors.departure)
        .minute_step(15)
        .build(theme, k, layer, |s: &mut State| {
            &mut s.catalog.editors.departure
        });
    let check_in = TimePicker::new("check-in-time", "Check-in time", &editors.check_in)
        .hour_cycle(HourCycle::H24)
        .minute_step(5)
        .build(theme, k, layer, |s: &mut State| {
            &mut s.catalog.editors.check_in
        });
    let label = |name: &str| text(name).font(FluentTheme::BODY).color(theme.text());
    let times = row()
        .w_full()
        .gap(12.0)
        .flex_wrap()
        .child(
            col()
                .gap(6.0)
                .child(label("Departure time"))
                .child(departure),
        )
        .child(col().gap(6.0).child(label("Check-in time")).child(check_in));
    let count = NumberField::new(&editors.count)
        .label("Team size")
        .range(1.0..=20.0)
        .step(1.0)
        .stepper(true)
        .on_edit(|s: &mut State| &mut s.catalog.editors.count)
        .build(k);
    let group = if editors.count.as_i64() == Some(1) {
        "Solo outing"
    } else {
        "Group outing"
    };
    let schedule = card("Schedule", theme)
        .child(times)
        .child(label("Team size"))
        .child(
            row()
                .center_y()
                .gap(12.0)
                .flex_wrap()
                .child(count)
                .child(Badge::new(group).variant(BadgeVariant::Accent).build(k)),
        );
    let dates = col()
        .w(300.0)
        .max_w_frac(1.0)
        .grow(1.0)
        .gap(8.0)
        .child(card("Outing calendar", theme).child(calendar.self_start()))
        .child(schedule);
    row()
        .w_full()
        .gap(8.0)
        .items_start()
        .flex_wrap()
        .child(dates)
        .child(color(editors, theme, k).w(300.0).max_w_frac(1.0).grow(1.0))
}

fn color(editors: &Editors, theme: &FluentTheme, kit: &Kit) -> El {
    let input = ColorPicker::new("marker-color", "Marker color", &editors.color)
        .entry_mode(editors.color_mode)
        .alpha(true)
        .swatches([
            ("River blue", Hsv::new(200.0, 0.75, 0.9)),
            ("Fern green", Hsv::new(120.0, 0.6, 0.7)),
            ("Trail orange", Hsv::new(30.0, 0.8, 0.9)),
        ])
        .build(kit, |s: &mut State| &mut s.catalog.editors.color);
    let selected = usize::from(editors.color_mode == ColorEntryMode::Hsv);
    let mut input = Some(input);
    let tabs = [("rgb", "RGB"), ("hsv", "HSV")]
        .into_iter()
        .enumerate()
        .map(|(i, (id, label))| {
            let tab = TabItem::new(id, label);
            if i == selected
                && let Some(input) = input.take()
            {
                tab.panel(col().child(input))
            } else {
                tab
            }
        });
    let (tabs, panel) = TabBar::new("marker-mode", "Color coordinates", selected)
        .tabs(tabs)
        .build_parts(theme, |s: &mut State, index, _, _| {
            s.catalog.editors.color_mode = [ColorEntryMode::Rgb, ColorEntryMode::Hsv][index];
        });
    card("Marker color", theme).child(tabs).children(panel)
}
