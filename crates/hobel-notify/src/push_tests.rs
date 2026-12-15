use super::*;

const P256_GENERATOR: &str =
    "BGsX0fLhLEJH-Lzm5WOkQPJ3A32BLeszoPShOUXYmMKWT-NC4v4af5uO5-tKfA-eFivOM1drMV7Oy7ZAaDe_UfU";

#[test]
fn vapid_key_requires_canonical_base64url_and_uncompressed_point_format() {
    let key = [
        0x04, 0x6b, 0x17, 0xd1, 0xf2, 0xe1, 0x2c, 0x42, 0x47, 0xf8, 0xbc, 0xe6, 0xe5, 0x63, 0xa4,
        0x40, 0xf2, 0x77, 0x03, 0x7d, 0x81, 0x2d, 0xeb, 0x33, 0xa0, 0xf4, 0xa1, 0x39, 0x45, 0xd8,
        0x98, 0xc2, 0x96, 0x4f, 0xe3, 0x42, 0xe2, 0xfe, 0x1a, 0x7f, 0x9b, 0x8e, 0xe7, 0xeb, 0x4a,
        0x7c, 0x0f, 0x9e, 0x16, 0x2b, 0xce, 0x33, 0x57, 0x6b, 0x31, 0x5e, 0xce, 0xcb, 0xb6, 0x40,
        0x68, 0x37, 0xbf, 0x51, 0xf5,
    ];
    assert_eq!(decode_vapid_key(P256_GENERATOR), Some(key));
    assert_eq!(decode_vapid_key(&format!("{P256_GENERATOR}=")), Some(key));
    for invalid in [
        P256_GENERATOR[1..].into(),
        format!("{P256_GENERATOR}=="),
        P256_GENERATOR.replacen('-', "+", 1),
        P256_GENERATOR.replacen('_', "/", 1),
        P256_GENERATOR.replacen('B', "A", 1),
        format!("{}V", &P256_GENERATOR[..86]),
    ] {
        assert_eq!(decode_vapid_key(&invalid), None, "accepted {invalid}");
    }
}

fn register(state: &mut State) -> Vec<Effect> {
    step(
        state,
        Event::Register {
            key: decode_vapid_key(P256_GENERATOR).unwrap(),
            reply: Box::new(|_| {}),
        },
    )
}

fn subscription() -> PushSubscription {
    PushSubscription::new(PushTransport::WebPush, "https://example.net/push/abc")
        .with_keys("public-key", "auth-secret")
}

#[test]
fn only_the_latest_registration_reply_updates_the_status() {
    let mut state = State::new();
    let [Effect::Subscribe(first, _)] = register(&mut state)[..] else {
        panic!("expected subscribe")
    };
    assert_eq!(state.status(), PushStatus::Registering);
    let [
        Effect::RegistrationReply(_, Err(PushError::Failed(_))),
        Effect::Subscribe(second, _),
    ] = register(&mut state)[..]
    else {
        panic!("expected first reply to be superseded")
    };
    assert_ne!(first, second);
    assert!(
        step(
            &mut state,
            Event::RegistrationFinished(first, Ok(subscription()))
        )
        .is_empty()
    );
    assert_eq!(state.status(), PushStatus::Registering);
    let denied = step(
        &mut state,
        Event::RegistrationFinished(second, Err(PushError::PermissionDenied)),
    );
    assert!(matches!(
        denied.as_slice(),
        [Effect::RegistrationReply(
            _,
            Err(PushError::PermissionDenied)
        )]
    ));
    assert_eq!(state.status(), PushStatus::Denied);
    let [Effect::Subscribe(third, _)] = register(&mut state)[..] else {
        panic!("expected retry")
    };
    let ready = step(
        &mut state,
        Event::RegistrationFinished(third, Ok(subscription())),
    );
    assert!(
        matches!(ready.as_slice(), [Effect::RegistrationReply(_, Ok(sub))] if sub == &subscription())
    );
    assert_eq!(state.status(), PushStatus::Registered(subscription()));
}

#[test]
fn unregister_clears_buffer_and_host_registration_fences_browser_work() {
    let mut state = State::new();
    step(
        &mut state,
        Event::Message(PushMessage {
            id: Some("before-reset".into()),
            ..Default::default()
        }),
    );
    let [Effect::Subscribe(attempt, _)] = register(&mut state)[..] else {
        panic!("expected subscribe")
    };
    let cancel = step(&mut state, Event::Unregister(Box::new(|_| {})));
    let [
        Effect::RegistrationReply(_, Err(PushError::Failed(_))),
        Effect::Unsubscribe(reset),
    ] = cancel[..]
    else {
        panic!("expected pending registration to be canceled")
    };
    assert_eq!(state.status(), PushStatus::Unregistered);
    assert!(
        step(
            &mut state,
            Event::RegistrationFinished(attempt, Ok(subscription()))
        )
        .is_empty()
    );
    assert!(step(&mut state, Event::OnMessage(Arc::new(|_| {}))).is_empty());
    let cleared = step(&mut state, Event::UnregistrationFinished(reset, true));
    assert!(matches!(
        cleared.as_slice(),
        [Effect::UnregisterReply(_, true)]
    ));

    let [Effect::Subscribe(attempt, _)] = register(&mut state)[..] else {
        panic!("expected subscribe")
    };
    let native = PushStatus::Registered(PushSubscription::new(
        PushTransport::UnifiedPush,
        "distributor-token",
    ));
    let replaced = step(&mut state, Event::HostStatus(native.clone()));
    assert!(matches!(
        replaced.as_slice(),
        [Effect::RegistrationReply(_, Err(PushError::Failed(_)))]
    ));
    assert!(
        step(
            &mut state,
            Event::RegistrationFinished(attempt, Err(PushError::PermissionDenied))
        )
        .is_empty()
    );
    assert_eq!(state.status(), native);
}

#[test]
fn early_message_buffer_drops_oversize_and_oldest_entries() {
    let mut state = State::new();
    for byte in 0..33 {
        step(
            &mut state,
            Event::Message(PushMessage {
                payload: vec![byte],
                ..Default::default()
            }),
        );
    }
    step(
        &mut state,
        Event::Message(PushMessage {
            payload: vec![0; 64 * 1024 + 1],
            ..Default::default()
        }),
    );
    let buffered = step(&mut state, Event::OnMessage(Arc::new(|_| {})));
    let bytes: Vec<_> = buffered
        .into_iter()
        .map(|effect| {
            let Effect::Message(_, message) = effect else {
                panic!("expected message")
            };
            message.payload
        })
        .collect();
    assert_eq!(bytes, (1..33).map(|byte| vec![byte]).collect::<Vec<_>>());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn native_callbacks_report_tokens_and_failures_and_drain_early_messages_once() {
    let token = PushSubscription::new(PushTransport::UnifiedPush, "distributor-token");
    deliver_push_registration(token.clone());
    let statuses = Arc::new(Mutex::new(Vec::new()));
    let seen = statuses.clone();
    on_push_token(move |status| {
        let _ = push_status();
        seen.lock().unwrap().push(status);
    });
    assert_eq!(push_status(), PushStatus::Registered(token.clone()));
    deliver_push_failure("distributor went away");

    let (tx, rx) = std::sync::mpsc::channel();
    let invalid = tx.clone();
    register_web_push("not a key", move |result| invalid.send(result).unwrap());
    assert_eq!(rx.try_recv(), Ok(Err(PushError::InvalidVapidKey)));
    assert_eq!(
        push_status(),
        PushStatus::Failed("distributor went away".into())
    );
    register_web_push(P256_GENERATOR, move |result| tx.send(result).unwrap());
    assert_eq!(rx.try_recv(), Ok(Err(PushError::Unsupported)));

    let early = PushMessage {
        id: Some("early".into()),
        payload: vec![1, 2],
        ..Default::default()
    };
    deliver_push_message(early.clone());
    let (tx, rx) = std::sync::mpsc::channel();
    on_push_message(move |msg| {
        let _status = push_status();
        tx.send(msg).unwrap();
    });
    assert_eq!(rx.try_recv(), Ok(early));
    let next = PushMessage {
        body: Some("next".into()),
        ..Default::default()
    };
    deliver_push_message(next.clone());
    assert_eq!(rx.try_recv(), Ok(next));
    assert!(rx.try_recv().is_err());

    let (tx, rx) = std::sync::mpsc::channel();
    unregister_push(move |ok| tx.send(ok).unwrap());
    assert_eq!(rx.try_recv(), Ok(true));
    assert_eq!(push_status(), PushStatus::Unregistered);
    assert_eq!(
        *statuses.lock().unwrap(),
        [
            PushStatus::Registered(token),
            PushStatus::Failed("distributor went away".into()),
            PushStatus::Registering,
            PushStatus::Unsupported,
            PushStatus::Unregistered,
        ]
    );
    *STATE.lock().unwrap() = State::new();
}

#[test]
fn android_registration_rotation_and_revocation_fence_early_delivery() {
    let mut state = State::new();
    step(&mut state, Event::OnToken(Arc::new(|_| {})));
    let update = |code, value: &str| Event::HostStatus(android_status(code, value.into()).unwrap());
    for (event, expected) in [
        (update(1, ""), PushStatus::Registering),
        (update(4, "NETWORK"), PushStatus::Failed("NETWORK".into())),
        (
            update(2, "https://example.org/a"),
            PushStatus::Registered(PushSubscription::new(
                PushTransport::UnifiedPush,
                "https://example.org/a",
            )),
        ),
        (
            update(2, "https://example.org/b"),
            PushStatus::Registered(PushSubscription::new(
                PushTransport::UnifiedPush,
                "https://example.org/b",
            )),
        ),
    ] {
        assert!(
            matches!(step(&mut state, event).as_slice(), [Effect::Status(_, s)] if *s == expected)
        );
        assert_eq!(state.status(), expected);
    }
    step(&mut state, Event::Message(PushMessage::default()));
    step(&mut state, update(0, ""));
    assert_eq!(state.status(), PushStatus::Unregistered);
    assert!(step(&mut state, Event::OnMessage(Arc::new(|_| {}))).is_empty());
    step(&mut state, update(3, "device"));
    assert_eq!(
        state.status(),
        PushStatus::Registered(PushSubscription::new(PushTransport::Fcm, "device"),)
    );
    let message = PushMessage {
        id: Some("new".into()),
        payload: vec![0xff, 0, 1],
        ..Default::default()
    };
    assert!(matches!(
        step(&mut state, Event::Message(message.clone())).as_slice(),
        [Effect::Message(_, delivered)] if *delivered == message
    ));
    assert!(android_status(3, " ".into()).is_none());
    assert!(android_status(99, "device".into()).is_none());
}

#[cfg(not(target_os = "android"))]
#[test]
fn unified_push_checks_keys_before_reporting_unsupported() {
    assert_eq!(
        register_unified_push("org.example", Some("bad")),
        Err(PushError::InvalidVapidKey)
    );
    assert_eq!(
        register_unified_push("org.example", Some(P256_GENERATOR)),
        Err(PushError::Unsupported)
    );
    assert_eq!(unregister_unified_push(), Err(PushError::Unsupported));
}
