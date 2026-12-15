use super::{check, parse};

#[test]
fn sentence_offsets_skip_surrogate_interiors_and_preserve_rank() {
    let marks = parse("🌍 téh\nwrng", "1\t1\n0\t1\n3\t3\ttéh\tthe\tthe\ttea\n7\t4\twrong\n3\t999\n7\t0");
    assert_eq!(marks.len(), 2);
    assert_eq!(marks[&(5, 9)], ["the", "tea"]);
    assert_eq!(marks[&(10, 14)], ["wrong"]);
}

#[test]
fn only_unanimous_rejections_are_marked_and_unavailable_is_not_acceptance() {
    let service = |tag: &str, _: &str| match tag {
        "fr" => Some("0\t3\tles\tlet\n4\t3\toui".into()),
        "en" => Some("0\t3\tlet\tleg\tled\tleek\tleft".into()),
        _ => None,
    };
    let marks = check("lee\nyes", &["fr".into(), "de".into(), "en".into()], Some(service));
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[&(0, 3)], ["les", "let", "leg", "led", "leek"]);
    assert!(check("lee", &["fr".into(), "en".into()], Some(|tag, _| {
        Some(if tag == "en" { String::new() } else { "0\t3".into() })
    })).is_empty());
    assert!(check("lee", &["de".into()], None).is_empty());
}

#[cfg(feature = "hunspell")]
#[test]
fn matching_registration_overrides_service_and_base_language_rescues_unavailable_service() {
    assert!(crate::registered::insert("qab", "SET UTF-8\n", "1\nhobel\n"));
    let marks = check("hobel\nwrng", &["QAB".into()], Some(|_, _| panic!("custom dictionary must win")));
    assert_eq!(marks.keys().copied().collect::<Vec<_>>(), [(6, 10)]);
    let fallback = check("hobel\nwrng", &["qab-AT".into()], Some(|_, _| None));
    assert_eq!(marks, fallback);
}
