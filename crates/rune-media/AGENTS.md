# AGENTS.md — rune-media

Video and audio playback, zero-copy native video surfaces (`IOSurface`, D3D shared textures, Linux dmabufs), and microphone audio recording.

## Layout
- `src/video/`: `Player`, `Video`, `Thumbnails`, playback phase state machines (`phases/`), `nv12.rs`, `pcm.rs`, backends (`android/`, `macos/`, `windows/`, `web/`, `unsupported.rs`).
- `src/audio/`: `AudioOutput`, ring buffers (`buffer.rs`), audio state machine (`machine.rs`), worker thread, backends (`android.rs`, `linux/`, `input/`, `silent.rs`, `unsupported.rs`).
- `src/recorder/`: `Recorder`, `MicPermission`, level meter, backends (`android.rs`, `macos.rs`, `fake.rs`, `unsupported.rs`). Android AAC and WAV writers live in `android_file.rs`.
- `src/native_surface/`: zero-copy surface handles and `SurfaceFit`.
- `src/aaudio.rs`, `src/media_ndk.rs`: ownership boundaries for Android NDK audio streams, extractors, codecs, and muxers.

## Features
- `metal-backend` (default), `ogg-audio`, `web-video`.

## Integration & invariants
- Dependencies: `rune-core`, `rune-gpu`, `rune-image`, `rune-staging`. Users: `crates/rune` (re-exported).
- Decoding, audio output, and surface completion run on background threads; state transitions stay in explicit state machines (`video/phases/`, `audio/machine.rs`, `recorder/control.rs`).
- Platforms and feature builds without a backend must fall back to `unsupported.rs` without panicking or failing cross-compilation.
