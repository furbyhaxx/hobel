use super::*;

const ORIGINAL: &str = r##"fn view() {
 let gap = hobel::dev_literal!(s.dev, "gap", 12.0f32);
 let color = hobel::dev_literal!(s.dev, "accent", "#336699");
 let count = 1;
}"##;

fn compare(old: &str, new: &str) -> Edit {
    let src = |code: &str| Snapshot::from([("lib.rs".into(), code.as_bytes().to_vec())]);
    classify(&BTreeSet::from(["lib.rs".into()]), &src(old), &src(new))
}

#[test]
fn changed_literal_values_follow_ids_across_line_shifts() {
    assert_eq!(
        compare(
            ORIGINAL,
            &format!(
                "\n{}",
                ORIGINAL
                    .replace("12.0", "24.0")
                    .replace("#336699", "#207060")
            )
        ),
        Edit::Values(BTreeMap::from([
            ("gap".into(), "24.0".into()),
            ("accent".into(), "#207060".into())
        ]))
    );
    assert_eq!(compare(ORIGINAL, ORIGINAL), Edit::Values(BTreeMap::new()));
}

#[test]
fn unregistered_mixed_or_type_changing_edits_fall_back() {
    for change in [
        ORIGINAL.replace("12.0f32", "12.0f64"),
        ORIGINAL.replace("12.0f32", "13.0"),
        ORIGINAL.replace("12.0f32", "4.0f32 + 5.0"),
        ORIGINAL
            .replace("12.0", "13.0")
            .replace("count = 1", "count = 2"),
        ORIGINAL.replace("12.0", "13.0").replace("s.dev", "s.other"),
        ORIGINAL.replace("12.0", "13.0").replace("accent", "gap"),
        ORIGINAL
            .replace("12.0", "13.0")
            .replace("fn view()", "fn view(x: u8)"),
    ] {
        assert_eq!(compare(ORIGINAL, &change), Edit::Compile, "{change}");
    }
    assert!(matches!(compare(ORIGINAL, "fn view() {"), Edit::Syntax(_)));
}
