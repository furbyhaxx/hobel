use super::*;
use crate::{Cx, El, Env, GrowthSpec, Runtime, ScrollSection, ScrollSpec, col, el};

#[test]
fn floating_reverses_immediately_and_never_lifts_above_the_natural_top() {
    let mut state = State::Natural;
    for (travel, expected) in [
        (0.0, 0.0),
        (200.0, 160.0),
        (190.0, 160.0),
        (140.0, 140.0),
        (180.0, 140.0),
    ] {
        let event = Event {
            mode: SectionHeader::Floating,
            height: 60.0,
            min: 20.0,
            travel,
        };
        let Shift(shift) = step(&mut state, event).into_iter().next().unwrap();
        assert_eq!(shift, expected);
    }
}

#[derive(Default)]
struct StateOfFeed {
    clicks: usize,
    float: bool,
}

fn view(s: &StateOfFeed, _: &mut Cx<StateOfFeed>) -> El {
    let title = |_: &StateOfFeed| el().w_full().h(60.0);
    let header = if s.float {
        ScrollSection::floating_header("title", 20.0, title)
    } else {
        ScrollSection::collapsing_header("title", 20.0, title)
    };
    let list = col()
        .key("items")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_sections(
            40.0,
            [
                header,
                ScrollSection::rows(
                    500,
                    |_: &StateOfFeed, i| format!("item-{i}").into(),
                    |_, _| {
                        el().w_full()
                            .h(40.0)
                            .on_press(|s: &mut StateOfFeed| s.clicks += 1)
                    },
                ),
            ],
        );
    col()
        .key("feed")
        .w_full()
        .h_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(list)
}

#[test]
fn collapsed_header_clips_paint_and_hits_but_keeps_the_uncovered_part_interactive() {
    let mut rt = Runtime::new(
        StateOfFeed::default(),
        view,
        (300.0, 240.0),
        Env::new(true, 2.0),
    );
    rt.frame(0.0);
    rt.update(|_, tx| tx.scroll_to_instant("feed", 0.0, 60.0));
    rt.frame(1.0 / 120.0);
    let elements = rt.elements();
    let row = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("item-0"))
        .unwrap();
    assert_eq!(row.visible, [0.0, 20.0, 300.0, 20.0]);
    let title = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("title"))
        .unwrap();
    assert_eq!(title.visible, [0.0, 0.0, 300.0, 20.0]);
    rt.pointer_down(10.0, 10.0);
    rt.pointer_up(10.0, 10.0);
    rt.frame(1.0 / 120.0);
    assert_eq!(rt.state.clicks, 0);
    rt.pointer_down(10.0, 30.0);
    rt.pointer_up(10.0, 30.0);
    rt.frame(1.0 / 120.0);
    assert_eq!(rt.state.clicks, 1);
}

#[test]
fn floating_header_survives_virtual_window_changes() {
    let mut rt = Runtime::new(
        StateOfFeed {
            float: true,
            clicks: 0,
        },
        view,
        (300.0, 240.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    for (y, expected) in [
        (4000.0, 20.0),
        (3980.0, 40.0),
        (3960.0, 60.0),
        (4000.0, 20.0),
    ] {
        rt.update(|_, tx| tx.scroll_to_instant("feed", 0.0, y));
        rt.frame(1.0 / 120.0);
        let header = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("title"))
            .unwrap();
        assert_eq!(header.visible[3], expected);
    }
}
