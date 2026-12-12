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
