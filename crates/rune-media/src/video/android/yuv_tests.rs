use super::{Crop, Plane, pack};
use crate::native_surface::{ColorInfo, Format, Orient};

#[test]
fn cropped_yuv_ignores_padding_and_interlaced_chroma() {
    let y = [0, 0, 0, 0, 99, 99, 0, 0, 0, 0, 99, 99, 0, 0, 1, 2, 99, 99, 0, 0, 3, 4];
    let u = [0, 90, 0, 90, 99, 99, 0, 90, 5];
    let v = [0, 90, 0, 90, 99, 99, 0, 90, 6];
    let crop = Crop { left: 2, top: 2, width: 2, height: 2 };
    let pack_planes = |u, v| {
        pack(crop, [
            Plane { data: &y, row: 6, pixel: 1 },
            Plane { data: u, row: 6, pixel: 2 },
            Plane { data: v, row: 6, pixel: 2 },
        ], Format::Nv12Video, ColorInfo::default(), Orient::UP)
    };
    let frame = pack_planes(&u, &v).unwrap();
    assert_eq!(frame.format, Format::Nv12Video);
    assert_eq!(frame.planes, [vec![1, 2, 3, 4], vec![5, 6]]);
    let Err(error) = pack_planes(&u[..8], &v) else { panic!("accepted truncated chroma") };
    assert_eq!(error, "Android YUV plane is truncated");
}

#[test]
fn odd_planar_picture_rotates_into_bgra_with_opaque_alpha() {
    let crop = Crop { left: 0, top: 0, width: 3, height: 1 };
    let frame = pack(crop, [
        Plane { data: &[0, 128, 255], row: 3, pixel: 1 },
        Plane { data: &[128, 128], row: 2, pixel: 1 },
        Plane { data: &[128, 128], row: 2, pixel: 1 },
    ], Format::Nv12Full, ColorInfo::default(), Orient([0, 1, -1, 0])).unwrap();
    assert_eq!((frame.width, frame.height, frame.format), (1, 3, Format::Bgra));
    assert_eq!(frame.planes[0], [0, 0, 0, 255, 128, 128, 128, 255, 255, 255, 255, 255]);
}
