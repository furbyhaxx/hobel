//! Maps Hobel actions to Android's positive, negative and neutral alert buttons.

use super::{MessageButton, MessageResult, resolve_cancel_button_index, resolve_default_button_index};

#[derive(Debug, PartialEq, Eq)]
struct ButtonPlan {
    slots: [Option<usize>; 3],
    default: Option<usize>,
    cancel: Option<usize>,
    count: usize,
}

impl ButtonPlan {
    fn new(buttons: &[MessageButton]) -> Self {
        let cancel = resolve_cancel_button_index(buttons);
        let default = resolve_default_button_index(buttons);
        let positive = default.filter(|index| Some(*index) != cancel);
        let mut extra = (0..buttons.len())
            .filter(|index| Some(*index) != positive && Some(*index) != cancel);
        let neutral = extra.next();
        let negative = cancel.or_else(|| extra.next());
        let positive = positive.or_else(|| extra.next());
        Self { slots: [positive, negative, neutral], default, cancel, count: buttons.len() }
    }

    fn result(&self, response: Option<i32>) -> MessageResult {
        match response {
            Some(-1) => self.cancel.map_or(MessageResult::Dismissed, MessageResult::Clicked),
            Some(index) => usize::try_from(index).ok().filter(|&index| index < self.count)
                .map_or(MessageResult::Unsupported, MessageResult::Clicked),
            None => MessageResult::Unsupported,
        }
    }
}

#[cfg(target_os = "android")]
pub(crate) struct Request<'a> {
    pub(crate) title: &'a str,
    pub(crate) body: &'a str,
    pub(crate) caution: bool,
    pub(crate) buttons: &'a [MessageButton],
    pub(crate) slots: [i32; 3],
    pub(crate) default: i32,
}

#[cfg(target_os = "android")]
pub(super) fn show(mut dialog: super::MessageDialog, callback: impl FnOnce(MessageResult) + 'static) {
    if dialog.buttons.is_empty() {
        dialog.buttons.push(MessageButton::default_action("OK"));
    }
    if i32::try_from(dialog.buttons.len()).is_err() {
        callback(MessageResult::Unsupported);
        return;
    }
    let plan = ButtonPlan::new(&dialog.buttons);
    let index = |index: Option<usize>| index.map_or(-1, |index| index as i32);
    let body = super::combined_body(dialog.message_text(), dialog.detail_text());
    let request = Request {
        title: dialog.title_text(),
        body: &body,
        caution: dialog.message_kind() != super::MessageKind::Info,
        buttons: &dialog.buttons,
        slots: plan.slots.map(index),
        default: index(plan.default),
    };
    crate::platform::android::post_message_dialog(request, move |result| callback(plan.result(result)));
}

#[cfg(test)]
#[path = "android_tests.rs"]
mod tests;
