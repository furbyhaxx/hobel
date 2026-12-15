use crate::{IslandsTheme, IslandsTransition};
use hobel::{El, Key, KeyEvent, ScrollPos, TextEdit, Tx, col, el, row, text, text_input};
use hobel_kit::headless::questionnaire::{
    self as q, ActiveSlotState, DockQueueState, FocusTarget, QuestionKind, QuestionnaireEffect as Effect,
    QuestionnaireEvent as Event, QuestionnaireState, Step, StepDirection,
};
use std::{cell::Cell, fmt::Display, rc::Rc};

/// A flush permission prompt. The host owns the scope policy and lifetime of the request.
pub struct PermissionDock {
    command: String,
    reason: String,
    actions: Vec<hobel_kit::Button>,
}
impl PermissionDock {
    /// Creates the command or target summary and explanatory text.
    pub fn new(command: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            reason: reason.into(),
            actions: Vec::new(),
        }
    }
    /// Adds a scope action. The badge describes the host's shortcut binding.
    pub fn action<S: 'static>(
        mut self,
        label: impl Into<String>,
        shortcut: impl Into<String>,
        press: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.actions.push(
            hobel_kit::Button::new(label)
                .variant(hobel_kit::ButtonVariant::Outline)
                .shortcut(shortcut)
                .show_shortcut()
                .on_press_tx(press),
        );
        self
    }
    /// Scrolls long commands independently of the actions.
    pub fn build(self, theme: IslandsTheme, pane_height: f32) -> El {
        let t = theme.tokens();
        let kit = theme.kit();
        let mut mono = kit.ty.mono;
        mono.size *= theme.text_scale();
        let summary = col()
            .w_full()
            .min_h(0.)
            .shrink()
            .scroll(Default::default())
            .gap(6.)
            .child(text(self.command).font(mono).color(t.text_primary).wrap_anywhere())
            .child(
                text(self.reason)
                    .font(theme.ui(13.))
                    .color(t.text_secondary)
                    .wrap_anywhere(),
            );
        let actions = row().w_full().gap(6.).scroll_x().children(
            self.actions
                .into_iter()
                .map(|b| b.part_style(theme.outlined_button_part_style(&kit)).build(&kit)),
        );
        q::dock_region(
            surface(theme, pane_height)
                .border_sides([0., 0., 0., 3.], t.warn)
                .padding(10.)
                .gap(8.)
                .children([summary, actions]),
            "Permission required",
        )
    }
}
fn surface(theme: IslandsTheme, pane_height: f32) -> El {
    col()
        .w_full()
        .max_h(pane_height * theme.metrics().desktop_dock_ratio)
        .fill(theme.tokens().layer_1)
        .clip_soft(0.)
        .motion(theme.spring(IslandsTransition::DockMorph))
}

type Queue<S, Id> = Rc<dyn Fn(&mut S) -> &mut DockQueueState<Id>>;
type Submit<S, Id> = Rc<dyn Fn(&mut S, &Id, &mut Tx)>;
type Preview<'a> = dyn Fn(&str) -> Option<El> + 'a;
/// The active questionnaire or its parked banner. Render a [PermissionDock] instead when
/// a permission occupies the slot. IDs must have unique, stable display strings.
pub struct QuestionnaireDock<'a, S, Id> {
    key: String,
    queue: &'a DockQueueState<Id>,
    access: Queue<S, Id>,
    submit: Submit<S, Id>,
    preview: Option<Box<Preview<'a>>>,
}
struct Binding<S, Id> {
    key: String,
    id: Id,
    access: Queue<S, Id>,
    submit: Submit<S, Id>,
}
impl<'a, S: 'static, Id: Clone + Ord + Display + 'static> QuestionnaireDock<'a, S, Id> {
    /// The submit callback receives the validated request ID; remove it when accepted.
    pub fn new(
        key: impl Into<String>,
        queue: &'a DockQueueState<Id>,
        access: impl Fn(&mut S) -> &mut DockQueueState<Id> + 'static,
        submit: impl Fn(&mut S, &Id, &mut Tx) + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            queue,
            access: Rc::new(access),
            submit: Rc::new(submit),
            preview: None,
        }
    }
    /// Builds only expanded previews, by option ID.
    pub fn preview(mut self, preview: impl Fn(&str) -> Option<El> + 'a) -> Self {
        self.preview = Some(Box::new(preview));
        self
    }
    /// Pass the host pane's height, not the dock's previous measured height.
    pub fn build(self, theme: IslandsTheme, pane_height: f32) -> El {
        let waiting = self.queue.waiting_count();
        let kit = theme.kit();
        let t = theme.tokens();
        let access = self.access;
        let switch = |label: String| {
            let access = access.clone();
            theme
                .outlined_button(&kit, label)
                .on_press(move |s: &mut S| {
                    access(s).open_next_waiting();
                })
                .build(&kit)
                .key(format!("{}-waiting", self.key))
        };
        let id = match self.queue.active_slot() {
            ActiveSlotState::Empty => return el(),
            ActiveSlotState::AllParked => {
                let key = format!("{}-waiting", self.key);
                return surface(theme, pane_height)
                    .child(switch(format!("Question waiting ({waiting})")))
                    .on_mount(move |_: &mut S, tx| tx.focus(key.clone(), true));
            }
            ActiveSlotState::Showing(id) => id,
        };
        let Some(state) = self.queue.questionnaire(id) else {
            return el();
        };
        let mut header = row()
            .w_full()
            .center_y()
            .gap(8.)
            .scroll_x()
            .key(format!("{}-header", self.key))
            .child(text("Questionnaire").font(theme.ui(14.)).color(t.text_primary).grow(1.));
        if waiting > 0 {
            header = header.child(switch(format!("{waiting} waiting")));
            if waiting > 1 {
                for (next, _) in self.queue.waiting_items() {
                    let access = access.clone();
                    let next = next.clone();
                    header = header.child(
                        theme
                            .outlined_button(&kit, next.to_string())
                            .on_press(move |s: &mut S| {
                                access(s).reopen(next.clone());
                            })
                            .build(&kit),
                    );
                }
            }
        }
        let binding = Rc::new(Binding {
            key: format!("{}-{id}", self.key),
            id: id.clone(),
            access,
            submit: self.submit,
        });
        let key = &binding.key;
        let step = state.current_step();
        let review = step == Step::Review;
        let mut tabs = row()
            .w_full()
            .scroll_x()
            .h(theme.metrics().tab_height * theme.text_scale())
            .key(format!("{key}-tabs"));
        for i in 0..=state.model().questions().len() {
            let (target, name) = if i == state.model().questions().len() {
                (Step::Review, "Review".to_owned())
            } else {
                (Step::Question(i), format!("Question {}", i + 1))
            };
            let selected = target == step;
            let tab = row()
                .center()
                .px(10.)
                .h_full()
                .role("tab")
                .focusable(true)
                .on_focus_change(binding.focus(FocusTarget::StepTabs))
                .label(name.clone())
                .key(format!("{key}-step-{i}"))
                .focus_selected(selected)
                .child(
                    text(name)
                        .font(theme.ui(13.))
                        .color(if selected { t.selection_ink } else { t.text_primary }),
                )
                .on_press_tx(binding.action(Event::SelectStep(target)));
            tabs = tabs.child(if selected {
                tab.fill(t.selection)
            } else {
                theme.interactive(tab)
            });
        }
        let tabs = q::step_tablist(tabs, "Questionnaire steps");
        let body = match step {
            Step::Question(i) => binding.question(theme, state, i, self.preview.as_deref()),
            Step::Review => review_body(theme, state),
        };
        let mut body = col().w_full().gap(8.).child(body);
        if state.form_note_open() {
            body = body.child(binding.edit(theme, "Form note", state.form_note(), FocusTarget::FormNoteEdit, step));
        }
        let viewport = binding.viewport(state, body);
        let mut footer = row()
            .w_full()
            .scroll_x()
            .center_y()
            .gap(8.)
            .key(format!("{key}-footer"));
        footer = footer
            .child(
                theme
                    .outlined_button(&kit, "Form note")
                    .on_press_tx(binding.action(Event::ToggleFormNote))
                    .build(&kit)
                    .key(format!("{key}-form-note")),
            )
            .child(
                text(if review {
                    "Ctrl/Cmd+Enter: Submit"
                } else {
                    "↑↓ Options   N Note   Ctrl/Cmd+Enter: Review"
                })
                .font(theme.ui(12.))
                .color(t.text_secondary)
                .grow(1.),
            );
        if step != Step::Question(0) {
            footer = footer.child(
                theme
                    .outlined_button(&kit, "Back")
                    .on_press_tx(binding.action(Event::MoveStep(StepDirection::Back)))
                    .build(&kit)
                    .key(format!("{key}-back")),
            );
        }
        let (label, event) = if review {
            ("Submit", Event::Submit)
        } else {
            ("Next", Event::MoveStep(StepDirection::Next))
        };
        footer = footer.child(
            theme
                .filled_button(&kit, label)
                .on_press_tx(binding.action(event))
                .build(&kit)
                .key(format!("{key}-primary")),
        );
        let focus = binding.focus_key(state, state.focus());
        let keys = binding.clone();
        let tabs = tabs.on_mount(move |_: &mut S, tx| tx.focus(focus.clone(), true));
        let dock = surface(theme, pane_height)
            .key(self.key)
            .h(pane_height * theme.metrics().desktop_dock_ratio)
            .gap(6.)
            .padding(8.)
            .child(header)
            .child(tabs)
            .child(viewport)
            .child(footer)
            .on_key_preview(move |s: &mut S, event: &KeyEvent, tx| keys.key_event(s, event, tx));
        q::dock_region(dock, "Questionnaire")
    }
}

fn editor_key(key: &str, target: &FocusTarget) -> String {
    match target {
        FocusTarget::FormNoteEdit => format!("{key}-form"),
        FocusTarget::CustomTextEdit => format!("{key}-custom"),
        FocusTarget::OptionNoteEdit(id) => format!("{key}-note-{id}"),
        _ => unreachable!("not an editor"),
    }
}

impl<S: 'static, Id: Ord + Clone + 'static> Binding<S, Id> {
    fn action(self: &Rc<Self>, event: Event) -> impl Fn(&mut S, &mut Tx) + use<S, Id> {
        let this = self.clone();
        move |s, tx| {
            let Some(state) = (this.access)(s).questionnaire_mut(&this.id) else {
                return;
            };
            let effects = state.step(event.clone());
            this.apply(s, effects, tx);
        }
    }
    fn key_event(&self, s: &mut S, event: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(state) = (self.access)(s).questionnaire_mut(&self.id) else {
            return false;
        };
        if tx.text_focused() && !matches!(event.key, Key::Escape | Key::Enter) {
            return false;
        }
        if event.key == Key::Enter
            && !event.mods.primary()
            && !event.mods.ctrl
            && !tx
                .focused()
                .and_then(|name| name.strip_prefix(&self.key))
                .is_some_and(|suffix| suffix.starts_with("-option-"))
        {
            return false;
        }
        let effects = state.handle_key(event, false);
        let handled = !effects.is_empty();
        self.apply(s, effects, tx);
        handled
    }
    fn apply(&self, s: &mut S, effects: hobel::machine::Effects<Effect>, tx: &mut Tx) {
        for effect in effects {
            let queue = (self.access)(s);
            let Some(state) = queue.questionnaire_mut(&self.id) else {
                return;
            };
            match effect {
                Effect::Park => {
                    queue.park_active();
                }
                Effect::Submit => (self.submit)(s, &self.id, tx),
                Effect::Focus(target) => tx.focus(self.focus_key(state, &target), true),
                Effect::RevealOption(i) => {
                    let key = format!("{}-option-{i}", self.key);
                    tx.focus(key.clone(), true);
                    tx.scroll_into_view(key);
                }
                Effect::SubmitBlocked(errors) => {
                    if let Some(issue) = errors.first() {
                        let effects = state.step(Event::SelectStep(Step::Question(issue.question)));
                        self.apply(s, effects, tx);
                    }
                }
            }
        }
    }
    fn focus_key(&self, state: &QuestionnaireState, target: &FocusTarget) -> String {
        let key = &self.key;
        match target {
            FocusTarget::CustomTextEdit | FocusTarget::OptionNoteEdit(_) | FocusTarget::FormNoteEdit => {
                editor_key(key, target)
            }
            FocusTarget::StepTabs => format!(
                "{key}-step-{}",
                match state.current_step() {
                    Step::Question(i) => i,
                    Step::Review => state.model().questions().len(),
                }
            ),
            FocusTarget::ReviewSubmit => format!("{key}-primary"),
            FocusTarget::OptionList => match state.highlighted_option() {
                Some(i) => format!("{key}-option-{i}"),
                None => format!("{key}-body"),
            },
        }
    }
    fn focus(self: &Rc<Self>, target: FocusTarget) -> impl Fn(&mut S, bool, &mut Tx) + use<S, Id> {
        let this = self.clone();
        move |s, on, tx| {
            if on && let Some(state) = (this.access)(s).questionnaire_mut(&this.id) {
                state.step(Event::SetFocus(target.clone()));
            }
            tx.live_only();
        }
    }
    fn edit(self: &Rc<Self>, theme: IslandsTheme, label: &str, edit: &TextEdit, target: FocusTarget, step: Step) -> El {
        let this = self.clone();
        let t = theme.tokens();
        let key = editor_key(&self.key, &target);
        text_input(edit, theme.ui(14.))
            .key(key)
            .w_full()
            .min_h(32. * theme.text_scale())
            .padding(6.)
            .label(label)
            .placeholder(label, t.text_muted)
            .fill(t.island)
            .color(t.text_primary)
            .caret(t.text_primary, t.selection)
            .border(1., t.border_active)
            .radius(theme.metrics().button_radius)
            .on_focus_change(self.focus(target.clone()))
            .on_edit(move |s: &mut S| {
                let Some(state) = (this.access)(s).questionnaire_mut(&this.id) else {
                    unreachable!("mounted questionnaire")
                };
                let edit = match (&target, step) {
                    (FocusTarget::FormNoteEdit, _) => Some(state.form_note_mut()),
                    (FocusTarget::CustomTextEdit, Step::Question(i)) => {
                        state.draft_mut(i).and_then(q::QuestionDraft::custom_text_mut)
                    }
                    (FocusTarget::OptionNoteEdit(id), Step::Question(i)) => {
                        state.draft_mut(i).and_then(|d| d.option_note_mut(id))
                    }
                    _ => None,
                };
                let Some(edit) = edit else {
                    unreachable!("mounted editor has a retained draft")
                };
                edit
            })
    }
    fn question(
        self: &Rc<Self>,
        theme: IslandsTheme,
        state: &QuestionnaireState,
        i: usize,
        preview: Option<&Preview<'_>>,
    ) -> El {
        let key = &self.key;
        let t = theme.tokens();
        let def = &state.model().questions()[i];
        let Some(draft) = state.draft(i) else { unreachable!() };
        let mut body = col().w_full().gap(8.).child(
            text(if def.required {
                format!("{} (required)", def.label)
            } else {
                def.label.clone()
            })
            .font(theme.ui(14.))
            .color(t.text_primary)
            .wrap_anywhere(),
        );
        for (index, option) in def.options.iter().enumerate() {
            let selected = draft.selected_option_ids.contains(&option.id);
            let ink = if selected { t.selection_ink } else { t.text_primary };
            let label = if option.recommended {
                format!("{} (recommended)", option.label)
            } else {
                option.label.clone()
            };
            let mut choice = col()
                .gap(4.)
                .grow(1.)
                .min_w(0.)
                .padding(8.)
                .radius(4.)
                .key(format!("{key}-option-{index}"))
                .focusable(true)
                .role(if def.kind == QuestionKind::Single {
                    "radio"
                } else {
                    "checkbox"
                })
                .label(label.clone())
                .checked(selected)
                .child(text(label).font(theme.ui(14.)).color(ink).wrap_anywhere())
                .on_press_tx(self.action(Event::ChooseOption(index)))
                .on_focus_change(self.focus(FocusTarget::OptionList));
            if let Some(detail) = &option.detail {
                choice = choice.child(
                    text(detail.clone())
                        .font(theme.ui(13.))
                        .color(if selected { ink } else { t.text_secondary })
                        .wrap_anywhere(),
                );
            }
            let mut line = row().gap(4.).w_full().child(if selected {
                choice.fill(t.selection)
            } else {
                theme.interactive(choice)
            });
            if option.has_preview {
                line = line.child(
                    theme
                        .glyph_button(
                            &hobel_icons::CHEVRON_DOWN,
                            format!("Preview {}", option.label),
                            self.action(Event::TogglePreview(index)),
                        )
                        .expanded(draft.expanded_previews().contains(&option.id))
                        .key(format!("{key}-preview-{index}")),
                );
            }
            body = body.child(
                line.child(
                    theme
                        .glyph_button(
                            &hobel_icons::PENCIL,
                            format!("Note for {}", option.label),
                            self.action(Event::ToggleOptionNote(index)),
                        )
                        .expanded(draft.option_note_open(&option.id))
                        .key(format!("{key}-edit-{index}")),
                ),
            );
            if draft.expanded_previews().contains(&option.id)
                && let Some(panel) = preview.and_then(|build| build(&option.id))
            {
                body = body.child(panel);
            }
            if draft.option_note_open(&option.id)
                && let Some(edit) = draft.option_notes().get(&option.id)
            {
                body = body.child(self.edit(
                    theme,
                    "Option note",
                    edit,
                    FocusTarget::OptionNoteEdit(option.id.clone()),
                    state.current_step(),
                ));
            }
        }
        if let Some(edit) = draft.custom_text() {
            body = body.child(self.edit(
                theme,
                "Your answer",
                edit,
                FocusTarget::CustomTextEdit,
                state.current_step(),
            ));
        }
        q::option_group(body, def.kind, def.label.clone())
    }
    fn viewport(self: &Rc<Self>, state: &QuestionnaireState, body: El) -> El {
        let step = state.current_step();
        let key = format!("{}-body", self.key);
        let restore = key.clone();
        let offset = state.scroll_offset_pt();
        // Offset callbacks have no app access. Copy the measured offset into the draft
        // on movement without committing a view for every scroll frame.
        let pos = Rc::new(Cell::new(None::<ScrollPos>));
        let observe = pos.clone();
        let this = self.clone();
        let content = body.on_drawn_layout_tx(move |s: &mut S, _, tx| {
            if let Some(pos) = pos.get()
                && let Some(state) = (this.access)(s).questionnaire_mut(&this.id)
                && state.current_step() == step
            {
                state.set_scroll_bounds(pos.max[1] + pos.viewport[1], pos.viewport[1]);
                state.set_scroll_offset_pt(pos.offset[1]);
            }
            tx.live_only();
        });
        col()
            .key(key)
            .role("region")
            .label("Answers")
            .focusable(true)
            .tab_index(-1)
            .grow(1.)
            .min_h(0.)
            .w_full()
            .scroll(Default::default())
            .on_scroll_offset(move |p| observe.set(Some(p)))
            .child(
                content
                    .key(format!("{}-{step:?}", self.key))
                    .on_mount(move |_: &mut S, tx| tx.scroll_to_instant(restore.clone(), 0., offset)),
            )
    }
}
fn review_body(theme: IslandsTheme, state: &QuestionnaireState) -> El {
    let t = theme.tokens();
    let mut body = col().w_full().gap(6.);
    let errors = state.validate_for_submit().err().unwrap_or_default();
    for (i, def) in state.model().questions().iter().enumerate() {
        let Some(draft) = state.draft(i) else { unreachable!() };
        body = body.child(
            text(def.label.clone())
                .font(theme.ui(14.))
                .color(t.text_primary)
                .wrap_anywhere(),
        );
        if errors.iter().any(|e| e.question == i) {
            body = body.child(
                text("Check this answer before submitting")
                    .font(theme.ui(13.))
                    .color(t.warn),
            );
        }
        for option in &def.options {
            if draft.selected_option_ids.contains(&option.id) {
                body = body.child(
                    text(option.label.clone())
                        .font(theme.ui(13.))
                        .color(t.text_primary)
                        .wrap_anywhere(),
                );
            }
            if let Some(note) = draft.option_notes().get(&option.id)
                && !note.text.is_empty()
            {
                body = body.child(
                    text(format!("{}: {}", option.label, note.text))
                        .font(theme.ui(13.))
                        .color(t.text_secondary)
                        .wrap_anywhere(),
                );
            }
        }
        if let Some(custom) = draft.custom_text()
            && !custom.text.is_empty()
        {
            body = body.child(
                text(custom.text.to_string())
                    .font(theme.ui(13.))
                    .color(t.text_primary)
                    .wrap_anywhere(),
            );
        }
    }
    if !state.form_note_open() && !state.form_note().text.is_empty() {
        body = body.child(
            text(state.form_note().text.to_string())
                .font(theme.ui(13.))
                .color(t.text_secondary)
                .wrap_anywhere(),
        );
    }
    body
}
