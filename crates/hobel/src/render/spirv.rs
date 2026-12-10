//! Precompiled SPIR-V loader for Hobel's core Classic and Windfoil uber shaders on Vulkan
//! (Linux and Android).
//!
//! `build.rs` compiles `clip.wgsl + shader.wgsl` (Classic) and `+ outline.wgsl` (Windfoil) with
//! Naga's SPIR-V 1.0 backend directly into `$OUT_DIR/uber_{classic,windfoil}.spv` on every build,
//! so the embedded bytecode is always in lockstep with the current WGSL and Naga version without
//! manual regeneration. On Vulkan devices supporting `wgpu::Features::PASSTHROUGH_SHADERS`,
//! passing the precompiled SPIR-V skips runtime WGSL parsing, validation, and Naga IR lowering.
//! Any refusal falls back transparently to runtime WGSL compilation.

#![allow(unsafe_code)]

use std::borrow::Cow;

use super::dxbc::Shaders;

#[cfg(any(target_os = "linux", target_os = "android"))]
const CLASSIC_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/uber_classic.spv"));

#[cfg(any(target_os = "linux", target_os = "android"))]
const WINDFOIL_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/uber_windfoil.spv"));

#[cfg(any(target_os = "linux", target_os = "android"))]
fn enabled() -> bool {
    !hobel_core::env::flag("HOBEL_DISABLE_SPIRV")
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn bytes_to_words(bytes: &[u8]) -> Option<Vec<u32>> {
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return None;
    }
    let mut words = Vec::with_capacity(bytes.len() / 4);
    for chunk in bytes.chunks_exact(4) {
        words.push(u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Some(words)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn try_load<T>(
    device: &wgpu::Device,
    label: &'static str,
    bytes: &[u8],
    make_pipeline: impl FnOnce(&Shaders) -> T,
) -> Option<(Shaders, T)> {
    if !enabled()
        || device.adapter_info().backend != wgpu::Backend::Vulkan
        || !device
            .features()
            .contains(wgpu::Features::PASSTHROUGH_SHADERS)
    {
        return None;
    }
    let words = bytes_to_words(bytes)?;
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    // SAFETY: `words` is Naga-validated SPIR-V 1.0 generated directly from this build's exact
    // WGSL sources in `build.rs` with full bounds checks and loop bounding enabled, and matches
    // the uber pipeline's exact bind-group and vertex layouts.
    let module = unsafe {
        device.create_shader_module_passthrough(wgpu::ShaderModuleDescriptorPassthrough {
            label: Some(label),
            entry_points: Cow::Borrowed(&[
                wgpu::PassthroughShaderEntryPoint {
                    name: Cow::Borrowed("vs"),
                    workgroup_size: (0, 0, 0),
                },
                wgpu::PassthroughShaderEntryPoint {
                    name: Cow::Borrowed("fs"),
                    workgroup_size: (0, 0, 0),
                },
            ]),
            spirv: Some(Cow::Owned(words)),
            ..Default::default()
        })
    };
    let shaders = Shaders::one(module);
    let pipeline = make_pipeline(&shaders);
    let refused = pollster::block_on(internal.pop()).or(pollster::block_on(validation.pop()));
    if refused.is_some() {
        return None;
    }
    Some((shaders, pipeline))
}

/// Loads the build-time precompiled SPIR-V Classic uber shader on Vulkan, or `None` to fall back
/// to WGSL.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub(super) fn load_classic<T>(
    device: &wgpu::Device,
    make_pipeline: impl FnOnce(&Shaders) -> T,
) -> Option<(Shaders, T)> {
    try_load(device, "uber classic spirv", CLASSIC_SPV, make_pipeline)
}

/// Loads the build-time precompiled SPIR-V Windfoil uber shader on Vulkan, or `None` to fall back
/// to WGSL.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub(super) fn load_windfoil<T>(
    device: &wgpu::Device,
    make_pipeline: impl FnOnce(&Shaders) -> T,
) -> Option<(Shaders, T)> {
    try_load(device, "uber windfoil spirv", WINDFOIL_SPV, make_pipeline)
}

#[cfg(all(test, any(target_os = "linux", target_os = "android")))]
mod tests {
    use super::*;

    #[test]
    fn embedded_spirv_has_valid_magic_word() {
        const SPIRV_MAGIC: u32 = 0x0723_0203;
        for (name, bytes) in [("classic", CLASSIC_SPV), ("windfoil", WINDFOIL_SPV)] {
            let words = bytes_to_words(bytes).expect("aligned non-empty SPIR-V");
            assert_eq!(words[0], SPIRV_MAGIC, "{name} SPIR-V magic mismatch");
            assert!(words.len() > 100, "{name} SPIR-V unexpectedly short");
        }
    }
}
