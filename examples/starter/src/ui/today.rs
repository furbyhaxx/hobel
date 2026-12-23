use hobel::El;
use hobel_icons as icons;
use hobel_kit::{Adaptive, BarChart, EmptyState, Kit, ListGroup, Screen, Section, StatTile};

use super::plans::plan_row;
use crate::app::{State, Tab};

const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const UP_NEXT: usize = 4;

pub fn screen(s: &State, k: &Kit, a: &Adaptive) -> El {
    let open = s.data.open().count();
    let subtitle = match open {
        0 => "Nothing left to do".to_owned(),
        1 => "One thing left".to_owned(),
        n => format!("{n} things left"),
    };
    let screen = Screen::new("today", "Today").subtitle(subtitle);
    if s.ready && s.data.plans.is_empty() {
        let empty = EmptyState::new("A clear day")
            .description("Add the first thing you want to get done.")
            .icon(&icons::SUN)
            .action("New plan", State::start_plan);
        return screen.child(empty.build(k)).build(k, a);
    }

    let finished: u32 = s.data.week.iter().sum();
    let stats = a.tiles([
        StatTile::new("Open", open.to_string()).icon(&icons::LIST_TODO).build(k),
        StatTile::new("Done", s.data.done_count().to_string()).icon(&icons::CIRCLE_CHECK).build(k),
        StatTile::new("This week", finished.to_string()).icon(&icons::FLAME).build(k),
    ]);
    let next = ListGroup::new().rows(s.data.open().take(UP_NEXT).map(|p| plan_row(p, false, k)));
    let next = Section::new("Up next")
        .action("See all", |s: &mut State| s.go(Tab::Plans.id()))
        .child(if open == 0 {
            k.panel().child(EmptyState::new("All done").icon(&icons::PARTY_POPPER).build(k))
        } else {
            next.build(k)
        })
        .build(k);
    let bars = DAYS.iter().zip(s.data.week).map(|(day, n)| (*day, n as f32));
    let week = Section::new("Finished this week")
        .child(k.panel().child(BarChart::new("week").label("Plans finished per day").bars(bars).height(180.0).build(k)))
        .build(k);

    screen.child(stats).child(a.grid(360.0, [next, week])).build(k, a)
}
