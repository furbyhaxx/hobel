//! Editable selection, suggestions and tags over Kit's shared suggestion machine.

use std::rc::Rc;

use hobel::{
    Align, Cursor, El, GrowthSpec, HasPopup, Key, KeyEvent, TextEdit, Tx, col, el, icon, row, text,
    text_input,
};
use hobel_kit::headless::{
    self, SuggestionEffect, SuggestionEvent, SuggestionState, rank_suggestions,
};

use crate::{FluentTheme, Panel, TextBox};

pub use hobel_kit::ComboboxOption as ChoiceOption;

/// An app-supplied option and its display label, or text entered by the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChoiceValue {
    Option { id: String, label: String },
    Text(String),
}

impl ChoiceValue {
    pub fn label(&self) -> &str {
        match self {
            Self::Option { label, .. } | Self::Text(label) => label,
        }
    }

    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Option { id, .. } => Some(id),
            Self::Text(_) => None,
        }
    }
}

/// App-owned committed values, draft text, and highlight for one field.
#[derive(Default)]
pub struct EditableChoiceState {
    edit: TextEdit,
    suggestions: SuggestionState,
    value: Option<ChoiceValue>,
    tags: Vec<ChoiceValue>,
}

impl EditableChoiceState {
    pub fn value(&self) -> Option<&ChoiceValue> {
        self.value.as_ref()
    }

    pub fn tags(&self) -> &[ChoiceValue] {
        &self.tags
    }

    pub fn draft(&self) -> &TextEdit {
        &self.edit
    }

    pub fn set_value(&mut self, value: Option<ChoiceValue>) {
        self.value = value;
        self.dismiss();
    }

    /// Close the suggestions and restore the committed text when leaving the field.
    pub fn dismiss(&mut self) {
        self.suggestions.step(SuggestionEvent::Dismiss, &[]);
        self.restore();
    }

    fn restore(&mut self) {
        let label = self.value.as_ref().map_or("", ChoiceValue::label);
        if self.edit.text != label || self.edit.preedit().is_some() {
            self.edit.replace_text(label);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Combo,
    Suggest,
    Tags,
}

type Submit<S> = Rc<dyn Fn(&mut S, ChoiceValue, &mut Tx)>;
type RemoveLabel = Rc<dyn Fn(&ChoiceValue) -> String>;

/// Fluent ComboBox, AutoSuggestBox and TagPicker. Mount the overlay layer at the
/// window root so the results can escape the field's scrolling container.
pub struct EditableChoice<'a, S> {
    key: &'a str,
    label: &'a str,
    action_label: &'a str,
    placeholder: &'a str,
    empty: &'a str,
    mode: Mode,
    allow_text: bool,
    remove_label: RemoveLabel,
    tag_help: &'a str,
    submit: Option<Submit<S>>,
}

impl<'a, S: 'static> EditableChoice<'a, S> {
    /// An editable ComboBox with fuzzy filtering and stable option IDs.
    pub fn combo_box(key: &'a str, label: &'a str, action_label: &'a str) -> Self {
        Self::new(key, label, action_label, Mode::Combo)
    }

    /// An AutoSuggestBox that can submit either a suggested option or a query.
    pub fn auto_suggest_box(key: &'a str, label: &'a str, action_label: &'a str) -> Self {
        Self::new(key, label, action_label, Mode::Suggest).free_text(true)
    }

    /// A TagPicker for multiple options, with localized removal labels and keyboard help.
    pub fn tag_picker(
        key: &'a str,
        label: &'a str,
        action_label: &'a str,
        remove_label: impl Fn(&ChoiceValue) -> String + 'static,
        help: &'a str,
    ) -> Self {
        let mut field = Self::new(key, label, action_label, Mode::Tags);
        field.remove_label = Rc::new(remove_label);
        field.tag_help = help;
        field
    }

    fn new(key: &'a str, label: &'a str, action_label: &'a str, mode: Mode) -> Self {
        Self {
            key,
            label,
            action_label,
            placeholder: "",
            empty: "No matching options",
            mode,
            allow_text: false,
            remove_label: Rc::new(|tag| tag.label().to_owned()),
            tag_help: "",
            submit: None,
        }
    }

    pub fn placeholder(mut self, hint: &'a str) -> Self {
        self.placeholder = hint;
        self
    }

    pub fn empty_message(mut self, message: &'a str) -> Self {
        self.empty = message;
        self
    }

    /// Accept a nonempty draft if no enabled result is highlighted.
    pub fn free_text(mut self, allow: bool) -> Self {
        self.allow_text = allow;
        self
    }

    /// Called after the state commits a selection, query, or new tag.
    pub fn on_submit(mut self, submit: impl Fn(&mut S, ChoiceValue, &mut Tx) + 'static) -> Self {
        self.submit = Some(Rc::new(submit));
        self
    }

    /// Option IDs must be unique within this field. Duplicate display labels are supported.
    pub fn build(
        self,
        state: &EditableChoiceState,
        options: &[ChoiceOption],
        theme: &FluentTheme,
        access: fn(&mut S) -> &mut EditableChoiceState,
        layer: &mut Vec<El>,
    ) -> El {
        let binding = Rc::new(Binding {
            key: self.key.to_owned(),
            mode: self.mode,
            allow_text: self.allow_text,
            access,
            options: options.into(),
            submit: self.submit,
        });
        let shown = state.suggestions.is_open();
        let list_key = format!("{}-choices", self.key);
        let field_key = format!("{}-field", self.key);
        let help_key = format!("{}-help", self.key);
        let active = if shown {
            let filtered = binding.filtered(state);
            let enabled = binding.enabled(&filtered);
            let active = state.suggestions.active(&enabled).map(str::to_owned);
            layer.push(binding.popup(Popup {
                anchor: &field_key,
                key: &list_key,
                label: self.label,
                empty: self.empty,
                active: active.as_deref(),
                filtered,
                theme: *theme,
            }));
            active
        } else {
            None
        };
        let input_binding = binding.clone();
        let changed_binding = binding.clone();
        let focus_binding = binding.clone();
        let mut input = text_input(&state.edit, FluentTheme::BODY)
            .key(self.key)
            .label(self.label)
            .placeholder(self.placeholder, theme.field_hint())
            .role("combobox")
            .has_popup(HasPopup::Listbox)
            .expanded(shown)
            .single_line()
            .align_y(Align::Center)
            .w_full()
            .h(32.0)
            .no_focus_ring()
            .on_edit(move |s: &mut S| &mut access(s).edit)
            .on_input_change(move |s: &mut S, tx| changed_binding.edited(s, tx))
            .on_input_key(move |s: &mut S, ev, tx| input_binding.key(s, ev, tx))
            .on_focus_change(move |s: &mut S, focused, tx| focus_binding.focus(s, focused, tx));
        if shown {
            input = input.controls(list_key);
        }
        if let Some(active) = active {
            input = input.active_descendant(binding.option_key(&active));
        }
        if self.mode == Mode::Tags && !self.tag_help.is_empty() {
            input = input.described_by(&help_key);
        }
        let action_binding = binding.clone();
        let action = icon_button(
            format!("{}-action", self.key),
            self.action_label,
            if self.mode == Mode::Suggest {
                &hobel_icons::SEARCH
            } else {
                &hobel_icons::CHEVRON_DOWN
            },
            theme,
            move |s: &mut S, tx| action_binding.action(s, tx),
        )
        .tab_index(-1)
        .pin(None, Some(4.0), Some(4.0), None);
        let field = el()
            .key(field_key)
            .w_full()
            .min_w(0.0)
            .child(TextBox::style(input, theme).pr(34.0))
            .child(action);
        if self.mode != Mode::Tags {
            return field;
        }
        let tags = state.tags.iter().map(|tag| {
            let id = match tag {
                ChoiceValue::Option { id, .. } => format!("option-{id}"),
                ChoiceValue::Text(text) => format!("text-{text}"),
            };
            let tag = tag.clone();
            let remove = icon_button(
                format!("{}-tag-{id}-remove", self.key),
                &(self.remove_label)(&tag),
                &hobel_icons::X,
                theme,
                {
                    let key = self.key.to_owned();
                    let tag = tag.clone();
                    move |s: &mut S, tx| {
                        access(s).tags.retain(|item| item != &tag);
                        tx.focus(&key, true);
                    }
                },
            );
            row()
                .max_w(208.0)
                .center_y()
                .gap(4.0)
                .pl(8.0)
                .pr(2.0)
                .radius(4.0)
                .fill(theme.control())
                .outline(
                    1.0,
                    -1.0,
                    if theme.forced_colors() {
                        theme.stroke
                    } else {
                        theme.control()
                    },
                )
                .child(
                    text(tag.label())
                        .font(FluentTheme::BODY)
                        .color(theme.text())
                        .min_w(0.0)
                        .shrink()
                        .truncate(),
                )
                .child(remove)
        });
        col()
            .w_full()
            .gap(6.0)
            .children(
                (!state.tags.is_empty())
                    .then(|| row().w_full().gap(4.0).flex_wrap().children(tags)),
            )
            .child(field)
            .children((!self.tag_help.is_empty()).then(|| {
                text(self.tag_help)
                    .key(help_key)
                    .font(FluentTheme::CAPTION)
                    .color(theme.secondary_text())
                    .wrap()
            }))
    }
}

struct Binding<S> {
    key: String,
    mode: Mode,
    allow_text: bool,
    access: fn(&mut S) -> &mut EditableChoiceState,
    options: Rc<[ChoiceOption]>,
    submit: Option<Submit<S>>,
}

impl<S: 'static> Binding<S> {
    fn option_key(&self, id: &str) -> String {
        format!("{}-option-{id}", self.key)
    }

    fn filtered(&self, state: &EditableChoiceState) -> Vec<usize> {
        let query = if state
            .value
            .as_ref()
            .is_some_and(|value| value.label() == state.edit.text)
        {
            ""
        } else {
            &state.edit.text
        };
        rank_suggestions(&self.options, query)
            .into_iter()
            .filter(|i| {
                !state
                    .tags
                    .iter()
                    .any(|tag| tag.id() == Some(&self.options[*i].id))
            })
            .collect()
    }

    fn enabled(&self, filtered: &[usize]) -> Vec<&str> {
        filtered
            .iter()
            .map(|i| &self.options[*i])
            .filter(|item| !item.disabled)
            .map(|item| item.id.as_str())
            .collect()
    }

    fn edited(&self, s: &mut S, tx: &mut Tx) {
        let state = (self.access)(s);
        let show = self.mode != Mode::Suggest || !state.edit.text.trim().is_empty();
        state.suggestions.step(SuggestionEvent::Edit { show }, &[]);
        if show {
            let filtered = self.filtered(state);
            if let Some(i) = filtered.first() {
                tx.scroll_into_view(self.option_key(&self.options[*i].id));
            }
        }
    }

    fn focus(&self, s: &mut S, focused: bool, tx: &mut Tx) {
        if !focused {
            (self.access)(s).dismiss();
        } else if self.mode != Mode::Suggest {
            self.edited(s, tx);
            tx.select_all_text(&self.key);
        }
    }

    fn action(&self, s: &mut S, tx: &mut Tx) {
        let state = (self.access)(s);
        if state.edit.preedit().is_some() {
            return;
        }
        if self.mode == Mode::Suggest {
            let filtered = self.filtered(state);
            let enabled = self.enabled(&filtered);
            if let Some(id) = state.suggestions.active(&enabled) {
                self.choose(s, id, tx);
            } else {
                self.submit_draft(s, tx);
            }
        } else if state.suggestions.is_open() {
            state.dismiss();
        } else {
            self.edited(s, tx);
        }
        tx.focus(&self.key, true);
    }

    fn key(&self, s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let state = (self.access)(s);
        if self.mode == Mode::Tags
            && ev.key == Key::Backspace
            && ev.mods == Default::default()
            && state.edit.preedit().is_none()
            && state.edit.text.is_empty()
            && !state.tags.is_empty()
        {
            if !tx.key_repeat() {
                state.tags.pop();
            }
            return true;
        }
        if self.mode == Mode::Suggest
            && state.edit.text.is_empty()
            && !state.suggestions.is_open()
            && matches!(ev.key, Key::Up | Key::Down)
        {
            return false;
        }
        let Some(action) = SuggestionState::key_action(&state.edit, ev, 5) else {
            return false;
        };
        let filtered = self.filtered(state);
        let enabled = self.enabled(&filtered);
        let (handled, effects) = state.suggestions.step(
            SuggestionEvent::Key {
                action,
                repeat: tx.key_repeat(),
            },
            &enabled,
        );
        for effect in effects {
            match effect {
                SuggestionEffect::Reveal(id) => tx.scroll_into_view(self.option_key(id)),
                SuggestionEffect::Choose(id) => self.commit_option(s, id, tx),
                SuggestionEffect::SubmitDraft => self.submit_draft(s, tx),
                SuggestionEffect::Dismissed => (self.access)(s).restore(),
            }
        }
        handled
    }

    fn submit_draft(&self, s: &mut S, tx: &mut Tx) {
        let state = (self.access)(s);
        let query = state.edit.text.trim();
        if self.allow_text && !query.is_empty() {
            if let Some(value) = state
                .value
                .as_ref()
                .filter(|value| value.label() == query)
                .cloned()
            {
                self.commit(s, value, tx);
                return;
            }
            let folded = query.to_lowercase();
            let unavailable = self
                .options
                .iter()
                .any(|option| option.disabled && option.label.to_lowercase() == folded)
                || state
                    .tags
                    .iter()
                    .any(|tag| tag.label().to_lowercase() == folded);
            if !unavailable {
                let value = ChoiceValue::Text(query.to_owned());
                self.commit(s, value, tx);
            }
        }
    }

    fn choose(&self, s: &mut S, id: &str, tx: &mut Tx) {
        let state = (self.access)(s);
        if state.edit.preedit().is_some() {
            return;
        }
        let filtered = self.filtered(state);
        let enabled = self.enabled(&filtered);
        let (accepted, _) = state
            .suggestions
            .step(SuggestionEvent::Choose(id), &enabled);
        if accepted {
            self.commit_option(s, id, tx);
        }
    }

    fn commit_option(&self, s: &mut S, id: &str, tx: &mut Tx) {
        if let Some(option) = self.options.iter().find(|option| option.id == id) {
            self.commit(
                s,
                ChoiceValue::Option {
                    id: option.id.clone(),
                    label: option.label.clone(),
                },
                tx,
            );
        }
    }

    fn commit(&self, s: &mut S, value: ChoiceValue, tx: &mut Tx) {
        let state = (self.access)(s);
        if self.mode == Mode::Tags {
            state.tags.push(value.clone());
        } else {
            state.value = Some(value.clone());
        }
        state.dismiss();
        if let Some(submit) = &self.submit {
            submit(s, value, tx);
        }
    }

    fn popup(self: &Rc<Self>, popup: Popup<'_>) -> El {
        const ROW_HEIGHT: f32 = 36.0;
        let Popup {
            anchor,
            key,
            label,
            empty,
            active,
            filtered,
            theme,
        } = popup;
        let count = filtered.len();
        let height = count.clamp(1, 6) as f32 * ROW_HEIGHT + 8.0;
        let active = active.map(str::to_owned);
        let rows = if count == 0 {
            text(empty)
                .font(FluentTheme::BODY)
                .color(theme.secondary_text())
                .px(10.0)
                .h(ROW_HEIGHT)
                .align_y(Align::Center)
                .wrap()
                .live_region(hobel::LiveRegion::Polite)
        } else {
            let indices: Rc<[usize]> = filtered.into();
            let keys = indices.clone();
            let ids = self.clone();
            let binding = self.clone();
            col().w_full().growth(GrowthSpec::default()).virtual_rows(
                count,
                ROW_HEIGHT,
                move |_: &S, i| ids.option_key(&ids.options[keys[i]].id).into(),
                move |_: &S, i| {
                    binding.option(&binding.options[indices[i]], active.as_deref(), &theme)
                },
            )
        };
        Panel::surface(&theme)
            .dropdown(anchor, 4.0)
            .outline(1.0, -1.0, Panel::separator_color(&theme))
            .key(key)
            .role("listbox")
            .label(label)
            .h(height)
            .min_h(0.0)
            .no_window_drag()
            .preserve_focus_on_press(true)
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .shrink()
                    .min_h(0.0)
                    .padding(4.0)
                    .scroll(Default::default())
                    .child(rows),
            )
    }

    fn option(
        self: &Rc<Self>,
        option: &ChoiceOption,
        active: Option<&str>,
        theme: &FluentTheme,
    ) -> El {
        let selected = active == Some(option.id.as_str());
        let ink = if option.disabled {
            theme.disabled_text()
        } else if selected {
            theme.selected_text()
        } else {
            theme.text()
        };
        let mut item = row()
            .w_full()
            .h(36.0)
            .center_y()
            .gap(10.0)
            .px(10.0)
            .radius(4.0)
            .role("option")
            .label(&option.label)
            .description(&option.detail)
            .focus_selected(selected)
            .disabled(option.disabled)
            .preserve_focus_on_press(true)
            .child(
                text(&option.label)
                    .font(FluentTheme::BODY)
                    .color(ink)
                    .truncate(),
            )
            .children((!option.detail.is_empty()).then(|| {
                text(&option.detail)
                    .font(FluentTheme::CAPTION)
                    .color(if selected || option.disabled {
                        ink
                    } else {
                        theme.secondary_text()
                    })
                    .truncate()
            }));
        if selected {
            item = item.fill(theme.selected()).child(
                el().pin(Some(0.0), Some(9.0), None, None)
                    .size(3.0, 18.0)
                    .radius(1.5)
                    .fill(if theme.forced_colors() {
                        ink
                    } else {
                        theme.accent()
                    }),
            );
        }
        if !option.disabled {
            let id = option.id.clone();
            let hover = id.clone();
            let binding = self.clone();
            let access = self.access;
            item = item
                .cursor(Cursor::Pointer)
                .press_fill(if theme.forced_colors() {
                    theme.selected()
                } else {
                    theme.pressed
                })
                .on_hover(move |s: &mut S| {
                    access(s)
                        .suggestions
                        .step(SuggestionEvent::Highlight(&hover), &[&hover]);
                })
                .on_press_tx(move |s: &mut S, tx| binding.choose(s, &id, tx));
        }
        item
    }
}

struct Popup<'a> {
    anchor: &'a str,
    key: &'a str,
    label: &'a str,
    empty: &'a str,
    active: Option<&'a str>,
    filtered: Vec<usize>,
    theme: FluentTheme,
}

fn icon_button<S: 'static>(
    key: String,
    label: &str,
    glyph: &'static hobel::Icon,
    theme: &FluentTheme,
    press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let visual = el()
        .key(key)
        .size(24.0, 24.0)
        .center()
        .radius(4.0)
        .cursor(Cursor::Pointer)
        .hover(theme.hover())
        .press_fill(theme.pressed)
        .focus_ring(2.0, -1.0, theme.focus())
        .preserve_focus_on_press(true)
        .child(icon(glyph, 14.0).color(theme.text()).a11y_hidden());
    headless::Button::new(visual)
        .label(label)
        .on_press_tx(press)
        .build()
}
