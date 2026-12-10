//! Pure-Rust WSOLA (Waveform Similarity Overlap-Add) pitch-preserving time-stretcher.
//!
//! Operates on interleaved `f32` PCM (`1..=8` channels) and supports playback rates in
//! `0.25..=4.0` (with zero-copy pass-through when `rate` is within `1e-4` of `1.0`).

/// Minimum supported playback rate for time-stretching.
pub const MIN_RATE: f32 = 0.25;
/// Maximum supported playback rate for time-stretching.
pub const MAX_RATE: f32 = 4.0;
/// Rates within this tolerance of `1.0` bypass WSOLA completely.
const BYPASS_EPS: f32 = 1e-4;

/// Interleaved multi-channel WSOLA time-stretcher.
pub(crate) struct TimeStretcher {
    sample_rate: u32,
    channels: usize,
    rate: f32,
    /// Analysis/synthesis window length in frames (always even, ~40 ms).
    window: usize,
    /// Synthesis hop in frames (`window / 2`, 50% Hann overlap -> constant-overlap-add = 1.0).
    syn_hop: usize,
    /// Search half-range in frames (±15 ms around nominal analysis position).
    search: usize,
    /// Precomputed Hann window of length `window` (sums to 1.0 at 50% overlap).
    hann: Vec<f32>,
    /// Unconsumed interleaved input frames.
    input: Vec<f32>,
    /// Interleaved tail from the previous output window (length `syn_hop * channels`).
    overlap: Vec<f32>,
    /// Whether `overlap` has been seeded with the first window's trailing half.
    primed: bool,
    /// Fractional analysis cursor in `input` frames.
    in_pos: f64,
    /// Expected natural continuation position in `input` frames after the previous synthesis
    /// window (`prev_best + syn_hop`), used as the similarity reference template.
    natural_pos: usize,
    /// Reference template from the previous window's natural continuation (mono mix, `syn_hop` frames).
    reference: Vec<f32>,
    /// Scratch buffer for downmixed mono signal during correlation search.
    mono: Vec<f32>,
}

impl TimeStretcher {
    /// Creates a new stretcher for `sample_rate` Hz, `channels` interleaved channels, and `rate`.
    pub(crate) fn new(sample_rate: u32, channels: u16, rate: f32) -> Self {
        let channels = usize::from(channels).max(1);
        let rate = clamp_rate(rate);
        // ~40 ms window, forced even and at least 64 frames so Hann 50% COLA holds cleanly.
        let half = ((sample_rate as usize * 20) / 1000).clamp(32, 4096);
        let window = half * 2;
        let syn_hop = half;
        // ±15 ms search range covers fundamentals down to ~67 Hz.
        let search = ((sample_rate as usize * 15) / 1000).clamp(16, half);
        let hann = make_hann(window);
        Self {
            sample_rate,
            channels,
            rate,
            window,
            syn_hop,
            search,
            hann,
            input: Vec::new(),
            overlap: vec![0.0; syn_hop * channels],
            primed: false,
            in_pos: 0.0,
            natural_pos: 0,
            reference: Vec::with_capacity(syn_hop),
            mono: Vec::new(),
        }
    }

    pub(crate) fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub(crate) fn channels(&self) -> u16 {
        self.channels as u16
    }

    /// Updates playback rate smoothly without clearing buffered state when staying in WSOLA mode.
    pub(crate) fn set_rate(&mut self, rate: f32) {
        let next = clamp_rate(rate);
        let was_bypass = is_bypass(self.rate);
        let now_bypass = is_bypass(next);
        self.rate = next;
        if was_bypass != now_bypass {
            self.reset();
        }
    }

    /// Clears all buffered audio and internal overlap state (call on seek).
    pub(crate) fn reset(&mut self) {
        self.input.clear();
        self.overlap.fill(0.0);
        self.primed = false;
        self.in_pos = 0.0;
        self.natural_pos = 0;
        self.reference.clear();
    }

    /// Feeds interleaved `f32` PCM samples and appends time-stretched output into `out`.
    pub(crate) fn process(&mut self, samples: &[f32], out: &mut Vec<f32>) {
        let usable = samples.len() - (samples.len() % self.channels);
        if usable == 0 {
            return;
        }
        if is_bypass(self.rate) {
            out.extend_from_slice(&samples[..usable]);
            return;
        }
        self.input.extend_from_slice(&samples[..usable]);
        self.drain_ready(out);
    }

    /// Flushes any remaining buffered frames at end-of-stream into `out`.
    pub(crate) fn flush(&mut self, out: &mut Vec<f32>) {
        if is_bypass(self.rate) {
            if !self.input.is_empty() {
                out.extend_from_slice(&self.input);
                self.input.clear();
            }
            return;
        }
        // Pad with enough zeros to emit one final overlap-added tail if audio was primed.
        if self.primed {
            let pad = self.window * self.channels;
            let orig_frames = self.input.len() / self.channels;
            let remaining_in = (orig_frames as f64 - self.in_pos).max(0.0);
            let remaining_out = (remaining_in / f64::from(self.rate)).round() as usize;
            let start_out = out.len();
            self.input.resize(self.input.len() + pad, 0.0);
            self.drain_ready(out);
            let emitted_frames = (out.len() - start_out) / self.channels;
            let keep_frames = remaining_out.min(emitted_frames + self.syn_hop);
            if emitted_frames < keep_frames {
                let extra = (keep_frames - emitted_frames).min(self.syn_hop);
                out.extend_from_slice(&self.overlap[..extra * self.channels]);
            } else {
                out.truncate(start_out + keep_frames * self.channels);
            }
        } else if !self.input.is_empty() {
            // Very short clip shorter than one window: emit as-is.
            out.extend_from_slice(&self.input);
        }
        self.reset();
    }

    fn drain_ready(&mut self, out: &mut Vec<f32>) {
        let ch = self.channels;
        let analysis_hop = self.syn_hop as f64 * f64::from(self.rate);

        // Prime the first half-window directly so output starts cleanly with zero leading fade.
        if !self.primed {
            let avail_frames = self.input.len() / ch;
            if avail_frames < self.window + self.search {
                return;
            }
            // Output the first `syn_hop` frames directly (unity gain), and store the second half
            // windowed by the falling half of Hann into `overlap`.
            out.extend_from_slice(&self.input[..self.syn_hop * ch]);
            for i in 0..self.syn_hop {
                let w = self.hann[self.syn_hop + i];
                let src_base = (self.syn_hop + i) * ch;
                let dst_base = i * ch;
                for c in 0..ch {
                    self.overlap[dst_base + c] = self.input[src_base + c] * w;
                }
            }
            self.capture_reference(self.syn_hop);
            self.in_pos = analysis_hop;
            self.primed = true;
        }

        loop {
            let avail_frames = self.input.len() / ch;
            let target = self.in_pos.round() as usize;
            let max_start = target + self.search;
            // Ensure we have enough frames to search up to `max_start`, read a full `window`,
            // and capture the next reference (`best + syn_hop + syn_hop`).
            if max_start + self.window + self.syn_hop > avail_frames {
                break;
            }
            let min_start = target.saturating_sub(self.search);
            let best = self.find_best_offset(min_start, max_start, target);

            // Overlap-add first half of candidate window with stored `overlap`, emit `syn_hop` frames.
            let out_base = out.len();
            out.resize(out_base + self.syn_hop * ch, 0.0);
            for i in 0..self.syn_hop {
                let w = self.hann[i];
                let src = (best + i) * ch;
                let ovl = i * ch;
                let dst = out_base + ovl;
                for c in 0..ch {
                    out[dst + c] = self.overlap[ovl + c] + self.input[src + c] * w;
                }
            }

            // Window second half of candidate into `overlap` for the next hop.
            for i in 0..self.syn_hop {
                let w = self.hann[self.syn_hop + i];
                let src = (best + self.syn_hop + i) * ch;
                let ovl = i * ch;
                for c in 0..ch {
                    self.overlap[ovl + c] = self.input[src + c] * w;
                }
            }

            // Reference for next synthesis hop is the natural continuation after `best`.
            self.capture_reference(best + self.syn_hop);
            self.in_pos += analysis_hop;

            // Compact consumed input frames when safe to keep buffer bounded.
            let keep_from = (self.in_pos.floor() as usize).saturating_sub(self.search);
            if keep_from >= self.window {
                self.input.drain(..keep_from * ch);
                self.in_pos -= keep_from as f64;
                self.natural_pos = self.natural_pos.saturating_sub(keep_from);
            }
        }
    }

    fn capture_reference(&mut self, start_frame: usize) {
        let ch = self.channels;
        let inv_ch = 1.0 / ch as f32;
        self.reference.clear();
        self.reference.reserve(self.syn_hop);
        for i in 0..self.syn_hop {
            let base = (start_frame + i) * ch;
            let mut sum = 0.0f32;
            for c in 0..ch {
                sum += self.input[base + c];
            }
            self.reference.push(sum * inv_ch);
        }
        self.natural_pos = start_frame;
    }

    /// Finds the candidate start frame in `[min_start, max_start]` that maximizes normalized
    /// cross-correlation with `self.reference`.
    fn find_best_offset(&mut self, min_start: usize, max_start: usize, target: usize) -> usize {
        let len = self.syn_hop;
        let ch = self.channels;
        let inv_ch = 1.0 / ch as f32;
        let total_frames = max_start + len - min_start;
        self.mono.clear();
        self.mono.reserve(total_frames);
        for f in min_start..(max_start + len) {
            let base = f * ch;
            let mut sum = 0.0f32;
            for c in 0..ch {
                sum += self.input[base + c];
            }
            self.mono.push(sum * inv_ch);
        }

        // Coarse search (step 2) then fine refinement (±2) keeps CPU low even at 48 kHz.
        let mut best_rel = target - min_start;
        let mut best_score = f32::NEG_INFINITY;
        let max_rel = max_start - min_start;
        let step = 2usize;

        let mut rel = 0usize;
        while rel <= max_rel {
            let score = ncc(&self.reference, &self.mono[rel..rel + len]);
            if score > best_score {
                best_score = score;
                best_rel = rel;
            }
            rel += step;
        }

        let refine_lo = best_rel.saturating_sub(step);
        let refine_hi = (best_rel + step).min(max_rel);
        for rel in refine_lo..=refine_hi {
            let score = ncc(&self.reference, &self.mono[rel..rel + len]);
            if score > best_score {
                best_score = score;
                best_rel = rel;
            }
        }

        min_start + best_rel
    }
}

/// Normalized cross-correlation between `a` and `b` of equal length.
/// Returns `0.0` for silent segments so the nominal target is preferred cleanly.
fn ncc(a: &[f32], b: &[f32]) -> f32 {
    let mut dot = 0.0f32;
    let mut ea = 0.0f32;
    let mut eb = 0.0f32;
    // Stride by 2 samples: correlation peak for speech/music (<10 kHz) is unaffected and 2x faster.
    let mut i = 0;
    let n = a.len();
    while i < n {
        let x = a[i];
        let y = b[i];
        dot += x * y;
        ea += x * x;
        eb += y * y;
        i += 2;
    }
    let denom = (ea * eb).sqrt();
    if denom < 1e-12 {
        0.0
    } else {
        dot / denom
    }
}

/// Periodic Hann window of length `n` (even), satisfying `w[i] + w[i + n/2] == 1.0`.
fn make_hann(n: usize) -> Vec<f32> {
    let mut w = Vec::with_capacity(n);
    let scale = std::f64::consts::TAU / n as f64;
    for i in 0..n {
        w.push((0.5 * (1.0 - (scale * i as f64).cos())) as f32);
    }
    w
}

fn clamp_rate(rate: f32) -> f32 {
    if rate.is_finite() {
        rate.clamp(MIN_RATE, MAX_RATE)
    } else {
        1.0
    }
}

fn is_bypass(rate: f32) -> bool {
    (rate - 1.0).abs() < BYPASS_EPS
}
