use super::stretch::TimeStretcher;

fn make_sine(sample_rate: u32, channels: u16, freq: f64, duration_secs: f64) -> Vec<f32> {
    let frames = (sample_rate as f64 * duration_secs).round() as usize;
    let ch = usize::from(channels);
    let mut out = Vec::with_capacity(frames * ch);
    for i in 0..frames {
        let s =
            (std::f64::consts::TAU * freq * (i as f64 / f64::from(sample_rate))).sin() as f32 * 0.5;
        for c in 0..ch {
            // Slight phase/amplitude difference on second channel to verify multi-channel handling.
            let gain = if c == 0 { 1.0 } else { 0.8 };
            out.push(s * gain);
        }
    }
    out
}

/// Estimates fundamental frequency of channel 0 using upward zero-crossings over the steady-state
/// middle portion of the signal (avoiding edge transients).
fn estimate_freq_hz(samples: &[f32], channels: usize, sample_rate: u32) -> f64 {
    let total_frames = samples.len() / channels;
    let start = total_frames / 5;
    let end = (total_frames * 4) / 5;
    let mut crossings = Vec::new();
    for i in (start + 1)..end {
        let prev = samples[(i - 1) * channels];
        let curr = samples[i * channels];
        if prev <= 0.0 && curr > 0.0 {
            let frac = if (curr - prev).abs() > 1e-12 {
                (-prev / (curr - prev)) as f64
            } else {
                0.0
            };
            crossings.push((i - 1) as f64 + frac);
        }
    }
    assert!(
        crossings.len() >= 10,
        "too few zero crossings: {}",
        crossings.len()
    );
    let span = crossings.last().unwrap() - crossings.first().unwrap();
    let cycles = (crossings.len() - 1) as f64;
    cycles * f64::from(sample_rate) / span
}

#[test]
fn wsola_preserves_pitch_and_scales_duration_across_rates() {
    let sample_rate = 48_000u32;
    let channels = 2u16;
    let freq = 440.0;
    let input_secs = 1.0;
    let input = make_sine(sample_rate, channels, freq, input_secs);
    let input_frames = input.len() / usize::from(channels);
    // Max expected single-sample step for a 0.5-amplitude 440 Hz sine at 48 kHz is
    // 0.5 * 2*pi*440/48000 ≈ 0.0288; allow generous headroom for overlap-add while still catching clicks.
    let max_allowed_step = 0.12f32;

    for rate in [0.75f32, 1.0, 1.5, 2.0] {
        let mut stretcher = TimeStretcher::new(sample_rate, channels, rate);
        let mut output = Vec::new();
        // Feed in realistic 1024-frame decoder chunks.
        let chunk_samples = 1024 * usize::from(channels);
        for chunk in input.chunks(chunk_samples) {
            stretcher.process(chunk, &mut output);
        }
        stretcher.flush(&mut output);

        assert_eq!(output.len() % usize::from(channels), 0);
        let out_frames = output.len() / usize::from(channels);
        let expected_frames = (input_frames as f64 / f64::from(rate)).round() as usize;
        let len_err = (out_frames as f64 - expected_frames as f64).abs() / expected_frames as f64;
        assert!(
            len_err <= 0.05,
            "rate {rate}: got {out_frames} frames, expected ~{expected_frames} (err {:.2}%)",
            len_err * 100.0
        );

        let measured_hz = estimate_freq_hz(&output, usize::from(channels), sample_rate);
        let freq_err = (measured_hz - freq).abs() / freq;
        assert!(
            freq_err <= 0.03,
            "rate {rate}: measured {measured_hz:.2} Hz, expected {freq:.2} Hz (err {:.2}%)",
            freq_err * 100.0
        );

        // Verify continuity (no clicks/discontinuities) across the steady-state interior.
        let ch = usize::from(channels);
        let start = out_frames / 10;
        let end = (out_frames * 9) / 10;
        let mut max_step = 0.0f32;
        for f in (start + 1)..end {
            let delta = (output[f * ch] - output[(f - 1) * ch]).abs();
            if delta > max_step {
                max_step = delta;
            }
        }
        assert!(
            max_step <= max_allowed_step,
            "rate {rate}: discontinuity detected, max step {max_step:.4} > {max_allowed_step}"
        );
    }
}

#[test]
fn rate_one_is_exact_passthrough_and_reset_clears_state() {
    let input = make_sine(48_000, 2, 440.0, 0.1);
    let mut stretcher = TimeStretcher::new(48_000, 2, 1.0);
    let mut out = Vec::new();
    stretcher.process(&input, &mut out);
    stretcher.flush(&mut out);
    assert_eq!(out, input, "rate 1.0 must pass samples through bit-for-bit");

    // Switching to 1.5x, feeding partial audio, then resetting must produce clean output on reuse.
    stretcher.set_rate(1.5);
    let mut partial = Vec::new();
    stretcher.process(&input[..2000], &mut partial);
    stretcher.reset();
    let mut after_reset = Vec::new();
    stretcher.process(&input, &mut after_reset);
    stretcher.flush(&mut after_reset);
    assert!(!after_reset.is_empty());
}
