//! Build-time WGSL → SPIR-V precompilation for Vulkan targets (Linux & Android).
//!
//! Translates Hobel's core Classic and Windfoil uber shaders once during `cargo build` using Naga's
//! SPIR-V 1.0 backend (the lowest common denominator supported by every Vulkan 1.0–1.3 driver,
//! matching `wgpu-hal`'s default vertex/fragment binding model). At runtime, Vulkan devices with
//! `wgpu::Features::PASSTHROUGH_SHADERS` pass the precompiled SPIR-V straight to
//! `vkCreateShaderModule` (combined with `VkPipelineCache`), skipping runtime WGSL lexing,
//! parsing, Naga validation, and SPIR-V codegen completely on cold start.

use std::path::Path;

use naga::back::spv;
use naga::front::wgsl;
use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};
use naga::valid::{Capabilities, ValidationFlags, Validator};

/// Compiles `wgsl_src` to SPIR-V words (`Vec<u8>`, little-endian u32 words) suitable for Vulkan
/// 1.0+ devices via `wgpu::Device::create_shader_module_passthrough`.
pub fn compile_wgsl_to_spv_bytes(name: &str, wgsl_src: &str) -> Vec<u8> {
    let module = wgsl::parse_str(wgsl_src).unwrap_or_else(|e| {
        panic!(
            "build.rs: {name} WGSL parse failed:\n{}",
            e.emit_to_string(wgsl_src)
        )
    });
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("build.rs: {name} WGSL validation failed: {e}"));
    // Match `vendor/wgpu-hal/src/vulkan/adapter.rs`: Vulkan uses a negative-height viewport so
    // `ADJUST_COORDINATE_SPACE` must stay off, and `LABEL_VARYINGS` stays off for Qualcomm Adreno
    // compatibility.
    let flags = spv::WriterFlags::FORCE_POINT_SIZE;
    let options = spv::Options {
        lang_version: (1, 0),
        flags,
        capabilities: Some(
            [
                spv::Capability::Shader,
                spv::Capability::Matrix,
                spv::Capability::Sampled1D,
                spv::Capability::Image1D,
                spv::Capability::ImageQuery,
                spv::Capability::DerivativeControl,
            ]
            .into_iter()
            .collect(),
        ),
        bounds_check_policies: BoundsCheckPolicies {
            index: BoundsCheckPolicy::Restrict,
            buffer: BoundsCheckPolicy::Restrict,
            image_load: BoundsCheckPolicy::Restrict,
            binding_array: BoundsCheckPolicy::Unchecked,
        },
        zero_initialize_workgroup_memory: spv::ZeroInitializeWorkgroupMemoryMode::Polyfill,
        force_loop_bounding: true,
        emit_int_div_checks: true,
        ..spv::Options::default()
    };
    let words = spv::write_vec(&module, &info, &options, None)
        .unwrap_or_else(|e| panic!("build.rs: {name} SPIR-V codegen failed: {e}"));
    let mut bytes = Vec::with_capacity(words.len() * 4);
    for w in words {
        bytes.extend_from_slice(&w.to_ne_bytes());
    }
    bytes
}

/// Emits precompiled SPIR-V binaries into `out_dir` for Vulkan targets (`linux`, `android`) so
/// runtime startup skips WGSL parsing and Naga IR lowering.
pub fn emit_vulkan_spirv(out_dir: &Path, classic: &str, windfoil: &str) {
    let is_vulkan_target = matches!(
        std::env::var_os("CARGO_CFG_TARGET_OS")
            .as_deref()
            .and_then(std::ffi::OsStr::to_str),
        Some("linux" | "android")
    );
    if !is_vulkan_target {
        return;
    }
    let classic_spv = compile_wgsl_to_spv_bytes("classic", classic);
    std::fs::write(out_dir.join("uber_classic.spv"), &classic_spv)
        .unwrap_or_else(|e| panic!("uber_classic.spv: {e}"));
    let windfoil_spv = compile_wgsl_to_spv_bytes("windfoil", windfoil);
    std::fs::write(out_dir.join("uber_windfoil.spv"), &windfoil_spv)
        .unwrap_or_else(|e| panic!("uber_windfoil.spv: {e}"));
}
