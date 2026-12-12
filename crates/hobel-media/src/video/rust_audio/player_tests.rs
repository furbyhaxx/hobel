use super::{probe_meta, AudioDecoder, AudioEngine};
use crate::audio::{AudioOutput, AudioOutputSpec};
use crate::video::{MediaSource, Player, PlayerState};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

fn open_silent_output(spec: AudioOutputSpec) -> Result<AudioOutput, String> {
    AudioOutput::open_silent(spec).map_err(|e| e.to_string())
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../hobel/tests/fixtures")
        .join(name)
}

/// Generates a minimal valid 16-bit stereo PCM WAV containing a 440 Hz sine wave.
fn synthesize_wav(sample_rate: u32, channels: u16, duration_secs: f64) -> Vec<u8> {
    let frames = (f64::from(sample_rate) * duration_secs).round() as usize;
    let ch = usize::from(channels);
    let data_bytes = (frames * ch * 2) as u32;
    let riff_size = 36 + data_bytes;
    let block_align = channels * 2;
    let byte_rate = sample_rate * u32::from(block_align);

    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..frames {
        let s = (std::f64::consts::TAU * 440.0 * (i as f64 / f64::from(sample_rate))).sin();
        let v = (s * 0.4 * 32767.0) as i16;
        for _ in 0..ch {
            wav.extend_from_slice(&v.to_le_bytes());
        }
    }
    wav
}

fn write_temp_wav(name: &str, duration_secs: f64) -> PathBuf {
    let path = std::env::temp_dir().join(format!("hobel-media-{}-{name}.wav", std::process::id()));
    std::fs::write(&path, synthesize_wav(24_000, 2, duration_secs)).unwrap();
    path
}

#[test]
fn decodes_existing_repo_audio_fixtures() {
    for (name, expected_dur) in [
        ("silence.wav", 0.5),
        ("silence.m4a", 1.0),
        ("sine-vorbis.ogg", 0.5),
        ("sine-opus.ogg", 0.5),
        ("sine-opus.webm", 0.5),
    ] {
        let path = fixture(name);
        let source = MediaSource::File(path);
        let mut decoder =
            AudioDecoder::open(&source, &[]).unwrap_or_else(|e| panic!("{name}: {e}"));
        let dur = decoder.duration();
        assert!(
            (dur - expected_dur).abs() < 0.1,
            "{name}: duration {dur}, expected ~{expected_dur}"
        );
        let mut total_samples = 0usize;
        while let Some(packet) = decoder
            .next_packet()
            .unwrap_or_else(|e| panic!("{name}: {e}"))
        {
            total_samples += packet.samples.len();
        }
        assert!(total_samples > 0, "{name}: decoded zero samples");
        assert!(decoder.is_eof());
    }
}

#[test]
fn engine_plays_seeks_changes_rate_and_reaches_end_on_silent_output() {
    let path = write_temp_wav("engine-e2e", 0.35);
    let source = MediaSource::File(path.clone());
    let (mut engine, meta) = AudioEngine::open(&source, &[], open_silent_output).unwrap();
    assert!(
        (meta.duration - 0.35).abs() < 0.02,
        "duration: {}",
        meta.duration
    );

    // Seek to 0.10 s and play at 2.0x speed so the remaining 0.25 s finishes in ~0.125 s real time.
    engine.seek(0.10).unwrap();
    assert!((engine.position() - 0.10).abs() < 0.01);
    engine.set_rate(2.0);

    let started = hobel_core::time::now();
    while !engine.at_end() && started.elapsed() < Duration::from_secs(3) {
        if engine.pump(0.8, false).unwrap() {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert!(engine.at_end(), "engine should reach end of stream cleanly");
    assert!(
        engine.position() >= 0.25,
        "position should advance near duration: {}",
        engine.position()
    );

    // Simulate looping: seek back to 0.0 and pump again.
    engine.seek(0.0).unwrap();
    assert!(!engine.at_end());
    assert!(engine.position() < 0.02);
    let _ = engine.pump(1.0, false).unwrap();

    std::fs::remove_file(&path).ok();
}

#[test]
fn headless_player_audio_opens_local_and_authenticated_http_sources() {
    // Local file via headless Player::audio (never opens an OS audio device).
    let wav = Player::audio(fixture("silence.wav"));
    assert_eq!(wav.state(), PlayerState::Ready);
    assert!((wav.duration().unwrap() - 0.5).abs() < 0.02);
    assert_eq!(wav.natural_size(), None);
    wav.play();
    assert_eq!(wav.state(), PlayerState::Playing);
    wav.seek(0.25);
    assert!((wav.time() - 0.25).abs() < 1e-6);

    // Authenticated HTTP loopback server for Player::request(url).header(...).audio().
    let body = synthesize_wav(24_000, 1, 0.4);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://127.0.0.1:{}/clip.wav",
        listener.local_addr().unwrap().port()
    );
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let body = body.clone();
            thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut req_line = String::new();
                    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
                        return;
                    }
                    let mut authorized = false;
                    let mut range = None;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 {
                            return;
                        }
                        let trimmed = line.trim_end();
                        if trimmed.is_empty() {
                            break;
                        }
                        if let Some((k, v)) = trimmed.split_once(':') {
                            match k.trim().to_ascii_lowercase().as_str() {
                                "authorization" => authorized = v.trim() == "Bearer audio-ok",
                                "range" => {
                                    range = v.trim().strip_prefix("bytes=").map(str::to_owned)
                                }
                                _ => {}
                            }
                        }
                    }
                    if !authorized {
                        stream
                            .write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                            .ok();
                        return;
                    }
                    let total = body.len();
                    let (start, end) = range
                        .and_then(|r| {
                            let (a, b) = r.split_once('-')?;
                            let a: usize = a.parse().ok()?;
                            let b: usize = b
                                .parse()
                                .ok()
                                .map_or(total - 1, |v: usize| v.min(total - 1));
                            Some((a, b))
                        })
                        .unwrap_or((0, total - 1));
                    let slice = &body[start..=end];
                    let head = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/wav\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {}\r\n\r\n",
                        slice.len()
                    );
                    if stream.write_all(head.as_bytes()).is_err()
                        || stream.write_all(slice).is_err()
                    {
                        return;
                    }
                }
            });
        }
    });

    let ok_player = Player::request(&url)
        .header("Authorization", "Bearer audio-ok")
        .audio();
    assert_eq!(ok_player.state(), PlayerState::Ready);
    assert!((ok_player.duration().unwrap() - 0.4).abs() < 0.02);

    let unauth_player = Player::audio(url.as_str());
    assert!(matches!(unauth_player.state(), PlayerState::Failed(_)));

    // Video-only file fails cleanly when opened as audio.
    let err = probe_meta(&MediaSource::File(fixture("rgbw.mp4")), &[]).unwrap_err();
    assert!(
        err.contains("no playable audio track"),
        "unexpected error: {err}"
    );
}

#[test]
fn engine_fills_ring_buffer_despite_high_bluetooth_hardware_latency() {
    let path = write_temp_wav("engine-bt-latency", 0.50);
    let source = MediaSource::File(path.clone());
    let (mut engine, _) = AudioEngine::open(&source, &[], |spec| {
        let validated = spec.validate().map_err(|e| e.to_string())?;
        let clock: crate::audio::ClockFn = std::sync::Arc::new(hobel_core::time::now);
        struct HighLatencySilent {
            inner: crate::audio::silent::SilentDevice,
            extra_latency: u64,
        }
        impl crate::audio::SinkDevice for HighLatencySilent {
            fn backend(&self) -> crate::audio::AudioBackend {
                self.inner.backend()
            }
            fn write(&mut self, pcm: &[u8]) -> Result<usize, crate::audio::SinkError> {
                self.inner.write(pcm)
            }
            fn latency_frames(&mut self) -> Result<u64, crate::audio::SinkError> {
                Ok(self
                    .inner
                    .latency_frames()?
                    .saturating_add(self.extra_latency))
            }
            fn flush(&mut self) -> Result<(), crate::audio::SinkError> {
                self.inner.flush()
            }
            fn pace(&self) -> Duration {
                self.inner.pace()
            }
        }
        let dev = HighLatencySilent {
            inner: crate::audio::silent::SilentDevice::new(&validated, clock.clone()),
            // 300 ms extra Bluetooth A2DP hardware latency.
            extra_latency: u64::from(validated.sample_rate) * 300 / 1000,
        };
        AudioOutput::from_device(validated, Box::new(dev), clock).map_err(|e| e.to_string())
    })
    .unwrap();
    let _ = engine.pump(1.0, false).unwrap();
    // Wait for the audio-output worker to consume at least one quantum and
    // report the 300 ms device latency before pumping again.
    thread::sleep(Duration::from_millis(25));
    let _ = engine.pump(1.0, false).unwrap();
    let queued = engine
        .output
        .as_ref()
        .expect("output opened")
        .position()
        .queued_frames();
    assert!(
        queued > 0,
        "high Bluetooth hardware latency must not stall AudioEngine from filling the ring buffer"
    );
    std::fs::remove_file(&path).ok();
}

#[test]
fn corrupted_audio_packets_fail_bounded_instead_of_spinning_silently() {
    let dir = std::env::temp_dir().join(format!("hobel-media-corrupt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Construct an MP3 with valid frame headers so Symphonia opens it, followed by invalid
    // side-info/reservoir bytes, or corrupt an existing AAC fixture's mdat payload.
    let valid_m4a = std::fs::read(fixture("silence.m4a")).unwrap();
    let mut corrupt = valid_m4a.clone();
    // Corrupt all bytes inside the mdat atom (keep ftyp/moov intact so demux succeeds).
    if let Some(mdat_pos) = corrupt.windows(4).position(|w| w == b"mdat") {
        let payload = &mut corrupt[mdat_pos + 4..];
        for (i, b) in payload.iter_mut().enumerate() {
            *b = ((i * 173 + 97) & 0xff) as u8;
        }
    }
    let path = dir.join("corrupt.m4a");
    std::fs::write(&path, &corrupt).unwrap();
    let mut decoder = AudioDecoder::open(&MediaSource::File(path.clone()), &[]).unwrap();
    let mut valid_packets = 0usize;
    let mut saw_err = None;
    for _ in 0..200 {
        match decoder.next_packet() {
            Ok(Some(_)) => valid_packets += 1,
            Ok(None) => break,
            Err(err) => {
                saw_err = Some(err);
                break;
            }
        }
    }
    drop(decoder);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        saw_err.is_some() || valid_packets == 0,
        "corrupted mdat should error or yield zero valid packets (got {valid_packets})"
    );
}

#[test]
fn sanitize_aac_extra_data_fixes_two_byte_m4b_asc_trailing_flags() {
    use symphonia::core::codecs::{CodecParameters, DecoderOptions, CODEC_TYPE_AAC};
    let mut params = CodecParameters::new();
    params
        .for_codec(CODEC_TYPE_AAC)
        .with_extra_data(Box::new([0x12, 0x12]));
    // Raw 0x12 0x12 fails in Symphonia 0.5 (`dependsOnCoreCoder=1` with no delay bits).
    assert!(symphonia::default::get_codecs()
        .make(&params, &DecoderOptions::default())
        .is_err());
    super::decoder::sanitize_aac_extra_data(&mut params);
    assert_eq!(params.extra_data.as_deref(), Some(&[0x12, 0x10][..]));
    assert!(symphonia::default::get_codecs()
        .make(&params, &DecoderOptions::default())
        .is_ok());
}
