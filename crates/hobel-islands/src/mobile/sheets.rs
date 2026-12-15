use super::{Handler, button};
use crate::{IslandsTheme, IslandsTransition};
use hobel::{
    Cx, Drag, El, Key, Phase, ScrollSpec, TextEdit, Tx, col, el, icon, machine::Effects, row, text,
    text_input,
};
use hobel_kit::{
    BottomSheetState, Kit, SheetEvent,
    headless::questionnaire::{
        self as q, FocusTarget, QuestionKind, QuestionnaireEffect as Effect,
        QuestionnaireEvent as Event, QuestionnaireState, Step, StepDirection,
    },
};
use std::rc::Rc;

/// A modal, draggable sheet with Kit's half/full detents and a scrolling body.
pub struct IslandsBottomSheet<'a, S> {
    key: String,
    title: String,
    state: &'a BottomSheetState,
    trigger: &'a str,
    access: Rc<dyn Fn(&mut S) -> &mut BottomSheetState>,
    children: Vec<El>,
}

impl<'a, S: 'static> IslandsBottomSheet<'a, S> {
    /// `trigger` is the focus key to restore after dismissal.
    pub fn new(
        key: impl Into<String>,
        title: impl Into<String>,
        state: &'a BottomSheetState,
        trigger: &'a str,
        access: impl Fn(&mut S) -> &mut BottomSheetState + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            state,
            trigger,
            access: Rc::new(access),
            children: Vec::new(),
        }
    }
    /// Appends scrollable content.
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }
    /// Mounts an open sheet in the window overlay, above the keyboard.
    pub fn mount(self, theme: &IslandsTheme, cx: &mut Cx<S>) {
        if self.state.detent().fraction() == 0.0 {
            return;
        }
        let theme = theme.with_context(cx);
        let k = super::mobile_kit(&theme);
        let t = theme.tokens();
        let [top, right, bottom, left] = cx.safe_area();
        let bottom = bottom.max(cx.keyboard_inset());
        let height = (cx.window_size().1 - top - bottom).max(0.0);
        let radius = theme.metrics().sheet_radius;
        let key = self.key;
        let close = self.access.clone();
        let drag = self.access.clone();
        let handle = col()
            .key(format!("{key}-handle"))
            .w_full()
            .min_h(44.0)
            .pt(8.0)
            .items_center()
            .child(
                el().size(36.0, 4.0)
                    .radius(2.0)
                    .fill(t.border_strong)
                    .a11y_hidden(),
            )
            .child(
                row()
                    .w_full()
                    .pl(16.0)
                    .center_y()
                    .child(
                        text(self.title.clone())
                            .font(k.ty.body_medium)
                            .color(t.text_primary)
                            .grow(1.0)
                            .min_w(0.0)
                            .shrink()
                            .truncate(),
                    )
                    .child(
                        button(
                            &k,
                            format!("{key}-close"),
                            "Close",
                            icon(k.glyph.close, 20.0).color(t.text_primary),
                        )
                        .autofocus()
                        .on_press_tx(move |s, tx| {
                            theme.commit_presence(tx);
                            close(s).close();
                        }),
                    ),
            )
            .touch_drag_axis(false)
            .on_drag(move |s, d: &mut Drag, tx| {
                theme.commit_presence(tx);
                let event = match d.phase {
                    Phase::Down => SheetEvent::DragStart,
                    Phase::Move => SheetEvent::DragMove {
                        dy: d.dy,
                        viewport_h: height,
                    },
                    Phase::Up if d.cancelled() => SheetEvent::DragCancel,
                    Phase::Up => SheetEvent::DragEnd {
                        velocity_y: 0.0,
                        viewport_h: height,
                    },
                };
                drag(s).step(event);
            });
        let body = col()
            .key(format!("{key}-body"))
            .w_full()
            .min_h(0.0)
            .grow(1.0)
            .scroll(ScrollSpec::default())
            .children(self.children);
        let up = self.access.clone();
        let down = self.access.clone();
        let dismiss = self.access;
        let panel = col()
            .key(key.clone())
            .role("dialog")
            .label(self.title)
            .focus_return(self.trigger)
            .modal_tx(true, move |s, tx| {
                theme.commit_presence(tx);
                dismiss(s).close();
            })
            .a11y_action("expand", "Expand", move |s, _| {
                up(s).step(SheetEvent::Step(1));
            })
            .a11y_action("collapse", "Collapse", move |s, _| {
                down(s).step(SheetEvent::Step(-1));
            })
            .pin(Some(left), None, Some(right), Some(bottom))
            .h(height * self.state.fraction())
            .fill(t.layer_1)
            .corners([radius, radius, 0.0, 0.0])
            .clip_corners([radius, radius, 0.0, 0.0])
            .transition(theme.transition(IslandsTransition::Sheet))
            .token_motion(theme.spring(IslandsTransition::Sheet))
            .child(handle)
            .child(body);
        let scrim = el()
            .key(format!("{key}-scrim"))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(k.c.scrim)
            .a11y_hidden()
            .transition(theme.transition(IslandsTransition::Overlay));
        cx.push_overlay(theme.presence(scrim));
        cx.push_overlay(theme.presence(panel));
    }
}

type Access<S> = dyn Fn(&mut S) -> &mut QuestionnaireState;
type Preview<'a> = dyn Fn(usize, &str) -> El + 'a;

struct Dispatch<S> {
    key: String,
    access: Box<Access<S>>,
    owner: Box<Handler<S, Effect>>,
}

impl<S: 'static> Dispatch<S> {
    fn key(&self, suffix: &str) -> String {
        format!("{}-{suffix}", self.key)
    }

    fn apply(&self, s: &mut S, effects: Effects<Effect>, tx: &mut Tx) -> bool {
        let mut handled = false;
        for effect in effects {
            handled = true;
            match effect {
                Effect::Focus(target) => {
                    let state = (self.access)(s);
                    let key = match target {
                        FocusTarget::OptionList => state
                            .highlighted_option()
                            .map_or_else(|| self.key("body"), |i| self.key(&format!("option-{i}"))),
                        FocusTarget::OptionNoteEdit(id) => self.key(&format!("note-{id}")),
                        FocusTarget::FormNoteEdit => self.key("form-note"),
                        FocusTarget::CustomTextEdit => self.key("answer"),
                        FocusTarget::ReviewSubmit => self.key("submit"),
                        FocusTarget::StepTabs => self.key("step"),
                    };
                    tx.scroll_into_view(key.clone());
                    tx.focus(key, true);
                }
                Effect::RevealOption(i) => {
                    let key = self.key(&format!("option-{i}"));
                    tx.scroll_into_view(key.clone());
                    if tx.by_keys() {
                        tx.focus(key, true);
                    }
                }
                _ => (self.owner)(s, effect, tx),
            }
        }
        handled
    }

    fn send(&self, s: &mut S, event: Event, tx: &mut Tx) {
        let effects = (self.access)(s).step(event);
        self.apply(s, effects, tx);
    }

    fn action(self: &Rc<Self>, k: &Kit, suffix: &str, label: &str, child: El, event: Event) -> El {
        let send = self.clone();
        button(k, self.key(suffix), label, child)
            .on_press_tx(move |s, tx| send.send(s, event.clone(), tx))
    }

    fn editor(
        self: &Rc<Self>,
        k: &Kit,
        suffix: &str,
        label: &str,
        edit: &TextEdit,
        target: FocusTarget,
        get: impl Fn(&mut QuestionnaireState) -> &mut TextEdit + 'static,
    ) -> El {
        let bind = self.clone();
        let focus = self.clone();
        text_input(edit, k.ty.body)
            .key(self.key(suffix))
            .label(label)
            .placeholder(label, k.c.text_muted)
            .w_full()
            .min_h(44.0)
            .px(8.0)
            .py(8.0)
            .wrap_anywhere()
            .enter_inserts_newline()
            .color(k.c.text_base)
            .border(1.0, k.c.border_base)
            .radius(k.radius.sm)
            .focus_ring(2.0, -2.0, k.c.border_focus)
            .caret(k.c.text_base, k.selection())
            .on_edit(move |s| get((bind.access)(s)))
            .on_focus_change(move |s, focused, _| {
                if focused {
                    (focus.access)(s).step(Event::SetFocus(target.clone()));
                }
            })
    }
}

/// A nonmodal questionnaire with pinned navigation and a continuously scrolling body.
pub struct MobileQuestionnaireDock<'a, S> {
    state: &'a QuestionnaireState,
    dispatch: Rc<Dispatch<S>>,
    waiting: Option<(usize, Box<super::Activate<S>>)>,
    preview: Option<Box<Preview<'a>>>,
}

impl<'a, S: 'static> MobileQuestionnaireDock<'a, S> {
    /// Binds a stable draft. The owner handles `Park`, `Submit` and `SubmitBlocked`.
    pub fn new(
        key: impl Into<String>,
        state: &'a QuestionnaireState,
        access: impl Fn(&mut S) -> &mut QuestionnaireState + 'static,
        owner: impl Fn(&mut S, Effect, &mut Tx) + 'static,
    ) -> Self {
        Self {
            state,
            dispatch: Rc::new(Dispatch {
                key: key.into(),
                access: Box::new(access),
                owner: Box::new(owner),
            }),
            waiting: None,
            preview: None,
        }
    }
    /// Builds an expanded preview on demand from the question index and option ID.
    pub fn preview(mut self, render: impl Fn(usize, &str) -> El + 'a) -> Self {
        self.preview = Some(Box::new(render));
        self
    }
    /// Shows a queue switcher when other items are waiting.
    pub fn waiting(mut self, count: usize, show: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        if count > 0 {
            self.waiting = Some((count, Box::new(show)));
        }
        self
    }

    fn question(&self, k: &Kit, t: &crate::IslandsTokens, index: usize) -> El {
        let d = &self.dispatch;
        let question = &self.state.model().questions()[index];
        let Some(draft) = self.state.draft(index) else {
            unreachable!("one draft per question")
        };
        let mut body = col().w_full().gap(4.0).child(
            text(question.label.clone())
                .font(k.ty.body_medium)
                .color(k.c.text_base)
                .wrap_anywhere(),
        );
        if question.required {
            body = body.child(
                text("Required")
                    .font(k.ty.small_medium)
                    .color(k.c.text_muted),
            );
        }
        for (i, option) in question.options.iter().enumerate() {
            let selected = draft.selected_option_ids.contains(&option.id);
            let ink = if selected {
                t.selection_ink
            } else {
                t.text_primary
            };
            let mut caption = col()
                .w_full()
                .py(6.0)
                .px(8.0)
                .children(selected.then(|| icon(&hobel_icons::CHECK, 16.0).color(ink)))
                .child(
                    text(option.label.clone())
                        .font(k.ty.body_medium)
                        .color(ink)
                        .wrap_anywhere(),
                );
            if option.recommended {
                caption = caption.child(text("Recommended").font(k.ty.small_medium).color(ink));
            }
            if let Some(detail) = &option.detail {
                caption = caption.child(
                    text(detail.clone())
                        .font(k.ty.body)
                        .color(ink)
                        .wrap_anywhere(),
                );
            }
            let send = d.clone();
            let keyboard = d.clone();
            let mut choice = d
                .action(
                    k,
                    &format!("option-{i}"),
                    &option.label,
                    caption,
                    Event::ChooseOption(i),
                )
                .w_full()
                .role(if question.kind == QuestionKind::Multi {
                    "checkbox"
                } else {
                    "radio"
                })
                .checked(selected)
                .on_key(move |s, event, tx| {
                    if event.key == Key::Enter && tx.key_repeat() {
                        return true;
                    }
                    let effects = (keyboard.access)(s).handle_key(event, false);
                    keyboard.apply(s, effects, tx)
                })
                .on_focus_change(move |s, focused, _| {
                    if focused {
                        let state = (send.access)(s);
                        state.step(Event::SetFocus(FocusTarget::OptionList));
                        state.step(Event::HighlightOption(i));
                    }
                });
            if selected {
                choice = choice.fill(t.selection);
            }
            let note = d
                .action(
                    k,
                    &format!("toggle-note-{i}"),
                    &format!("Note for {}", option.label),
                    icon(&hobel_icons::PENCIL, 18.0).color(k.c.text_base),
                    Event::ToggleOptionNote(i),
                )
                .expanded(draft.option_note_open(&option.id));
            let mut tools = row().w_full().justify_end().child(note);
            let expanded = draft.expanded_previews().contains(&option.id);
            if option.has_preview && self.preview.is_some() {
                tools = tools.child(
                    d.action(
                        k,
                        &format!("preview-{i}"),
                        &format!("Preview {}", option.label),
                        text("Preview").font(k.ty.body).color(k.c.text_base),
                        Event::TogglePreview(i),
                    )
                    .expanded(expanded),
                );
            }
            body = body.child(choice).child(tools);
            if expanded && let Some(preview) = &self.preview {
                body = body.child(preview(index, &option.id));
            }
            if draft.option_note_open(&option.id)
                && let Some(note) = draft.option_notes().get(&option.id)
            {
                let id = option.id.clone();
                body = body.child(d.editor(
                    k,
                    &format!("note-{id}"),
                    "Option note",
                    note,
                    FocusTarget::OptionNoteEdit(id.clone()),
                    move |state| {
                        let Some(edit) = state
                            .draft_mut(index)
                            .and_then(|draft| draft.option_note_mut(&id))
                        else {
                            unreachable!("open notes retain their editor")
                        };
                        edit
                    },
                ));
            }
        }
        if let Some(edit) = draft.custom_text() {
            body = body.child(d.editor(
                k,
                "answer",
                "Your answer",
                edit,
                FocusTarget::CustomTextEdit,
                move |state| {
                    let Some(edit) = state
                        .draft_mut(index)
                        .and_then(q::QuestionDraft::custom_text_mut)
                    else {
                        unreachable!("text questions retain their editor")
                    };
                    edit
                },
            ));
        }
        q::option_group(body, question.kind, question.label.clone())
    }

    fn review(&self, k: &Kit) -> El {
        let errors = self.state.validate_for_submit().err().unwrap_or_default();
        let mut body = col().w_full().gap(6.0);
        for (i, question) in self.state.model().questions().iter().enumerate() {
            let Some(draft) = self.state.draft(i) else {
                unreachable!("one draft per question")
            };
            body = body.child(
                self.dispatch.action(
                    k,
                    &format!("edit-{i}"),
                    &format!("Edit {}", question.label),
                    text(question.label.clone())
                        .font(k.ty.body_medium)
                        .color(k.c.text_base)
                        .wrap_anywhere(),
                    Event::SelectStep(Step::Question(i)),
                ),
            );
            if errors.iter().any(|error| error.question == i) {
                body = body.child(
                    text("Check this answer")
                        .font(k.ty.body)
                        .color(k.c.danger.fg),
                );
            }
            for option in &question.options {
                if draft.selected_option_ids.contains(&option.id) {
                    body = body.child(
                        text(option.label.clone())
                            .font(k.ty.body)
                            .color(k.c.text_base)
                            .wrap_anywhere(),
                    );
                }
                if let Some(note) = draft
                    .option_notes()
                    .get(&option.id)
                    .filter(|note| !note.text.is_empty())
                {
                    body = body.child(
                        text(format!("{}: {}", option.label, note.text))
                            .font(k.ty.body)
                            .color(k.c.text_muted)
                            .wrap_anywhere(),
                    );
                }
            }
            if let Some(edit) = draft.custom_text().filter(|edit| !edit.text.is_empty()) {
                body = body.child(
                    text(edit.text.clone())
                        .font(k.ty.body)
                        .color(k.c.text_base)
                        .wrap_anywhere(),
                );
            }
        }
        if !self.state.form_note_open() && !self.state.form_note().text.is_empty() {
            body = body.child(
                text(self.state.form_note().text.clone())
                    .font(k.ty.body)
                    .color(k.c.text_muted)
                    .wrap_anywhere(),
            );
        }
        body
    }

    /// Builds the dock at no more than 70% of the window or the remaining visible height.
    pub fn build(self, theme: &IslandsTheme, cx: &Cx<S>) -> El {
        let theme = theme.with_context(cx);
        let k = super::mobile_kit(&theme);
        let t = theme.tokens();
        let height = cx.window_size().1;
        let [top, _, bottom, _] = cx.safe_area();
        let cap = (height * theme.metrics().mobile_dock_ratio)
            .min((height - top - bottom.max(cx.keyboard_inset())).max(0.0));
        let d = &self.dispatch;
        let step = self.state.current_step();
        let count = self.state.model().questions().len();
        let (label, mut body) = match step {
            Step::Question(i) => (
                format!("Q{} {}/{count}", i + 1, i + 1),
                self.question(&k, &t, i),
            ),
            Step::Review => ("Review".into(), self.review(&k)),
        };
        if self.state.form_note_open() {
            body = body.child(d.editor(
                &k,
                "form-note",
                "Form note",
                self.state.form_note(),
                FocusTarget::FormNoteEdit,
                QuestionnaireState::form_note_mut,
            ));
        }
        let back = d.action(
            &k,
            "back",
            "Previous question",
            icon(&hobel_icons::CHEVRON_LEFT, 20.0).color(t.text_primary),
            Event::MoveStep(StepDirection::Back),
        );
        let next = d.action(
            &k,
            "next",
            "Next step",
            icon(&hobel_icons::CHEVRON_RIGHT, 20.0).color(t.text_primary),
            Event::MoveStep(StepDirection::Next),
        );
        let tabs = d.clone();
        let tab_focus = d.clone();
        let header = row()
            .w_full()
            .center_y()
            .children((step != Step::Question(0) && count != 0).then_some(back))
            .child(
                text(label.clone())
                    .key(d.key("step"))
                    .focusable(true)
                    .role("group")
                    .label(label)
                    .font(k.ty.body_medium)
                    .color(t.text_primary)
                    .grow(1.0)
                    .min_h(44.0)
                    .min_w(0.0)
                    .shrink()
                    .truncate()
                    .on_focus_change(move |s, focused, _| {
                        if focused {
                            (tab_focus.access)(s).step(Event::SetFocus(FocusTarget::StepTabs));
                        }
                    })
                    .on_key(move |s, event, tx| {
                        let effects = (tabs.access)(s).handle_key(event, false);
                        tabs.apply(s, effects, tx)
                    }),
            )
            .children((step != Step::Review).then_some(next));
        let (suffix, primary, event) = if step == Step::Review {
            ("submit", "Submit", Event::Submit)
        } else {
            ("review", "Review", Event::ReviewOrSubmit)
        };
        let footer = row()
            .w_full()
            .justify_between()
            .child(
                d.action(
                    &k,
                    "toggle-form",
                    "Form note",
                    text("Form note").font(k.ty.body).color(t.text_primary),
                    Event::ToggleFormNote,
                )
                .expanded(self.state.form_note_open()),
            )
            .child(
                d.action(
                    &k,
                    suffix,
                    primary,
                    text(primary)
                        .font(k.ty.body_medium)
                        .color(t.on_button)
                        .px(14.0),
                    event,
                )
                .fill(t.button_fill),
            );
        let scroll = col()
            .key(d.key("body"))
            .role("region")
            .label("Answers")
            .focusable(true)
            .w_full()
            .min_h(0.0)
            .shrink()
            .scroll(ScrollSpec::default())
            .child(body);
        let send = d.clone();
        let dock = col()
            .key(d.key.clone())
            .max_h(cap)
            .w_full()
            .px(8.0)
            .fill(t.layer_1)
            .children(self.waiting.map(|(count, show)| {
                let label = format!("{count} waiting");
                button(
                    &k,
                    d.key("waiting"),
                    &label,
                    text(label.clone()).font(k.ty.body).color(t.info),
                )
                .w_full()
                .on_press_tx(show)
            }))
            .child(header)
            .child(scroll)
            .child(footer)
            .on_key_preview(move |s, event, tx| {
                let global = event.key == Key::Escape
                    || (event.key == Key::Enter && (event.mods.ctrl || event.mods.primary()));
                if !global {
                    return false;
                }
                if tx.key_repeat() {
                    return true;
                }
                let effects = (send.access)(s).handle_key(event, false);
                send.apply(s, effects, tx)
            });
        q::dock_region(dock, "Questionnaire")
    }
}
