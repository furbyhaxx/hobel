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
