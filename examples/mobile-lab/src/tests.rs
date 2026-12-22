use super::*;
use hobel::{Env, Runtime, TouchPhase};

fn settle(rt: &mut Runtime<Journal>) {
    for _ in 0..240 {
        if !rt.frame(1.0 / 120.0) {
            return;
        }
    }
    panic!("journal did not return to idle");
}

fn journal() -> Runtime<Journal> {
    let mut rt = Runtime::new(
        Journal::default(),
        view,
        (360.0, 720.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    settle(&mut rt);
    rt
}

fn tap(rt: &mut Runtime<Journal>, key: &str, time: f64) {
    let (x, y) = rt.find(key).unwrap();
    rt.touch(1, TouchPhase::Started, x, y, time);
    rt.touch(1, TouchPhase::Ended, x, y, time + 0.04);
    settle(rt);
}

#[test]
fn state_survives_recycling_a_variable_height_row() {
    let mut rt = journal();
    tap(&mut rt, "site-1", 0.1);
    assert_eq!(rt.state.site, 1);
    tap(&mut rt, "entry-0", 1.0);
    assert_eq!(rt.state.expanded, Some(0));
    let before = rt.find("entry-1").unwrap();
    rt.update(|_, tx| tx.scroll_to_instant("feed", 0.0, 3_200_000.0));
    settle(&mut rt);
    assert!(rt.find("entry-0").is_none());
    let mounted = rt
        .elements()
        .iter()
        .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("entry-")))
        .count();
    assert!((1..=200).contains(&mounted), "mounted {mounted} records");
    rt.update(|_, tx| tx.scroll_to_instant("feed", 0.0, 0.0));
    settle(&mut rt);
    assert_eq!(rt.state.site, 1);
    assert_eq!(rt.state.expanded, Some(0));
    assert_eq!(rt.find("entry-1"), Some(before));
    tap(&mut rt, "entry-0", 2.0);
    assert_eq!(rt.state.expanded, None);
    assert!(rt.find("entry-1").unwrap().1 < before.1);
}

#[test]
fn horizontal_swipe_does_not_select_a_site_or_move_the_feed() {
    let mut rt = journal();
    let (x, y) = rt.find("site-1").unwrap();
    let before = rt.find("entry-0").unwrap();
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    rt.touch(1, TouchPhase::Moved, x - 30.0, y + 1.0, 0.06);
    rt.touch(1, TouchPhase::Moved, x - 90.0, y + 2.0, 0.12);
    rt.touch(1, TouchPhase::Ended, x - 90.0, y + 2.0, 0.4);
    settle(&mut rt);
    assert_eq!(rt.state.site, 0);
    assert_eq!(rt.find("entry-0"), Some(before));
    assert!(rt.find("site-1").unwrap().0 < x - 20.0);
}

#[test]
fn vertical_swipe_over_a_site_scrolls_only_the_journal() {
    let mut rt = journal();
    let (x, y) = rt.find("site-1").unwrap();
    let before = rt.find("entry-0").unwrap();
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    rt.touch(1, TouchPhase::Moved, x + 1.0, y - 18.0, 0.06);
    rt.touch(1, TouchPhase::Moved, x + 2.0, y - 44.0, 0.12);
    rt.frame(1.0 / 120.0);
    assert_eq!(rt.find("site-1").unwrap().0, x);
    assert!(rt.find("entry-0").unwrap().1 < before.1 - 10.0);
    rt.touch(1, TouchPhase::Ended, x + 2.0, y - 44.0, 0.4);
    settle(&mut rt);
    assert_eq!(rt.state.site, 0);
}

#[test]
fn daily_totals_and_observations_share_one_scroll_position() {
    let mut rt = journal();
    tap(&mut rt, "jump-days", 0.1);
    assert!(rt.find("day-0").is_some());
    assert!(rt.find("entry-0").is_none());
    let feed = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("feed"))
        .unwrap();
    let header = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("days"))
        .unwrap();
    assert_eq!(header.rect[1], feed.rect[1]);
    tap(&mut rt, "jump-selector", 1.0);
    assert!(rt.find("site-0").is_some());
    assert!(rt.find("day-0").is_none());
}

#[test]
fn accent_edits_preserve_the_open_record_and_vertical_offset() {
    let mut rt = journal();
    tap(&mut rt, "site-1", 0.1);
    tap(&mut rt, "entry-2", 1.0);
    rt.update(|_, tx| tx.scroll_to_instant("feed", 0.0, 120.0));
    settle(&mut rt);
    let before = rt.find("entry-2").unwrap();
    let edit =
        |value: &str| std::collections::BTreeMap::from([("accent".to_owned(), value.to_owned())]);
    assert!(rt.update_if(|s, _| s.apply_tokens(&edit("#713073"))));
    settle(&mut rt);
    for value in ["invalid", "#713073", "#xyz123"] {
        assert!(!rt.update_if(|s, _| s.apply_tokens(&edit(value))));
    }
    assert_eq!(rt.state.accent, hobel::color::hex("#713073"));
    assert_eq!(rt.state.site, 1);
    assert_eq!(rt.state.expanded, Some(2));
    assert_eq!(rt.find("entry-2"), Some(before));
}
