use hobel::{Cx, Direction, El, Env, Key, KeyEvent, Runtime, col, row};
use hobel_fluent::{
    CalendarView, ColorEntryMode, ColorPicker, ColorPickerState, FluentTheme, TimePicker,
    TimePickerState,
};
use hobel_kit::{DatePicker, DatePickerState, DateValue, HourCycle, Hsv, TimeValue, Weekday};

const DATES: std::ops::RangeInclusive<DateValue> =
    match (DateValue::new(2028, 2, 21), DateValue::new(2028, 3, 5)) {
        (Some(first), Some(last)) => first..=last,
        _ => panic!("test uses valid civil dates"),
    };
const RIVER_BLUE: [u8; 3] = [0x33, 0x66, 0xff];

struct State {
    date: DatePickerState,
    time: TimePickerState,
    color: ColorPickerState,
    cycle: HourCycle,
    rtl: bool,
    mode: ColorEntryMode,
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = FluentTheme::for_window(cx);
    let kit = theme.kit(true);
    let mut layer = Vec::new();
    let date = CalendarView::build(
        DatePicker::new(&s.date)
            .key("calendar")
            .first_day_of_week(Weekday::Monday)
            .range(DATES)
            .on_edit(|s: &mut State| &mut s.date),
        &kit,
    )
    .dir(if s.rtl {
        Direction::Rtl
    } else {
        Direction::Ltr
    });
    let time = TimePicker::new("start-time", "Start time", &s.time)
        .hour_cycle(s.cycle)
        .minute_step(15)
        .build(&theme, &kit, &mut layer, |s: &mut State| &mut s.time);
    let color = ColorPicker::new("accent", "Marker", &s.color)
        .entry_mode(s.mode)
        .alpha(true)
        .swatches([("River blue", Hsv::from_srgb8(RIVER_BLUE))])
        .build(&kit, |s: &mut State| &mut s.color);
    col()
        .child(
            row()
                .gap(16.0)
                .padding(16.0)
                .child(col().gap(10.0).child(date).child(time))
                .child(color),
        )
        .children(layer)
}

fn runtime(cycle: HourCycle, rtl: bool, mode: ColorEntryMode) -> Runtime<State> {
    let state = State {
        date: DatePickerState::new(DateValue::new(2028, 2, 28)),
        time: TimePickerState::new(TimeValue::hm(11, 47)),
        color: ColorPickerState::new(Hsv::from_srgb8(RIVER_BLUE).to_color()),
        cycle,
        rtl,
        mode,
    };
    let mut runtime = Runtime::new(state, view, (660.0, 500.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime
}

fn node(rt: &Runtime<State>, key: &str) -> hobel::runtime::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let [x, y, w, h] = node(rt, key).rect;
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Default::default(),
    });
    rt.frame(0.016);
}

fn replace(rt: &mut Runtime<State>, id: &str, value: &str) {
    click(rt, id);
    key(rt, Key::Home);
    rt.key(KeyEvent {
        key: Key::End,
        mods: hobel::Mods {
            shift: true,
            ..Default::default()
        },
    });
    key(rt, Key::Text(value.into()));
    key(rt, Key::Enter);
}

#[test]
fn inline_calendar_mirrors_weekdays_and_selects_a_leap_day_then_crosses_month() {
    let mut rt = runtime(HourCycle::H24, true, ColorEntryMode::Rgb);
    assert!(node(&rt, "calendar-wd-0").rect[0] > node(&rt, "calendar-wd-1").rect[0]);
    click(&mut rt, "calendar-day-2028-02-20");
    assert_eq!(rt.state.date.selected(), DateValue::new(2028, 2, 28));
    click(&mut rt, "calendar-day-2028-02-28");
    key(&mut rt, Key::Left);
    assert!(node(&rt, "calendar-day-2028-02-29").focused);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.date.selected(), DateValue::new(2028, 2, 29));
    key(&mut rt, Key::Left);
    assert!(node(&rt, "calendar-day-2028-03-01").focused);
    assert_eq!(rt.state.date.month(), 3);
    assert!(!node(&rt, "calendar-next-month").focusable);
}

#[test]
fn time_picker_applies_stepped_draft_and_cancels_on_escape_and_outside_press() {
    let mut rt = runtime(HourCycle::H12, false, ColorEntryMode::Rgb);
    click(&mut rt, "start-time-open");
    assert!(node(&rt, "start-time-choice-hour").focused);
    click(&mut rt, "start-time-choice-period-next");
    click(&mut rt, "start-time-choice-minute-previous");
    assert_eq!(rt.state.time.draft(), TimeValue::hm(23, 30));
    assert_eq!(rt.state.time.value(), TimeValue::hm(11, 47));
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.time.draft(), None);
    assert!(node(&rt, "start-time-open").focused);
    assert_eq!(rt.state.time.value(), TimeValue::hm(11, 47));

    click(&mut rt, "start-time-open");
    click(&mut rt, "calendar-day-2028-02-28");
    assert_eq!(rt.state.time.draft(), None);
    assert_eq!(rt.state.time.value(), TimeValue::hm(11, 47));
    click(&mut rt, "start-time-open");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Tab);
    assert!(node(&rt, "start-time-choice-minute").focused);
    key(&mut rt, Key::Down);
    click(&mut rt, "start-time-apply");
    assert_eq!(rt.state.time.value(), TimeValue::hm(0, 0));
    assert!(node(&rt, "start-time-open").focused);
}

#[test]
fn time_picker_keeps_24_hour_entry_and_dismisses_with_cancel() {
    let mut rt = runtime(HourCycle::H24, false, ColorEntryMode::Rgb);
    click(&mut rt, "start-time-open");
    assert!(
        !rt.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("start-time-choice-period"))
    );
    key(&mut rt, Key::End);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Home);
    click(&mut rt, "start-time-cancel");
    assert_eq!(rt.state.time.value(), TimeValue::hm(11, 47));
    click(&mut rt, "start-time-open");
    key(&mut rt, Key::End);
    key(&mut rt, Key::Tab);
    key(&mut rt, Key::Home);
    click(&mut rt, "start-time-apply");
    assert_eq!(rt.state.time.value(), TimeValue::hm(23, 0));
}

#[test]
fn rgb_alpha_and_hex_edits_sync_and_recover_invalid_hex() {
    let mut rt = runtime(HourCycle::H24, false, ColorEntryMode::Rgb);
    replace(&mut rt, "accent-red", "255");
    assert_eq!(rt.state.color.hsv().hex(), "#ff66ff");
    replace(&mut rt, "accent-opacity", "25");
    assert_eq!(rt.state.color.color().a, 0.25);
    replace(&mut rt, "accent-hex", "#bad-value");
    assert_eq!(rt.state.color.hsv().hex(), "#ff66ff");
    assert!(rt.elements().iter().any(|el| {
        el.label.as_deref() == Some("Hex color") && el.text.as_deref() == Some("#ff66ff")
    }));
    replace(&mut rt, "accent-hex", "#abc");
    assert_eq!(rt.state.color.hsv().hex(), "#aabbcc");
    let tree = rt.accessibility_tree();
    let (_, field) = tree
        .nodes
        .iter()
        .find(|(_, node)| {
            node.label() == Some("Red") && node.role() == hobel::accesskit::Role::SpinButton
        })
        .unwrap_or_else(|| panic!("missing Red spin button"));
    assert_eq!(field.numeric_value(), Some(170.0));
    assert_eq!(rt.state.color.color().a, 0.25);
    assert!(rt.accessibility_json().to_string().contains("River blue"));
}

#[test]
fn hsv_numeric_entry_updates_the_spectrum_and_keeps_hue_through_gray() {
    let mut rt = runtime(HourCycle::H24, false, ColorEntryMode::Hsv);
    replace(&mut rt, "accent-hue", "120");
    replace(&mut rt, "accent-saturation", "0");
    replace(&mut rt, "accent-value", "50");
    assert_eq!(rt.state.color.hsv().hex(), "#808080");
    replace(&mut rt, "accent-saturation", "100");
    assert_eq!(rt.state.color.hsv().hex(), "#008000");
}
