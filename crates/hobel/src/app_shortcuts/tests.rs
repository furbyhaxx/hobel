use super::*;
use std::sync::mpsc;

#[test]
fn invalid_or_duplicate_actions_are_rejected_before_transport() {
    let action = Action::new("a", "Orchard", "app://home/a");
    let (tx, rx) = mpsc::channel();
    publish(vec![action.clone(), action], move |r| tx.send(r).unwrap());
    assert!(matches!(rx.recv().unwrap(), Err(Error::Invalid(_))));

    let (tx, rx) = mpsc::channel();
    update(Action::new("a/b", "Orchard", "app://home/a"), move |r| {
        tx.send(r).unwrap()
    });
    assert!(matches!(rx.recv().unwrap(), Err(Error::Invalid(_))));
}

#[test]
fn throttle_reports_actual_partial_publication() {
    let result = response(Ok(
        json!({"error":"RateLimited", "published":["b"], "omitted":["a", "c"]}),
    ));
    assert_eq!(
        result,
        Err(Error::RateLimited(Publication {
            published: vec!["b".into()],
            omitted: vec!["a".into(), "c".into()],
        }))
    );
    assert!(matches!(
        response(Ok(json!({"error":"RateLimited"}))),
        Err(Error::Failed(_))
    ));
}

#[test]
fn malformed_and_transport_results_are_not_reported_as_success() {
    assert!(strings(&json!({"ids":["valid", 4]}), "ids").is_err());
    assert_eq!(response(Err("Superseded".into())), Err(Error::Superseded));
    assert_eq!(response(Err("Unsupported".into())), Err(Error::Unsupported));
    assert!(matches!(
        response(Ok(json!({"error": 5}))),
        Err(Error::Failed(_))
    ));
    assert!(matches!(
        response(Ok(
            json!({"error":"Partial", "message":"SecurityException", "published":[], "omitted":["a"]})
        )),
        Err(Error::Partial { .. })
    ));
}

#[cfg(not(target_os = "android"))]
#[test]
fn supported_input_on_a_host_completes_as_unsupported() {
    let (tx, rx) = mpsc::channel();
    publish(
        vec![Action::new("a", "Orchard", "app://home/a")],
        move |r| tx.send(r).unwrap(),
    );
    assert_eq!(rx.recv().unwrap(), Err(Error::Unsupported));
}
