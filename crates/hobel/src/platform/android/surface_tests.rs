use super::{
    acquire_guarded, apply_alpha_config, apply_resize_config, choreographer_frame_target,
    select_surface_alpha, AcquireOutcome, SurfaceAlpha,
};
use crate::frame::host_step::Acquire;
use crate::platform::embed_frame::{EmbedSurfaceEvent, EmbedSurfaceHealth};
use crate::window::Missed;

#[test]
fn android_wide_color_requires_root_opt_in_and_display_support() {
    use crate::platform::android::stack::PageStack;
    use crate::{App, AppSpec, WindowSpec, el};

    static LINKS: crate::open_url::incoming::Inbox = crate::open_url::incoming::Inbox::new();
    let mut stack = PageStack::new(std::sync::Arc::new(|| {}), &LINKS);
    for requested in [false, true] {
        let app = App::new(AppSpec::new("Main", (360.0, 800.0), || (), |_, _| el())).wide_color(requested);
        stack.set_initial(vec![WindowSpec::from_app("main", app).into()]);
        assert!(!stack.wide_color(false));
        assert_eq!(stack.wide_color(true), requested);
    }
}

#[test]
fn android_wide_color_encodes_srgb_red_in_display_p3_before_premultiplication() {
    use crate::render::{Gpu, Offscreen, surface_alpha::AlphaSurface};

    let Some(gpu) = Gpu::test_headless() else { return };
    let target = Offscreen::with_format(&gpu.device, 1, 1, wgpu::TextureFormat::Rgba16Float);
    for straight in [false, true] {
        let conversion = AlphaSurface::display_p3(&gpu.device, (1, 1), straight);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let red = wgpu::Color { r: 0.5, g: 0.0, b: 0.0, a: 0.5 };
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &conversion.view, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(red), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        }));
        conversion.draw(&mut encoder, &target.view);
        target.copy(&mut encoder);
        gpu.queue.submit([encoder.finish()]);
        let bytes = target.read(&gpu.device);
        let scale = if straight { 1.0 } else { 0.5 };
        let expected = [0.91749 * scale, 0.20029 * scale, 0.13856 * scale, 0.5];
        for (i, want) in expected.into_iter().enumerate() {
            let got = half::f16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]).to_f32();
            assert!((got - want).abs() < 0.001, "channel {i}: got {got}, wanted {want}");
        }
    }
}

fn test_config(width: u32, height: u32) -> wgpu::SurfaceConfiguration {
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: wgpu::TextureFormat::Rgba8Unorm,
        width,
        height,
        present_mode: wgpu::PresentMode::Fifo,
        desired_maximum_frame_latency: 2,
        alpha_mode: wgpu::CompositeAlphaMode::Auto,
        view_formats: Vec::new(),
        color_space: Default::default(),
    }
}

#[test]
fn acquire_guarded_refuses_lost_gpu_without_touching_surface_or_reconfiguring() {
    let mut get_calls = 0usize;
    let mut reconfig_calls = 0usize;
    let got = acquire_guarded::<u32>(
        || true,
        true,
        || {
            get_calls += 1;
            AcquireOutcome::Ready(1)
        },
        || {
            reconfig_calls += 1;
            Ok(())
        },
    );
    assert!(matches!(got, Acquire::Missed(Missed::Unconfigured)));
    assert_eq!(get_calls, 0, "lost GPU must never call get_current_texture");
    assert_eq!(reconfig_calls, 0, "lost GPU must never call configure");
}

#[test]
fn acquire_guarded_stops_before_reconfigure_if_gpu_is_lost_during_acquire() {
    let lost = std::cell::Cell::new(false);
    let mut get_calls = 0usize;
    let mut reconfig_calls = 0usize;
    let got = acquire_guarded::<u32>(
        || lost.get(),
        true,
        || {
            get_calls += 1;
            lost.set(true);
            AcquireOutcome::OutdatedOrLost
        },
        || {
            reconfig_calls += 1;
            Ok(())
        },
    );
    assert!(matches!(got, Acquire::Missed(Missed::Unconfigured)));
    assert_eq!(get_calls, 1);
    assert_eq!(
        reconfig_calls, 0,
        "mid-acquire device loss must skip reconfiguration"
    );
}

#[test]
fn acquire_guarded_preserves_healthy_retry_and_miss_behaviour() {
    // Detached surface: Missed::Unconfigured without touching surface.
    let mut get_calls = 0usize;
    let detached = acquire_guarded::<u32>(
        || false,
        false,
        || {
            get_calls += 1;
            AcquireOutcome::Ready(1)
        },
        || Ok(()),
    );
    assert!(matches!(detached, Acquire::Missed(Missed::Unconfigured)));
    assert_eq!(get_calls, 0);

    // Healthy immediate ready.
    let ready = acquire_guarded(|| false, true, || AcquireOutcome::Ready(7u32), || Ok(()));
    assert!(matches!(ready, Acquire::Ready(7)));

    // Single Outdated -> reconfigure succeeds -> retry succeeds.
    let mut attempt = 0usize;
    let mut reconfig_calls = 0usize;
    let recovered = acquire_guarded(
        || false,
        true,
        || {
            attempt += 1;
            if attempt == 1 {
                AcquireOutcome::OutdatedOrLost
            } else {
                AcquireOutcome::Ready(9u32)
            }
        },
        || {
            reconfig_calls += 1;
            Ok(())
        },
    );
    assert!(matches!(recovered, Acquire::Ready(9)));
    assert_eq!(attempt, 2);
    assert_eq!(reconfig_calls, 1);

    // Persistent Outdated exhausts 1 retry and reports Missed::Outdated.
    let mut get_outdated = 0usize;
    let mut reconfig_outdated = 0usize;
    let exhausted = acquire_guarded::<u32>(
        || false,
        true,
        || {
            get_outdated += 1;
            AcquireOutcome::OutdatedOrLost
        },
        || {
            reconfig_outdated += 1;
            Ok(())
        },
    );
    assert!(matches!(exhausted, Acquire::Missed(Missed::Outdated)));
    assert_eq!(get_outdated, 2);
    assert_eq!(reconfig_outdated, 2);

    // Reconfigure failure reports Missed::Unconfigured immediately.
    let failed = acquire_guarded::<u32>(
        || false,
        true,
        || AcquireOutcome::OutdatedOrLost,
        || Err("configure refused".into()),
    );
    assert!(matches!(failed, Acquire::Missed(Missed::Unconfigured)));

    // Other (Timeout/Occluded/Validation) reports Missed::Timeout.
    let timeout = acquire_guarded::<u32>(|| false, true, || AcquireOutcome::Other, || Ok(()));
    assert!(matches!(timeout, Acquire::Missed(Missed::Timeout)));
}

#[test]
fn apply_resize_config_keeps_previous_dimensions_when_configure_fails() {
    let mut config = test_config(1080, 1920);
    let mut health = EmbedSurfaceHealth::default();
    health.step(EmbedSurfaceEvent::Missed(Missed::Unconfigured));
    assert_eq!(health, EmbedSurfaceHealth::GaveUp);

    let mut seen_candidate = None;
    let res = apply_resize_config(&mut config, &mut health, (1440, 2560), |candidate| {
        seen_candidate = Some((candidate.width, candidate.height));
        Err("swapchain refused 1440x2560".into())
    });

    assert!(res.is_err());
    assert_eq!(
        seen_candidate,
        Some((1440, 2560)),
        "configure must be called with candidate dimensions"
    );
    assert_eq!(
        (config.width, config.height),
        (1080, 1920),
        "rejected dimensions must not be stored in config"
    );
    assert_eq!(
        health,
        EmbedSurfaceHealth::GaveUp,
        "failed resize must not falsely reset GaveUp health"
    );
}

#[test]
fn apply_resize_config_commits_accepted_dimensions_and_skips_unchanged_size() {
    let mut config = test_config(1080, 1920);
    let mut health = EmbedSurfaceHealth::default();
    health.step(EmbedSurfaceEvent::Missed(Missed::Unconfigured));
    assert_eq!(health, EmbedSurfaceHealth::GaveUp);

    // Same dimensions: skips configure and resets surface health to Ready.
    let mut configure_calls = 0usize;
    let same = apply_resize_config(&mut config, &mut health, (1080, 1920), |_| {
        configure_calls += 1;
        Ok(())
    });
    assert!(same.is_ok());
    assert_eq!(configure_calls, 0);
    assert_eq!(health, EmbedSurfaceHealth::Ready);

    // New dimensions accepted: commits candidate dimensions and resets health to Ready.
    health.step(EmbedSurfaceEvent::Missed(Missed::Unconfigured));
    let accepted = apply_resize_config(&mut config, &mut health, (1440, 2560), |candidate| {
        configure_calls += 1;
        assert_eq!((candidate.width, candidate.height), (1440, 2560));
        Ok(())
    });
    assert!(accepted.is_ok());
    assert_eq!(configure_calls, 1);
    assert_eq!((config.width, config.height), (1440, 2560));
    assert_eq!(health, EmbedSurfaceHealth::Ready);
}

#[test]
fn select_surface_alpha_follows_transparent_option_and_backend() {
    use wgpu::{Backend, CompositeAlphaMode};

    // Opaque default keeps Auto on both Vulkan and GLES even when a translucent mode is offered.
    assert_eq!(
        select_surface_alpha(
            CompositeAlphaMode::Auto,
            Some(CompositeAlphaMode::PreMultiplied),
            Backend::Vulkan,
            false,
        ),
        SurfaceAlpha {
            mode: CompositeAlphaMode::Auto,
            transparent: false
        },
    );
    assert_eq!(
        select_surface_alpha(CompositeAlphaMode::Auto, None, Backend::Gl, false),
        SurfaceAlpha {
            mode: CompositeAlphaMode::Auto,
            transparent: false
        },
    );

    // Transparent Vulkan takes the offered translucent mode (PreMultiplied, PostMultiplied, or
    // Inherit), and falls back to opaque when the driver advertises none.
    for offered in [
        CompositeAlphaMode::PreMultiplied,
        CompositeAlphaMode::PostMultiplied,
        CompositeAlphaMode::Inherit,
    ] {
        assert_eq!(
            select_surface_alpha(
                CompositeAlphaMode::Auto,
                Some(offered),
                Backend::Vulkan,
                true
            ),
            SurfaceAlpha {
                mode: offered,
                transparent: true
            },
        );
    }
    assert_eq!(
        select_surface_alpha(CompositeAlphaMode::Auto, None, Backend::Vulkan, true),
        SurfaceAlpha {
            mode: CompositeAlphaMode::Auto,
            transparent: false
        },
    );

    // Transparent GLES keeps Auto (wgpu-hal advertises only [Opaque]) while keeping runtime
    // transparency enabled so EGL RGBA8888 / SurfaceFlinger composites alpha.
    assert_eq!(
        select_surface_alpha(CompositeAlphaMode::Auto, None, Backend::Gl, true),
        SurfaceAlpha {
            mode: CompositeAlphaMode::Auto,
            transparent: true
        },
    );
}

#[test]
fn apply_alpha_config_commits_accepted_mode_and_preserves_prior_on_refusal() {
    use wgpu::CompositeAlphaMode;

    let mut config = test_config(1080, 1920);
    assert_eq!(config.alpha_mode, CompositeAlphaMode::Auto);

    // Unchanged alpha mode skips reconfiguration.
    let mut calls = 0usize;
    let same = apply_alpha_config(
        &mut config,
        SurfaceAlpha {
            mode: CompositeAlphaMode::Auto,
            transparent: false,
        },
        |_| {
            calls += 1;
            Ok(())
        },
    );
    assert!(same.is_ok());
    assert_eq!(calls, 0);

    // Refused reconfiguration keeps the prior alpha mode.
    let refused = apply_alpha_config(
        &mut config,
        SurfaceAlpha {
            mode: CompositeAlphaMode::PreMultiplied,
            transparent: true,
        },
        |candidate| {
            calls += 1;
            assert_eq!(candidate.alpha_mode, CompositeAlphaMode::PreMultiplied);
            Err("swapchain refused alpha mode".into())
        },
    );
    assert!(refused.is_err());
    assert_eq!(calls, 1);
    assert_eq!(config.alpha_mode, CompositeAlphaMode::Auto);

    // Accepted reconfiguration commits the new alpha mode.
    let accepted = apply_alpha_config(
        &mut config,
        SurfaceAlpha {
            mode: CompositeAlphaMode::PreMultiplied,
            transparent: true,
        },
        |candidate| {
            calls += 1;
            assert_eq!(candidate.alpha_mode, CompositeAlphaMode::PreMultiplied);
            Ok(())
        },
    );
    assert!(accepted.is_ok());
    assert_eq!(calls, 2);
    assert_eq!(config.alpha_mode, CompositeAlphaMode::PreMultiplied);
}

#[test]
fn choreographer_frame_target_clamps_lead_lag_and_monotonicity() {
    use std::time::Duration;

    let base = crate::time::now() + Duration::from_secs(1);
    let now_ns = 10_000_000_000i64;

    // Invalid timestamp falls back to now.
    assert_eq!(choreographer_frame_target(0, base, now_ns, None), base);
    assert_eq!(choreographer_frame_target(-5, base, now_ns, None), base);

    // Normal vsync slightly behind now (typical UI-thread callback latency of 2 ms) shifts back by 2 ms.
    let vsync_behind = choreographer_frame_target(now_ns - 2_000_000, base, now_ns, None);
    assert_eq!(base.duration_since(vsync_behind), Duration::from_millis(2));

    // Normal vsync slightly ahead (3 ms lead) shifts forward by 3 ms.
    let vsync_ahead = choreographer_frame_target(now_ns + 3_000_000, base, now_ns, None);
    assert_eq!(vsync_ahead.duration_since(base), Duration::from_millis(3));

    // Wildly stale or future timestamps clamp to ±50 ms.
    let clamped_back = choreographer_frame_target(now_ns - 500_000_000, base, now_ns, None);
    assert_eq!(base.duration_since(clamped_back), Duration::from_millis(50));
    let clamped_ahead = choreographer_frame_target(now_ns + 500_000_000, base, now_ns, None);
    assert_eq!(
        clamped_ahead.duration_since(base),
        Duration::from_millis(50)
    );

    // Monotonicity: never regresses below the previous frame target.
    let prev = base + Duration::from_millis(10);
    assert_eq!(
        choreographer_frame_target(now_ns - 1_000_000, base, now_ns, Some(prev)),
        prev
    );
}
