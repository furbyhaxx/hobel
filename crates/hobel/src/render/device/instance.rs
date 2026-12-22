//! Backend instance configuration shared by surface and headless devices.

use super::Gpu;

impl Gpu {
    /// Builds a `wgpu::InstanceDescriptor` for `backends`. When `allow_noncompliant` is true,
    /// `ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER` is set so Vulkan drivers reporting conformance
    /// version `0.0.0.0` (such as Mesa Honeykrisp/Aurora on Apple silicon Linux) are enumerated.
    pub(super) fn instance_descriptor(
        backends: wgpu::Backends,
        allow_noncompliant: bool,
    ) -> wgpu::InstanceDescriptor {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = backends;
        descriptor.flags.remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
        if allow_noncompliant {
            descriptor.flags.insert(wgpu::InstanceFlags::ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER);
        }
        // An HWND's DXGI swapchain is opaque only; DirectComposition composites alpha on every GPU.
        // Honour `WGPU_DX12_PRESENTATION_SYSTEM` (`hwnd` enables RenderDoc and Wine/Proton).
        descriptor.backend_options.dx12.presentation_system = Self::dx12_swapchain_kind();
        // A window waits for room in its swap chain itself, in the loop rather than in
        // `acquire` (`window::slot`).
        descriptor.backend_options.dx12.latency_waitable_object = wgpu::Dx12UseFrameLatencyWaitableObject::DontWait;
        // Shipped `dxcompiler.dll` beside the executable by full path, else FXC (`d3dcompiler_47.dll`).
        descriptor.backend_options.dx12.shader_compiler = Self::dx12_compiler();
        descriptor
    }
}
