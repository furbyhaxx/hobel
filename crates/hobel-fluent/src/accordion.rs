//! Fluent expanders styled as settings rows and grouped accordion panels.

use std::rc::Rc;

use hobel::{Anim, Cursor, El, Icon, Tx, col, icon};
use hobel_kit::headless::Disclosure;

use crate::{AccordionState, Divider, FluentTheme, FluentTransition, Panel, SettingsRow};

/// A setting with an always-visible heading and optional content immediately below it.
pub struct Expander<'a> {
    key: String,
    row: SettingsRow<'a>,
    label: &'a str,
    disabled: bool,
    heading_level: Option<u32>,
    grouped: bool,
}

impl<'a> Expander<'a> {
    pub fn new(key: impl Into<String>, title: &'a str) -> Self {
        Self {
            key: key.into(),
            row: SettingsRow::plain(title, ""),
            label: title,
            disabled: false,
            heading_level: None,
            grouped: false,
        }
    }

    /// Use the same title, description and icon layout as other settings rows.
    pub fn description(mut self, description: &'a str) -> Self {
        self.row = self.row.description(description);
        self
    }

    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.row = self.row.icon(icon);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn heading_level(mut self, level: u32) -> Self {
        self.heading_level = Some(level);
        self
    }

    /// The content is built only while expanded. Keep the open state in the owning app.
    pub fn build<S: 'static>(
        self,
        open: bool,
        theme: &FluentTheme,
        content: impl FnOnce() -> El,
        toggle: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let glyph = if open {
            &hobel_icons::CHEVRON_UP
        } else {
            &hobel_icons::CHEVRON_DOWN
        };
        let mut trigger = self.row.unavailable(self.disabled).content(
            theme,
            icon(glyph, 14.0)
                .color(if self.disabled {
                    theme.disabled_text()
                } else {
                    theme.text()
                })
                .group_color(theme.button_active_text)
                .a11y_hidden(),
        );
        if self.grouped && theme.forced_colors() {
            trigger = trigger.outline(0.0, 0.0, hobel::Color::TRANSPARENT);
        }
        if !self.disabled {
            trigger = trigger
                .cursor(Cursor::Pointer)
                .hover_group_pointer()
                .hover_fill(theme.hover())
                .press_fill(theme.pressed)
                .focus_ring(2.0, -2.0, theme.focus());
            if theme.forced_colors() {
                trigger = trigger
                    .hover_motion(Anim::INSTANT, Anim::INSTANT)
                    .press_motion(Anim::INSTANT, Anim::INSTANT);
            }
        }
        let (trigger, body) = Disclosure::new(&self.key, open)
            .label(self.label)
            .disabled(self.disabled)
            .trigger(trigger)
            .content_with(content)
            .on_toggle_tx(toggle)
            .build_parts();
        let body = body.map(|body| body.transition(theme.transition(FluentTransition::Disclosure)));
        let heading = match self.heading_level {
            Some(level) => col().w_full().role("heading").level(level).child(trigger),
            None => trigger,
        };
        col().key(self.key).w_full().child(heading).children(body)
    }
}

/// One accordion section. The body is only evaluated for open sections.
pub struct AccordionItem<'a> {
    id: &'a str,
    header: Expander<'a>,
    body: Box<dyn FnOnce() -> El + 'a>,
}

impl<'a> AccordionItem<'a> {
    pub fn new(id: &'a str, title: &'a str, body: impl FnOnce() -> El + 'a) -> Self {
        Self {
            id,
            header: Expander::new(id, title),
            body: Box::new(body),
        }
    }

    pub fn description(mut self, description: &'a str) -> Self {
        self.header = self.header.description(description);
        self
    }

    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.header = self.header.icon(icon);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.header = self.header.disabled(disabled);
        self
    }
}

/// Sections bound to a Kit single-open or multi-open expansion model.
pub struct Accordion<'a> {
    key: String,
    label: String,
    items: Vec<AccordionItem<'a>>,
    heading_level: u32,
}

impl<'a> Accordion<'a> {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            items: Vec::new(),
            heading_level: 3,
        }
    }

    pub fn item(mut self, item: AccordionItem<'a>) -> Self {
        self.items.push(item);
        self
    }

    pub fn heading_level(mut self, level: u32) -> Self {
        self.heading_level = level;
        self
    }

    pub fn build<S: 'static>(
        self,
        state: &AccordionState,
        theme: &FluentTheme,
        access: impl for<'s> Fn(&'s mut S) -> &'s mut AccordionState + 'static,
    ) -> El {
        let access = Rc::new(access);
        let mut root = Panel::surface(theme)
            .key(&self.key)
            .w_full()
            .role("group")
            .label(self.label);
        if theme.forced_colors() {
            root = root.padding(1.0);
        }
        for (index, item) in self.items.into_iter().enumerate() {
            if index > 0 {
                root = root.child(Divider::horizontal().decorative().build(theme));
            }
            let id = item.id;
            let open = state.is_open(id);
            let access = Rc::clone(&access);
            let mut header = item.header.heading_level(self.heading_level);
            header.key = format!("{}-{id}", self.key);
            header.grouped = true;
            let body = item.body;
            let item = header.build(
                open,
                theme,
                || col().w_full().px(18.0).py(12.0).child(body()),
                {
                    let id = id.to_owned();
                    move |s, _| {
                        access(s).toggle(&id);
                    }
                },
            );
            root = root.child(item);
        }
        root
    }
}
