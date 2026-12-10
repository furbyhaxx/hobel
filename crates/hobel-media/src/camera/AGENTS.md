# Live camera

- Fence callbacks in `machine.rs`; publish or clear `NativeSurface` under the attempt lock, then call wakers outside it.
- Android Camera2 NDK and image reader symbols load dynamically (`android/api.rs`); no static camera-library imports. The host owns the runtime camera permission prompt.
- `web.rs` owns browser tracks and stops them on drop, including when a permission reply arrives after stop. Copy through `NativeSurface`'s existing web video importer.
