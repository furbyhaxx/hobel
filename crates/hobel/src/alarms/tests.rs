use super::*;

#[test]
fn dropping_ring_listener_stops_future_updates() {
    let (tx, rx) = std::sync::mpsc::channel();
    let sub = subscribe(move || tx.send(()).unwrap());
    changed();
    drop(sub);
    changed();
    assert_eq!(rx.into_iter().count(), 1);
}

#[test]
fn invalid_schedules_and_silent_clocks_never_reach_the_platform() {
    for when in [
        When::at(0),
        When::after(Duration::ZERO),
        When::after(Duration::MAX),
        When::once_local(24, 0),
        When::daily_local(0, 60),
        When::weekly_local(7, 0, 0),
        When::weekly_local(7, 0, 128),
    ] {
        assert!(matches!(when.encode(json!({})), Err(Error::Invalid(_))));
    }
    let morning = AlarmClock::new("wake", When::weekly_local(7, 15, 31), "Morning");
    for clock in [
        morning.clone().tone(Tone::Silent).vibrate(false),
        morning.clone().tone(Tone::Bundled("silent".into())),
        morning.clone().snooze_for(Duration::from_secs(61)),
        morning.clone().ring_for(Duration::from_secs(3601)),
    ] {
        assert!(matches!(clock.request(), Err(Error::Invalid(_))));
    }
    let req = morning.tone(Tone::Silent).request().unwrap();
    assert_eq!(req["days"], 31);
    assert_eq!(req["tone"], "silent");
    assert_eq!(
        When::after(Duration::from_nanos(1))
            .encode(json!({}))
            .unwrap()["millis"],
        1
    );
}

#[test]
fn unsupported_and_invalid_complete_once() {
    let (tx, rx) = std::sync::mpsc::channel();
    let send = tx.clone();
    schedule(
        Alarm::new("review", When::daily_local(8, 30), "Notes"),
        move |r| send.send(r).unwrap(),
    );
    arm(
        AlarmClock::new("", When::daily_local(8, 30), "Morning"),
        move |r| tx.send(r).unwrap(),
    );
    assert!(matches!(
        rx.into_iter().collect::<Vec<_>>().as_slice(),
        [Err(Error::Unsupported), Err(Error::Invalid(_))]
    ));
}

#[test]
fn controls_use_live_token_not_alarm_id() {
    let mut record =
        json!({"id":"morning","enabled":true,"clock":true,"occurrence":"attempt-2","tone":"bell"});
    let live = entry(&record).unwrap();
    assert_eq!(live.occurrence.as_deref(), Some("attempt-2"));
    assert_eq!(live.tone, Tone::Bundled("bell".into()));
    record["occurrence"] = Value::Null;
    assert_eq!(entry(&record).unwrap().occurrence, None);
    assert!(entry(&json!({})).is_err());
}
