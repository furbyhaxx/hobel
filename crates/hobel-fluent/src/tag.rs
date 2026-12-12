//! Informational, selectable and removable Fluent tags.

use std::rc::Rc;

use hobel::{El, Key, LiveRegion, Tx, el, icon, row, text};
use hobel_kit::headless;

use crate::{Button, ButtonAppearance, FluentTheme};

type TagAction<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

enum TagBehavior<S> {
    Label,
    Select {
        selected: bool,
        action: TagAction<S>,
    },
    Remove {
        name: String,
        announcement: Option<String>,
        action: TagAction<S>,
    },
}

/// A tag with stable identity and caller-owned behavior.
pub struct Tag<S> {
    key: String,
    label: String,
    disabled: bool,
    behavior: TagBehavior<S>,
}

impl<S: 'static> Tag<S> {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled: false,
            behavior: TagBehavior::Label,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn selectable(
        mut self,
        selected: bool,
        action: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.behavior = TagBehavior::Select {
            selected,
            action: Rc::new(action),
        };
        self
    }

    pub fn dismissible(
        mut self,
        name: impl Into<String>,
        announcement: Option<String>,
        action: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.behavior = TagBehavior::Remove {
            name: name.into(),
            announcement,
            action: Rc::new(action),
        };
        self
    }

    fn focus_key(&self) -> Option<String> {
        if self.disabled {
            return None;
        }
        match self.behavior {
            TagBehavior::Label => None,
            TagBehavior::Select { .. } => Some(self.key.clone()),
            TagBehavior::Remove { .. } => Some(format!("{}-remove", self.key)),
        }
    }

    pub fn build(self, theme: &FluentTheme) -> El {
        self.build_with_fallback(theme, None)
    }

    fn build_with_fallback(self, theme: &FluentTheme, fallback: Option<String>) -> El {
        let content = text(&self.label)
            .font(theme.scaled_text(theme.body_style()))
            .color(theme.text())
            .min_w(0.0)
            .shrink()
            .truncate()
            .help_when_truncated(&self.label);
        let chip = row()
            .key(&self.key)
            .max_w(208.0)
            .center_y()
            .gap(4.0)
            .pl(8.0)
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
            );
        match self.behavior {
            TagBehavior::Label => chip.pr(8.0).min_h(theme.scaled_height(24.0)).child(content),
            TagBehavior::Select { selected, action } => Button::new(self.key, self.label)
                .disabled(self.disabled)
                .appearance(if selected {
                    ButtonAppearance::Primary
                } else {
                    ButtonAppearance::Secondary
                })
                .build(theme, move |s, tx| action(s, tx))
                .checked(selected),
            TagBehavior::Remove {
                name,
                announcement,
                action,
            } => {
                let key = format!("{}-remove", self.key);
                let focus_key = key.clone();
                let disabled = self.disabled;
                let remove = Rc::new(move |s: &mut S, tx: &mut Tx| {
                    let focused = tx.focused() == Some(focus_key.as_str());
                    action(s, tx);
                    if focused && let Some(fallback) = &fallback {
                        tx.return_focus(fallback.clone(), tx.focus_visible());
                    }
                    if let Some(announcement) = &announcement {
                        tx.announce(announcement, LiveRegion::Polite);
                    }
                });
                let keyboard_remove = Rc::clone(&remove);
                let visual = el()
                    .key(key)
                    .size(24.0, 24.0)
                    .center()
                    .radius(4.0)
                    .cursor(hobel::Cursor::Pointer)
                    .hover(theme.hover())
                    .press_fill(theme.pressed)
                    .focus_ring(2.0, -1.0, theme.focus())
                    .child(
                        icon(&hobel_icons::X, 14.0)
                            .color(theme.text())
                            .a11y_hidden(),
                    );
                let button = headless::Button::new(visual)
                    .label(name)
                    .disabled(disabled)
                    .on_press_tx(move |s, tx| remove(s, tx))
                    .build()
                    .on_key(move |s: &mut S, event, tx| {
                        if !disabled
                            && matches!(event.key, Key::Delete | Key::Backspace)
                            && event.mods == Default::default()
                        {
                            if !tx.key_repeat() {
                                keyboard_remove(s, tx);
                            }
                            true
                        } else {
                            false
                        }
                    });
                chip.pr(2.0).child(content).child(button)
            }
        }
    }
}

/// A named group that wraps tags and keeps dismissal focus in reading order.
pub struct TagGroup {
    key: String,
    label: String,
    fallback: Option<String>,
}

impl TagGroup {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            fallback: None,
        }
    }

    pub fn focus_fallback(mut self, key: impl Into<String>) -> Self {
        self.fallback = Some(key.into());
        self
    }

    pub fn build<S: 'static>(self, tags: Vec<Tag<S>>, theme: &FluentTheme) -> El {
        let keys: Vec<_> = tags.iter().map(Tag::focus_key).collect();
        row()
            .key(self.key)
            .role("group")
            .label(self.label)
            .w_full()
            .gap(4.0)
            .flex_wrap()
            .children(tags.into_iter().enumerate().map(|(index, tag)| {
                let fallback = keys[index + 1..]
                    .iter()
                    .chain(keys[..index].iter().rev())
                    .find_map(Clone::clone)
                    .or_else(|| self.fallback.clone());
                tag.build_with_fallback(theme, fallback)
            }))
    }
}
