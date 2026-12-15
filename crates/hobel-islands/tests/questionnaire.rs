use hobel::{Cx, El, Ime, Key, Mods, col, el, test::TestApp, text};
use hobel_islands::{IslandsTheme, PermissionDock, QuestionnaireDock};
use hobel_kit::headless::questionnaire::{
    ActiveSlotState, DockItem, DockQueueEvent, DockQueueState, Question, QuestionKind, QuestionOption,
    QuestionnaireModel, QuestionnaireState, Step,
};

#[derive(Default)]
struct State {
    queue: DockQueueState<u32>,
    submitted: Option<u32>,
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let theme = IslandsTheme::default().for_window(cx);
    let height = cx.window_size().1;
    let dock = if s.queue.active_slot() == ActiveSlotState::Showing(&2) {
        PermissionDock::new("project/manifest", "Access required")
            .action("Allow", "A", |s: &mut State, _| {
                assert!(s.queue.step(DockQueueEvent::Remove(2)).is_ok());
            })
            .build(theme, height)
            .key("permission")
    } else {
        QuestionnaireDock::new(
            "ask",
            &s.queue,
            |s: &mut State| &mut s.queue,
            |s, id, _| s.submitted = Some(*id),
        )
        .preview(|id| (id == "a").then(|| text("Preview text").key("preview")))
        .build(theme, height)
    };
    col()
        .w_full()
        .h_full()
        .fill(theme.tokens().island)
        .child(el().grow(1.))
        .child(dock)
}
fn fixture(size: (f32, f32), tall: bool) -> TestApp<State> {
    let opt = |name: &str| QuestionOption {
        id: name.into(),
        label: format!("Choice {name}"),
        detail: (tall && name == "a").then(|| {
            "Long detail
"
            .repeat(75)
        }),
        recommended: name == "a",
        has_preview: name == "a",
    };
    let Ok(model) = QuestionnaireModel::new(vec![Question {
        label: "Choose one".into(),
        kind: QuestionKind::Single,
        required: true,
        allow_custom: true,
        options: vec![opt("a"), opt("b")],
    }]) else {
        panic!("invalid fixture")
    };
    let mut state = State::default();
    assert!(
        state
            .queue
            .enqueue(
                1,
                DockItem::AsyncQuestionnaire(Box::new(QuestionnaireState::new(model)))
            )
            .is_ok()
    );
    let mut app = TestApp::new(size, state, view);
    app.settle();
    app
}
fn draft(a: &TestApp<State>) -> &QuestionnaireState {
    let Some(q) = a.state().queue.questionnaire(&1) else {
        panic!("questionnaire lost")
    };
    q
}
fn ctrl_enter(a: &mut TestApp<State>) {
    a.press_key_with_mods(
        Key::Enter,
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
    a.settle();
}
#[test]
fn keyboard_only_review_required_gate_and_submit() {
    let mut a = fixture((1024., 768.), false);
    assert!(a.key("ask-1-option-0").focused);
    a.assert_a11y_guidelines();
    ctrl_enter(&mut a);
    assert_eq!(draft(&a).current_step(), Step::Review);
    assert!(a.key("ask-1-primary").focused);
    ctrl_enter(&mut a);
    assert_eq!(a.state().submitted, None);
    assert_eq!(draft(&a).current_step(), Step::Question(0));
    a.press_key(Key::Tab);
    a.press_key(Key::Text("2".into()));
    a.settle();
    assert!(draft(&a).draft(0).is_some_and(|d| d.selected_option_ids.contains("b")));
    ctrl_enter(&mut a);
    assert_eq!(draft(&a).current_step(), Step::Review);
    assert_eq!(a.state().submitted, None);
    a.assert_a11y_guidelines();
    ctrl_enter(&mut a);
    assert_eq!(a.state().submitted, Some(1));
    assert!(!a.tick());
}
#[test]
fn pointer_notes_and_preview_survive_preemption_and_parking() {
    let mut a = fixture((1440., 900.), false);
    a.tap_key("ask-1-option-0");
    a.tap_key("ask-1-preview-0");
    a.settle();
    assert!(a.find_key("preview").is_some());
    a.tap_key("ask-1-edit-0");
    a.settle();
    assert!(a.key("ask-1-note-a").focused);
    a.runtime_mut().ime(Ime::Preedit("川".into(), Some((3, 3)), vec![]));
    a.press_key(Key::Right);
    assert_eq!(draft(&a).current_step(), Step::Question(0));
    a.runtime_mut().ime(Ime::Commit("川".into()));
    a.type_text("nfp1");
    a.settle();
    a.runtime_mut()
        .update(|s, _| assert!(s.queue.enqueue(2, DockItem::Permission).is_ok()));
    a.settle();
    assert!(a.find_key("ask").is_none());
    a.assert_a11y_guidelines();
    a.tap_text("Allow");
    a.settle();
    assert!(a.key("ask-1-note-a").focused);
    assert!(a.find_key("preview").is_some());
    assert!(
        draft(&a)
            .draft(0)
            .is_some_and(|d| d.selected_option_ids.contains("a") && d.option_notes()["a"].text.as_str() == "川nfp1")
    );
    a.press_key(Key::Escape);
    a.settle();
    assert!(a.key("ask-1-option-0").focused);
    a.press_key(Key::Escape);
    a.settle();
    assert_eq!(a.state().queue.active_slot(), ActiveSlotState::AllParked);
    a.tap_key("ask-waiting");
    a.settle();
    a.tap_key("ask-1-form-note");
    a.settle();
    a.type_text("whole");
    assert_eq!(draft(&a).form_note().text.as_str(), "whole");
    a.tap_key("ask-1-primary");
    a.settle();
    assert_eq!(draft(&a).current_step(), Step::Review);
    a.tap_key("ask-1-primary");
    assert_eq!(a.state().submitted, Some(1));
}
#[test]
fn tall_option_scroll_is_continuous_and_chrome_stays_pinned() {
    for size in [(1024., 768.), (1440., 900.)] {
        for scale in [1., 2.] {
            let mut a = fixture(size, true);
            a.runtime_mut().set_system_text_scale(scale);
            a.settle();
            assert!(a.key("ask").rect[3] <= size.1 * 0.55 + 0.01);
            let chrome = |a: &TestApp<State>| ["ask-header", "ask-1-tabs", "ask-1-footer"].map(|k| a.key(k).rect);
            let pinned = chrome(&a);
            let [x, y, _, h] = a.key("ask-1-body").rect;
            assert!(h > 0.);
            let first = a.key("ask-1-option-0").rect;
            assert!(first[3] > h);
            a.runtime_mut().wheel(x + 20., y + 20., -100.);
            a.settle();
            let offset = first[1] - a.key("ask-1-option-0").rect[1];
            assert!(offset > 0. && offset < first[3], "offset {offset}");
            assert_eq!(pinned, chrome(&a));
            assert!((draft(&a).scroll_offset_pt() - offset).abs() < 2.);
            a.runtime_mut()
                .update(|s, _| assert!(s.queue.enqueue(2, DockItem::Permission).is_ok()));
            a.settle();
            a.tap_text("Allow");
            a.settle();
            let restored = first[1] - a.key("ask-1-option-0").rect[1];
            assert!((restored - offset).abs() < 2., "{restored} vs {offset}");
            a.press_key(Key::Down);
            a.settle();
            assert!(a.key("ask-1-option-1").visible[3] > 0.);
            assert_eq!(pinned, chrome(&a));
            a.assert_a11y_guidelines();
            assert!(!a.tick());
        }
    }
}
