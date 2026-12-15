use hobel::machine::{Attempt, Effects, Seq};

const HOLD_THRESHOLD_SEC: f64 = 0.35;
const SLOP_PT: f32 = 8.0;

/// The current long-press gesture. Drag previews never change the committed order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ToolDockGesture {
    /// No gesture or logical hold deadline.
    #[default]
    Idle,
    /// Waiting for the pointer to lift, move beyond slop, or reach the hold deadline.
    Pressing {
        /// Identifies this capture in the dock.
        pointer_id: u64,
        /// Pressed tool's index in the committed order.
        index: usize,
        /// Press origin in window points.
        origin_x: f32,
        /// Hold deadline on the window clock.
        due_sec: f64,
        /// Fences the hold against previous captures.
        attempt: Attempt,
    },
    /// Previewing a reorder until the captured pointer lifts or is cancelled.
    Dragging {
        /// Identifies this capture in the dock.
        pointer_id: u64,
        /// Dragged tool's index in the committed order.
        source_index: usize,
        /// Final index of the tool if dropped at the current insertion gap.
        target_index: usize,
        /// Last pointer position in window points.
        pointer_x: f32,
    },
}

/// Interaction state for one [`crate::ToolDock`]. Keep it in app state beside the item order.
#[derive(Debug)]
pub struct ToolDockState {
    gesture: ToolDockGesture,
    seq: Seq,
    hold_threshold_sec: f64,
    slop_pt: f32,
}

impl Default for ToolDockState {
    fn default() -> Self {
        Self {
            gesture: ToolDockGesture::Idle,
            seq: Seq::default(),
            hold_threshold_sec: HOLD_THRESHOLD_SEC,
            slop_pt: SLOP_PT,
        }
    }
}

impl ToolDockState {
    /// Sets the hold threshold in seconds for future presses (default 0.35).
    pub fn hold_threshold(mut self, seconds: f64) -> Self {
        if seconds.is_finite() && seconds > 0.0 {
            self.hold_threshold_sec = seconds;
        }
        self
    }

    /// Sets the maximum travel before a hold or tap is cancelled (default 8 points).
    pub fn slop(mut self, points: f32) -> Self {
        if points.is_finite() && points >= 0.0 {
            self.slop_pt = points;
        }
        self
    }

    /// Returns the current gesture, including the live insertion target when dragging.
    pub const fn gesture(&self) -> ToolDockGesture {
        self.gesture
    }

    /// Cancels any active gesture without selecting or moving a tool.
    /// Call this before replacing the tools or changing their order externally during a gesture.
    pub fn cancel(&mut self) {
        self.gesture = ToolDockGesture::Idle;
    }

    /// Steps the one-shot hold deadline. Call from the owning window's poll hook with its
    /// `now` argument and use the result to signal whether the preview needs a view commit.
    pub fn poll(&mut self, now_sec: f64) -> bool {
        let ToolDockGesture::Pressing { attempt, .. } = self.gesture else { return false };
        self.step(Event::PollClock { now_sec, attempt });
        matches!(self.gesture, ToolDockGesture::Dragging { .. })
    }

    pub(super) fn pointer_id(&self) -> Option<u64> {
        match self.gesture {
            ToolDockGesture::Idle => None,
            ToolDockGesture::Pressing { pointer_id, .. } | ToolDockGesture::Dragging { pointer_id, .. } => {
                Some(pointer_id)
            }
        }
    }

    pub(super) fn preview(&self) -> Option<(usize, usize)> {
        match self.gesture {
            ToolDockGesture::Dragging { source_index, target_index, .. } => Some((source_index, target_index)),
            _ => None,
        }
    }

    pub(super) fn step(&mut self, event: Event) -> Effects<Effect> {
        use ToolDockGesture::{Dragging, Idle, Pressing};
        match (&mut self.gesture, event) {
            (Idle, Event::PointerDown { index, origin_x, now_sec }) => {
                let attempt = self.seq.next();
                let due_sec = now_sec + self.hold_threshold_sec;
                self.gesture = Pressing { pointer_id: u64::from(attempt.0), index, origin_x, due_sec, attempt };
                Effects::one(Effect::WakeAt(due_sec))
            }
            (
                &mut Pressing { pointer_id, index, origin_x, due_sec, attempt },
                Event::PollClock { now_sec, attempt: tick },
            ) if attempt == tick && now_sec >= due_sec => {
                self.gesture = Dragging { pointer_id, source_index: index, target_index: index, pointer_x: origin_x };
                Effects::none()
            }
            (Pressing { pointer_id, .. }, Event::PointerMove { id, travel, .. })
                if *pointer_id == id && travel > self.slop_pt =>
            {
                self.cancel();
                Effects::none()
            }
            (Dragging { pointer_id, target_index, pointer_x, .. }, Event::PointerMove { id, x, target, .. })
                if *pointer_id == id =>
            {
                *target_index = target;
                *pointer_x = x;
                Effects::none()
            }
            (&mut Pressing { pointer_id, index, .. }, Event::PointerUp { id, travel, inside, .. })
                if pointer_id == id =>
            {
                self.cancel();
                if inside && travel <= self.slop_pt { Effects::one(Effect::Select(index)) } else { Effects::none() }
            }
            (&mut Dragging { pointer_id, source_index, .. }, Event::PointerUp { id, target, .. })
                if pointer_id == id =>
            {
                self.cancel();
                if source_index == target {
                    Effects::none()
                } else {
                    Effects::one(Effect::Move { from: source_index, to: target })
                }
            }
            (Pressing { pointer_id, .. } | Dragging { pointer_id, .. }, Event::PointerCancel(id))
                if *pointer_id == id =>
            {
                self.cancel();
                Effects::none()
            }
            _ => Effects::none(),
        }
    }
}

pub(super) enum Event {
    PointerDown { index: usize, origin_x: f32, now_sec: f64 },
    PollClock { now_sec: f64, attempt: Attempt },
    PointerMove { id: u64, x: f32, travel: f32, target: usize },
    PointerUp { id: u64, travel: f32, target: usize, inside: bool },
    PointerCancel(u64),
}

pub(super) enum Effect {
    WakeAt(f64),
    Select(usize),
    Move { from: usize, to: usize },
}

/// Moves an item to its final index in place, keeping the relative order of its neighbours.
/// Returns `false` without changing anything if either index is out of bounds or both are equal.
pub fn move_item<T>(items: &mut [T], from: usize, to: usize) -> bool {
    if from == to || from >= items.len() || to >= items.len() {
        return false;
    }
    if from < to {
        items[from..=to].rotate_left(1);
    } else {
        items[to..=from].rotate_right(1);
    }
    true
}
