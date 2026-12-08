use std::sync::{Arc, Mutex};

use super::PageStack;
use crate::platform::android::{host::ViewBridge, picker::PickAnswer};

impl PageStack {
    pub(in crate::platform::android) fn deliver_file_pick(&mut self, id: u64, answer: PickAnswer, bridge: &Arc<Mutex<Option<ViewBridge>>>) {
        let target = self
            .pending_pick_owner
            .filter(|&(req_id, _)| req_id == id)
            .map(|(_, slot)| slot)
            .or_else(|| self.visible_stack.last().copied());
        if self.pending_pick_owner.is_some_and(|(req_id, _)| req_id == id) {
            self.pending_pick_owner = None;
        }
        if let Some(slot) = target
            && let Some(Some(page)) = self.slots.get_mut(slot)
        {
            page.deliver_file_pick(id, answer, bridge);
        }
    }
}
