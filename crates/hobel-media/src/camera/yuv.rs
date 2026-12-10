use crate::native_surface::{ByteFrame, ColorInfo, Format};

pub(super) struct Plane<'a> {
    pub(super) data: &'a [u8],
    pub(super) row: usize,
    pub(super) pixel: usize,
}

impl Plane<'_> {
    fn fits(&self, w: usize, h: usize) -> bool {
        let last = (h - 1).checked_mul(self.row).and_then(|row| {
            (w - 1)
                .checked_mul(self.pixel)
                .and_then(|x| row.checked_add(x))
        });
        last.is_some_and(|i| i < self.data.len())
    }

    fn at(&self, x: usize, y: usize) -> i32 {
        i32::from(self.data[y * self.row + x * self.pixel])
    }
}

pub(super) fn bgra([w, h]: [usize; 2], [y, u, v]: [Plane<'_>; 3]) -> Option<ByteFrame> {
    if w == 0
        || h == 0
        || w > 16384
        || h > 16384
        || !y.fits(w, h)
        || !u.fits(w.div_ceil(2), h.div_ceil(2))
        || !v.fits(w.div_ceil(2), h.div_ceil(2))
    {
        return None;
    }
    let mut pixels = Vec::with_capacity(w * h * 4);
    for row in 0..h {
        for col in 0..w {
            let y = y.at(col, row) * 256;
            let u = u.at(col / 2, row / 2) - 128;
            let v = v.at(col / 2, row / 2) - 128;
            let byte = |x: i32| ((x + 128) >> 8).clamp(0, 255) as u8;
            pixels.extend_from_slice(&[
                byte(y + 454 * u),
                byte(y - 88 * u - 183 * v),
                byte(y + 359 * v),
                255,
            ]);
        }
    }
    Some(ByteFrame {
        width: w as u32,
        height: h as u32,
        format: Format::Bgra,
        color: ColorInfo::default(),
        planes: [pixels, Vec::new()],
    })
}
