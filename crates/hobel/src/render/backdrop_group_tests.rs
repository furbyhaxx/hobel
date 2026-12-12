use super::*;
use bytemuck::Zeroable;

fn blur(at: u32, x: f32, y: f32, key: u64) -> (u32, Instance) {
    let mut instance = Instance::zeroed();
    instance.rect = [x, y, 100.0, 20.0];
    instance.clip = NO_CLIP;
    instance.params = [1.0, KIND_BACKDROP_BLUR, 0.0, 1.0];
    instance.uv = pack_u64_f32(key);
    (at, instance)
}

#[test]
fn consecutive_rows_share_one_capture() {
    let rows: Vec<_> = (0..10)
        .map(|i| blur(i, 20.0, 20.0 + i as f32 * 26.0, 1))
        .collect();
    let planned = captures(&rows, (512, 512));
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0].members.len(), 10);
}

#[test]
fn overlap_intervening_draws_and_sparse_unions_split_captures() {
    assert_eq!(
        captures(
            &[blur(0, 20.0, 20.0, 1), blur(1, 20.0, 39.0, 1)],
            (512, 512)
        )
        .len(),
        2
    );
    assert_eq!(
        captures(
            &[blur(0, 20.0, 20.0, 1), blur(1, 20.0, 42.0, 1)],
            (512, 512)
        )
        .len(),
        2
    );
    assert_eq!(
        captures(
            &[blur(0, 20.0, 20.0, 1), blur(2, 20.0, 45.0, 1)],
            (512, 512)
        )
        .len(),
        2
    );
    assert_eq!(
        captures(
            &[blur(0, 20.0, 20.0, 1), blur(1, 300.0, 300.0, 1)],
            (512, 512)
        )
        .len(),
        2
    );
}

#[test]
fn grouped_rows_reuse_one_prepared_blur_and_match_individual_pixels() {
    use crate::{el, Color, Cx, El, Env, Runtime};
    let Some(gpu) = Gpu::test_headless() else {
        return;
    };
    fn view(grouped: &bool, _: &mut Cx<bool>) -> El {
        let mut root = el().size(160.0, 320.0).fill(Color::BLACK).child(
            el().absolute(50.0, 0.0)
                .size(40.0, 320.0)
                .fill(Color::WHITE),
        );
        for i in 0..10 {
            let row = el()
                .absolute(20.0, 20.0 + i as f32 * 26.0)
                .size(100.0, 20.0)
                .backdrop_blur(1.0);
            root = root.child(if *grouped {
                row.backdrop_group("rows")
            } else {
                row
            });
        }
        root
    }
    let draw = |grouped, split_range| {
        ENCODED.with(|n| n.set(0));
        let mut rt = Runtime::new(grouped, view, (160.0, 320.0), Env::new(true, 1.0));
        let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
        let target = Offscreen::new(&gpu.device, 160, 320);
        rt.frame(0.0);
        renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut rt);
        if split_range {
            let middle = renderer.backdrop_blur.as_ref().unwrap().records[5].at;
            ENCODED.with(|n| n.set(0));
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            renderer.encode_layers(&mut encoder);
            renderer.draw_target_range_with(
                &mut encoder,
                &target.view,
                OFFSCREEN_FORMAT,
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                0..middle,
                &mut |_, _| {},
            );
            renderer.draw_target_range_with(
                &mut encoder,
                &target.view,
                OFFSCREEN_FORMAT,
                wgpu::LoadOp::Load,
                middle..renderer.count,
                &mut |_, _| {},
            );
            target.copy(&mut encoder);
            renderer.submit(&gpu.queue, encoder);
        }
        let slots: Vec<_> = renderer
            .backdrop_blur
            .as_ref()
            .unwrap()
            .records
            .iter()
            .map(|r| r.slot)
            .collect();
        (
            target.read(&gpu.device),
            slots,
            ENCODED.with(std::cell::Cell::get),
        )
    };
    let (grouped, slots, grouped_passes) = draw(true, false);
    let (separate, separate_slots, separate_passes) = draw(false, false);
    let (split, _, split_passes) = draw(true, true);
    assert_eq!(slots.len(), 10);
    assert!(slots.iter().all(|slot| *slot == slots[0]));
    assert_eq!(separate_slots.len(), 10);
    assert!(separate_slots.windows(2).all(|w| w[0] != w[1]));
    assert_eq!(grouped_passes, 1);
    assert_eq!(separate_passes, 10);
    assert_eq!(split_passes, 2);
    assert_eq!(grouped, split);
    let max_difference = grouped
        .iter()
        .zip(&separate)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    assert!(
        max_difference <= 3,
        "grouped pixels differ by {max_difference}"
    );
}
