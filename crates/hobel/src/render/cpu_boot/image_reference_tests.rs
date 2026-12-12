//! Independent f64 oracle for the two-image CPU/GPU comparison fixture.
//!
//! sRGB texture decoding and fixed-point blending admit implementation precision differences:
//! <https://microsoft.github.io/DirectX-Specs/d3d/archive/D3D11_3_FunctionalSpec.htm#3.2.3.7>
//! and <https://microsoft.github.io/DirectX-Specs/d3d/archive/D3D11_3_FunctionalSpec.htm#17.5>.

const W: usize = 96;
const H: usize = 64;
const CLEAR: [f64; 4] = [15.0, 20.0, 31.0, 255.0];

/// The fixture's straight-alpha source texel, premultiplied in encoded byte units.
fn texel(x: usize, y: usize) -> [f64; 4] {
    let alpha = if x == 0 { 128.0 / 255.0 } else { 1.0 };
    [
        x as f64 * 16.0 * alpha,
        y as f64 * 16.0 * alpha,
        (200 - x * 8) as f64 * alpha,
        255.0 * alpha,
    ]
}

/// Evaluate ideal bilinear filtering and source-over in f64, independent of the production
/// shader, its sRGB lookup tables, and its fixed-point CPU blend implementation.
fn image(
    x: usize,
    y: usize,
    rect: [f64; 4],
    origin: [usize; 2],
    span: [f64; 2],
    opacity: f64,
    radius: f64,
) -> [u8; 4] {
    let pos = [x as f64 + 0.5, y as f64 + 0.5];
    let local = [
        (pos[0] - rect[0]) * span[0] / rect[2] - 0.5,
        (pos[1] - rect[1]) * span[1] / rect[3] - 0.5,
    ];
    let base = [local[0].floor(), local[1].floor()];
    let fraction = [local[0] - base[0], local[1] - base[1]];
    let mut filtered = [0.0; 4];
    for dy in 0..2 {
        for dx in 0..2 {
            let tx = origin[0] + (base[0] as i32 + dx).clamp(0, span[0] as i32 - 1) as usize;
            let ty = origin[1] + (base[1] as i32 + dy).clamp(0, span[1] as i32 - 1) as usize;
            let wx = if dx == 0 {
                1.0 - fraction[0]
            } else {
                fraction[0]
            };
            let wy = if dy == 0 {
                1.0 - fraction[1]
            } else {
                fraction[1]
            };
            for (sum, value) in filtered.iter_mut().zip(texel(tx, ty)) {
                *sum += value * wx * wy;
            }
        }
    }

    let qx = (pos[0] - rect[0] - rect[2] / 2.0).abs() - rect[2] / 2.0 + radius;
    let qy = (pos[1] - rect[1] - rect[3] / 2.0).abs() - rect[3] / 2.0 + radius;
    let distance = qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - radius;
    let coverage = (0.5 - distance).clamp(0.0, 1.0);
    let alpha = filtered[3] / 255.0 * opacity * coverage;
    let rgba = std::array::from_fn::<_, 4, _>(|channel| {
        (filtered[channel] * opacity * coverage + CLEAR[channel] * (1.0 - alpha)).round() as u8
    });
    [rgba[2], rgba[1], rgba[0], rgba[3]]
}

fn expected(x: usize, y: usize) -> [u8; 4] {
    if (8..40).contains(&x) && (8..40).contains(&y) {
        image(x, y, [8.0, 8.0, 32.0, 32.0], [0, 0], [16.0, 16.0], 0.9, 6.0)
    } else if (48..84).contains(&x) && (12..52).contains(&y) {
        image(
            x,
            y,
            [48.0, 12.0, 36.0, 40.0],
            [3, 2],
            [7.5, 9.25],
            1.0,
            0.0,
        )
    } else {
        [31, 20, 15, 255]
    }
}

pub(super) fn assert_fixture_matches(cpu: &[u8], gpu: &[u8]) {
    assert_eq!(cpu.len(), W * H * 4);
    assert_eq!(gpu.len(), W * H * 4);
    for y in 0..H {
        for x in 0..W {
            let ideal = expected(x, y);
            let at = (y * W + x) * 4;
            for (label, actual) in [("CPU", &cpu[at..at + 4]), ("GPU", &gpu[at..at + 4])] {
                assert!(
                    actual.iter().zip(ideal).all(|(a, b)| a.abs_diff(b) <= 1),
                    "{label} image ({x}, {y}) differs from ideal: {actual:?} vs {ideal:?}"
                );
            }
        }
    }
}
