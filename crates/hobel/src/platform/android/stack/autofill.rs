//! Autofill reads and edits are restricted to the top in-activity page.

use zeroize::Zeroizing;

use super::PageStack;
use super::super::autofill::{Event, State, Submission};

impl PageStack {
    pub(super) fn take_autofill_submission(&mut self) -> Option<(usize, Submission)> {
        let page = *self.visible_stack.last()?;
        self.top_core(|core, _| core.take_android_autofill_submission())?
            .map(|submission| (page, submission))
    }

    pub(in crate::platform::android) fn sync_autofill(&mut self, state: &mut State, events: &mut Vec<Event>) {
        if let Some(&page) = self.visible_stack.last()
            && self.top_core(|core, _| state.sync(page, core, events)).is_some()
        {
            return;
        }
        state.clear(events);
    }

    pub(in crate::platform::android) fn apply_autofill(
        &mut self,
        state: &State,
        values: Vec<(i32, Zeroizing<String>)>,
    ) -> bool {
        let Some(&page) = self.visible_stack.last() else { return false };
        let fills = values.into_iter().filter_map(|(id, value)| Some((state.target(page, id)?, value)));
        self.top_core(|core, app| core.apply_android_autofill(app, fills)).unwrap_or(false)
    }
}
