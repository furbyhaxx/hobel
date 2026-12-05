# AGENTS.md — rune-media

Video and audio playback, zero-copy native video surfaces (`IOSurface`, D3D shared textures, Linux dmabufs), and microphone audio recording.

## Layout
- `src/video/`: `Player`, `Video`, `Thumbnails`, playback phase state machines (`phases/`), `nv12.rs`, `pcm.rs`, backends (`macos/`, `windows/`, `web/`, `unsupported.rs`).
- `src/audio/`: `AudioOutput`, ring buffers (`buffer.rs`), audio state machine (`machine.rs`), worker thread, backends (`linux/`, `input/`, `silent.rs`, `unsupported.rs`).
- `src/recorder/`: `Recorder`, `MicPermission`, level meter, backends (`macos.rs`, `fake.rs`, `unsupported.rs`).
- `src/native_surface/`: zero-copy surface handles and `SurfaceFit`.

## Features
- `metal-backend` (default), `ogg-audio`, `web-video`.

## Integration & invariants
- Dependencies: `rune-core`, `rune-gpu`, `rune-image`, `rune-staging`. Users: `crates/rune` (re-exported).
- Decoding, audio output, and surface completion run on background threads; state transitions stay in explicit state machines (`video/phases/`, `audio/machine.rs`, `recorder/control.rs`).
- Platforms without a backend must cleanly fall back to `unsupported.rs` without panicking or failing cross-compilation (including `wasm32`, iOS, Android).
