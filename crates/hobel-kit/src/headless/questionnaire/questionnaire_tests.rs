use hobel::machine::Effects;
use hobel::{Cx, El, Env, Ime, Key, KeyEvent, Mods, Runtime, col};

use super::*;

fn option(id: &str) -> QuestionOption {
    QuestionOption { id: id.into(), label: id.into(), detail: None, recommended: false, has_preview: true }
}

fn question(kind: QuestionKind) -> Question {
    Question {
        label: "Select a destination".into(),
        kind,
        required: true,
        allow_custom: true,
        options: if kind == QuestionKind::Text { Vec::new() } else { ["a", "b", "c"].map(option).into() },
    }
}

fn state(kinds: &[QuestionKind]) -> QuestionnaireState {
    QuestionnaireState::new(QuestionnaireModel::new(kinds.iter().copied().map(question).collect()).unwrap())
}

fn press(draft: &mut QuestionnaireState, key: Key) -> Effects<QuestionnaireEffect> {
    draft.handle_key(&KeyEvent::from(key), false)
}

fn primary_enter(draft: &mut QuestionnaireState, mods: Mods) -> Effects<QuestionnaireEffect> {
    draft.handle_key(&KeyEvent { key: Key::Enter, mods }, false)
}

fn assert_draft(draft: &QuestionnaireState) {
    assert_eq!(draft.current_step(), Step::Review);
    assert_eq!(draft.focus(), &FocusTarget::ReviewSubmit);
    assert_eq!(draft.scroll_offset_pt(), 241.5);
    let answer = draft.draft(0).unwrap();
    assert_eq!(answer.selected_option_ids.iter().map(String::as_str).collect::<Vec<_>>(), ["a", "b"]);
    let custom = answer.custom_text().unwrap();
    assert_eq!(custom.text, "custom answer");
    assert_eq!(custom.range(), (0, 6));
    assert_eq!(answer.option_notes()["b"].text, "option note");
    assert!(answer.option_note_open("b"));
    assert!(answer.expanded_previews().contains("b"));
    assert_eq!(draft.form_note().text, "form note");
    assert!(draft.form_note_open());
}

#[test]
fn questionnaire_priority_fifo_and_preemption_retain_entire_draft() {
    let mut queue = DockQueueState::default();
    let mut draft = state(&[QuestionKind::Multi, QuestionKind::Text]);
    draft.step(QuestionnaireEvent::ChooseOption(0));
    draft.step(QuestionnaireEvent::ChooseOption(1));
    draft.step(QuestionnaireEvent::TogglePreview(1));
    draft.step(QuestionnaireEvent::ToggleOptionNote(1));
    draft.draft_mut(0).unwrap().option_note_mut("b").unwrap().insert("option note");
    let custom = draft.draft_mut(0).unwrap().custom_text_mut().unwrap();
    custom.insert("custom answer");
    custom.set_selection(0, 6);
    draft.step(QuestionnaireEvent::ToggleFormNote);
    draft.form_note_mut().insert("form note");
    draft.step(QuestionnaireEvent::ReviewOrSubmit);
    draft.set_scroll_bounds(900.0, 320.0);
    draft.set_scroll_offset_pt(241.5);

    queue.enqueue("z-async", DockItem::AsyncQuestionnaire(Box::new(draft))).unwrap();
    queue.enqueue("a-async", DockItem::AsyncQuestionnaire(Box::new(state(&[QuestionKind::Text])))).unwrap();
    assert_eq!(queue.active_slot(), ActiveSlotState::Showing(&"z-async"));
    queue.enqueue("z-blocking", DockItem::BlockingQuestionnaire(Box::new(state(&[QuestionKind::Text])))).unwrap();
    queue.enqueue("a-blocking", DockItem::BlockingQuestionnaire(Box::new(state(&[QuestionKind::Text])))).unwrap();
    assert_eq!(queue.active_slot(), ActiveSlotState::Showing(&"z-blocking"));
    assert_eq!(
        queue.enqueue("z-permission", DockItem::Permission).unwrap(),
        Effects::one(DockQueueEffect::Show("z-permission"))
    );
    queue.enqueue("a-permission", DockItem::Permission).unwrap();
    assert_eq!(queue.enqueue("z-async", DockItem::Permission), Err(DockQueueError::DuplicateId));
    assert!(queue.reopen("z-async").is_empty());
    assert_eq!(
        queue.waiting_items().map(|(id, _)| *id).collect::<Vec<_>>(),
        ["a-permission", "z-blocking", "a-blocking", "z-async", "a-async"],
    );
    for (done, next) in [
        ("z-permission", "a-permission"),
        ("a-permission", "z-blocking"),
        ("z-blocking", "a-blocking"),
        ("a-blocking", "z-async"),
    ] {
        assert_eq!(queue.step(DockQueueEvent::Remove(done)).unwrap(), Effects::one(DockQueueEffect::Show(next)));
    }
    assert_draft(queue.questionnaire(&"z-async").unwrap());
    queue.park_active();
    assert_eq!(queue.waiting_count(), 2);
    assert_eq!(queue.reopen("z-async"), Effects::one(DockQueueEffect::Show("z-async")));
    assert_draft(queue.questionnaire(&"z-async").unwrap());
}

#[test]
fn questionnaire_tall_preview_can_scroll_everywhere_and_reveal_nested_editor() {
    let mut draft = state(&[QuestionKind::Single]);
    draft.step(QuestionnaireEvent::TogglePreview(0));
    draft.set_scroll_bounds(900.0, 320.0);
    assert_eq!(draft.ensure_rect_visible(0.0, 900.0, 320.0), 0.0);
    for offset in [0.25, 100.5, 319.75, 511.5, 580.0] {
        assert_eq!(draft.set_scroll_offset_pt(offset), offset);
        assert_eq!(draft.ensure_rect_visible(0.0, 900.0, 320.0), offset);
    }
    assert_eq!(draft.scroll_by(40.0), 580.0);
    assert_eq!(draft.scroll_by(-900.0), 0.0);
    assert_eq!(draft.ensure_rect_visible(800.0, 36.0, 320.0), 516.0);
    assert_eq!(draft.set_scroll_bounds(900.0, 400.0), 500.0);
}

#[test]
fn questionnaire_arrows_and_primary_enter_reach_review_then_submit() {
    let mut draft = state(&[QuestionKind::Single, QuestionKind::Multi, QuestionKind::Text]);
    assert_eq!(press(&mut draft, Key::Down), Effects::one(QuestionnaireEffect::RevealOption(1)));
    press(&mut draft, Key::End);
    press(&mut draft, Key::Up);
    assert_eq!(draft.highlighted_option(), Some(1));
    press(&mut draft, Key::Enter);
    assert_eq!(draft.current_step(), Step::Question(1));
    assert!(draft.draft(0).unwrap().selected_option_ids.contains("b"));
    press(&mut draft, Key::Left);
    assert_eq!(draft.current_step(), Step::Question(0));
    press(&mut draft, Key::Right);
    press(&mut draft, Key::Home);
    press(&mut draft, Key::Text(" ".into()));
    assert!(draft.draft(1).unwrap().selected_option_ids.contains("a"));
    press(&mut draft, Key::Right);
    draft.step(QuestionnaireEvent::SetFocus(FocusTarget::CustomTextEdit));
    assert!(press(&mut draft, Key::Left).is_empty());
    draft.draft_mut(2).unwrap().custom_text_mut().unwrap().ime(&Ime::Preedit("Later".into(), None, Vec::new()));
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    let cmd = Mods { cmd: true, logo: true, ..Mods::default() };
    assert_eq!(primary_enter(&mut draft, ctrl), Effects::one(QuestionnaireEffect::Focus(FocusTarget::ReviewSubmit)));
    assert_eq!(draft.current_step(), Step::Review);
    assert_eq!(primary_enter(&mut draft, cmd), Effects::one(QuestionnaireEffect::Submit));
    draft.step(QuestionnaireEvent::SelectStep(Step::Question(1)));
    assert_eq!(draft.focus(), &FocusTarget::StepTabs);
    press(&mut draft, Key::Right);
    assert_eq!(draft.current_step(), Step::Question(2));
    assert_eq!(draft.focus(), &FocusTarget::StepTabs);
    press(&mut draft, Key::Left);
    assert_eq!(draft.current_step(), Step::Question(1));
}

#[test]
fn questionnaire_two_stage_escape_parks_without_skipping_permission() {
    let mut queue = DockQueueState::default();
    queue.enqueue(4, DockItem::BlockingQuestionnaire(Box::new(state(&[QuestionKind::Single])))).unwrap();
    let draft = queue.active_questionnaire_mut().unwrap();
    assert_eq!(
        press(draft, Key::Text("n".into())),
        Effects::one(QuestionnaireEffect::Focus(FocusTarget::OptionNoteEdit("a".into())))
    );
    draft.draft_mut(0).unwrap().option_note_mut("a").unwrap().insert("Notes");
    assert_eq!(press(draft, Key::Escape), Effects::one(QuestionnaireEffect::Focus(FocusTarget::OptionList)));
    assert_eq!(press(draft, Key::Escape), Effects::one(QuestionnaireEffect::Park));
    assert_eq!(queue.active_slot(), ActiveSlotState::Showing(&4));
    assert_eq!(queue.park_active(), Effects::one(DockQueueEffect::ShowWaitingBanner));
    assert_eq!(queue.active_slot(), ActiveSlotState::AllParked);
    queue.enqueue(3, DockItem::AsyncQuestionnaire(Box::new(state(&[QuestionKind::Text])))).unwrap();
    assert_eq!(queue.active_slot(), ActiveSlotState::AllParked);
    queue.enqueue(2, DockItem::Permission).unwrap();
    queue.enqueue(1, DockItem::Permission).unwrap();
    assert_eq!(queue.active_slot(), ActiveSlotState::Showing(&2));
    assert!(queue.park_active().is_empty());
    assert!(queue.open_next_waiting().is_empty());
    queue.step(DockQueueEvent::Remove(2)).unwrap();
    assert_eq!(queue.active_slot(), ActiveSlotState::Showing(&1));
    queue.step(DockQueueEvent::Remove(1)).unwrap();
    assert_eq!(queue.active_slot(), ActiveSlotState::AllParked);
    assert_eq!(queue.open_next_waiting(), Effects::one(DockQueueEffect::Show(4)));
    let draft = queue.questionnaire(&4).unwrap();
    assert_eq!(draft.draft(0).unwrap().option_notes()["a"].text, "Notes");
    assert_eq!(queue.reopen(3), Effects::one(DockQueueEffect::Show(3)));
}

#[test]
fn questionnaire_review_gate_rejects_missing_and_invalid_answers() {
    let mut draft = state(&[QuestionKind::Single, QuestionKind::Multi, QuestionKind::Text]);
    assert!(draft.step(QuestionnaireEvent::Submit).is_empty(), "Review cannot be bypassed");
    draft.step(QuestionnaireEvent::ReviewOrSubmit);
    let missing: Vec<_> =
        (0..3).map(|question| QuestionError { question, issue: QuestionIssue::MissingAnswer }).collect();
    assert_eq!(draft.step(QuestionnaireEvent::Submit), Effects::one(QuestionnaireEffect::SubmitBlocked(missing)));
    let single = draft.draft_mut(0).unwrap();
    single.selected_option_ids.insert("a".into());
    single.custom_text_mut().unwrap().replace_text("alternative");
    let multi = draft.draft_mut(1).unwrap();
    multi.selected_option_ids.insert("unknown".into());
    multi.custom_text_mut().unwrap().replace_text(" \n\t");
    let text = draft.draft_mut(2).unwrap();
    text.selected_option_ids.insert("a".into());
    text.custom_text_mut().unwrap().replace_text("explanation");
    assert_eq!(
        draft.validate_for_submit(),
        Err(vec![
            QuestionError { question: 0, issue: QuestionIssue::MultipleSelections },
            QuestionError { question: 1, issue: QuestionIssue::UnknownOption("unknown".into()) },
            QuestionError { question: 1, issue: QuestionIssue::MissingAnswer },
            QuestionError { question: 2, issue: QuestionIssue::OptionsForText },
        ])
    );
    draft.draft_mut(0).unwrap().selected_option_ids.clear();
    let multi = draft.draft_mut(1).unwrap();
    multi.selected_option_ids.clear();
    multi.selected_option_ids.insert("a".into());
    multi.selected_option_ids.insert("b".into());
    multi.custom_text_mut().unwrap().replace_text("another valid response");
    draft.draft_mut(2).unwrap().selected_option_ids.clear();
    assert_eq!(draft.step(QuestionnaireEvent::Submit), Effects::one(QuestionnaireEffect::Submit));
}

#[test]
fn questionnaire_editor_typing_and_ime_do_not_trigger_shortcuts() {
    let mut draft = state(&[QuestionKind::Multi]);
    draft.step(QuestionnaireEvent::ToggleOptionNote(0));
    for ch in ["n", "p", "f", "1", " "] {
        let event = KeyEvent::from(Key::Text(ch.into()));
        assert!(draft.handle_key(&event, false).is_empty());
        draft.draft_mut(0).unwrap().option_note_mut("a").unwrap().key(&event, None);
    }
    let note = draft.draft_mut(0).unwrap().option_note_mut("a").unwrap();
    assert_eq!(note.text, "npf1 ");
    note.ime(&Ime::Preedit("日本".into(), None, Vec::new()));
    assert!(press(&mut draft, Key::Escape).is_empty(), "the IME gets Escape first");
    assert_eq!(draft.focus(), &FocusTarget::OptionNoteEdit("a".into()));
    draft.draft_mut(0).unwrap().option_note_mut("a").unwrap().ime(&Ime::Commit("日本".into()));
    press(&mut draft, Key::Escape);
    for ch in ["n", "p", "f", "1", " "] {
        assert!(draft.handle_key(&KeyEvent::from(Key::Text(ch.into())), true).is_empty());
    }
    let answer = draft.draft(0).unwrap();
    assert_eq!(answer.option_notes()["a"].text, "npf1 日本");
    assert!(answer.option_note_open("a"));
    assert!(answer.selected_option_ids.is_empty());
    assert!(answer.expanded_previews().is_empty());
    assert!(!draft.form_note_open());
    draft.step(QuestionnaireEvent::SetFocus(FocusTarget::CustomTextEdit));
    for ch in ["n", "p", "f", "1", " "] {
        let event = KeyEvent::from(Key::Text(ch.into()));
        assert!(draft.handle_key(&event, false).is_empty());
        draft.draft_mut(0).unwrap().custom_text_mut().unwrap().key(&event, None);
    }
    let answer = draft.draft(0).unwrap();
    assert_eq!(answer.custom_text().unwrap().text, "npf1 ");
    assert!(answer.selected_option_ids.is_empty());
}

#[test]
fn questionnaire_model_rejects_duplicate_ids_and_multiple_recommendations() {
    let mut single = question(QuestionKind::Single);
    single.options.push(option("a"));
    assert_eq!(
        QuestionnaireModel::new(vec![single.clone()]),
        Err(QuestionnaireModelError::DuplicateOptionId { question: 0, id: "a".into() })
    );
    single.options.pop();
    single.options[0].recommended = true;
    single.options[1].recommended = true;
    assert_eq!(
        QuestionnaireModel::new(vec![single]),
        Err(QuestionnaireModelError::MultipleRecommendations { question: 0 })
    );
}

#[test]
fn questionnaire_semantic_helpers_name_regions_and_groups() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        dock_region(
            col()
                .key("dock")
                .size(240.0, 180.0)
                .child(step_tablist(col().key("steps").size(200.0, 32.0), "Questionnaire steps"))
                .child(option_group(col().key("single").size(200.0, 44.0), QuestionKind::Single, "Choose one"))
                .child(option_group(col().key("multi").size(200.0, 44.0), QuestionKind::Multi, "Choose any")),
            "Questionnaire",
        )
    }
    fn lookup<'a>(node: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
        if node["key"] == key {
            return Some(node);
        }
        node["children"].as_array()?.iter().find_map(|child| lookup(child, key))
    }
    let mut runtime = Runtime::new((), view, (240.0, 180.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime.settle_all();
    let tree = runtime.accessibility_json();
    for (key, role, label) in [
        ("dock", "region", "Questionnaire"),
        ("steps", "tab-list", "Questionnaire steps"),
        ("single", "radio-group", "Choose one"),
        ("multi", "group", "Choose any"),
    ] {
        let node = lookup(&tree, key).unwrap();
        assert_eq!(node["role"], role);
        assert_eq!(node["name"], label);
    }
}
