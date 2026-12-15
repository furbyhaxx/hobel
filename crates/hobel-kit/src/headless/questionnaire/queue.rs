//! Priority arbitration for a single dock slot, without moving any draft on preemption.

use std::collections::{BTreeMap, btree_map};
use std::fmt;

use hobel::machine::Effects;

use super::model::QuestionnaireState;

/// Automatic promotion order; items in the same tier are shown oldest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DockPriority {
    /// A permission prompt, promoted before any questionnaire.
    Permission,
    /// A questionnaire blocking further work.
    BlockingQuestionnaire,
    /// A questionnaire that does not block work.
    AsyncQuestionnaire,
}

/// One queued request. The host owns any permission prompt content, keyed by the same ID.
pub enum DockItem {
    /// A permission prompt that cannot be parked.
    Permission,
    /// A blocking questionnaire and its retained draft.
    BlockingQuestionnaire(Box<QuestionnaireState>),
    /// A non-blocking questionnaire and its retained draft.
    AsyncQuestionnaire(Box<QuestionnaireState>),
}

impl DockItem {
    /// This request's automatic promotion tier.
    pub const fn priority(&self) -> DockPriority {
        match self {
            Self::Permission => DockPriority::Permission,
            Self::BlockingQuestionnaire(_) => DockPriority::BlockingQuestionnaire,
            Self::AsyncQuestionnaire(_) => DockPriority::AsyncQuestionnaire,
        }
    }

    fn questionnaire(&self) -> Option<&QuestionnaireState> {
        match self {
            Self::Permission => None,
            Self::BlockingQuestionnaire(state) | Self::AsyncQuestionnaire(state) => Some(state),
        }
    }

    fn questionnaire_mut(&mut self) -> Option<&mut QuestionnaireState> {
        match self {
            Self::Permission => None,
            Self::BlockingQuestionnaire(state) | Self::AsyncQuestionnaire(state) => Some(state),
        }
    }
}

/// The slot visible to a dock skin. [`DockQueueState::active_slot`] borrows its ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveSlotState<Id> {
    /// Nothing is active or waiting.
    Empty,
    /// The request occupying the slot.
    Showing(Id),
    /// Questionnaires are waiting, but the user has collapsed the slot to a waiting banner.
    AllParked,
}

/// Events accepted by the dock queue.
pub enum DockQueueEvent<Id> {
    /// Insert a new request in its priority tier.
    Enqueue {
        /// Unique identifier used for the life of the request.
        id: Id,
        /// The request and, for questionnaires, its draft.
        item: DockItem,
    },
    /// Remove a resolved or cancelled request, discarding its draft.
    Remove(Id),
    /// Park the current questionnaire, if any.
    ParkActive,
    /// Explicitly show a waiting request by ID.
    Reopen(Id),
    /// Show the highest-priority, oldest waiting request.
    OpenNextWaiting,
}

/// Owner effects emitted when the visible dock slot changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DockQueueEffect<Id> {
    /// Show this request and restore its focus and scroll state.
    Show(Id),
    /// Show the compact waiting banner.
    ShowWaitingBanner,
    /// Clear the dock slot.
    Clear,
}

/// A dock queue event that could not be applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockQueueError {
    /// Inserting a request would overwrite an unresolved entry with the same identifier.
    DuplicateId,
}

impl fmt::Display for DockQueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateId => f.write_str("a dock request already has that ID"),
        }
    }
}

impl std::error::Error for DockQueueError {}

struct Pending {
    order: u64,
    item: DockItem,
}

impl Pending {
    fn rank(&self) -> (DockPriority, u64) {
        (self.item.priority(), self.order)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Promotion {
    Automatic,
    Parked,
}

#[derive(PartialEq, Eq)]
enum Slot<Id> {
    Empty,
    ShowingQuestionnaire(Id),
    ShowingPermission { id: Id, after: Promotion },
    AllParked,
}

/// A single-slot dock queue with stable priority ordering and retained questionnaire drafts.
///
/// Higher-priority arrivals can preempt the visible request. An explicit switch can override
/// questionnaire ordering, but never interrupts a permission prompt. Parking suppresses
/// automatic questionnaire promotion until a user reopens the dock, even across permissions.
pub struct DockQueueState<Id> {
    slot: Slot<Id>,
    pending: BTreeMap<Id, Pending>,
    next_order: u64,
}

impl<Id> Default for DockQueueState<Id> {
    fn default() -> Self {
        Self { slot: Slot::Empty, pending: BTreeMap::new(), next_order: 0 }
    }
}

impl<Id: Ord + Clone> DockQueueState<Id> {
    /// The current slot, borrowing the visible request's ID when present.
    pub fn active_slot(&self) -> ActiveSlotState<&Id> {
        match &self.slot {
            Slot::Empty => ActiveSlotState::Empty,
            Slot::ShowingQuestionnaire(id) | Slot::ShowingPermission { id, .. } => ActiveSlotState::Showing(id),
            Slot::AllParked => ActiveSlotState::AllParked,
        }
    }

    /// How many requests are waiting, excluding the one currently showing.
    pub fn waiting_count(&self) -> usize {
        self.pending.len() - usize::from(self.active_id().is_some())
    }

    /// Waiting requests in priority and insertion order, excluding the one currently showing.
    pub fn waiting_items(&self) -> impl ExactSizeIterator<Item = (&Id, &DockItem)> {
        let active = self.active_id();
        let mut items: Vec<_> = self.pending.iter().filter(|(id, _)| Some(*id) != active).collect();
        items.sort_unstable_by_key(|(_, entry)| entry.rank());
        items.into_iter().map(|(id, entry)| (id, &entry.item))
    }

    /// A questionnaire's draft, including when it is waiting or preempted.
    pub fn questionnaire(&self, id: &Id) -> Option<&QuestionnaireState> {
        self.pending.get(id)?.item.questionnaire()
    }

    /// A questionnaire's editable draft, including when it is waiting or preempted.
    pub fn questionnaire_mut(&mut self, id: &Id) -> Option<&mut QuestionnaireState> {
        self.pending.get_mut(id)?.item.questionnaire_mut()
    }

    /// The editable draft currently showing, without looking up or cloning its request ID.
    pub fn active_questionnaire_mut(&mut self) -> Option<&mut QuestionnaireState> {
        let Slot::ShowingQuestionnaire(id) = &self.slot else { return None };
        self.pending.get_mut(id)?.item.questionnaire_mut()
    }

    /// Insert a request and preempt the slot if this entry outranks the visible request.
    pub fn enqueue(&mut self, id: Id, item: DockItem) -> Result<Effects<DockQueueEffect<Id>>, DockQueueError> {
        self.step(DockQueueEvent::Enqueue { id, item })
    }

    /// Park the visible questionnaire, leaving the other requests waiting.
    pub fn park_active(&mut self) -> Effects<DockQueueEffect<Id>> {
        if matches!(self.slot, Slot::ShowingQuestionnaire(_)) {
            self.set_slot(Slot::AllParked)
        } else {
            Effects::none()
        }
    }

    /// Reopen a specific waiting request, unless a permission is already showing.
    pub fn reopen(&mut self, id: Id) -> Effects<DockQueueEffect<Id>> {
        if matches!(self.slot, Slot::ShowingPermission { .. }) {
            return Effects::none();
        }
        let Some(entry) = self.pending.get(&id) else { return Effects::none() };
        self.set_slot(Self::show(id, entry.item.priority(), Promotion::Automatic))
    }

    /// Reopen the highest-priority waiting request, unless a permission is already showing.
    pub fn open_next_waiting(&mut self) -> Effects<DockQueueEffect<Id>> {
        if matches!(self.slot, Slot::ShowingPermission { .. }) {
            return Effects::none();
        }
        let Some((id, entry)) = self.next(self.active_id()) else { return Effects::none() };
        self.set_slot(Self::show(id.clone(), entry.item.priority(), Promotion::Automatic))
    }

    /// Update the slot and return its presentation effects. Duplicate insertion changes nothing.
    pub fn step(&mut self, event: DockQueueEvent<Id>) -> Result<Effects<DockQueueEffect<Id>>, DockQueueError> {
        Ok(match event {
            DockQueueEvent::Enqueue { id, item } => return self.insert(id, item),
            DockQueueEvent::Remove(id) => self.remove(&id),
            DockQueueEvent::ParkActive => self.park_active(),
            DockQueueEvent::Reopen(id) => self.reopen(id),
            DockQueueEvent::OpenNextWaiting => self.open_next_waiting(),
        })
    }

    fn active_id(&self) -> Option<&Id> {
        match &self.slot {
            Slot::ShowingQuestionnaire(id) | Slot::ShowingPermission { id, .. } => Some(id),
            Slot::Empty | Slot::AllParked => None,
        }
    }

    fn insert(&mut self, id: Id, item: DockItem) -> Result<Effects<DockQueueEffect<Id>>, DockQueueError> {
        let priority = item.priority();
        let promotion = match &self.slot {
            Slot::Empty => Some(Promotion::Automatic),
            Slot::AllParked if priority == DockPriority::Permission => Some(Promotion::Parked),
            Slot::ShowingQuestionnaire(active) if priority < self.pending[active].item.priority() => {
                Some(Promotion::Automatic)
            }
            _ => None,
        };
        let entry = match self.pending.entry(id) {
            btree_map::Entry::Vacant(entry) => entry,
            btree_map::Entry::Occupied(_) => return Err(DockQueueError::DuplicateId),
        };
        entry.insert(Pending { order: self.next_order, item });
        self.next_order += 1;
        Ok(promotion.map_or_else(Effects::none, |promotion| self.set_slot(self.promote(promotion))))
    }

    fn remove(&mut self, id: &Id) -> Effects<DockQueueEffect<Id>> {
        self.pending.remove(id);
        let next = match &self.slot {
            Slot::ShowingPermission { id: active, after } if active == id => self.promote(*after),
            Slot::ShowingQuestionnaire(active) if active == id => self.promote(Promotion::Automatic),
            Slot::AllParked if self.pending.is_empty() => Slot::Empty,
            _ => return Effects::none(),
        };
        self.set_slot(next)
    }

    fn next(&self, excluding: Option<&Id>) -> Option<(&Id, &Pending)> {
        self.pending.iter().filter(|(id, _)| Some(*id) != excluding).min_by_key(|(_, entry)| entry.rank())
    }

    fn promote(&self, promotion: Promotion) -> Slot<Id> {
        match self.next(None) {
            None => Slot::Empty,
            Some((_, entry)) if promotion == Promotion::Parked && entry.item.priority() != DockPriority::Permission => {
                Slot::AllParked
            }
            Some((id, entry)) => Self::show(id.clone(), entry.item.priority(), promotion),
        }
    }

    fn show(id: Id, priority: DockPriority, after: Promotion) -> Slot<Id> {
        match priority {
            DockPriority::Permission => Slot::ShowingPermission { id, after },
            _ => Slot::ShowingQuestionnaire(id),
        }
    }

    fn set_slot(&mut self, slot: Slot<Id>) -> Effects<DockQueueEffect<Id>> {
        if slot == self.slot {
            return Effects::none();
        }
        self.slot = slot;
        Effects::one(match self.active_slot() {
            ActiveSlotState::Empty => DockQueueEffect::Clear,
            ActiveSlotState::Showing(id) => DockQueueEffect::Show(id.clone()),
            ActiveSlotState::AllParked => DockQueueEffect::ShowWaitingBanner,
        })
    }
}
