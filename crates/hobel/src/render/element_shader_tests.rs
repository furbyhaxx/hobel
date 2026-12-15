use super::*;
use crate::color::srgb_decode;
use crate::render::cpu_boot::{CpuPainter, Scene as CpuScene, Target as CpuTarget};
use crate::render::{Gpu, Offscreen, Renderer, OFFSCREEN_FORMAT};
use crate::runtime::AnimSource;
use crate::window::damage::{Damage, GlyphAtlas, Plan};
use crate::{el, Color, Cx, El, ElementShader, Env, Live, Runtime, ShaderSpec, ShaderUniforms};

const INVERT_WGSL: &str = r#"
@fragment
fn fs_main(in: HobelShaderIn) -> @location(0) vec4<f32> {
    let c = hobel_sample_srgb(in.uv);
    return hobel_from_srgb(vec4<f32>(1.0 - c.rgb, c.a));
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CheckedParams {
    color: [f32; 4],
}

impl crate::ShaderParams for CheckedParams {
    const FIELDS: &'static [crate::ShaderParamField] = &[crate::ShaderParamField {
        name: "color",
        ty: "vec4<f32>",
        offset: 0,
        size: 16,
    }];
}

#[test]
fn checked_params_validate_before_upload() {
    let shader = ElementShader::new(INVERT_WGSL)
        .params(&CheckedParams {
            color: [0.25, 0.5, 0.75, 1.0],
        })
        .unwrap();
    assert_eq!(shader.uniform_data().resolve().0[0], [0.25, 0.5, 0.75, 1.0]);

    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct Bad([f32; 4]);
    impl crate::ShaderParams for Bad {
        const FIELDS: &'static [crate::ShaderParamField] = &[crate::ShaderParamField {
            name: "color",
            ty: "vec4<f32>",
            offset: 4,
            size: 16,
        }];
        fn validate_layout() -> Result<(), String> {
            Ok(())
        }
    }
    let error = ElementShader::new(INVERT_WGSL)
        .params(&Bad([0.0; 4]))
        .unwrap_err();
    assert!(error.contains("color"));
}

#[test]
fn checked_params_accept_the_full_uniform_capacity() {
    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct Wide {
        first: [f32; 4],
        padding: [[f32; 4]; 14],
        last: [f32; 4],
    }
    impl crate::ShaderParams for Wide {
        const FIELDS: &'static [crate::ShaderParamField] = &[
            crate::ShaderParamField {
                name: "first",
                ty: "vec4<f32>",
                offset: 0,
                size: 16,
            },
            crate::ShaderParamField {
                name: "last",
                ty: "vec4<f32>",
                offset: 240,
                size: 16,
            },
        ];
    }
    let shader = ElementShader::new(INVERT_WGSL)
        .params(&Wide {
            first: [0.0; 4],
            padding: [[0.0; 4]; 14],
            last: [1.0, 2.0, 3.0, 4.0],
        })
        .unwrap();
    let (params, count) = shader.uniform_data().resolve();
    assert_eq!(count, 64);
    assert_eq!(params[15], [1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn checked_params_reject_unpadded_vec3_struct() {
    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct Unpadded([f32; 3]);
    impl crate::ShaderParams for Unpadded {
        const FIELDS: &'static [crate::ShaderParamField] = &[crate::ShaderParamField {
            name: "color",
            ty: "vec3<f32>",
            offset: 0,
            size: 12,
        }];
    }
    let error = ElementShader::new(INVERT_WGSL)
        .params(&Unpadded([0.0; 3]))
        .unwrap_err();
    assert!(error.contains("alignment 16"), "{error}");
}

#[test]
fn gpu_filter_reach_keeps_offscreen_source_pixels() {
    let Some(gpu) = Gpu::test_headless() else {
        return;
    };
    fn view(reach: &f32, _: &mut Cx<f32>) -> El {
        let shader = ShaderSpec::new(
            r#"
            @fragment fn fs_main(input: HobelShaderIn) -> @location(0) vec4<f32> {
                return hobel_sample(input.uv - vec2<f32>(12.0 / u_hobel.pixel_size.x, 0.0));
            }
        "#,
        )
        .filter_reach(*reach);
        el().size(64.0, 32.0).clip_soft(0.0).child(
            el().absolute(-20.0, 0.0)
                .size(60.0, 20.0)
                .shader(ElementShader::new(shader))
                .child(el().absolute(0.0, 0.0).size(16.0, 20.0).fill(Color::WHITE)),
        )
    }
    let mut rt = Runtime::new(0.0, view, (64.0, 32.0), Env::new(true, 1.0));
    rt.transparent = true;
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    let target = Offscreen::new(&gpu.device, 64, 32);
    rt.frame(0.0);
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    assert_eq!(pixel_at(&target.read(&gpu.device), 64, 1, 10), [0; 4]);
    rt.update(|reach, _| *reach = 12.0);
    rt.frame(0.0);
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    assert_rgba_near(
        pixel_at(&target.read(&gpu.device), 64, 1, 10),
        [255, 255, 255, 255],
        3,
        "offscreen source",
    );
}

const LIVE_TINT_WGSL: &str = r#"
@fragment
fn fs_main(in: HobelShaderIn) -> @location(0) vec4<f32> {
    let c = hobel_sample_srgb(in.uv);
    let amount = clamp(hobel_param(0u), 0.0, 1.0);
    let tint = vec3<f32>(hobel_param(1u), hobel_param(2u), hobel_param(3u));
    let out_rgb = mix(c.rgb, tint, amount);
    return hobel_from_srgb(vec4<f32>(out_rgb, c.a));
}
"#;

const CLOCK_RED_WGSL: &str = r#"
@fragment
fn fs_main(_in: HobelShaderIn) -> @location(0) vec4<f32> {
    let r = clamp(u_hobel.time, 0.0, 1.0);
    return hobel_from_srgb(vec4<f32>(r, 0.0, 0.0, 1.0));
}
"#;

fn srgb_color(r: f32, g: f32, b: f32) -> Color {
    Color {
        r: srgb_decode(r),
        g: srgb_decode(g),
        b: srgb_decode(b),
        a: 1.0,
    }
}

fn pixel_at(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

fn assert_rgba_near(actual: [u8; 4], expected: [u8; 4], tol: u8, label: &str) {
    for ch in 0..4 {
        let diff = actual[ch].abs_diff(expected[ch]);
        assert!(
            diff <= tol,
            "{label}: channel {ch} actual={actual:?} expected={expected:?} (diff {diff} > {tol})"
        );
    }
}

#[test]
fn shader_spec_content_hash_and_equality() {
    let a = ShaderSpec::new(INVERT_WGSL);
    let b = ShaderSpec::new(INVERT_WGSL.to_string());
    let c = ShaderSpec::with_entry_point(INVERT_WGSL, "custom_fs");
    let d = ShaderSpec::new(LIVE_TINT_WGSL);
    assert_eq!(a, b);
    assert_eq!(a.content_hash(), b.content_hash());
    assert_ne!(a, c);
    assert_ne!(a.content_hash(), c.content_hash());
    assert_ne!(a, d);
    assert_ne!(a.content_hash(), d.content_hash());
    assert_eq!(a.entry_point(), "fs_main");
    assert_eq!(c.entry_point(), "custom_fs");
}

#[test]
fn shader_uniforms_packing_bytes_and_capacity() {
    let raw = [0.25f32.to_le_bytes(), 0.75f32.to_le_bytes()].concat();
    let u = ShaderUniforms::new()
        .f32(1.5)
        .vec2([2.0, 3.0])
        .vec4([4.0, 5.0, 6.0, 7.0])
        .color(Color {
            r: 0.1,
            g: 0.2,
            b: 0.3,
            a: 0.9,
        })
        .bytes(&raw);
    assert_eq!(u.len(), 13);
    assert!(!u.is_empty());
    assert!(!u.has_live());
    let (params, count) = u.resolve();
    assert_eq!(count, 13);
    assert_eq!(params[0], [1.5, 2.0, 3.0, 4.0]);
    assert_eq!(params[1], [5.0, 6.0, 7.0, 0.1]);
    assert_eq!(params[2], [0.2, 0.3, 0.9, 0.25]);
    assert_eq!(params[3][0], 0.75);

    // Pushing past capacity clamps cleanly at 64 floats (256 bytes).
    let mut full = ShaderUniforms::new();
    for i in 0..80 {
        full = full.f32(i as f32);
    }
    assert_eq!(full.len(), crate::MAX_SHADER_UNIFORM_FLOATS);
    let (params, count) = full.resolve();
    assert_eq!(count, crate::MAX_SHADER_UNIFORM_FLOATS as u32);
    assert_eq!(params[15][3], 63.0);
}

#[test]
fn live_uniforms_update_without_view_rebuild() {
    struct State {
        mix: Live<f32>,
        tint: Live<[f32; 4]>,
    }
    fn view(s: &State, _: &mut Cx<State>) -> El {
        let shader = ElementShader::new(LIVE_TINT_WGSL)
            .live_f32(&s.mix)
            .live_vec4(&s.tint);
        el().size(40.0, 30.0)
            .fill(Color::WHITE)
            .shader(shader)
            .on_press_tx(|s: &mut State, tx| {
                s.mix.set(0.8);
                s.tint.set([0.2, 0.6, 0.9, 1.0]);
                tx.live_only();
            })
    }
    let state = State {
        mix: Live::new(0.25),
        tint: Live::new([1.0, 0.0, 0.0, 1.0]),
    };
    let mut rt = Runtime::new(state, view, (64.0, 64.0), Env::new(true, 1.0));
    rt.check_live_only(false);
    assert!(
        !rt.frame(0.0),
        "static shader with Live values rests when unchanged"
    );
    let commits = rt.stats.commits;
    assert_eq!(rt.core().element_shaders().len(), 1);
    let d0 = rt.core().element_shaders()[0].clone();
    assert_eq!(d0.param_count, 5);
    assert_eq!(d0.params[0], [0.25, 1.0, 0.0, 0.0]);
    assert_eq!(d0.params[1][0], 1.0);

    // Press triggers Tx::live_only() -> updates Live uniforms with ZERO view rebuilds.
    rt.pointer_move(10.0, 10.0);
    rt.pointer_down(10.0, 10.0);
    rt.pointer_up(10.0, 10.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.stats.commits, commits,
        "Live shader uniform update must not rebuild view"
    );
    let d1 = rt.core().element_shaders()[0].clone();
    assert_eq!(d1.params[0], [0.8, 0.2, 0.6, 0.9]);
    assert_eq!(d1.params[1][0], 1.0);
    assert_ne!(d0.state_hash, d1.state_hash);

    // Direct out-of-band Live::set also wakes the runtime live lane.
    assert!(rt.state.mix.set(0.9));
    assert!(rt.live_pending(), "Live::set wakes the runtime live lane");
}

#[test]
fn clock_is_opt_in_and_sleeps_when_static_or_hidden() {
    fn view_static(_: &(), _: &mut Cx<()>) -> El {
        el().size(32.0, 32.0)
            .fill(Color::WHITE)
            .shader(ElementShader::new(INVERT_WGSL))
    }
    let mut rt_static = Runtime::new((), view_static, (64.0, 64.0), Env::new(true, 1.0));
    assert!(
        !rt_static.frame(0.1),
        "static shader must let the window go idle"
    );
    assert_eq!(rt_static.core().element_shaders()[0].time, 0.0);
    assert_eq!(
        rt_static.core().motion.anim_sources() & AnimSource::SHADER_CLOCK,
        0
    );

    fn view_clock(_: &(), _: &mut Cx<()>) -> El {
        el().size(32.0, 32.0)
            .fill(Color::WHITE)
            .shader(ElementShader::new(CLOCK_RED_WGSL).with_clock())
    }
    let mut rt_clock = Runtime::new((), view_clock, (64.0, 64.0), Env::new(true, 1.0));
    assert!(
        rt_clock.frame(0.25),
        "opt-in clock shader keeps animating while visible"
    );
    assert_ne!(
        rt_clock.core().motion.anim_sources() & AnimSource::SHADER_CLOCK,
        0
    );
    let t0 = rt_clock.core().element_shaders()[0].time;
    assert!((t0 - 0.25).abs() < 1e-4, "expected time ~0.25, got {t0}");
    assert!(rt_clock.frame(0.5));
    let t1 = rt_clock.core().element_shaders()[0].time;
    assert!((t1 - 0.75).abs() < 1e-4, "expected time ~0.75, got {t1}");

    fn view_hidden(_: &(), _: &mut Cx<()>) -> El {
        el().size(32.0, 32.0)
            .fill(Color::WHITE)
            .opacity(0.0)
            .shader(ElementShader::new(CLOCK_RED_WGSL).with_clock())
    }
    let mut rt_hidden = Runtime::new((), view_hidden, (64.0, 64.0), Env::new(true, 1.0));
    assert!(
        !rt_hidden.frame(0.25),
        "zero-opacity clocked shader must sleep"
    );
    assert!(rt_hidden.core().element_shaders().is_empty());
}

#[test]
fn spec_clock_runs_only_while_visible() {
    fn view(position: &f32, _: &mut Cx<f32>) -> El {
        el().size(64.0, 64.0).clip_soft(0.0).child(
            el().absolute(*position, 0.0)
                .size(24.0, 24.0)
                .fill(Color::WHITE)
                .shader(ElementShader::new(
                    ShaderSpec::new(CLOCK_RED_WGSL).uses_time(true),
                )),
        )
    }
    let mut rt = Runtime::new(100.0, view, (64.0, 64.0), Env::new(true, 1.0));
    assert!(
        !rt.frame(0.25),
        "a clipped-out shader must not request frames"
    );
    assert_eq!(
        rt.core().motion.anim_sources() & AnimSource::SHADER_CLOCK,
        0
    );
    rt.update(|position, tx| {
        *position = 0.0;
        tx.instant();
    });
    assert!(rt.frame(0.25), "a visible shader requests frames");
    assert_ne!(
        rt.core().motion.anim_sources() & AnimSource::SHADER_CLOCK,
        0
    );
    rt.update(|position, tx| {
        *position = 100.0;
        tx.instant();
    });
    rt.frame(0.25);
    assert!(
        !rt.frame(0.25),
        "a shader moved outside its clip returns to idle"
    );
    assert_eq!(
        rt.core().motion.anim_sources() & AnimSource::SHADER_CLOCK,
        0
    );
}

#[test]
fn shader_clock_sleeps_behind_opaque_sibling_and_wakes_when_uncovered() {
    fn view(mode: &u8, _: &mut Cx<u8>) -> El {
        let shader = el()
            .absolute(30.0, 30.0)
            .size(20.0, 20.0)
            .fill(Color::WHITE)
            .shader(ElementShader::new(
                ShaderSpec::new(CLOCK_RED_WGSL).uses_time(true),
            ));
        let mut root = el().size(96.0, 96.0).child(shader);
        if *mode == 3 {
            root = root.child(el().absolute(0.0, 0.0).size(20.0, 20.0).backdrop_blur(4.0));
        }
        if *mode != 0 {
            let ink = if *mode == 2 {
                Color::BLACK.alpha(0.5)
            } else {
                Color::BLACK
            };
            root = root.child(el().absolute(20.0, 20.0).size(40.0, 40.0).fill(ink));
        }
        root
    }
    let mut rt = Runtime::new(1, view, (96.0, 96.0), Env::new(true, 1.0));
    assert!(
        !rt.frame(0.0),
        "a fully covered shader should let the window rest"
    );
    for (mode, active) in [(2, true), (1, false), (3, true), (0, true)] {
        rt.update(|state, tx| {
            *state = mode;
            tx.instant();
        });
        assert_eq!(rt.frame(0.0), active, "cover mode {mode}");
    }
}

#[test]
fn shader_clock_checks_clipped_pixels_across_later_subtrees() {
    fn view(mode: &u8, _: &mut Cx<u8>) -> El {
        let shader = el().absolute(-5.0, -5.0).size(40.0, 40.0)
            .fill(Color::WHITE)
            .shader(ElementShader::new(CLOCK_RED_WGSL).with_clock());
        let group = el().absolute(20.0, 20.0).size(30.0, 30.0)
            .clip_soft(0.0).layer_opacity(0.75).child(shader);
        let left = el().absolute(0.0, 0.0).size(15.0, 30.0).fill(Color::BLACK);
        let right = el().absolute(15.0, 0.0).size(15.0, 30.0).fill(Color::BLACK);
        let root = el().size(96.0, 96.0);
        if *mode == 0 {
            return root.child(group.child(left).child(right));
        }
        let right = match mode {
            2 => right.opacity(0.5),
            3 => right.size(14.0, 30.0),
            4 => right.corners([5.0; 4]),
            _ => right,
        };
        let covers = el().absolute(20.0, 20.0).size(30.0, 30.0).child(left).child(right);
        match mode {
            5 => root.child(covers).child(group),
            6 => root.child(group).child(covers.opacity(0.5)),
            7 => root.child(group).child(covers.cache()),
            8 => root.child(group).child(el().absolute(20.0, 20.0).size(30.0, 30.0).fill(Color::BLACK)),
            9 => root.child(group).child(covers.shader(ElementShader::new(INVERT_WGSL))),
            _ => root.child(group).child(covers),
        }
    }
    for mode in 0..=9 {
        let mut rt = Runtime::new(mode, view, (96.0, 96.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert_eq!(rt.core().motion.anim_sources() & AnimSource::SHADER_CLOCK != 0,
            matches!(mode, 2..=6 | 9), "cover mode {mode}");
    }
}

#[test]
fn shader_clock_rechecks_an_animated_cover_on_loop_frames() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        el().size(96.0, 96.0)
            .child(
                el().absolute(30.0, 30.0)
                    .size(20.0, 20.0)
                    .fill(Color::WHITE)
                    .shader(ElementShader::new(
                        ShaderSpec::new(CLOCK_RED_WGSL).uses_time(true),
                    )),
            )
            .child(
                el().absolute(20.0, 20.0)
                    .size(40.0, 40.0)
                    .fill(Color::BLACK)
                    .a11y_hidden()
                    .cycle(crate::Cycle {
                        period: 1.0,
                        phase: 0.0,
                        stops: &[(0.0, 1.0), (0.2, 1.0), (0.5, 0.2), (1.0, 1.0)],
                        still: 1.0,
                        fps: 10.0,
                    }),
            )
    }
    let mut rt = Runtime::new((), view, (96.0, 96.0), Env::new(true, 1.0));
    rt.frame(0.0);
    assert_ne!(
        rt.core().motion.anim_sources() & AnimSource::SHADER_CLOCK,
        0
    );
    let due = rt.wake_deadline().expect("cover cycle wake");
    rt.wall_start = Some(crate::time::now() - std::time::Duration::from_secs_f64(due + 0.31));
    assert!(!rt.core_mut().paint_cycle_tick());
    assert_eq!(
        rt.core_mut().loop_step(1.0 / 60.0),
        Err("a shader clock needs paint")
    );
    rt.frame(0.25);
    assert_ne!(
        rt.core().motion.anim_sources() & AnimSource::SHADER_CLOCK,
        0
    );
}

#[test]
fn damage_plan_tracks_shader_uniform_changes_within_bounds() {
    fn view(amount: &Live<f32>, _: &mut Cx<Live<f32>>) -> El {
        let shader = ElementShader::new(LIVE_TINT_WGSL).live_f32(amount);
        el().size(200.0, 200.0)
            .padding(10.0)
            .child(el().size(20.0, 20.0).fill(Color::WHITE).shader(shader))
    }
    let mut rt = Runtime::new(Live::new(0.0), view, (200.0, 200.0), Env::new(true, 1.0));
    let mut damage = Damage::default();
    let clear = [0.0, 0.0, 0.0, 1.0];
    let size = (200, 200);

    rt.frame(0.0);
    let atlas = GlyphAtlas::of(&rt.text.atlas);
    let _ = damage.plan_with(&rt.instances, size, clear, 1, atlas, true, false);

    // Unchanged frame -> zero damage (minimal 1x1 keepalive rect).
    rt.frame(0.0);
    let atlas = GlyphAtlas::of(&rt.text.atlas);
    assert_eq!(
        damage.plan_with(&rt.instances, size, clear, 1, atlas, true, false),
        Plan::Part {
            draw: vec![[0, 0, 1, 1]],
            present: vec![[0, 0, 1, 1]]
        }
    );

    // Mutating Live uniform -> partial damage covering the 20x20 shaded rect at (10, 10).
    rt.state.set(0.5);
    rt.frame(1.0 / 60.0);
    let atlas = GlyphAtlas::of(&rt.text.atlas);
    match damage.plan_with(&rt.instances, size, clear, 1, atlas, true, false) {
        Plan::Part { draw, .. } => {
            // Damage::plan pads instance bounds by 2 px for antialiasing.
            assert_eq!(
                draw,
                vec![[8, 8, 24, 24]],
                "expected partial damage on shaded element only"
            );
        }
        other => panic!("expected partial damage for Live shader uniform update, got {other:?}"),
    }
}

#[test]
fn cpu_painter_falls_back_to_unshaded_element() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        el().size(64.0, 64.0).padding(8.0).child(
            el().size(32.0, 32.0)
                .fill(srgb_color(1.0, 0.0, 0.0))
                .shader(ElementShader::new(INVERT_WGSL)),
        )
    }
    let mut rt = Runtime::new((), view, (64.0, 64.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let mut painter = CpuPainter::new(1);
    let mut bgra = vec![0u8; 64 * 64 * 4];
    let scene = CpuScene::new(
        &rt.instances,
        &rt.text.atlas,
        &rt.images,
        (64, 64),
        [0.0, 0.0, 0.0, 1.0],
    );
    let mut target = CpuTarget::new(&mut bgra, 64, 64);
    painter
        .paint(&scene, &mut target)
        .expect("CpuPainter paints shaded element unshaded");
    // CpuPainter outputs BGRA: inside [8..40, 8..40] must be unshaded red (B=0, G=0, R=255, A=255).
    let inside = pixel_at(&bgra, 64, 20, 20);
    assert_eq!(
        inside,
        [0, 0, 255, 255],
        "CpuPainter must render shaded element unshaded"
    );
    let outside = pixel_at(&bgra, 64, 2, 2);
    assert_eq!(
        outside,
        [0, 0, 0, 255],
        "background outside element must stay clear black"
    );
}

#[test]
fn gpu_custom_wgsl_invert_shader_transforms_exact_pixels() {
    let Some(gpu) = Gpu::test_headless() else {
        return;
    };
    fn view(_: &(), _: &mut Cx<()>) -> El {
        el().size(64.0, 64.0).padding(8.0).child(
            el().size(32.0, 32.0)
                .fill(srgb_color(0.2, 0.4, 0.8))
                .shader(ElementShader::new(INVERT_WGSL)),
        )
    }
    let mut rt = Runtime::new((), view, (64.0, 64.0), Env::new(true, 1.0));
    rt.transparent = true;
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    let target = Offscreen::new(&gpu.device, 64, 64);

    rt.frame(0.0);
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let rgba = target.read(&gpu.device);

    assert_eq!(
        renderer.layer_stats().extra_passes,
        2,
        "1 isolated subtree pass + 1 shader pass"
    );
    // sRGB(0.2, 0.4, 0.8) inverted -> sRGB(0.8, 0.6, 0.2) -> (204, 153, 51, 255).
    assert_rgba_near(
        pixel_at(&rgba, 64, 24, 24),
        [204, 153, 51, 255],
        3,
        "inverted interior (srgb_blend)",
    );
    assert_rgba_near(
        pixel_at(&rgba, 64, 2, 2),
        [0, 0, 0, 0],
        0,
        "transparent outside",
    );

    // Linear-light mode produces the exact same visual output through hobel_sample_srgb / hobel_from_srgb.
    rt.set_srgb_blend(false);
    let mut linear_renderer = Renderer::new(&gpu.device, crate::render::OFFSCREEN_FORMAT_LINEAR);
    linear_renderer.set_srgb_blend(false);
    let linear_target =
        Offscreen::with_format(&gpu.device, 64, 64, crate::render::OFFSCREEN_FORMAT_LINEAR);
    rt.frame(0.0);
    linear_renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &linear_target, &mut rt);
    let linear_rgba = linear_target.read(&gpu.device);
    assert_rgba_near(
        pixel_at(&linear_rgba, 64, 24, 24),
        [204, 153, 51, 255],
        3,
        "inverted interior (linear)",
    );
}

#[test]
fn gpu_live_uniform_tint_shader_updates_pixels_without_view_rebuild() {
    let Some(gpu) = Gpu::test_headless() else {
        return;
    };
    struct State {
        amount: Live<f32>,
        tint: Live<[f32; 4]>,
    }
    fn view(s: &State, _: &mut Cx<State>) -> El {
        el().size(64.0, 64.0).padding(8.0).child(
            el().size(32.0, 32.0).fill(Color::WHITE).shader(
                ElementShader::new(LIVE_TINT_WGSL)
                    .live_f32(&s.amount)
                    .live_vec4(&s.tint),
            ),
        )
    }
    let state = State {
        amount: Live::new(0.0),
        tint: Live::new([0.0, 1.0, 0.0, 1.0]),
    };
    let mut rt = Runtime::new(state, view, (64.0, 64.0), Env::new(true, 1.0));
    rt.transparent = true;
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    let target = Offscreen::new(&gpu.device, 64, 64);

    // Frame 1: amount = 0.0 -> pure white.
    rt.frame(0.0);
    let commits = rt.stats.commits;
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let rgba1 = target.read(&gpu.device);
    assert_rgba_near(
        pixel_at(&rgba1, 64, 24, 24),
        [255, 255, 255, 255],
        2,
        "frame 1 white",
    );

    // Frame 2: update Live values -> pure green with ZERO view rebuilds.
    rt.state.amount.set(1.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.stats.commits, commits,
        "Live uniform update must skip view rebuild"
    );
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let rgba2 = target.read(&gpu.device);
    assert_rgba_near(
        pixel_at(&rgba2, 64, 24, 24),
        [0, 255, 0, 255],
        2,
        "frame 2 green",
    );
}

#[test]
fn gpu_clocked_shader_advances_output_with_time() {
    let Some(gpu) = Gpu::test_headless() else {
        return;
    };
    fn view(_: &(), _: &mut Cx<()>) -> El {
        // Empty element (no fill) still renders synthetic shader output within its bounds.
        el().size(32.0, 32.0)
            .shader(ElementShader::new(CLOCK_RED_WGSL).with_clock())
    }
    let mut rt = Runtime::new((), view, (32.0, 32.0), Env::new(true, 1.0));
    rt.transparent = true;
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    let target = Offscreen::new(&gpu.device, 32, 32);

    assert!(rt.frame(0.25));
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let rgba1 = target.read(&gpu.device);
    assert_rgba_near(pixel_at(&rgba1, 32, 16, 16), [64, 0, 0, 255], 3, "t = 0.25");

    assert!(rt.frame(0.5));
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let rgba2 = target.read(&gpu.device);
    assert_rgba_near(
        pixel_at(&rgba2, 32, 16, 16),
        [191, 0, 0, 255],
        3,
        "t = 0.75",
    );
}

#[test]
fn gpu_shader_respects_clip_and_opacity() {
    let Some(gpu) = Gpu::test_headless() else {
        return;
    };
    fn view(_: &(), _: &mut Cx<()>) -> El {
        el().size(64.0, 64.0).child(
            el().size(24.0, 24.0).clip_soft(0.0).child(
                el().size(48.0, 48.0)
                    .fill(srgb_color(1.0, 0.0, 0.0))
                    .opacity(0.5)
                    .shader(ElementShader::new(INVERT_WGSL)),
            ),
        )
    }
    let mut rt = Runtime::new((), view, (64.0, 64.0), Env::new(true, 1.0));
    rt.transparent = true;
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    let target = Offscreen::new(&gpu.device, 64, 64);

    rt.frame(0.0);
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
    let rgba = target.read(&gpu.device);

    // Red inverted -> cyan (0, 255, 255), composited at opacity 0.5 -> premultiplied (0, 128, 128, 128).
    let inside = pixel_at(&rgba, 64, 12, 12);
    assert_rgba_near(
        inside,
        [0, 128, 128, 128],
        4,
        "clipped shaded interior at 0.5 opacity",
    );
    // Outside the 24x24 clip must remain transparent.
    let clipped = pixel_at(&rgba, 64, 36, 36);
    assert_rgba_near(clipped, [0, 0, 0, 0], 0, "outside parent clip");
}

#[test]
fn gpu_shader_inherits_rounded_and_continuous_clips() {
    let Some(gpu) = Gpu::test_headless() else {
        return;
    };
    fn view(state: &(bool, bool), _: &mut Cx<(bool, bool)>) -> El {
        let child = el()
            .absolute(-8.0, -8.0)
            .size(64.0, 48.0)
            .fill(Color::WHITE);
        let child = if state.0 {
            child.shader(ElementShader::new("@fragment fn fs_main(i: HobelShaderIn) -> @location(0) vec4<f32> { return hobel_sample(i.uv); }"))
        } else {
            child
        };
        let parent = el()
            .absolute(8.0, 8.0)
            .size(48.0, 32.0)
            .corners([12.0, 4.0, 0.0, 8.0]);
        let parent = if state.1 {
            parent.continuous_corners()
        } else {
            parent
        };
        el().size(64.0, 48.0)
            .child(parent.clip_rounded(2.0).child(child))
    }
    let format = wgpu::TextureFormat::Rgba8Unorm;
    for continuous in [false, true] {
        let mut outputs = Vec::new();
        for shader in [false, true] {
            let mut rt = Runtime::new(
                (shader, continuous),
                view,
                (64.0, 48.0),
                Env::new(true, 1.0),
            );
            rt.transparent = true;
            let mut renderer = Renderer::new(&gpu.device, format);
            let target = Offscreen::with_format(&gpu.device, 64, 48, format);
            rt.frame(0.0);
            renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
            outputs.push(target.read(&gpu.device));
        }
        for (i, (plain, shaded)) in outputs[0].iter().zip(&outputs[1]).enumerate() {
            assert!(
                plain.abs_diff(*shaded) <= 2,
                "continuous={continuous}, pixel=({}, {}) channel={} plain={plain} shaded={shaded}",
                i / 4 % 64,
                i / 4 / 64,
                i % 4
            );
        }
    }
}

#[test]
fn gpu_invalid_wgsl_falls_back_gracefully_to_unshaded() {
    let Some(gpu) = Gpu::test_headless() else {
        return;
    };
    let bad_sources = [
        "this is not valid wgsl !!!",
        "@fragment fn fs_main(in: HobelShaderIn) -> @location(0) vec4<f32> { return missing_ident; }",
        "@fragment fn wrong_entry_name(in: HobelShaderIn) -> @location(0) vec4<f32> { return hobel_sample(in.uv); }",
    ];
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    let target = Offscreen::new(&gpu.device, 64, 64);

    for bad in bad_sources {
        let spec = ShaderSpec::new(bad);
        let hash = spec.content_hash();
        let mut rt = Runtime::new(
            spec,
            |spec: &ShaderSpec, _: &mut Cx<ShaderSpec>| {
                el().size(64.0, 64.0).padding(8.0).child(
                    el().size(32.0, 32.0)
                        .fill(srgb_color(0.0, 0.0, 1.0))
                        .shader(ElementShader::new(spec)),
                )
            },
            (64.0, 64.0),
            Env::new(true, 1.0),
        );
        rt.transparent = true;
        rt.frame(0.0);
        renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
        let rgba = target.read(&gpu.device);
        assert_rgba_near(
            pixel_at(&rgba, 64, 24, 24),
            [0, 0, 255, 255],
            2,
            "invalid WGSL must fall back to unshaded blue",
        );
        assert_eq!(
            renderer.layer_stats().extra_passes,
            0,
            "broken shader falls back inline"
        );
        assert!(
            renderer
                .layers
                .element_shaders
                .as_ref()
                .is_some_and(|c| c.is_broken(hash)),
            "invalid shader must be cached as Broken"
        );
    }
}

#[test]
fn gpu_pipeline_cache_reuses_content_hash_and_bounds_entries() {
    let Some(gpu) = Gpu::test_headless() else {
        return;
    };
    let mut cache = Cache::new(&gpu.device);
    let a = ShaderSpec::new(INVERT_WGSL);
    let b = ShaderSpec::new(INVERT_WGSL.to_string());
    assert!(cache.prepare_pipeline(&gpu.device, &a).is_some());
    assert!(cache.prepare_pipeline(&gpu.device, &b).is_some());
    assert_eq!(
        cache.len(),
        1,
        "identical WGSL source shares one pipeline entry"
    );

    for i in 0..(MAX_SHADER_PIPELINES + 8) {
        let src = format!(
            "@fragment fn fs_main(in: HobelShaderIn) -> @location(0) vec4<f32> {{ let k = {i}.0 * 0.001; return hobel_sample(in.uv) * (1.0 - k); }}"
        );
        let spec = ShaderSpec::new(src);
        assert!(cache.prepare_pipeline(&gpu.device, &spec).is_some());
    }
    assert_eq!(
        cache.len(),
        MAX_SHADER_PIPELINES,
        "pipeline cache stays bounded"
    );
}
