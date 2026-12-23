use super::*;

#[test]
fn routes_are_exact_and_reject_untrusted_uri_parts() {
    assert_eq!(parse_route("hobel-gallery://home/new"), Route::New);
    assert_eq!(parse_route("hobel-gallery://home/list"), Route::List);
    assert_eq!(
        parse_route("hobel-gallery://home/session/a7"),
        Route::Session("a7")
    );
    for url in [
        "hobel-gallery://home/session/",
        "hobel-gallery://home/session/a7/extra",
        "hobel-gallery://home/session/a7%2fb2",
        "hobel-gallery://home/session/%61%37",
        "hobel-gallery://home/session/a7?token=private",
        "hobel-gallery://home/session/a7#fragment",
        "hobel-gallery://user@home/session/a7",
        "hobel-gallery://home:80/session/a7",
        "hobel-gallery://HOME/session/a7",
        "hobel-gallery://home/new/",
        "hobel-gallery://home/session/ABC",
    ] {
        assert_eq!(parse_route(url), Route::Invalid, "{url}");
    }
    assert_eq!(parse_route("hobel-gallery://other/demo"), Route::Other);
}

#[test]
fn successive_new_routes_preserve_independent_drafts_without_creating_sessions() {
    let mut home = Home::default();
    home.open(parse_route("hobel-gallery://home/new"));
    home.drafts[0] = TextEdit::new("keep me");
    home.open(parse_route("hobel-gallery://home/new"));
    assert_eq!(home.events, 2);
    assert_eq!(home.destination, Destination::Composer(1));
    assert_eq!(home.drafts[0].text, "keep me");
    assert!(home.drafts[1].text.is_empty());
    assert_eq!(home.sessions.len(), 3);
}

#[test]
fn opens_reorder_recents_and_missing_or_unauthorized_targets_do_not_open() {
    let mut home = Home { signed_in: true, ..Home::default() };
    assert_eq!(home.open(Route::Session("c9")), Some("c9"));
    assert_eq!(home.recents, ["c9", "a7", "b2"]);
    home.sessions.retain(|s| s.id != "a7");
    assert_eq!(home.open(Route::Session("a7")), None);
    assert_eq!(home.destination, Destination::List);
    assert!(home.launch_status.contains("unavailable"));
    home.signed_in = false;
    assert_eq!(home.open(Route::Session("c9")), None);
    assert_eq!(home.destination, Destination::List);
    assert_eq!(home.open(Route::New), None);
    assert_eq!(home.destination, Destination::Composer(0));
    home.signed_in = true;
    assert_eq!(home.open(Route::Session("a7")), None);
}

#[test]
fn early_route_is_retained_and_invalid_routes_do_not_change_destination() {
    let mut home = Home::default();
    assert!(home.handle.is_none());
    assert!(receive(&mut home, "hobel-gallery://home/session/b2"));
    assert_eq!(home.events, 0);
    loaded(&mut home, Ok(store::Snapshot::fresh()));
    assert_eq!(home.destination, Destination::Session("b2"));
    assert_eq!(home.events, 1);
    home.open(parse_route("hobel-gallery://home/session/b2%2fa7"));
    assert_eq!(home.destination, Destination::Session("b2"));
    assert_eq!(home.events, 2);
    home.open(parse_route("hobel-gallery://other/route"));
    assert_eq!(home.events, 2);
}

#[test]
fn queued_routes_respect_restored_account_and_deleted_sessions() {
    let mut signed_out = store::Snapshot::fresh();
    signed_out.signed_in = false;
    let mut home = Home::default();
    receive(&mut home, "hobel-gallery://home/session/a7");
    loaded(&mut home, Ok(signed_out));
    assert_eq!(home.destination, Destination::List);
    assert!(home.launch_status.contains("unavailable"));
    assert_eq!(home.events, 1);

    let mut deleted = store::Snapshot::fresh();
    deleted.sessions.retain(|s| s.id != "a7");
    deleted.recents.retain(|id| *id != "a7");
    let mut home = Home::default();
    receive(&mut home, "hobel-gallery://home/session/a7");
    receive(&mut home, "hobel-gallery://home/session/c9");
    loaded(&mut home, Ok(deleted));
    assert_eq!(home.events, 2);
    assert_eq!(home.destination, Destination::Session("c9"));
    assert_eq!(home.recents, ["c9", "b2"]);
}

#[test]
fn durable_snapshot_preserves_changes_and_corruption_fails_closed() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "hobel-home-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let path = dir.join("account");
    let mut data = store::load(&path).unwrap();
    assert!(data.signed_in);
    data.signed_in = false;
    data.sessions.retain(|s| s.id != "a7");
    data.sessions
        .iter_mut()
        .find(|s| s.id == "b2")
        .unwrap()
        .title = "Renamed • notes".into();
    data.recents = vec!["c9", "b2"];
    store::save(&path, &data).unwrap();
    assert_eq!(store::load(&path).unwrap(), data);

    std::fs::write(&path, b"hobel-home-1\nin\nsession b2 broken\n").unwrap();
    assert!(store::load(&path).is_err());
    assert!(store::load(&path).is_err());
    let mut home = Home::default();
    receive(&mut home, "hobel-gallery://home/session/b2");
    loaded(&mut home, store::load(&path));
    assert!(matches!(home.storage, Storage::Failed));
    assert_eq!(home.destination, Destination::List);
    assert!(!home.signed_in);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn sign_in_preserves_deleted_and_renamed_sessions() {
    let mut home = Home::default();
    loaded(&mut home, Ok(store::Snapshot::fresh()));
    home.sessions
        .iter_mut()
        .find(|s| s.id == "b2")
        .unwrap()
        .title = "Renamed".into();
    delete(&mut home, "a7");
    sign_out(&mut home);
    restore(&mut home);
    assert!(home.session("a7").is_none());
    assert_eq!(home.session("b2").unwrap().title, "Renamed");
}

#[test]
fn pinned_only_session_remains_openable_after_restore() {
    let mut snapshot = store::Snapshot::fresh();
    snapshot.recents.retain(|id| *id != "a7");
    snapshot
        .sessions
        .iter_mut()
        .find(|s| s.id == "a7")
        .unwrap()
        .title = "Orchard renamed".into();
    let mut home = Home::default();
    receive(&mut home, "hobel-gallery://home/session/a7");
    loaded(&mut home, Ok(snapshot));
    assert_eq!(home.destination, Destination::Session("a7"));
    assert_eq!(home.rename.text, "Orchard renamed");
    assert_eq!(home.recents, ["a7", "b2", "c9"]);
}

#[test]
fn account_starts_closed_and_delete_and_sign_out_invalidate_targets() {
    let mut home = Home::default();
    assert_eq!(home.open(Route::Session("a7")), None);
    restore(&mut home);
    assert_eq!(home.open(Route::Session("a7")), Some("a7"));
    delete(&mut home, "a7");
    assert_eq!(home.open(Route::Session("a7")), None);
    assert_eq!(home.open(Route::Session("b2")), Some("b2"));
    home.open(Route::New);
    home.drafts[0] = TextEdit::new("private draft");
    sign_out(&mut home);
    assert!(home.drafts.is_empty());
    assert_eq!(home.open(Route::Session("b2")), None);
    assert_eq!(home.destination, Destination::List);
    assert_eq!(Home::default().open(Route::Session("b2")), None);
}
