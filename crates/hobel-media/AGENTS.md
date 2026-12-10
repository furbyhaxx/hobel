# AGENTS.md — hobel-media

Video and audio playback, zero-copy native video surfaces, live camera capture, and microphone recording.

## Layout
- `src/video/`: `Player`, `Video`, `Thumbnails`, playback phase state machines (`phases/`), `nv12.rs`, `pcm.rs`, backends (`android/`, `macos/`, `windows/`, `web/`, `unsupported.rs`).
- `src/audio/`: `AudioOutput`, ring buffers (`buffer.rs`), audio state machine (`machine.rs`), worker thread, backends (`android.rs`, `linux/`, `input/`, `silent.rs`, `unsupported.rs`).
- `src/audio/route/`: output device enumeration and selection. See its AGENTS.md for platform scope.
- `src/camera/`: `CameraStream`, attempt-fenced capture into `NativeSurface`. See its AGENTS.md for backend contracts.
- `src/recorder/`: `Recorder`, `MicPermission`, level meter, backends (`android.rs`, `macos.rs`, `fake.rs`, `unsupported.rs`). Android AAC and WAV writers live in `android_file.rs`.
- `src/native_surface/`: zero-copy surface handles and `SurfaceFit`.
- `src/aaudio.rs`, `src/media_ndk.rs`: ownership boundaries for Android NDK audio streams, extractors, codecs, and muxers.

## Features
- `metal-backend` (default), `ogg-audio`, `web-video`.

## Integration & invariants
- Dependencies: `hobel-core`, `hobel-gpu`, `hobel-image`, `hobel-staging`. `crates/hobel` re-exports playback and recording; camera and route APIs are in `hobel-media`.
- Decoding, audio output, and surface completion run on background threads; state transitions stay in explicit state machines (`video/phases/`, `audio/machine.rs`, `recorder/control.rs`).
- Platforms and feature builds without a backend must fall back to `unsupported.rs` without panicking or failing cross-compilation.
