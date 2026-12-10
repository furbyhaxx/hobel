//! Visible labels and validation around Hobel Kit editors.

use hobel::{Cursor, El, HasPopup, Tx, col, icon, row, text};
use hobel_kit::{FieldBinding, Kit, Popover, headless};

use crate::FluentTheme;

/// A wrapping control label, with an optional required marker.
pub struct Label {
    key: String,
    title: String,
    required: bool,
}

impl Label {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            required: false,
        }
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn build(self, theme: &FluentTheme) -> El {
        let label = text(self.title)
            .key(self.key)
            .font(FluentTheme::BODY)
            .color(theme.text())
            .wrap()
            .shrink()
            .min_w(0.0);
        let required = self.required.then(|| {
            text("*")
                .font(FluentTheme::BODY)
                .color(theme.text())
                .a11y_hidden()
        });
        row()
            .center_y()
            .min_w(0.0)
            .shrink()
            .gap(4.0)
            .child(label)
            .children(required)
    }
}

/// An inline message and its validation severity.
pub enum FieldValidation {
    Success(String),
    Warning(String),
    Error(String),
}

impl FieldValidation {
    fn words(&self) -> &str {
        match self {
            Self::Success(words) | Self::Warning(words) | Self::Error(words) => words,
        }
    }

    fn visual(&self, kit: &Kit) -> (&'static hobel::Icon, hobel::Color) {
        match self {
            Self::Success(_) => (&hobel_icons::CHECK_CIRCLE_2, kit.c.success.fg),
            Self::Warning(_) => (&hobel_icons::ALERT_TRIANGLE, kit.c.warning.fg),
            Self::Error(_) => (&hobel_icons::ALERT_CIRCLE, kit.c.danger.fg),
        }
    }
}

/// A visible label, editor, and optional supporting and validation text.
pub struct Field {
    key: String,
    label: String,
    help: Option<String>,
    validation: Option<FieldValidation>,
    required: bool,
}

impl Field {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            help: None,
            validation: None,
            required: false,
        }
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn helper(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn validation(mut self, validation: FieldValidation) -> Self {
        self.validation = Some(validation);
        self
    }

    /// Pass the supplied binding to the editor builder.
    pub fn build(
        self,
        theme: &FluentTheme,
        kit: &Kit,
        editor: impl FnOnce(&FieldBinding) -> El,
    ) -> El {
        self.build_with_label(theme, kit, |label| label.build(theme), editor)
    }

    /// Customize the row with an InfoLabel or another labelled control.
    pub fn build_with_label(
        self,
        theme: &FluentTheme,
        kit: &Kit,
        label: impl FnOnce(Label) -> El,
        editor: impl FnOnce(&FieldBinding) -> El,
    ) -> El {
        let invalid = matches!(self.validation, Some(FieldValidation::Error(_)));
        let support = [
            self.help.as_deref(),
            self.validation.as_ref().map(FieldValidation::words),
        ];
        let mut binding = FieldBinding::new(self.key, self.label.clone())
            .required(self.required)
            .invalid(invalid);
        if support.iter().any(Option::is_some) {
            binding =
                binding.description(support.into_iter().flatten().collect::<Vec<_>>().join(" "));
        }
        let label = label(Label::new(binding.label_key(), self.label).required(self.required));
        let helper = self.help.map(|words| {
            text(words)
                .font(FluentTheme::CAPTION)
                .color(theme.secondary_text())
                .w_full()
                .wrap()
        });
        let validation = self.validation.map(|validation| {
            let (glyph, color) = validation.visual(kit);
            let color = if theme.forced_colors() {
                theme.text()
            } else {
                color
            };
            row()
                .w_full()
                .gap(5.0)
                .items_start()
                .child(icon(glyph, 14.0).color(color).a11y_hidden())
                .child(
                    text(validation.words())
                        .font(FluentTheme::CAPTION)
                        .color(color)
                        .wrap()
                        .shrink()
                        .min_w(0.0),
                )
        });
        col()
            .w_full()
            .min_w(0.0)
            .gap(4.0)
            .child(label)
            .child(editor(&binding))
            .children((helper.is_some() || validation.is_some()).then(|| {
                col()
                    .key(binding.description_key())
                    .w_full()
                    .gap(3.0)
                    .children(helper)
                    .children(validation)
            }))
    }
}

/// A label with a separate button that opens supplemental content in an anchored popover.
pub struct InfoLabel {
    key: String,
    label: Label,
    name: String,
    details: El,
}

impl InfoLabel {
    /// Give the info button a contextual name, such as "About the workspace name".
    pub fn new(key: impl Into<String>, label: Label, name: impl Into<String>, details: El) -> Self {
        Self {
            key: key.into(),
            label,
            name: name.into(),
            details,
        }
    }

    /// Appends the open popover to the window's overlay layer.
    pub fn build<S: 'static>(
        self,
        theme: &FluentTheme,
        kit: &Kit,
        layer: &mut Vec<El>,
        open: bool,
        set_open: impl Fn(&mut S, bool, &mut Tx) + Clone + 'static,
    ) -> El {
        let close = set_open.clone();
        let button = headless::Button::new(
            row()
                .key(format!("{}-button", self.key))
                .size(24.0, 24.0)
                .center()
                .radius(4.0)
                .cursor(Cursor::Pointer)
                .hover_fill(theme.hover())
                .press_fill(theme.pressed)
                .focus_ring(2.0, -1.0, theme.focus())
                .has_popup(HasPopup::Dialog)
                .child(
                    icon(&hobel_icons::INFO, 16.0)
                        .color(theme.secondary_text())
                        .a11y_hidden(),
                ),
        )
        .label(self.name.clone())
        .on_press_tx(move |s, tx| set_open(s, !open, tx))
        .build();
        let trigger = Popover::new(self.key)
            .label(self.name)
            .trigger(button)
            .open(open)
            .child(self.details)
            .on_close_tx(move |s, tx| close(s, false, tx))
            .build(kit, layer);
        row()
            .center_y()
            .gap(4.0)
            .child(self.label.build(theme))
            .child(trigger)
    }
}
