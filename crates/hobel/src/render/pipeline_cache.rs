//! Persistent on-disk `wgpu::PipelineCache` for Vulkan (Android and Linux) and backends
//! advertising `wgpu::Features::PIPELINE_CACHE`.
//!
//! Loaded once during device setup (never inside the frame loop) and written atomically on a
//! background thread after pipelines finish compiling or on teardown so cold launches skip
//! redundant WGSL -> driver ISA compilation.

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, OnceLock};

    use super::super::uber_wgsl;

    /// Format header + version for persisted pipeline cache blobs.
    const MAGIC: &[u8; 8] = b"HOBLPC01";

    struct Entry {
        cache: Arc<wgpu::PipelineCache>,
        path: Option<PathBuf>,
        key: [u8; 32],
    }

    struct LiveCaches {
        entries: Vec<(wgpu::Device, Entry)>,
    }

    static LIVE: OnceLock<Mutex<LiveCaches>> = OnceLock::new();

    fn live() -> &'static Mutex<LiveCaches> {
        LIVE.get_or_init(|| {
            Mutex::new(LiveCaches {
                entries: Vec::new(),
            })
        })
    }

    pub(crate) fn cache_key(info: &wgpu::AdapterInfo) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(MAGIC);
        hasher.update(&info.vendor.to_le_bytes());
        hasher.update(&info.device.to_le_bytes());
        hasher.update(&[info.backend as u8]);
        hasher.update(info.name.as_bytes());
        hasher.update(b"\0");
        hasher.update(info.driver.as_bytes());
        hasher.update(b"\0");
        hasher.update(info.driver_info.as_bytes());
        hasher.update(b"\0");
        hasher.update(uber_wgsl::CLASSIC_BLAKE3.as_bytes());
        hasher.update(uber_wgsl::WINDFOIL_BLAKE3.as_bytes());
        *hasher.finalize().as_bytes()
    }

    fn cache_path(key: &[u8; 32]) -> Option<PathBuf> {
        if cfg!(test) {
            return None;
        }
        if hobel_core::env::var("HOBEL_PIPELINE_CACHE").as_deref() == Some("0") {
            return None;
        }
        let dirs = hobel_core::dirs::AppDirs::new("hobel-gpu")?;
        let mut hex = String::with_capacity(16);
        for b in &key[..8] {
            use std::fmt::Write as _;
            write!(&mut hex, "{b:02x}").ok();
        }
        Some(dirs.cache().join(format!("pipeline-cache-{hex}.bin")))
    }

    pub(crate) fn decode_blob<'a>(raw: &'a [u8], key: &[u8; 32]) -> Option<&'a [u8]> {
        let body = raw
            .strip_prefix(MAGIC.as_slice())?
            .strip_prefix(key.as_slice())?;
        (!body.is_empty()).then_some(body)
    }

    pub(crate) fn encode_blob(key: &[u8; 32], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(MAGIC.len() + key.len() + data.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(key);
        out.extend_from_slice(data);
        out
    }

    fn read_disk(path: &PathBuf, key: &[u8; 32]) -> Option<Vec<u8>> {
        let raw = std::fs::read(path).ok()?;
        decode_blob(&raw, key).map(<[u8]>::to_vec)
    }

    /// Initializes and registers a `wgpu::PipelineCache` for `device` when `PIPELINE_CACHE` is
    /// enabled on `device`. Called once at device creation, never inside the frame loop.
    #[allow(unsafe_code)]
    pub(crate) fn init_for_device(adapter: &wgpu::Adapter, device: &wgpu::Device) {
        if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
            return;
        }
        let info = adapter.get_info();
        // Native Apple Metal already uses precompiled `.metallib` and has its own cache path;
        // persist pipeline caches primarily for Vulkan (Android/Linux) and other wgpu backends.
        if info.backend == wgpu::Backend::Metal {
            return;
        }
        let key = cache_key(&info);
        let path = cache_path(&key);
        let initial = path.as_ref().and_then(|p| read_disk(p, &key));
        // SAFETY: `fallback: true` guarantees wgpu/Vulkan ignores stale or corrupt driver blobs
        // and starts an empty cache instead of failing or misbehaving.
        let cache = unsafe {
            device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
                label: Some("hobel pipeline cache"),
                data: initial.as_deref(),
                fallback: true,
            })
        };
        let mut guard = live().lock().unwrap_or_else(|e| e.into_inner());
        guard.entries.retain(|(d, _)| d != device);
        // Bound the table in case tests create many ephemeral devices.
        if guard.entries.len() >= 8 {
            guard.entries.remove(0);
        }
        guard.entries.push((
            device.clone(),
            Entry {
                cache: Arc::new(cache),
                path,
                key,
            },
        ));
    }

    /// Returns the registered `PipelineCache` for `device`, if any.
    pub(crate) fn get(device: &wgpu::Device) -> Option<Arc<wgpu::PipelineCache>> {
        let guard = live().lock().unwrap_or_else(|e| e.into_inner());
        guard
            .entries
            .iter()
            .find(|(d, _)| d == device)
            .map(|(_, e)| Arc::clone(&e.cache))
    }

    /// Spawns a low-overhead background write of `device`'s current pipeline cache bytes to disk.
    /// Never performs file I/O on the calling (UI) thread.
    pub(crate) fn persist_async(device: &wgpu::Device) {
        let target = {
            let guard = live().lock().unwrap_or_else(|e| e.into_inner());
            guard
                .entries
                .iter()
                .find(|(d, _)| d == device)
                .and_then(|(_, e)| e.path.clone().map(|p| (Arc::clone(&e.cache), p, e.key)))
        };
        let Some((cache, path, key)) = target else {
            return;
        };
        std::thread::Builder::new()
            .name("hobel-pipeline-cache-save".into())
            .spawn(move || {
                let Some(data) = cache.get_data() else {
                    return;
                };
                if data.is_empty() {
                    return;
                }
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).ok();
                }
                let out = encode_blob(&key, &data);
                let tmp = path.with_extension("tmp");
                if std::fs::write(&tmp, &out).is_ok() {
                    std::fs::rename(&tmp, &path).ok();
                }
            })
            .ok();
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use imp::{get, init_for_device, persist_async};

#[cfg(target_arch = "wasm32")]
pub(crate) fn get(_device: &wgpu::Device) -> Option<std::sync::Arc<wgpu::PipelineCache>> {
    None
}

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
pub(crate) fn persist_async(_device: &wgpu::Device) {}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::imp::{decode_blob, encode_blob};

    #[test]
    fn blob_roundtrip_rejects_wrong_key_or_empty_payload() {
        let key = [0x5Au8; 32];
        let other = [0xA5u8; 32];
        let blob = encode_blob(&key, b"vk-cache-bytes");
        assert_eq!(decode_blob(&blob, &key), Some(&b"vk-cache-bytes"[..]));
        assert_eq!(decode_blob(&blob, &other), None);
        assert_eq!(decode_blob(&encode_blob(&key, b""), &key), None);
        assert_eq!(decode_blob(b"corrupt", &key), None);
    }
}
