# Audio routes

- `linux.rs` enumerates PulseAudio/PipeWire sinks and selectable ports, then sets the port and sink default. Reuse `audio/linux`'s dynamic loader. Do not spawn a daemon or require an external command.
- `android.rs` takes a Java `Context` through `register_jni` for `AudioManager.getDevices`. Selection applies to Hobel's AAudio PCM output, not all device playback. IDs are valid only while reported by the backend.
