//! Rolling frame-time and build/encode metrics collector for the Lighthouse benchmark app.

use std::cell::RefCell;
use std::rc::Rc;

use hobel::time::Instant;
use hobel::{FrameEncoded, FrameOutcome};

const WINDOW: usize = 240;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FrameSample {
    pub(crate) dt_ms: f64,
    pub(crate) update_ms: f64,
    pub(crate) encode_ms: f64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Summary {
    pub(crate) frames: u64,
    pub(crate) jank_16ms: u64,
    pub(crate) jank_8ms: u64,
    pub(crate) first_frame_ms: Option<f64>,
    pub(crate) fps: f64,
    pub(crate) frame_p50_ms: f64,
    pub(crate) frame_p95_ms: f64,
    pub(crate) frame_p99_ms: f64,
    pub(crate) update_p50_ms: f64,
    pub(crate) update_p95_ms: f64,
    pub(crate) encode_p50_ms: f64,
    pub(crate) encode_p95_ms: f64,
}

struct Inner {
    started_at: Instant,
    first_frame_ms: Option<f64>,
    last_frame_at: Option<Instant>,
    total_frames: u64,
    jank_16ms: u64,
    jank_8ms: u64,
    ring: Vec<FrameSample>,
    cursor: usize,
}

impl Inner {
    fn new() -> Self {
        Self {
            started_at: hobel::time::now(),
            first_frame_ms: None,
            last_frame_at: None,
            total_frames: 0,
            jank_16ms: 0,
            jank_8ms: 0,
            ring: Vec::with_capacity(WINDOW),
            cursor: 0,
        }
    }

    fn reset(&mut self) {
        self.last_frame_at = None;
        self.total_frames = 0;
        self.jank_16ms = 0;
        self.jank_8ms = 0;
        self.ring.clear();
        self.cursor = 0;
    }

    fn record(&mut self, frame: &FrameEncoded) {
        if frame.outcome() != FrameOutcome::Drawn {
            return;
        }
        let now = frame.at();
        if self.first_frame_ms.is_none() {
            self.first_frame_ms =
                Some(now.saturating_duration_since(self.started_at).as_secs_f64() * 1000.0);
        }
        let dt_ms = self
            .last_frame_at
            .map(|prev| now.saturating_duration_since(prev).as_secs_f64() * 1000.0)
            .unwrap_or(0.0);
        self.last_frame_at = Some(now);
        self.total_frames += 1;

        let update_ms = frame.update_ms().unwrap_or(0.0);
        let encode_ms = frame.encode_ms().unwrap_or(0.0);

        if dt_ms > 0.0 && dt_ms < 250.0 {
            if dt_ms > 16.67 {
                self.jank_16ms += 1;
            }
            if dt_ms > 8.33 {
                self.jank_8ms += 1;
            }
            let sample = FrameSample {
                dt_ms,
                update_ms,
                encode_ms,
            };
            if self.ring.len() < WINDOW {
                self.ring.push(sample);
            } else {
                self.ring[self.cursor] = sample;
                self.cursor = (self.cursor + 1) % WINDOW;
            }
        }
    }

    fn record_step(&mut self, dt_secs: f64, cpu_ms: f64) {
        let now = hobel::time::now();
        if self.first_frame_ms.is_none() {
            self.first_frame_ms =
                Some(now.saturating_duration_since(self.started_at).as_secs_f64() * 1000.0);
        }
        let dt_ms = dt_secs * 1000.0;
        self.total_frames += 1;
        if dt_ms > 0.0 && dt_ms < 250.0 {
            if dt_ms > 16.67 {
                self.jank_16ms += 1;
            }
            if dt_ms > 8.33 {
                self.jank_8ms += 1;
            }
            let sample = FrameSample {
                dt_ms,
                update_ms: cpu_ms,
                encode_ms: 0.0,
            };
            if self.ring.len() < WINDOW {
                self.ring.push(sample);
            } else {
                self.ring[self.cursor] = sample;
                self.cursor = (self.cursor + 1) % WINDOW;
            }
        }
    }

    fn summary(&self) -> Summary {
        let n = self.ring.len();
        if n == 0 {
            return Summary {
                frames: self.total_frames,
                jank_16ms: self.jank_16ms,
                jank_8ms: self.jank_8ms,
                first_frame_ms: self.first_frame_ms,
                ..Summary::default()
            };
        }
        let mut dts: Vec<f64> = self.ring.iter().map(|s| s.dt_ms).collect();
        let mut updates: Vec<f64> = self.ring.iter().map(|s| s.update_ms).collect();
        let mut encodes: Vec<f64> = self.ring.iter().map(|s| s.encode_ms).collect();
        dts.sort_by(f64::total_cmp);
        updates.sort_by(f64::total_cmp);
        encodes.sort_by(f64::total_cmp);
        let mean_dt = dts.iter().sum::<f64>() / n as f64;
        Summary {
            frames: self.total_frames,
            jank_16ms: self.jank_16ms,
            jank_8ms: self.jank_8ms,
            first_frame_ms: self.first_frame_ms,
            fps: if mean_dt > 0.0 { 1000.0 / mean_dt } else { 0.0 },
            frame_p50_ms: percentile(&dts, 0.50),
            frame_p95_ms: percentile(&dts, 0.95),
            frame_p99_ms: percentile(&dts, 0.99),
            update_p50_ms: percentile(&updates, 0.50),
            update_p95_ms: percentile(&updates, 0.95),
            encode_p50_ms: percentile(&encodes, 0.50),
            encode_p95_ms: percentile(&encodes, 0.95),
        }
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

#[derive(Clone)]
pub(crate) struct Metrics(Rc<RefCell<Inner>>);

impl Metrics {
    pub(crate) fn new() -> Self {
        Self(Rc::new(RefCell::new(Inner::new())))
    }

    pub(crate) fn reset(&self) {
        self.0.borrow_mut().reset();
    }

    pub(crate) fn record_encoded(&self, frame: &FrameEncoded) {
        self.0.borrow_mut().record(frame);
    }

    pub(crate) fn record_step(&self, dt_secs: f64, cpu_ms: f64) {
        self.0.borrow_mut().record_step(dt_secs, cpu_ms);
    }

    pub(crate) fn summary(&self) -> Summary {
        self.0.borrow().summary()
    }
}
