//! Bounded carousel selection and deadline-driven optional rotation.

use hobel::{Tx, machine::Effects};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Rotation {
    #[default]
    Stopped,
    Playing {
        interval: f64,
        due: f64,
    },
}

enum Event {
    Choose { index: usize, count: usize },
    Play { interval: f64, now: f64 },
    Pause,
    Tick { now: f64, count: usize, visible: bool, reduced: bool },
}

enum Effect {
    WakeAt(f64),
}

/// Application-owned selection and playback. Connect `poll` to the window's poll hook.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarouselState {
    index: usize,
    rotation: Rotation,
}

impl CarouselState {
    pub fn selected(&self, count: usize) -> usize {
        self.index.min(count.saturating_sub(1))
    }

    pub fn playing(&self) -> bool {
        matches!(self.rotation, Rotation::Playing { .. })
    }

    /// A manual change stops rotation. Returns whether the selected index changed.
    pub fn select(&mut self, index: usize, count: usize) -> bool {
        let prior = self.selected(count);
        self.step(Event::Choose { index, count });
        prior != self.selected(count)
    }

    pub fn advance(&mut self, forward: bool, count: usize) -> bool {
        self.select(self.step_index(forward, count), count)
    }

    /// Pause until the user explicitly restarts rotation.
    pub fn pause(&mut self) {
        self.step(Event::Pause);
    }

    pub fn play(&mut self, seconds: f64, tx: &mut Tx) {
        if tx.system_reduced_motion() || !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        self.dispatch(Event::Play { interval: seconds, now: tx.clock() }, tx);
    }

    pub fn poll(&mut self, now: f64, count: usize, tx: &mut Tx) -> bool {
        if !self.playing() {
            return false;
        }
        self.dispatch(Event::Tick { now, count, visible: tx.window_visible(), reduced: tx.system_reduced_motion() }, tx)
    }

    fn step_index(&self, forward: bool, count: usize) -> usize {
        let current = self.selected(count);
        if forward {
            if current + 1 < count { current + 1 } else { 0 }
        } else {
            current.checked_sub(1).unwrap_or_else(|| count.saturating_sub(1))
        }
    }

    fn dispatch(&mut self, event: Event, tx: &mut Tx) -> bool {
        let prior = *self;
        for effect in self.step(event) {
            match effect {
                Effect::WakeAt(due) => tx.wake_at(due),
            }
        }
        prior != *self
    }

    fn step(&mut self, event: Event) -> Effects<Effect> {
        match event {
            Event::Choose { index, count } => {
                self.index = index.min(count.saturating_sub(1));
                self.rotation = Rotation::Stopped;
            }
            Event::Play { interval, now } => {
                let due = now + interval;
                self.rotation = Rotation::Playing { interval, due };
                return Effects::one(Effect::WakeAt(due));
            }
            Event::Pause => self.rotation = Rotation::Stopped,
            Event::Tick { now, count, visible, reduced } => {
                if !visible || reduced || count <= 1 {
                    self.rotation = Rotation::Stopped;
                } else if let Rotation::Playing { interval, due } = self.rotation
                    && now >= due
                {
                    self.index = self.step_index(true, count);
                    let due = now + interval;
                    self.rotation = Rotation::Playing { interval, due };
                    return Effects::one(Effect::WakeAt(due));
                }
            }
        }
        Effects::none()
    }
}
