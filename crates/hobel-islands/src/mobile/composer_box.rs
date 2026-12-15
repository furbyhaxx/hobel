use super::{Handler, button};
use crate::IslandsTheme;
use hobel::{Cx, El, TextEdit, Tx, auto_grow, col, icon, row, text, text_input};
use hobel_icons::{PAPERCLIP, SEND, SQUARE};
use std::rc::Rc;

/// Actions for the owner of the composer draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposerAction {
    /// Add an attachment.
    Attach,
    /// Pick a mode.
    Mode,
    /// Pick a model.
    Model,
    /// Send the current draft.
    Send,
    /// Stop the operation in progress.
    Stop,
}

/// A one-to-six-line editor with a separate row of thumb targets.
pub struct MobileComposerBox<'a, S> {
    key: String,
    draft: &'a TextEdit,
    access: Box<dyn Fn(&mut S) -> &mut TextEdit>,
    handle: Rc<Handler<S, ComposerAction>>,
    mode: String,
    model: String,
    running: bool,
    above_dock: bool,
}

impl<'a, S: 'static> MobileComposerBox<'a, S> {
    /// Binds to a draft in the owner state.
    pub fn new(
        key: impl Into<String>,
        draft: &'a TextEdit,
        access: impl Fn(&mut S) -> &mut TextEdit + 'static,
        handle: impl Fn(&mut S, ComposerAction, &mut Tx) + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            draft,
            access: Box::new(access),
            handle: Rc::new(handle),
            mode: "Mode".into(),
            model: "Model".into(),
            running: false,
            above_dock: false,
        }
    }
    /// Sets the two picker labels.
    pub fn choices(mut self, mode: impl Into<String>, model: impl Into<String>) -> Self {
        self.mode = mode.into();
        self.model = model.into();
        self
    }
    /// Replaces Send with Stop while work is running.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }
    /// Let a visible tool dock reserve the home indicator while the keyboard is closed.
    pub fn above_tool_dock(mut self, above: bool) -> Self {
        self.above_dock = above;
        self
    }

    /// Builds the editor and reserves the larger of the keyboard and safe-area insets.
    pub fn build(self, theme: &IslandsTheme, cx: &Cx<S>) -> El {
        use ComposerAction::*;
        let theme = theme.with_context(cx);
        let t = theme.tokens();
        let k = super::mobile_kit(&theme);
        let key = self.key;
        let input = text_input(self.draft, k.ty.body)
            .key(format!("{key}-input"))
            .w_full()
            .min_h(44.0)
            .label("Message")
            .placeholder("Message", t.text_muted)
            .color(t.text_primary)
            .caret(t.text_primary, k.selection())
            .wrap_anywhere()
            .enter_inserts_newline()
            .on_edit(self.access);
        let editor = col()
            .w_full()
            .min_h(44.0)
            .px(8.0)
            .py(2.0)
            .center_y()
            .focus_within_underline(2.0, t.border_focus)
            .child(auto_grow(input, 1, 6));
        let action = |suffix: &str, name: &str, child, event| {
            let handle = self.handle.clone();
            button(&k, format!("{key}-{suffix}"), name, child)
                .on_press_tx(move |s, tx| handle(s, event, tx))
        };
        let pill = |suffix: &str, label: String, event| {
            let name = format!("Choose {suffix}: {label}");
            let caption = text(label)
                .font(k.ty.small_medium)
                .color(t.text_secondary)
                .truncate()
                .min_w(0.0)
                .shrink()
                .px(10.0)
                .py(5.0)
                .radius(18.0)
                .fill(t.layer_2);
            action(suffix, &name, caption, event).shrink()
        };
        let primary = if self.running {
            action("stop", "Stop", icon(&SQUARE, 20.0).color(t.danger), Stop)
        } else {
            action("send", "Send", icon(&SEND, 20.0).color(t.on_button), Send).fill(t.button_fill)
        };
        let controls = row()
            .key(format!("{key}-controls"))
            .w_full()
            .gap(4.0)
            .center_y()
            .child(action(
                "attach",
                "Attach",
                icon(&PAPERCLIP, 20.0).color(t.text_primary),
                Attach,
            ))
            .child(pill("mode", self.mode, Mode))
            .child(pill("model", self.model, Model))
            .child(hobel::el().grow(1.0))
            .child(primary);
        let ime = cx.keyboard_inset();
        let inset = if self.above_dock && ime == 0.0 {
            0.0
        } else {
            ime.max(cx.safe_area()[2])
        };
        col()
            .key(key)
            .w_full()
            .fill(t.layer_1)
            .px(4.0)
            .pb(4.0 + inset)
            .child(editor)
            .child(controls)
    }
}
