//! A group of named avatars with an anchored overflow menu.

use std::rc::Rc;

use hobel::{Cursor, Cx, El, Tx, row, text};
use hobel_kit::{Kit, Menu, MenuItem, headless};

use crate::{Avatar, FluentTheme};

/// A row of people or teams. The overflow trigger counts as one avatar slot.
pub struct AvatarGroup<'a> {
    key: String,
    label: String,
    more_label: String,
    size: f32,
    limit: usize,
    open: bool,
    items: Vec<(&'a str, Avatar<'a>)>,
}

impl<'a> AvatarGroup<'a> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        more_label: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            more_label: more_label.into(),
            size: 36.0,
            limit: 5,
            open: false,
            items: Vec::new(),
        }
    }

    pub fn size(mut self, diameter: f32) -> Self {
        if diameter.is_finite() && diameter > 0.0 {
            self.size = diameter;
        }
        self
    }

    pub fn max_visible(mut self, slots: usize) -> Self {
        self.limit = slots.max(1);
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn item(mut self, id: &'a str, avatar: Avatar<'a>) -> Self {
        self.items.push((id, avatar));
        self
    }

    /// Supply the current open state and callbacks for closing and selecting a person.
    /// The owning app can use the selected ID to display details elsewhere.
    pub fn build<S: 'static>(
        self,
        cx: &Cx<S>,
        theme: &FluentTheme,
        kit: &Kit,
        layer: &mut Vec<El>,
        set_open: impl Fn(&mut S, bool, &mut Tx) + 'static,
        select: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> El {
        let open = self.open;
        let width = cx
            .layout_size(&self.key)
            .map_or_else(|| cx.window_size().0, |size| size[0]);
        let gap = 6.0;
        let fitted = ((width + gap) / (self.size + gap)).floor().max(1.0) as usize;
        let total = self.items.len();
        let slots = self.limit.min(fitted);
        let mut count = if open || total > slots {
            total.min(slots).saturating_sub(1)
        } else {
            total
        };
        let more_width = self.size.max(40.0);
        if total > count && count > 0 && count as f32 * (self.size + gap) + more_width > width {
            count -= 1;
        }
        let mut root = row()
            .key(&self.key)
            .w_full()
            .min_w(0.0)
            .gap(gap)
            .items_center()
            .role("group")
            .label(self.label);
        let mut people = self.items.into_iter();
        for (id, avatar) in people.by_ref().take(count) {
            root = root.child(
                avatar
                    .size(self.size)
                    .build(theme, kit)
                    .key(format!("{}-{id}", self.key)),
            );
        }
        let remaining = total - count;
        if remaining == 0 {
            return root;
        }
        let set_open = Rc::new(set_open);
        let more_key = format!("{}-more", self.key);
        let popup_key = format!("{}-people", self.key);
        let mut menu = Menu::new(&popup_key)
            .label(&self.more_label)
            .open(open)
            .on_close_tx({
                let set_open = Rc::clone(&set_open);
                let key = more_key.clone();
                move |s, tx| {
                    set_open(s, false, tx);
                    tx.return_focus(key.clone(), tx.by_keys());
                }
            });
        if open {
            let select = Rc::new(select);
            for (id, person) in people {
                let select = Rc::clone(&select);
                let set_open = Rc::clone(&set_open);
                let key = more_key.clone();
                let id = id.to_owned();
                menu = menu.item(MenuItem::new(person.name).key(id.clone()).on_select_tx(
                    move |s, tx| {
                        set_open(s, false, tx);
                        tx.return_focus(key.clone(), tx.by_keys());
                        select(s, &id, tx);
                    },
                ));
            }
        }
        let popup_surface = menu.surface_key();
        menu.mount_at(&more_key, kit, layer);
        let caption = if remaining > 99 {
            "99+".to_owned()
        } else {
            format!("+{remaining}")
        };
        let mut trigger = row()
            .key(&more_key)
            .size(more_width.min(width.max(1.0)), self.size)
            .center()
            .radius(self.size / 2.0)
            .fill(theme.control())
            .outline(1.0, -1.0, theme.stroke)
            .cursor(Cursor::Pointer)
            .hover_group_pointer()
            .hover_fill(theme.hover())
            .press_fill(theme.pressed)
            .focus_ring(2.0, -2.0, theme.focus())
            .child(
                text(caption)
                    .font(FluentTheme::CAPTION)
                    .color(theme.text())
                    .group_color(theme.button_active_text)
                    .a11y_hidden(),
            )
            .has_popup(hobel::HasPopup::Menu)
            .expanded(open);
        if open {
            trigger = trigger.controls(popup_surface.clone());
        }
        root.child(
            headless::Button::new(trigger)
                .label(format!("{} ({remaining})", self.more_label))
                .on_press_tx(move |s, tx| {
                    set_open(s, !open, tx);
                    if !open {
                        tx.focus(popup_surface.clone(), tx.by_keys());
                    }
                })
                .build(),
        )
    }
}
